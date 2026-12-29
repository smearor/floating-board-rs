//! Standalone rotation-contract demo: a `FloatingBoard` with a single
//! card whose two buttons rotate it - never directly. Every click
//! calls `io.smearor.Rotation1.RotateBy` on the session bus; the call
//! loops back into this same process where `CardRotationBackend`
//! applies it to the card. A label listens for `PropertiesChanged`
//! and re-reads `GetRotation` over D-Bus, so the full contract
//! (method call + property read + change signal) is exercised
//! without any local shortcut - that round-trip IS the test.
//!
//! External peers behave identically, e.g.:
//! `busctl --user call io.smearor.floating-board.rotation-contract
//!   /io/smearor/Rotation io.smearor.Rotation1 RotateBy d 90`
//!
//! Run with `cargo run --example rotation_contract`.

use floating_board::CardConfig;
use floating_board::CardRotationBackend;
use floating_board::FloatingBoard;
use glib::Propagation;
use glib::spawn_future_local;
use glib::variant::ToVariant;
use gtk4::gio::DBusCallFlags;
use gtk4::gio::DBusConnection;
use gtk4::gio::DBusSignalFlags;
use gtk4::gio::SignalSubscription;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use gtk4::{Align, Application, ApplicationWindow, Box, Button, Label, Orientation};
use smearor_rotation_dbus::EnvironmentOverrides;
use smearor_rotation_dbus::RotationService;
use std::cell::RefCell;
use std::rc::Rc;
use tracing::warn;
use tracing_subscriber::EnvFilter;

/// The application's well-known bus name - gio claims it for the
/// `Application` id, and the buttons call back into it.
const BUS_NAME: &str = "io.smearor.floating-board.rotation-contract";
const OBJECT_PATH: &str = smearor_rotation_dbus::OBJECT_PATH;
const INTERFACE: &str = smearor_rotation_dbus::INTERFACE_NAME;
const ROTATE_STEP_DEGREES: f64 = 90.0;
const DBUS_TIMEOUT_MS: i32 = 2_000;

fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let application = Application::new(Some(BUS_NAME), Default::default());
    application.connect_activate(build_ui);
    application.run();
}

/// The whole contract loop lives here: the buttons never touch the
/// card - every rotation goes `D-Bus -> CardRotationBackend -> card`,
/// and the label comes back through `PropertiesChanged` +
/// `GetRotation`.
fn build_ui(application: &Application) {
    let backdrop = Label::new(Some("The card's buttons rotate it over D-Bus - busctl works too"));
    let board = FloatingBoard::new(&backdrop);

    let rotation_label = Label::new(Some("Rotation: -"));
    let left = Button::with_label("⟲ -90°");
    let right = Button::with_label("⟳ +90°");
    let buttons = Box::new(Orientation::Horizontal, 12);
    buttons.set_halign(Align::Center);
    buttons.append(&left);
    buttons.append(&right);
    let content = Box::new(Orientation::Vertical, 12);
    content.set_valign(Align::Center);
    content.append(&buttons);
    content.append(&rotation_label);
    let card_id = board.add_card(
        &content,
        CardConfig {
            title: Some("Rotation contract".to_string()),
            ..Default::default()
        },
    );

    let window = ApplicationWindow::builder()
        .application(application)
        .title("Rotation contract")
        .default_width(700)
        .default_height(500)
        .child(&board)
        .build();

    let Some(connection) = application.dbus_connection() else {
        warn!("no session bus - the contract is disabled, buttons will fail");
        window.present();
        return;
    };

    // P7a wiring: the card hosts `io.smearor.Rotation1` through
    // `CardRotationBackend`; spawn-env overrides apply like in a real
    // app (`IO_SMEAROR_ROTATION_*`).
    let backend = Rc::new(CardRotationBackend::new(&board, &card_id));
    EnvironmentOverrides::from_env().apply(&*backend);
    let service = RotationService::register_backend(&connection, backend);
    let subscription = subscribe_rotation_changed(&connection, &rotation_label);
    refresh_rotation_label(connection.clone(), rotation_label.clone());

    // The service unregisters the object and the subscription
    // unsubscribes on drop - keep both until the window is gone.
    let keep_alive = RefCell::new(Some((service, subscription)));
    window.connect_close_request(move |_| {
        drop(keep_alive.borrow_mut().take());
        Propagation::Proceed
    });

    connect_rotate_button(&left, &connection, -ROTATE_STEP_DEGREES);
    connect_rotate_button(&right, &connection, ROTATE_STEP_DEGREES);

    window.present();
}

/// `clicked` -> `RotateBy` on the session bus - async, because the
/// same main loop must dispatch the incoming call; a blocking
/// `call_sync` would deadlock.
fn connect_rotate_button(button: &Button, connection: &DBusConnection, delta_degrees: f64) {
    let connection = connection.clone();
    button.connect_clicked(move |_| {
        let connection = connection.clone();
        spawn_future_local(async move {
            let result = connection
                .call_future(
                    Some(BUS_NAME),
                    OBJECT_PATH,
                    INTERFACE,
                    "RotateBy",
                    Some(&(delta_degrees,).to_variant()),
                    None,
                    DBusCallFlags::NONE,
                    DBUS_TIMEOUT_MS,
                )
                .await;
            if let Err(error) = result {
                warn!(%error, "RotateBy({delta_degrees}) over D-Bus failed");
            }
        });
    });
}

/// `PropertiesChanged` on the contract -> re-read `GetRotation` over
/// D-Bus and update the label: the signal/read-back path is part of
/// the loop, nothing reads the card locally.
fn subscribe_rotation_changed(connection: &DBusConnection, label: &Label) -> SignalSubscription {
    let label = label.clone();
    let reader = connection.clone();
    connection.subscribe_to_signal(
        Some(BUS_NAME),
        Some("org.freedesktop.DBus.Properties"),
        Some("PropertiesChanged"),
        Some(OBJECT_PATH),
        Some(INTERFACE),
        DBusSignalFlags::NONE,
        move |_| refresh_rotation_label(reader.clone(), label.clone()),
    )
}

/// One `GetRotation` round-trip -> label text.
fn refresh_rotation_label(connection: DBusConnection, label: Label) {
    spawn_future_local(async move {
        let Ok(reply) = connection
            .call_future(Some(BUS_NAME), OBJECT_PATH, INTERFACE, "GetRotation", None, None, DBusCallFlags::NONE, DBUS_TIMEOUT_MS)
            .await
        else {
            return;
        };
        if let Some((degrees,)) = reply.get::<(f64,)>() {
            label.set_text(&format!("Rotation: {degrees:.0}°"));
        }
    });
}
