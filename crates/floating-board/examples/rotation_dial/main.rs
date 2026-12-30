//! `RotationDial` on a fixed circle card driving the board's view
//! rotation through `ViewRotationBackend` - the same backend served
//! as `io.smearor.Rotation1`, so `busctl` drives it identically:
//!
//! `busctl --user call io.smearor.floating-board.rotation-dial
//!   /io/smearor/Rotation io.smearor.Rotation1 RotateBy d 90`
//! `busctl --user set-property io.smearor.floating-board.rotation-dial
//!   /io/smearor/Rotation io.smearor.Rotation1 GestureRotation b false`
//!
//! What it exercises:
//! - The dial sits on a card inside the rotated workspace - its
//!   `CounterRotation::View` keeps chrome and needle upright for the
//!   viewer while the card frame turns underneath.
//! - The card toggle and the D-Bus `GestureRotation` property both
//!   switch the board's empty-space rotate gesture.
//! - The workspace grid on the backdrop is painted through the live
//!   `view.to_widget` mapping, so view rotation *and* pan are visible.
//! - The bottom satellite strip carries the gesture toggle, a live
//!   `Rotation` readout and a "Center" button that calls `goto_card` -
//!   the recenter that puts the rotation pivot back under the card
//!   after an empty-space twist moved `shown.center` away.
//!
//! Run with `cargo run --example rotation_dial`.

use floating_board::CardAnchor;
use floating_board::CardConfig;
use floating_board::CardContent;
use floating_board::CardId;
use floating_board::CardSatellites;
use floating_board::CardShape;
use floating_board::FloatingBoard;
use floating_board::GotoRotation;
use floating_board::GotoTransition;
use floating_board::SatelliteConfig;
use floating_board::ViewRotationBackend;
use glib::Propagation;
use glib::WeakRef;
use gtk4::DrawingArea;
use gtk4::prelude::*;
use libadwaita as adw;
use smearor_commons_color::Alpha;
use smearor_commons_color::Color;
use smearor_commons_drawing::DrawPrimitiveOps;
use smearor_commons_drawing::FillCircle;
use smearor_commons_drawing::StrokePolyline;
use smearor_commons_drawing::gtk::drawing_target;
use smearor_commons_geometry::Circle;
use smearor_commons_geometry::EighthTurn;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Polyline;
use smearor_commons_geometry::QuarterTurn;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Vec2;
use smearor_rotation_controls::CounterRotation;
use smearor_rotation_controls::RotationDial;
use smearor_rotation_dbus::EnvironmentOverrides;
use smearor_rotation_dbus::RotationService;
use smearor_rotation_model::AllowedRotations;
use smearor_rotation_model::RotationMode;
use smearor_wrot_rotation::RotationBackend;
use smearor_wrot_rotation::property_name;
use std::cell::RefCell;
use std::rc::Rc;
use tracing::warn;
use tracing_subscriber::EnvFilter;

/// The application's well-known bus name - gio claims it for the
/// `Application` id, and the served `Rotation1` object lives on it.
const BUS_NAME: &str = "io.smearor.floating-board.rotation-dial";
/// Workspace grid pitch in workspace pixels.
const GRID_SPACING: f64 = 64.0;

fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let application = adw::Application::new(Some(BUS_NAME), Default::default());
    application.connect_activate(build_ui);
    application.run();
}

/// A workspace-space grid painted on the backdrop through the live
/// `view.to_widget` mapping - the grid rotates and pans with the
/// camera, repainted on `view-changed`. The returned slot takes the
/// board's `WeakRef` after construction (the board needs the grid as
/// its content first); a `WeakRef` cloned *before* `set` stays empty,
/// so the indirection goes through `RefCell` instead.
fn grid() -> (DrawingArea, Rc<RefCell<WeakRef<FloatingBoard>>>) {
    let board_slot: Rc<RefCell<WeakRef<FloatingBoard>>> = Rc::new(RefCell::new(WeakRef::new()));
    let target = drawing_target(None, {
        let board_slot = board_slot.clone();
        move |target| {
            let Some(board) = board_slot.borrow().upgrade() else {
                return;
            };
            let size = target.size().to_f64().with_unit::<Pixels>();
            let widget = Rect::<Pixels>::from_size(size);
            let view = board.view();
            let shown = view.shown_region(size);
            let ink = Color::<f64>::new(0.3, 0.35, 0.45);
            let line = |a: Vec2<Pixels>, b: Vec2<Pixels>, alpha: f64| {
                let a = view.to_widget(a, widget);
                let b = view.to_widget(b, widget);
                StrokePolyline::new(Polyline::new(vec![a, b]), ink, Pixels::new(1.0f32), Alpha::new(alpha))
            };
            let x0 = (shown.min.x / GRID_SPACING).floor() as i64;
            let x1 = ((shown.min.x + shown.size.x) / GRID_SPACING).ceil() as i64;
            let y0 = (shown.min.y / GRID_SPACING).floor() as i64;
            let y1 = ((shown.min.y + shown.size.y) / GRID_SPACING).ceil() as i64;
            let top = shown.min.y;
            let bottom = shown.min.y + shown.size.y;
            let left = shown.min.x;
            let right = shown.min.x + shown.size.x;
            for i in x0..=x1 {
                let alpha = if i % 8 == 0 { 0.45 } else { 0.22 };
                let x = i as f64 * GRID_SPACING;
                let _ = target.stroke_polyline(line(Vec2::new(x, top), Vec2::new(x, bottom), alpha));
            }
            for i in y0..=y1 {
                let alpha = if i % 8 == 0 { 0.45 } else { 0.22 };
                let y = i as f64 * GRID_SPACING;
                let _ = target.stroke_polyline(line(Vec2::new(left, y), Vec2::new(right, y), alpha));
            }
            // The workspace origin gets a cross plus a short north
            // tick - the asymmetric mark makes rotation legible.
            let origin = Vec2::<Pixels>::new(0.0, 0.0);
            let arms = [
                Vec2::new(GRID_SPACING, 0.0),
                Vec2::new(-GRID_SPACING, 0.0),
                Vec2::new(0.0, GRID_SPACING),
                Vec2::new(0.0, -GRID_SPACING * 1.5),
            ];
            for arm in arms {
                let _ = target.stroke_polyline(line(origin, origin + arm, 0.6));
            }
            let center = view.to_widget(origin, widget);
            let _ = target.fill_circle(FillCircle::new(Circle::new(center, 4.0), ink, Alpha::new(0.7)));
        }
    });
    target.set_hexpand(true);
    target.set_vexpand(true);
    (target, board_slot)
}

/// An icon-toggle binding one `GestureRotation` control (titlebar or
/// satellite) to the backend - every twin re-syncs via `watch`.
fn gesture_toggle() -> gtk4::ToggleButton {
    let toggle = gtk4::ToggleButton::new();
    toggle.set_icon_name("hand-open-symbolic");
    toggle.set_tooltip_text(Some("Board rotate gestures"));
    toggle
}

/// The frame icon per `CounterRotation` mode - a crossed circle for
/// the un-compensated `None`, a monitor for the viewer-locked `View`,
/// a globe for the surface-anchored `World`.
fn counter_icon(mode: CounterRotation) -> &'static str {
    match mode {
        CounterRotation::None => "action-unavailable-symbolic",
        CounterRotation::View => "video-single-display-symbolic",
        CounterRotation::World => "globe-symbolic",
    }
}

/// The next mode in the `None -> View -> World -> None` cycle.
fn next_counter(mode: CounterRotation) -> CounterRotation {
    match mode {
        CounterRotation::None => CounterRotation::View,
        CounterRotation::View => CounterRotation::World,
        CounterRotation::World => CounterRotation::None,
    }
}

/// The mode name shown in the button's tooltip.
fn counter_label(mode: CounterRotation) -> &'static str {
    match mode {
        CounterRotation::None => "none",
        CounterRotation::View => "view",
        CounterRotation::World => "world",
    }
}

/// An icon button cycling the dial's `CounterRotation` one mode per
/// click, switching its icon to the new mode. `twins` collects every
/// button built this way so a click re-icons all of them - the
/// counter mode is control-local (no pspec), so the twins sync
/// themselves.
fn counter_button(dial: &Rc<RotationDial>, twins: &Rc<RefCell<Vec<gtk4::Button>>>) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name(counter_icon(dial.counter_rotation()));
    button.set_tooltip_text(Some(&format!("Counter rotation: {}", counter_label(dial.counter_rotation()))));
    twins.borrow_mut().push(button.clone());
    button.connect_clicked({
        let dial = dial.clone();
        let twins = twins.clone();
        move |_| {
            let next = next_counter(dial.counter_rotation());
            dial.set_counter_rotation(next);
            for twin in twins.borrow().iter() {
                twin.set_icon_name(counter_icon(next));
                twin.set_tooltip_text(Some(&format!("Counter rotation: {}", counter_label(next))));
            }
        }
    });
    button
}

/// The mode icon - `aspect-ratio-free` while the camera turns
/// freely, `view-pin` while positions are pinned.
fn mode_icon(mode: RotationMode) -> &'static str {
    match mode {
        RotationMode::Free => "aspect-ratio-free-symbolic",
        RotationMode::Steps => "view-pin-symbolic",
        RotationMode::None => "action-unavailable-symbolic",
    }
}

/// An icon button toggling the reported `RotationMode` between
/// `free` and `steps` - an explicit override, so `steps` stays
/// reported (and writes rejected) even with an empty snap
/// vocabulary.
fn mode_button(board: &FloatingBoard) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name(mode_icon(board.view_rotation_mode()));
    button.set_tooltip_text(Some("Rotation mode: free"));
    button.connect_clicked({
        let board = board.clone();
        move |button| {
            let next = match board.view_rotation_mode() {
                RotationMode::Free => RotationMode::Steps,
                _ => RotationMode::Free,
            };
            board.set_view_rotation_mode(Some(next));
            button.set_icon_name(mode_icon(next));
            button.set_tooltip_text(Some(&format!("Rotation mode: {}", next)));
        }
    });
    button
}

/// The vocabulary icon by position count - unrestricted, the
/// four-cell grid of quarter turns, the finer app-grid of eighths.
fn allowed_icon(positions: usize) -> &'static str {
    match positions {
        0 => "aspect-ratio-free-symbolic",
        4 => "view-grid-symbolic",
        _ => "view-app-grid-symbolic",
    }
}

/// The vocabulary name shown in the button's tooltip.
fn allowed_label(positions: usize) -> &'static str {
    match positions {
        0 => "free",
        4 => "quarter turns",
        _ => "eighth turns",
    }
}

/// An icon button cycling the reported `AllowedRotations` through
/// `empty -> quarter turns -> eighth turns`, writing the board's
/// `view_rotation_snap` - the same list the snap reads.
fn allowed_button(board: &FloatingBoard) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name(allowed_icon(board.view_rotation_snap().as_slice().len()));
    button.set_tooltip_text(Some("Allowed rotations: free"));
    button.connect_clicked({
        let board = board.clone();
        move |button| {
            let vocabulary: AllowedRotations = match board.view_rotation_snap().as_slice().len() {
                0 => AllowedRotations::of::<QuarterTurn>(),
                4 => AllowedRotations::of::<EighthTurn>(),
                _ => AllowedRotations::default(),
            };
            board.set_view_rotation_snap(vocabulary);
            let positions = board.view_rotation_snap().as_slice().len();
            button.set_icon_name(allowed_icon(positions));
            button.set_tooltip_text(Some(&format!("Allowed rotations: {}", allowed_label(positions))));
        }
    });
    button
}

/// An icon button toggling the reported `PreferredRotations`
/// between empty and the quarter-turn targets - the star pair
/// marks soft snap targets.
fn preferred_button(board: &FloatingBoard) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name("non-starred-symbolic");
    button.set_tooltip_text(Some("Preferred rotations: none"));
    button.connect_clicked({
        let board = board.clone();
        move |button| {
            let targets = if board.view_rotation_preferred().as_slice().is_empty() {
                AllowedRotations::of::<QuarterTurn>()
            } else {
                AllowedRotations::default()
            };
            board.set_view_rotation_preferred(targets);
            let preferred = !board.view_rotation_preferred().as_slice().is_empty();
            button.set_icon_name(if preferred { "starred-symbolic" } else { "non-starred-symbolic" });
            button.set_tooltip_text(Some(&format!("Preferred rotations: {}", if preferred { "quarter turns" } else { "none" })));
        }
    });
    button
}

/// The board, the dial card, the `Rotation1` wiring and the Adwaita
/// chrome: a `HeaderBar` carrying the center action, the gesture
/// toggle and the rotation readout.
fn build_ui(application: &adw::Application) {
    let (grid_target, board_slot) = grid();
    let board = FloatingBoard::new(&grid_target);
    *board_slot.borrow_mut() = board.downgrade();
    board.connect_view_changed(move |_| grid_target.queue_draw());

    // The board's camera is the backend - the dial writes `Rotation`
    // and the toggle `GestureRotation` through the same accessors the
    // D-Bus surface exposes.
    let backend = Rc::new(ViewRotationBackend::new(&board));
    let dial = Rc::new(
        RotationDial::new(backend.clone())
            .with_counter_rotation(CounterRotation::View)
            .with_frame_arcs(true),
    );
    dial.widget.set_size_request(240, 240);

    // The counter-rotation cycler: one icon button in the headerbar,
    // one twin on the satellite strip - both cycle
    // `None -> View -> World` and re-icon every twin.
    let counter_twins: Rc<RefCell<Vec<gtk4::Button>>> = Rc::new(RefCell::new(Vec::new()));
    let titlebar_counter = counter_button(&dial, &counter_twins);
    let satellite_counter = counter_button(&dial, &counter_twins);

    // The reported contract state - `RotationMode`, `AllowedRotations`
    // and `PreferredRotations` - gets one cycling icon button each:
    // `view-changed` forwards them through the backend watch to the
    // D-Bus properties, so the process manager's controls re-sync.
    let titlebar_mode = mode_button(&board);
    let titlebar_allowed = allowed_button(&board);
    let titlebar_preferred = preferred_button(&board);

    // `GestureRotation` gets two synchronized controls - an icon
    // toggle on the card's satellite strip and one in the headerbar.
    // Both write through the backend; the watch re-syncs every twin.
    let satellite_gesture = gesture_toggle();
    let titlebar_gesture = gesture_toggle();
    for toggle in [&satellite_gesture, &titlebar_gesture] {
        toggle.set_active(backend.gesture_rotation());
        toggle.connect_toggled({
            let backend = backend.clone();
            move |button| backend.set_gesture_rotation(button.is_active())
        });
    }

    // "Center" re-frames the camera onto the card (`goto_card`):
    // after an empty-space twist moved `shown.center` off the card,
    // the next dial turn would orbit the card around the screen
    // center - recentering puts the rotation pivot back on the card.
    // `Keep` preserves the twisted view rotation. The satellite twin
    // is an icon toggle that springs back after firing.
    let card_id = CardId::new("rotate");
    let titlebar_center = gtk4::Button::from_icon_name("zoom-fit-best-symbolic");
    titlebar_center.set_tooltip_text(Some("Center card"));
    titlebar_center.connect_clicked({
        let board = board.clone();
        let card_id = card_id.clone();
        move |_| {
            let _ = board.goto_card(&card_id, GotoTransition::Glide, GotoRotation::Keep);
        }
    });
    let satellite_center = gtk4::ToggleButton::new();
    satellite_center.set_icon_name("zoom-fit-best-symbolic");
    satellite_center.set_tooltip_text(Some("Center card"));
    satellite_center.connect_toggled({
        let board = board.clone();
        let card_id = card_id.clone();
        move |button| {
            if button.is_active() {
                let _ = board.goto_card(&card_id, GotoTransition::Glide, GotoRotation::Keep);
                button.set_active(false);
            }
        }
    });

    // The rotation readout - a read-only button in the headerbar
    // showing the live `Rotation` value, fed by the backend watch.
    let readout = gtk4::Button::with_label(&format!("{:.1}°", backend.rotation().to_degrees()));
    readout.set_can_target(false);
    readout.set_tooltip_text(Some("Board rotation"));

    // Follow `GestureRotation`/`Rotation` writes coming over D-Bus -
    // the backend watch fires its pspecs on `view-changed`.
    let toggle_watch = backend.watch(std::boxed::Box::new({
        let toggles = [satellite_gesture.clone(), titlebar_gesture.clone()];
        let readout = readout.clone();
        let backend = backend.clone();
        move |name| {
            if name == property_name::GESTURE_ROTATION_ENABLED {
                let enabled = backend.gesture_rotation();
                for toggle in &toggles {
                    toggle.set_active(enabled);
                }
            } else if name == property_name::ROTATION {
                readout.set_label(&format!("{:.1}°", backend.rotation().to_degrees()));
            }
        }
    }));

    // `Inscribed` gives the content the circle's inscribed square:
    // picks stay inside the silhouette so the subtree is interactive
    // (a `Fill` card makes content non-targetable - no gestures!), and
    // the square centers the dial exactly on the disc. The controls
    // dock as a sidebar strip below the card instead - nothing hides
    // behind the dial.
    let _ = board.add_card_with_id(
        card_id,
        &dial.widget,
        CardConfig {
            title: Some("Rotate".to_string()),
            shape: CardShape::Circle,
            position: CardAnchor::Center,
            content: CardContent::Inscribed,
            draggable: false,
            rotatable: false,
            scalable: false,
            resizable: false,
            rotate_grip: false,
            foldable: false,
            closable: true,
            satellites: Some(CardSatellites {
                satellites: vec![
                    SatelliteConfig::custom("gesture-toggle", satellite_gesture),
                    SatelliteConfig::custom("counter", satellite_counter),
                    SatelliteConfig::custom("center", satellite_center),
                ],
                ..Default::default()
            }),
            ..Default::default()
        },
    );

    // The header's close chrome exits the whole app - veto the
    // card-level close, quit the application instead.
    board.connect_card_close_request({
        let application = application.clone();
        move |_, _| {
            application.quit();
            true
        }
    });

    // Adwaita chrome: `ToolbarView` + `HeaderBar` carrying the same
    // order as the card's satellite strip - gesture toggle, counter
    // cycler, center action - plus the read-only rotation readout
    // (`pack_end` stacks right-to-left, readout rightmost).
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.pack_end(&readout);
    header.pack_end(&titlebar_center);
    header.pack_end(&titlebar_preferred);
    header.pack_end(&titlebar_allowed);
    header.pack_end(&titlebar_mode);
    header.pack_end(&titlebar_counter);
    header.pack_end(&titlebar_gesture);
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&board));

    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Rotation dial")
        .default_width(800)
        .default_height(640)
        .content(&toolbar)
        .build();

    let Some(connection) = application.dbus_connection() else {
        warn!("no session bus - `io.smearor.Rotation1` is disabled");
        window.present();
        return;
    };

    EnvironmentOverrides::from_env().apply(&*backend);
    let service = RotationService::register_backend(&connection, backend);
    let keep_alive = RefCell::new(Some((service, toggle_watch)));
    window.connect_close_request(move |_| {
        drop(keep_alive.borrow_mut().take());
        Propagation::Proceed
    });
    window.present();
}
