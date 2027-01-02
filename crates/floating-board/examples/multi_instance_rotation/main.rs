//! Multi-instance contract demo: two cards, each serving its own
//! `io.smearor.Rotation1` + `io.smearor.Surface1` on a named instance
//! path (`/io/smearor/<Contract>/<card>`) - the shape a process
//! manager discovers as two contract instances of one process.
//!
//! Each card carries a `RotationDial` that steers the *other* card -
//! card `alpha`'s dial turns `beta`, card `beta`'s dial turns
//! `alpha`. The served `Rotation1` applies to the card that owns the
//! endpoint: a write on `/io/smearor/Rotation/alpha` turns `alpha`.
//!
//! `Surface1` is the reduced two-property surface: `BackgroundColor`
//! and `BackgroundOpacity` fold into the card's `CardColor::Background`
//! palette slot (alpha carried by the painted color; an unset color
//! applies the opacity over a neutral base).
//!
//! External peers behave identically, e.g.:
//! `busctl --user call io.smearor.floating-board.multi-instance-rotation
//!   /io/smearor/Rotation/alpha io.smearor.Rotation1 RotateBy d 90`
//! `busctl --user set-property io.smearor.floating-board.multi-instance-rotation
//!   /io/smearor/Surface/beta io.smearor.Surface1 BackgroundOpacity d 0.5`
//! `busctl --user set-property io.smearor.floating-board.multi-instance-rotation
//!   /io/smearor/Surface/alpha io.smearor.Surface1 BackgroundColor s "#dc0073"`
//!
//! Run with `cargo run --example multi_instance_rotation`.

use floating_board::CardAnchor;
use floating_board::CardColor;
use floating_board::CardConfig;
use floating_board::CardContent;
use floating_board::CardId;
use floating_board::CardPalette;
use floating_board::CardRotationBackend;
use floating_board::CardShape;
use floating_board::FloatingBoard;
use floating_board::domain::CardPosition;
use glib::Propagation;
use glib::WeakRef;
use glib::prelude::*;
use gtk4::ApplicationWindow;
use gtk4::Label;
use gtk4::prelude::*;
use libadwaita as adw;
use smearor_commons_color::Alpha;
use smearor_commons_color::Color;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Vec2;
use smearor_rotation_controls::RotationDial;
use smearor_rotation_dbus::RotationService;
use smearor_translucency::SurfaceBackend;
use smearor_translucency_dbus::SurfaceService;
use smearor_translucency_model::SurfaceCapabilities;
use smearor_wrot_rotation::RotationBackend;
use std::cell::Cell;
use std::cell::RefCell;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::rc::Rc;
use tracing::warn;
use tracing_subscriber::EnvFilter;

/// The application's well-known bus name - gio claims it for the
/// `Application` id, and the served contract objects live on it.
const BUS_NAME: &str = "io.smearor.floating-board.multi-instance-rotation";
/// The `Surface1` endpoint paints the alpha over this neutral base
/// while `BackgroundColor` is unset - the opacity slider must show
/// *something* even before a color pick lands.
const FALLBACK_BASE: Color<f64> = Color::<f64>::new(0.18, 0.19, 0.23);

fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let application = adw::Application::new(Some(BUS_NAME), Default::default());
    application.connect_activate(build_ui);
    application.run();
}

/// `io.smearor.Surface1` on one card, reduced to the two background
/// properties: `BackgroundColor` + `BackgroundOpacity` fold into the
/// card's `CardColor::Background` palette slot (the alpha rides on
/// the painted color). Everything else is filtered out of the served
/// interface by `capabilities`, so `Set`/`GetAll` only ever see the
/// two.
///
/// The board is held weakly: a removed card degrades every write to
/// a no-op while reads keep reporting the last applied state.
struct CardSurfaceBackend {
    /// The board owning the card (`WeakRef`).
    board: WeakRef<FloatingBoard>,
    /// Which card this backend styles.
    card_id: CardId,
    /// The last applied `BackgroundColor` - `None` paints the alpha
    /// over `FALLBACK_BASE`.
    color: RefCell<Option<Color<f64>>>,
    /// The last applied `BackgroundOpacity`.
    opacity: Cell<Alpha>,
}

impl Debug for CardSurfaceBackend {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardSurfaceBackend").field("card_id", &self.card_id).finish()
    }
}

impl CardSurfaceBackend {
    /// A backend bound to `card_id` on `board`.
    fn new(board: &FloatingBoard, card_id: &CardId) -> Self {
        Self {
            board: board.downgrade(),
            card_id: card_id.clone(),
            color: RefCell::new(None),
            opacity: Cell::new(Alpha::OPAQUE),
        }
    }

    /// Rebuilds the card's palette slot from the tracked state -
    /// both setters funnel through here so color and alpha always
    /// paint as one `Background` color.
    fn apply(&self) {
        let Some(card) = self.board.upgrade().and_then(|board| board.card(&self.card_id).ok()) else {
            return;
        };
        let mut palette = CardPalette::new();
        let base = self.color.borrow().unwrap_or(FALLBACK_BASE);
        palette.insert(CardColor::Background, base.with_alpha(self.opacity.get()));
        card.set_palette(&palette);
    }
}

impl SurfaceBackend for CardSurfaceBackend {
    fn background_opacity(&self) -> Alpha {
        self.opacity.get()
    }

    fn set_background_opacity(&self, opacity: Alpha) {
        self.opacity.set(opacity);
        self.apply();
    }

    fn background_color(&self) -> Option<Color<f64>> {
        *self.color.borrow()
    }

    fn set_background_color(&self, color: Option<Color<f64>>) {
        *self.color.borrow_mut() = color;
        self.apply();
    }

    fn capabilities(&self) -> SurfaceCapabilities {
        SurfaceCapabilities::BACKGROUND_COLOR.union(SurfaceCapabilities::BACKGROUND_OPACITY)
    }
}

/// Registers one card's two contract endpoints under its instance
/// segment - `Rotation1` steered by `rotation` (the card's own
/// backend) and the reduced `Surface1` by a fresh
/// [`CardSurfaceBackend`]. `None` when registration fails (no bus).
fn install_card_contracts(
    connection: &gtk4::gio::DBusConnection,
    board: &FloatingBoard,
    card_id: &CardId,
    rotation: Rc<dyn RotationBackend>,
) -> Option<(RotationService, SurfaceService)> {
    let segment = card_id.as_str();
    let rotation = RotationService::register_backend_at(connection, &format!("{}/{segment}", smearor_rotation_dbus::OBJECT_PATH), rotation)?;
    let surface_backend = Rc::new(CardSurfaceBackend::new(board, card_id));
    smearor_translucency_dbus::EnvironmentOverrides::from_env().apply(&*surface_backend);
    let surface = SurfaceService::register_backend_at(connection, &format!("{}/{segment}", smearor_translucency_dbus::OBJECT_PATH), surface_backend)?;
    Some((rotation, surface))
}

/// The board, both dial cards and the per-instance D-Bus wiring.
fn build_ui(application: &adw::Application) {
    let backdrop = Label::new(Some("Each dial turns the other card - busctl hits the endpoints independently"));
    let board = FloatingBoard::new(&backdrop);

    // The two rotation backends - one per card. Each dial drives the
    // *other* card's backend, so twisting `alpha`'s dial turns `beta`.
    let alpha_id = CardId::new("alpha");
    let beta_id = CardId::new("beta");
    let alpha_rotation: Rc<dyn RotationBackend> = Rc::new(CardRotationBackend::new(&board, &alpha_id));
    let beta_rotation: Rc<dyn RotationBackend> = Rc::new(CardRotationBackend::new(&board, &beta_id));
    let alpha_dial = RotationDial::new(beta_rotation.clone());
    let beta_dial = RotationDial::new(alpha_rotation.clone());
    alpha_dial.widget.set_size_request(200, 200);
    beta_dial.widget.set_size_request(200, 200);

    // `Inscribed` gives the dial the circle's inscribed square: picks
    // stay inside the silhouette so the dial stays interactive, and
    // the square centers it exactly on the disc. The board gestures
    // (drag/scale/rotate) are off - otherwise the card's move gesture
    // claims the pick before the dial's own gestures see it. Rotation
    // stays contract/dial-driven only (no grips).
    let card_config = |title: &str, position: Vec2<Pixels>| CardConfig {
        title: Some(title.to_string()),
        shape: CardShape::Circle,
        position: CardAnchor::Explicit(CardPosition::new(position)),
        content: CardContent::Inscribed,
        draggable: false,
        rotatable: false,
        scalable: false,
        resizable: false,
        rotate_grip: false,
        foldable: false,
        closable: false,
        ..Default::default()
    };
    if let Err(error) = board.add_card_with_id(alpha_id.clone(), &alpha_dial.widget, card_config("alpha (steers beta)", Vec2::<Pixels>::new(340.0, 420.0))) {
        warn!(%error, "alpha card rejected");
    }
    if let Err(error) = board.add_card_with_id(beta_id.clone(), &beta_dial.widget, card_config("beta (steers alpha)", Vec2::<Pixels>::new(760.0, 420.0))) {
        warn!(%error, "beta card rejected");
    }

    let window = ApplicationWindow::builder()
        .application(application)
        .title("Multi-instance rotation")
        .default_width(1100)
        .default_height(700)
        .child(&board)
        .build();

    let Some(connection) = application.dbus_connection() else {
        warn!("no session bus - the contracts are disabled, dials still work");
        window.present();
        return;
    };

    // Spawn-env overrides apply like in a real app
    // (`IO_SMEAROR_ROTATION_*` / `IO_SMEAROR_SURFACE_*`) - one env set
    // seeds both instances identically.
    smearor_rotation_dbus::EnvironmentOverrides::from_env().apply(&*alpha_rotation);
    smearor_rotation_dbus::EnvironmentOverrides::from_env().apply(&*beta_rotation);

    let keep_alive = RefCell::new(Some((
        install_card_contracts(&connection, &board, &alpha_id, alpha_rotation),
        install_card_contracts(&connection, &board, &beta_id, beta_rotation),
    )));
    window.connect_close_request(move |_| {
        drop(keep_alive.borrow_mut().take());
        Propagation::Proceed
    });

    window.present();
}
