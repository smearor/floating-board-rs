use crate::photo_book::FrameStyle;
use crate::photo_book::Scene;
use crate::photo_book::patrol::random_point;
use floating_board::Card;
use floating_board::CardAnchor;
use floating_board::CardConfig;
use floating_board::CardContent;
use floating_board::CardId;
use floating_board::CardPosition;
use floating_board::CardSatellites;
use floating_board::CardShape;
use floating_board::DragHandle;
use floating_board::SatelliteConfig;
use floating_board::ScaleFactor;
use gtk4::Button;
use gtk4::DrawingArea;
use gtk4::Image;
use gtk4::Label;
use gtk4::Overlay;
use gtk4::ToggleButton;
use gtk4::glib::closure_local;
use gtk4::prelude::*;
use smearor_commons_color::Color;
use smearor_commons_drawing::DrawPrimitiveOps;
use smearor_commons_drawing::FillCircle;
use smearor_commons_drawing::FillSector;
use smearor_commons_drawing::StrokeCircle;
use smearor_commons_drawing::gtk::drawing_target;
use smearor_commons_geometry::Annulus;
use smearor_commons_geometry::Arc;
use smearor_commons_geometry::Circle;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Size;
use std::cell::Cell;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;
use tracing::debug;

/// Physics/lifetime suspension after a real user edit in seconds: a
/// drag, rotate or scale drops the card's velocity channel for this
/// long, then the patrol re-plans a leg and the lifetime restarts.
const SUSPEND: Duration = Duration::from_secs(5);
/// The spawn fade-in duration: the card scales up from a third and
/// fades its content in over this span.
const FADE_IN: Duration = Duration::from_millis(500);
/// The young-card kick grace: for this long after spawning a card
/// ignores `card-bumped` scatter kicks - overlapping the hand-off
/// zone or an existing card shouldn't explode the newcomer's drift.
const KICK_GRACE: Duration = Duration::from_secs(4);
/// Gap between two `card-rotated` emits that still counts as one
/// stream: the sim's spin write-back turns the rotation widget every
/// frame (8-17 ms apart), a real edit is a lone emit.
const ROTATED_STREAM_GAP: Duration = Duration::from_millis(80);
/// Rapid `card-rotated` emits in a row that reveal the sim stream.
const ROTATED_STREAM_STREAK: u32 = 3;

/// A live photo card: the board card plus its lifetime bookkeeping and
/// the pie satellite the bookkeeping keeps redrawing.
pub struct PhotoCard {
    /// The card id - also the patrol run's key.
    pub id: CardId,
    /// The card handle.
    pub card: Card,
    /// The drawn full lifetime.
    pub lifetime: Duration,
    /// When the card expires - restarted on a suspension resume.
    pub expires_at: Instant,
    /// Physics/lifetime suspension end after a user edit, if any.
    pub suspended_until: Option<Instant>,
    /// Remaining lifetime fraction `0.0..=1.0` driving the pie.
    pub pie_fraction: Rc<Cell<f64>>,
    /// The lifetime pie satellite widget.
    pub pie: DrawingArea,
    /// All satellite widgets (pin, pie, close) - the transparent
    /// mode's input region unions their bounds with the card's.
    pub satellites: Vec<gtk4::Widget>,
    /// The spawn instant - drives the fade-in and the kick grace.
    born_at: Instant,
    /// `true` once the fade-in finished - skips the per-tick writes.
    fade_done: bool,
    /// The framed content widget - the fade-in fades its opacity in.
    content: Overlay,
    /// The last `card-rotated` emit - with `rotated_streak` the
    /// sim's per-frame stream detection.
    rotated_at: Option<Instant>,
    /// Consecutive `card-rotated` emits inside [`ROTATED_STREAM_GAP`].
    rotated_streak: u32,
    /// Whether the active suspension was armed by a `card-rotated`
    /// emit - only those roll back when the emit turns out to be the
    /// sim's stream.
    rotated_suspension: bool,
    /// The pool photo the card shows, marked in use until the card's
    /// removal releases it - `None` on the empty-pool hint card.
    pub path: Option<PathBuf>,
}

impl PhotoCard {
    /// Whether the card is suspended at `now`.
    pub fn suspended(&self, now: Instant) -> bool {
        self.suspended_until.is_some_and(|until| now < until)
    }

    /// The spawn fade-in step: the eased progress over [`FADE_IN`]
    /// with the card and content handles to apply it to - the write
    /// itself is [`Scene`]'s job because `Card::set_scale` emits
    /// `card-scaled` and the signal handlers need the `photos` cell
    /// free. `None` once the fade finished.
    pub fn fade_step(&mut self, now: Instant) -> Option<(Card, Overlay, f64)> {
        if self.fade_done {
            return None;
        }
        let progress = (now.saturating_duration_since(self.born_at).as_secs_f64() / FADE_IN.as_secs_f64()).min(1.0);
        if progress >= 1.0 {
            self.fade_done = true;
        }
        let ease = 1.0 - (1.0 - progress).powi(3);
        Some((self.card.clone(), self.content.clone(), ease))
    }

    /// Whether the card is still inside its [`KICK_GRACE`] window -
    /// a just-spawned card coasts through overlaps instead of being
    /// scattered by the bump kick.
    pub fn young(&self, now: Instant) -> bool {
        now < self.born_at + KICK_GRACE
    }

    /// Suspends physics after a real user edit: the velocity channel
    /// drops so the card coasts freely until [`SUSPEND`]
    /// elapsed, then `resume` re-plans a leg and restarts the
    /// lifetime.
    pub fn suspend(&mut self, now: Instant) {
        self.suspended_until = Some(now + SUSPEND);
        self.rotated_suspension = false;
        self.card.set_velocity(None, None);
    }

    /// A `card-rotated` emit: unlike `card-moved`/`card-scaled` this
    /// signal also fires for sim-driven rotation - the spin
    /// write-back turns the rotation widget every frame while the
    /// patrol tumbles the card. A real rotate edit is a lone emit
    /// (the quad transform commits one rotated/moved/scaled triple),
    /// sim motion a frame-rate stream: lone emits suspend, emits in
    /// a [`ROTATED_STREAM_STREAK`]-long streak roll the suspension
    /// the stream's head armed back - unless a moved/scaled edit
    /// armed it in between.
    pub fn rotated_edit(&mut self, now: Instant) {
        let streaming = self.rotated_at.is_some_and(|last| now.duration_since(last) < ROTATED_STREAM_GAP);
        self.rotated_at = Some(now);
        self.rotated_streak = if streaming { self.rotated_streak + 1 } else { 1 };
        if self.rotated_streak >= ROTATED_STREAM_STREAK {
            if self.rotated_suspension {
                self.suspended_until = None;
                self.rotated_suspension = false;
            }
            return;
        }
        if !self.suspended(now) {
            self.suspended_until = Some(now + SUSPEND);
            self.rotated_suspension = true;
            self.card.set_velocity(None, None);
        }
    }

    /// Ends a suspension: the patrol re-plans the leg (the caller's
    /// `replan` flag) and the lifetime restarts at the drawn duration.
    pub fn resume(&mut self, now: Instant) {
        self.suspended_until = None;
        self.rotated_suspension = false;
        self.expires_at = now + self.lifetime;
    }

    /// Whether the card expired at `now` - suspended and pinned cards
    /// never expire.
    pub fn expired(&self, now: Instant) -> bool {
        !self.card.sticky() && !self.suspended(now) && now >= self.expires_at
    }

    /// Refreshes the pie fraction and redraws the satellite; suspended
    /// cards hold their dial, pinned cards show it full (they do not
    /// consume lifetime).
    pub fn tick_pie(&self, now: Instant) {
        if self.card.sticky() {
            self.pie_fraction.set(1.0);
        } else if !self.suspended(now) {
            let remaining = self.expires_at.saturating_duration_since(now).as_secs_f64();
            self.pie_fraction.set((remaining / self.lifetime.as_secs_f64()).clamp(0.0, 1.0));
        }
        self.pie.queue_draw();
    }
}

/// Spawns a photo card: a random image from the pool in a random frame
/// on a random enabled shape at a random interior position, with the
/// translucent satellite set and the suspend/bump signal wiring. The
/// image loads scaled and off the UI thread - the card only lands on
/// the board once its texture is ready, so the decode never stutters
/// a frame. With an empty pool a hint card spawns immediately.
pub fn spawn_photo_card(scene: &Scene) {
    let frame = FrameStyle::random();
    let cap = quarter_screen_cap(&scene.window);
    let shape = pick_shape(&scene.shapes.borrow());
    let size = scene.population.borrow().card_size.draw();
    let Some(path) = scene.pool.borrow_mut().take() else {
        // An exhausted pool just skips the spawn - the governor keeps
        // polling and a card's removal returns its photo. Only the
        // truly empty pool shows the hint card.
        if !scene.pool.borrow().images.is_empty() {
            return;
        }
        let label = Label::new(Some("Pick a photo folder\nin the controls card"));
        label.set_margin_top(12);
        label.set_margin_bottom(12);
        label.set_margin_start(12);
        label.set_margin_end(12);
        let (width, height) = scaled_extent(shape, 240.0, 180.0, size);
        finish_spawn(scene, shape, &photo_content(&label.upcast(), frame, shape, width, height), width, height, None);
        return;
    };
    // The spawn is committed: `pending` holds the governor's next
    // `due` until `finish_spawn` (or a decode failure) clears it - one
    // card spawns at a time.
    scene.population.borrow_mut().pending = true;
    // A header-only probe for the natural aspect - the decode itself
    // runs async at cover size, this only reads the file's header.
    let natural = gdk_pixbuf::Pixbuf::file_info(&path)
        .map(|(_format, width, height)| (f64::from(width), f64::from(height)))
        .filter(|(width, height)| *width > 0.0 && *height > 0.0)
        .unwrap_or((4.0, 3.0));
    let fit = (cap.0 / natural.0).min(cap.1 / natural.1).clamp(0.05, 1.0);
    let (width, height) = scaled_extent(shape, natural.0 * fit, natural.1 * fit, size);
    let scene = scene.clone();
    gtk4::glib::MainContext::default().spawn_local(async move {
        let Some(picture) = load_cover_picture(&path, width, height, natural).await else {
            // A failed decode returns the path to the pool and frees
            // the spawn slot - neither the in-use mark nor `pending`
            // may leak.
            scene.pool.borrow_mut().release(&path);
            scene.population.borrow_mut().pending = false;
            return;
        };
        let content = photo_content(&picture.upcast(), frame, shape, width, height);
        finish_spawn(&scene, shape, &content, width, height, Some(path));
    });
}

/// Lands the framed `content` on the board: a card at a random
/// interior position with the translucent satellite set and the
/// suspend/bump signal wiring, registered in the live map. `path` is
/// the in-use pool photo the card owns - released on removal.
fn finish_spawn(scene: &Scene, shape: CardShape, content: &Overlay, width: f64, height: f64, path: Option<PathBuf>) -> Option<CardId> {
    // The spawn slot frees - the next `due` may accept one again.
    scene.population.borrow_mut().pending = false;
    let board = scene.board.clone();
    let position = random_point(board.workspace_bounds());

    // The satellite widgets must exist before the config consumes
    // clones; their behavior is wired once the card handle exists.
    let pin_toggle = icon_toggle("view-pin-symbolic", "Pin/Unpin");
    let close_button = icon_button("window-close-symbolic", "Remove the photo");
    let pie_fraction = Rc::new(Cell::new(1.0));
    let pie = pie_satellite(&pie_fraction);

    let id = board.add_card(
        content,
        CardConfig {
            title: None,
            headerless: true,
            // No chrome slots at all - the satellites are the only
            // chrome and the photo the only content.
            chrome: Some(Vec::new()),
            position: CardAnchor::Explicit(CardPosition::new(position)),
            shape,
            // The photo fills the whole card - the silhouette clip is
            // the only bound, cut corners are fine.
            content: CardContent::Cover,
            drag_handle: DragHandle::WholeCard,
            content_padding: Pixels::new(0.0),
            // The framed card is capped at a quarter of the monitor.
            max_width: Some(Pixels::new(width)),
            max_height: Some(Pixels::new(height)),
            satellites: Some(CardSatellites {
                open: scene.satellites_open.get(),
                satellites: vec![
                    SatelliteConfig::custom("pin", pin_toggle.clone()),
                    SatelliteConfig::custom("lifetime", pie.clone()),
                    SatelliteConfig::custom("close", close_button.clone()),
                ],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    let Ok(card) = board.card(&id) else { return None };

    {
        let card = card.clone();
        pin_toggle.connect_toggled(move |toggle| {
            let pinned = toggle.is_active();
            if pinned {
                toggle.add_css_class("pb-pinned");
            } else {
                toggle.remove_css_class("pb-pinned");
            }
            card.set_sticky(pinned);
        });
    }
    {
        let board = board.clone();
        let id = id.clone();
        close_button.connect_clicked(move |_| {
            let _ = board.remove_card(&id);
        });
    }
    wire_signals(&card, scene);

    let lifetime = scene.population.borrow().draw_lifetime();
    let photo = PhotoCard {
        id: id.clone(),
        card,
        lifetime,
        expires_at: Instant::now() + lifetime,
        suspended_until: None,
        pie_fraction,
        satellites: vec![pin_toggle.upcast(), pie.clone().upcast(), close_button.upcast()],
        pie,
        born_at: Instant::now(),
        fade_done: false,
        content: content.clone(),
        rotated_at: None,
        rotated_streak: 0,
        rotated_suspension: false,
        path,
    };
    scene.photos.borrow_mut().insert(id.clone(), photo);
    // The fade-in's starting state - applied while the photo already
    // sits in the map so the `card-scaled` emit lands in the grace
    // window and skips the suspension.
    if let Some(photo) = scene.photos.borrow().get(&id) {
        photo.card.set_scale(ScaleFactor::new(0.35));
    }
    content.set_opacity(0.0);
    debug!(card = %id, shape = ?shape, "photo card spawned");
    Some(id)
}

/// A random spawnable shape - the toggle row keeps the set non-empty,
/// so `Rectangle` is only a defensive fallback.
fn pick_shape(shapes: &[CardShape]) -> CardShape {
    shapes
        .get(gtk4::glib::random_int_range(0, shapes.len().max(1) as i32) as usize)
        .copied()
        .unwrap_or_default()
}

/// The framed photo content: a `Picture` covering its whole
/// allocation under a drawing area painting `frame` along `shape`'s
/// silhouette in the `(width, height)` card box. The card's `Cover`
/// content mode clips both layers at the silhouette - the photo
/// fills the card and the frame follows the shape.
fn photo_content(child: &gtk4::Widget, frame: FrameStyle, shape: CardShape, width: f64, height: f64) -> Overlay {
    let overlay = Overlay::new();
    // The card's content holder is a plain vertical box: it hands a
    // child its natural height (the `Picture`'s height-for-width
    // request) instead of the card's extent - without `vexpand` a
    // landscape photo ends up a horizontal slice inside a square
    // silhouette card. Expanding makes the overlay claim the whole
    // content allocation.
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    overlay.set_child(Some(child));
    let frame_area = drawing_target(None, move |target| frame.draw(target, shape));
    frame_area.set_hexpand(true);
    frame_area.set_vexpand(true);
    // Pin minimum == natural on the content: `gtk4::Fixed` (the card
    // layer) allocates the transform stack at (min width, natural
    // height) - a `can_shrink` picture reports a zero minimum beside
    // the capped natural, and that split renders the stack displaced
    // from the sim's collider footprint. An explicit request makes
    // measure report the extent both ways, so sim body, predicted
    // footprint and stack allocation coincide (the demo does the
    // same via `set_size_request`).
    overlay.set_size_request(width.ceil() as i32, height.ceil() as i32);
    overlay.add_overlay(&frame_area);
    overlay
}

/// The image at `path` as a `Picture` decoded just large enough to
/// cover the `(width, height)` card box - the async pixbuf pipeline
/// reads and scales off the UI thread, so a 24 MP photo lands as a
/// card-size picture instead of a full-resolution decode on the
/// spawn path.
async fn load_cover_picture(path: &Path, width: f64, height: f64, natural: (f64, f64)) -> Option<gtk4::Picture> {
    // Cover, not fit: scale until the photo blankets the box in both
    // dimensions, then decode exactly that - `preserve_aspect=false`
    // hits the target without distorting.
    let cover = (width / natural.0).max(height / natural.1);
    let (target_width, target_height) = ((natural.0 * cover).ceil() as i32, (natural.1 * cover).ceil() as i32);
    let stream = gtk4::gio::File::for_path(path).read_future(gtk4::glib::Priority::LOW).await.ok()?;
    let pixbuf = gdk_pixbuf::Pixbuf::from_stream_at_scale_future(&stream, target_width, target_height, false)
        .await
        .ok()?;
    // Pixbuf straight-alpha pixels into a `MemoryTexture` - the
    // pixbuf paintable constructors are deprecated since GTK 4.12.
    let format = if pixbuf.n_channels() == 4 {
        gtk4::gdk::MemoryFormat::R8g8b8a8
    } else {
        gtk4::gdk::MemoryFormat::R8g8b8
    };
    let texture = gtk4::gdk::MemoryTexture::new(pixbuf.width(), pixbuf.height(), format, &pixbuf.read_pixel_bytes(), pixbuf.rowstride() as usize);
    let picture = gtk4::Picture::new();
    picture.set_content_fit(gtk4::ContentFit::Cover);
    picture.set_paintable(Some(&texture));
    picture.set_can_shrink(true);
    Some(picture)
}

/// The card's bounding box for `shape`: the photo's fitted
/// `(width, height)` extent takes the shape's native aspect, then
/// scales uniformly until its larger edge is `size`.
fn scaled_extent(shape: CardShape, fit_width: f64, fit_height: f64, size: Pixels) -> (f64, f64) {
    let (width, height) = card_extent(shape, fit_width, fit_height);
    let scale = size.as_raw() / width.max(height);
    (width * scale, height * scale)
}

/// The card's bounding box for `shape` inside the photo's fitted
/// `(width, height)` extent. Non-rectangular silhouettes keep their
/// native aspect - any other box would leave dead card surface
/// beside the centered shape region (the silhouette cannot span a
/// non-native aspect box). `Rectangle` keeps the photo's aspect.
fn card_extent(shape: CardShape, fit_width: f64, fit_height: f64) -> (f64, f64) {
    const SQRT_3: f64 = 1.732_050_807_568_877_2;
    match shape {
        CardShape::Rectangle => (fit_width, fit_height),
        CardShape::Circle | CardShape::Annulus | CardShape::Octagon => {
            let side = fit_width.min(fit_height);
            (side, side)
        }
        CardShape::Semicircle => {
            // The dome's bounding box is `2r x r`.
            let width = fit_width.min(fit_height * 2.0);
            (width, width / 2.0)
        }
        CardShape::Hexagon => {
            // A flat-top hexagon's bounding box is `2R x sqrt(3)R`.
            let width = fit_width.min(fit_height * 2.0 / SQRT_3);
            (width, width * SQRT_3 / 2.0)
        }
    }
}

/// A translucent satellite `ToggleButton` around a symbolic icon.
fn icon_toggle(icon_name: &str, tooltip: &str) -> ToggleButton {
    let toggle = ToggleButton::new();
    toggle.set_child(Some(&icon_image(icon_name)));
    toggle.set_tooltip_text(Some(tooltip));
    toggle.add_css_class("pb-satellite");
    toggle
}

/// A translucent satellite `Button` around a symbolic icon.
fn icon_button(icon_name: &str, tooltip: &str) -> Button {
    let button = Button::new();
    button.set_child(Some(&icon_image(icon_name)));
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("pb-satellite");
    button
}

/// A symbolic icon at satellite size.
fn icon_image(icon_name: &str) -> Image {
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(16);
    icon
}

/// The lifetime pie satellite: a sector proportional to the remaining
/// lifetime draining from the top, painted with commons-drawing and
/// refreshed from the patrol tick via [`PhotoCard::tick_pie`].
fn pie_satellite(fraction: &Rc<Cell<f64>>) -> DrawingArea {
    let fraction = fraction.clone();
    let pie = drawing_target(Some(Size::new(22, 22)), move |target| {
        let bounds = Rect::<Pixels>::from_size(target.size().to_f64().with_unit::<Pixels>()).inset(Pixels::new(1.0));
        let radius = bounds.size.x.min(bounds.size.y) / 2.0;
        if radius <= 0.0 {
            return;
        }
        let center = bounds.center();
        // The faint full dial under the draining sector.
        let disc = Circle::new(center, radius);
        let _ = target.fill_circle(FillCircle::new(disc, Color::<f64>::new(0.9, 0.9, 0.9), 0.35));
        let remaining = fraction.get();
        if remaining > 0.0 {
            // A zero-inner-radius annulus sector is the pie wedge -
            // drained clockwise from twelve o'clock.
            let sector = Annulus::new(center, 0.0, radius);
            let arc = Arc::new(RotationRad::new(-std::f64::consts::FRAC_PI_2), RotationRad::new(std::f64::consts::TAU * remaining));
            let _ = target.fill_sector(FillSector::new(sector, arc, Color::<f64>::new(0.95, 0.8, 0.25), 0.85));
        }
        let _ = target.stroke_circle(StrokeCircle::new(disc, Color::<f64>::new(0.2, 0.2, 0.2), Pixels::<f32>::new(1.0), 0.6));
    });
    pie.set_tooltip_text(Some("Remaining lifetime"));
    pie.add_css_class("pb-satellite");
    pie
}

/// Wires the per-card signals: `card-moved`/`card-scaled` suspend
/// physics for [`SUSPEND`], `card-rotated` goes through the
/// stream filter (the sim's spin write-back emits it per frame),
/// `card-bumped` marks the patrol run released and flashes the card,
/// `card-settled` lets it drive again. Ported from the demo's
/// `wire_sim_signals`, extended by the suspend bookkeeping.
fn wire_signals(card: &Card, scene: &Scene) {
    let suspend = {
        let photos = scene.photos.clone();
        Rc::new(move |card: &Card| {
            let now = Instant::now();
            // A card inside its grace window ignores the suspension:
            // the spawn fade-in's `set_scale` emits `card-scaled`
            // too and must not drop its physics or restart its
            // lifetime.
            let young = photos.borrow().get(&card.id()).is_some_and(|photo| photo.young(now));
            if young {
                return;
            }
            match photos.borrow_mut().get_mut(&card.id()) {
                Some(photo) => photo.suspend(now),
                None => card.set_velocity(None, None),
            }
        }) as Rc<dyn Fn(&Card)>
    };
    for signal in ["card-moved", "card-scaled"] {
        let suspend = suspend.clone();
        card.connect_closure(signal, false, closure_local!(move |card: Card| suspend(&card)));
    }
    {
        let photos = scene.photos.clone();
        card.connect_closure(
            "card-rotated",
            false,
            closure_local!(move |card: Card| {
                if let Some(photo) = photos.borrow_mut().get_mut(&card.id()) {
                    photo.rotated_edit(Instant::now());
                }
            }),
        );
    }
    {
        let patrol = scene.patrol.clone();
        let photos = scene.photos.clone();
        card.connect_closure(
            "card-bumped",
            false,
            closure_local!(move |card: Card| {
                card.add_css_class("floating-card-bumped");
                let bumped = card.clone();
                gtk4::glib::timeout_add_local_once(Duration::from_millis(150), move || {
                    bumped.remove_css_class("floating-card-bumped");
                });
                // Fresh cards coast through their grace untouched - a
                // just-spawned card overlapping another shouldn't be
                // scattered by the kick.
                let young = photos.borrow().get(&card.id()).is_some_and(|photo| photo.young(Instant::now()));
                if !young {
                    patrol.borrow_mut().bump(&card.id());
                }
            }),
        );
    }
    {
        let patrol = scene.patrol.clone();
        card.connect_closure("card-settled", false, closure_local!(move |card: Card| patrol.borrow_mut().settle(&card.id())));
    }
}

/// A quarter of the monitor geometry as `(width, height)` - the photo
/// card cap: a large image would otherwise request its full pixel
/// size. `monitor_at_surface` fails before the window maps onto a
/// monitor, so fall back to the first one - and to a conservative
/// default without any monitor.
fn quarter_screen_cap(widget: &impl IsA<gtk4::Widget>) -> (f64, f64) {
    widget
        .native()
        .and_then(|native| native.surface())
        .and_then(|surface| {
            surface
                .display()
                .monitor_at_surface(&surface)
                .or_else(|| surface.display().monitors().item(0).and_downcast::<gtk4::gdk::Monitor>())
        })
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width() as f64 * 0.25, geometry.height() as f64 * 0.25)
        })
        .unwrap_or((480.0, 270.0))
}
