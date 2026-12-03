use crate::photo_book::FrameStyle;
use crate::photo_book::Scene;
use crate::photo_book::patrol::random_point;
use crate::photo_book::prefetch::Prefetched;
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
use smearor_commons_drawing::CairoTarget;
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
use std::cell::RefCell;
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
    content: gtk4::Widget,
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
    /// itself is [`Scene`]'s job so the tick never holds the `photos`
    /// borrow across a card call. `None` once the fade finished.
    pub fn fade_step(&mut self, now: Instant) -> Option<(Card, gtk4::Widget, f64)> {
        if self.fade_done {
            return None;
        }
        let progress = (now.saturating_duration_since(self.born_at).as_secs_f64() / FADE_IN.as_secs_f64()).min(1.0);
        if progress >= 1.0 {
            self.fade_done = true;
            debug!(card = %self.id, settle_ms = self.born_at.elapsed().as_secs_f64() * 1000.0, "fade complete");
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

/// The empty-pool placeholder: a hint label card instead of a
/// photo. [`Scene`] calls it when a spawn is due while the pool
/// has no images at all.
#[tracing::instrument(level = "debug", skip_all)]
pub fn spawn_hint_card(scene: &Scene) {
    let frame = FrameStyle::random();
    let shape = pick_shape(&scene.shapes.borrow());
    let size = scene.population.borrow().card_size.draw();
    let label = Label::new(Some("Pick a photo folder\nin the controls card"));
    label.set_margin_top(12);
    label.set_margin_bottom(12);
    label.set_margin_start(12);
    label.set_margin_end(12);
    let (width, height) = scaled_extent(shape, 240.0, 180.0, size);
    finish_spawn(
        scene,
        shape,
        &photo_content(&label.upcast(), frame, shape, width, height),
        width,
        height,
        None,
        Instant::now(),
    );
}

/// Spawns a photo card from a prefetched image: a random frame on a
/// random enabled shape at a random interior position, with the
/// translucent satellite set and the suspend/bump signal wiring.
/// The prefetch pipeline decoded the image ahead of time, so the
/// spawn is a pure UI step (~1 ms). `spawn_started` marks when the
/// governor accepted the spawn - the profile line reports the
/// queue wait plus this step.
#[tracing::instrument(level = "debug", skip_all)]
pub fn spawn_photo_card(scene: &Scene, entry: Prefetched, spawn_started: Instant) {
    let frame = FrameStyle::random();
    let shape = pick_shape(&scene.shapes.borrow());
    let size = scene.population.borrow().card_size.draw();
    let cap = quarter_screen_cap(&scene.window);
    let fit = (cap.0 / entry.natural.0).min(cap.1 / entry.natural.1).clamp(0.05, 1.0);
    let (width, height) = scaled_extent(shape, entry.natural.0 * fit, entry.natural.1 * fit, size);
    let placeholder = gtk4::Picture::new();
    placeholder.set_size_request(width.floor() as i32, height.floor() as i32);
    placeholder.set_can_shrink(true);
    let Some(id) = finish_spawn(scene, shape, &placeholder.upcast::<gtk4::Widget>(), width, height, Some(entry.path), spawn_started) else {
        return;
    };
    // The bake is the expensive spawn step (swizzle, cover-rescale,
    // frame strokes) - it rides the blocking pool so spawn bursts
    // do not hitch the animation, while the card already fades its
    // placeholder in. `set_masked_content` then cuts the silhouette
    // alpha once, so the card's snapshot composites a single texture.
    let (pixels, pixels_width, pixels_height) = (entry.pixels, entry.width, entry.height);
    let scene = scene.clone();
    gtk4::glib::MainContext::default().spawn_local(async move {
        // `ImageSurface` is `!Send` - the blocking task returns the
        // baked pixels and the surface wraps them back on the main
        // context.
        let baked = gtk4::gio::spawn_blocking(move || {
            bake_content_surface(&pixels, pixels_width, pixels_height, frame, shape, width, height)
        })
        .await
        .ok()
        .flatten();
        let surface = baked.and_then(|(pixels, width, height)| {
            gtk4::cairo::ImageSurface::create_for_data(pixels, gtk4::cairo::Format::ARgb32, width, height, width * 4).ok()
        });
        if let (Some(surface), Ok(card)) = (surface, scene.board.card(&id)) {
            card.set_masked_content(surface);
            if let Some(photo) = scene.photos.borrow_mut().get_mut(&id)
                && let Some(mounted) = card.content()
            {
                photo.content = mounted;
            }
        }
    });
}

/// Composes a photo card's visual into one image surface: the photo
/// cover-scaled and centered, the frame's bands stroked on top - the
/// same drawing the `frame_area` produced per frame, baked once per
/// spawn. `Card::set_masked_content` cuts the silhouette alpha when
/// mounting it.
fn bake_content_surface(pixels: &[u8], pixels_width: u32, pixels_height: u32, frame: FrameStyle, shape: CardShape, width: f64, height: f64) -> Option<(Vec<u8>, i32, i32)> {
    // `floor` matches the holder's allocation - a `ceil`ed surface
    // would make the mounted picture report a minimum one pixel over
    // the extent it is allocated at.
    let (width, height) = (width.floor() as i32, height.floor() as i32);
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, width, height).ok()?;
    let context = gtk4::cairo::Context::new(&surface).ok()?;
    // `RGBA8` straight alpha into cairo `ARgb32` - premultiplied BGRA
    // in memory order.
    let stride = pixels_width as usize * 4;
    if pixels.len() < stride * pixels_height as usize {
        return None;
    }
    let photo = gtk4::cairo::ImageSurface::create_for_data(rgba8_to_argb32(pixels), gtk4::cairo::Format::ARgb32, pixels_width as i32, pixels_height as i32, stride as i32).ok()?;
    // Cover-fit the photo over the surface, centered on the overlap.
    let cover = (f64::from(width) / f64::from(pixels_width)).max(f64::from(height) / f64::from(pixels_height));
    context.save().ok()?;
    context.scale(cover, cover);
    context
        .set_source_surface(
            &photo,
            (f64::from(width) / cover - f64::from(pixels_width)) / 2.0,
            (f64::from(height) / cover - f64::from(pixels_height)) / 2.0,
        )
        .ok()?;
    context.paint().ok()?;
    context.restore().ok()?;
    frame.draw(&mut CairoTarget::new(&context, Size::new(width as u32, height as u32)), shape);
    drop(context);
    // `data` is exclusive here (the only reference): the baked
    // `ARgb32` rows ride back to the main context as a plain
    // buffer - `ImageSurface` itself is `!Send`.
    let stride = surface.stride() as usize;
    let data = surface.data().ok()?;
    Some((data[..stride * height as usize].to_vec(), width, height))
}

/// Swizzles packed `RGBA8` straight-alpha pixels into cairo `ARgb32`
/// layout - little-endian BGRA with alpha-premultiplied channels.
fn rgba8_to_argb32(rgba: &[u8]) -> Vec<u8> {
    let mut argb = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        let (red, green, blue) = (u32::from(pixel[0]), u32::from(pixel[1]), u32::from(pixel[2]));
        let alpha = u32::from(pixel[3]);
        argb.extend_from_slice(&[
            ((blue * alpha + 127) / 255) as u8,
            ((green * alpha + 127) / 255) as u8,
            ((red * alpha + 127) / 255) as u8,
            alpha as u8,
        ]);
    }
    argb
}

/// Lands the framed `content` on the board: a card at a random
/// interior position with the translucent satellite set and the
/// suspend/bump signal wiring, registered in the live map. `path` is
/// the in-use pool photo the card owns - released on removal.
#[tracing::instrument(level = "debug", skip_all, fields(shape = ?shape))]
fn finish_spawn(
    scene: &Scene,
    shape: CardShape,
    content: &impl IsA<gtk4::Widget>,
    width: f64,
    height: f64,
    path: Option<PathBuf>,
    spawn_started: Instant,
) -> Option<CardId> {
    // The spawn slot frees - the next `due` may accept one again.
    scene.population.borrow_mut().pending = None;
    let board = scene.board.clone();
    let position = random_point(board.workspace_bounds());

    // The satellite widgets must exist before the config consumes
    // clones; their behavior is wired once the card handle exists.
    let pin_toggle = icon_toggle("view-pin-symbolic", "Pin/Unpin");
    let close_button = icon_button("window-close-symbolic", "Remove the photo");
    let pie_fraction = Rc::new(Cell::new(1.0));
    let pie = pie_satellite(&pie_fraction);

    let add_started = Instant::now();
    let add_span = tracing::debug_span!("add_card").entered();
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
    drop(add_span);
    let add_ms = add_started.elapsed().as_secs_f64() * 1000.0;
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
        content: content.clone().upcast(),
        rotated_at: None,
        rotated_streak: 0,
        rotated_suspension: false,
        path,
    };
    scene.photos.borrow_mut().insert(id.clone(), photo);
    // The fade-in's starting state: a render excursion - the
    // footprint (and the sim collider) already stand at the final
    // size, only the rendering grows in.
    if let Some(photo) = scene.photos.borrow().get(&id) {
        photo.card.set_render_transform(RotationRad::ZERO, ScaleFactor::new(0.35));
    }
    content.set_opacity(0.0);
    debug!(
        card = %id,
        shape = ?shape,
        add_ms,
        total_ms = spawn_started.elapsed().as_secs_f64() * 1000.0,
        "photo card spawned"
    );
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
    // The frame is static per (style, shape, size): rasterize it once
    // into an image surface, then only blit. Without the cache the
    // DrawingArea's recording replays the whole band stroking into a
    // software rasterization on every damaged frame - moving cards
    // paid a card-sized cairo pass per frame.
    let frame_cache: Rc<RefCell<Option<(u32, u32, gtk4::cairo::ImageSurface)>>> = Rc::new(RefCell::new(None));
    let frame_area = drawing_target(None, move |target| {
        let size = target.size();
        if size.x == 0 || size.y == 0 {
            return;
        }
        let cached = frame_cache
            .borrow()
            .as_ref()
            .and_then(|(w, h, surface)| (*w == size.x && *h == size.y).then(|| surface.clone()));
        let surface = cached.or_else(|| {
            let rendered = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, size.x as i32, size.y as i32)
                .ok()
                .and_then(|surface| {
                    let context = gtk4::cairo::Context::new(&surface).ok()?;
                    frame.draw(&mut CairoTarget::new(&context, size), shape);
                    drop(context);
                    surface.flush();
                    Some(surface)
                });
            *frame_cache.borrow_mut() = rendered.clone().map(|surface| (size.x, size.y, surface));
            rendered
        });
        if let Some(surface) = surface {
            let context = target.context();
            let _ = context.set_source_surface(&surface, 0.0, 0.0);
            let _ = context.paint();
        }
    });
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
            // scale events while it settles must not drop its
            // physics or restart its lifetime.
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
