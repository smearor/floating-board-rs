use crate::photo_book::ImagePool;
use crate::photo_book::Patrol;
use crate::photo_book::PhotoBookArgs;
use crate::photo_book::PhotoBookConfig;
use crate::photo_book::PhotoCard;
use crate::photo_book::Population;
use crate::photo_book::ProfileRotation;
use crate::photo_book::config::sanitize_name;
use crate::photo_book::frame_style;
use crate::photo_book::photo_card::spawn_photo_card;
use floating_board::Card;
use floating_board::CardId;
use floating_board::CardShape;
use floating_board::FloatingBoard;
use floating_board::ScaleFactor;
use gtk4::Overlay;
use gtk4::Picture;
use gtk4::glib::closure_local;
use gtk4::prelude::*;
use gtk4_layer_shell::Edge;
use gtk4_layer_shell::LayerShell;
use smearor_commons_animation::EasingFunction;
use smearor_commons_animation::Span;
use smearor_commons_animation::TimedAnimation;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;
use tracing::debug;
use tracing::warn;

/// The wired profile-switch call: loads the named profile, quickens
/// the live cards' expiry and applies the config - shared by the
/// Select buttons and the rotation timer.
pub type ProfileSwitch = Rc<dyn Fn(&str)>;

/// The background crossfade duration on a profile switch.
const BACKGROUND_FADE: Duration = Duration::from_millis(700);

/// The photo-book scene: window, board, background picture and the
/// shared `Rc<RefCell<..>>` state the controls card, the spawner and
/// the tick driver all reach into - the demo's wiring pattern.
#[derive(Clone)]
pub struct Scene {
    /// The application window.
    pub window: gtk4::ApplicationWindow,
    /// The floating board carrying the controls and the photo cards.
    pub board: FloatingBoard,
    /// The background picture filling the board's content layer.
    pub background: Picture,
    /// The current background image path (config persistence).
    pub background_path: Rc<RefCell<Option<PathBuf>>>,
    /// The crossfade picture stacked over `background` - holds the
    /// outgoing background while the new one decodes underneath, then
    /// fades out. Driven by `tick`.
    crossfade: Picture,
    /// The running background crossfade ramp, if any.
    crossfade_anim: Rc<RefCell<Option<TimedAnimation<Span<f64>>>>>,
    /// The image pool photo cards are drawn from.
    pub pool: Rc<RefCell<ImagePool>>,
    /// The population governor: rest timers, min/max and spawn polls.
    pub population: Rc<RefCell<Population>>,
    /// The patrol driver: bezier legs, tumbles and collision release.
    pub patrol: Rc<RefCell<Patrol>>,
    /// The live photo cards keyed by card id.
    pub photos: Rc<RefCell<HashMap<CardId, PhotoCard>>>,
    /// The shapes photo cards may spawn as - the controls card's
    /// shape toggles edit this set live.
    pub shapes: Rc<RefCell<Vec<CardShape>>>,
    /// Whether photo-card satellites are shown - the controls card's
    /// satellite toggle flips this and every live card's set.
    pub satellites_open: Rc<Cell<bool>>,
    /// The live configuration - name, folders, ranges, shape set; the
    /// controls card reads it for Save and rewrites it on Load.
    pub config: Rc<RefCell<PhotoBookConfig>>,
    /// The controls card - set by `build_controls_card`; the
    /// transparent mode's input region must always include it.
    pub controls_card: Rc<RefCell<Option<Card>>>,
    /// The profile rotation driver - armed/disarmed by the Rotation
    /// tab, polled in `tick`.
    pub rotation: Rc<RefCell<ProfileRotation>>,
    /// The wired profile-switch handler - the Select tab's buttons
    /// and the rotation timer share it; `build_controls_card`
    /// installs it.
    pub profile_switch: Rc<RefCell<Option<ProfileSwitch>>>,
    /// Transparent mode (`--transparent`): no background image and
    /// the input region tracks the cards instead of the window.
    pub transparent: bool,
}

impl Scene {
    /// Builds the window, the board and the shared state: the
    /// background picture under the card layer, the example's
    /// stylesheet and the default config's initial values. `args`
    /// selects a layer-shell surface (the demo's wiring) and/or the
    /// transparent mode.
    pub fn build(application: &gtk4::Application, args: &PhotoBookArgs) -> Self {
        let window = gtk4::ApplicationWindow::new(application);
        window.set_title(Some("floating-board photo book"));
        match args.layer {
            Some(layer) if gtk4_layer_shell::is_supported() => {
                // Full-surface layer-shell: anchored to all four edges
                // the surface spans the whole output, the compositor
                // stacks it by layer. No exclusive zone - the book
                // floats above regular content.
                window.init_layer_shell();
                window.set_layer(layer.into());
                window.set_namespace(Some("photo-book"));
                for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                    window.set_anchor(edge, true);
                }
                window.set_exclusive_zone(0);
            }
            Some(_) => {
                warn!("layer-shell unsupported on this display - running as a regular window");
                window.set_default_size(1920, 1080);
            }
            None => window.set_default_size(1920, 1080),
        }
        if args.transparent {
            window.add_css_class("pb-transparent");
        }

        let css = gtk4::CssProvider::new();
        css.load_from_string(frame_style::CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        // The board's bottom layer: the background image alone - the
        // card layer covers it, empty areas let clicks fall through.
        // Transparent mode hides it entirely; the input region then
        // does the real fall-through (see `sync_input_region`). The
        // `crossfade` picture stacked on top carries the outgoing
        // background while a profile switch's new one decodes.
        let background = Picture::new();
        background.set_content_fit(gtk4::ContentFit::Cover);
        background.set_hexpand(true);
        background.set_vexpand(true);
        background.set_visible(!args.transparent);
        let crossfade = Picture::new();
        crossfade.set_content_fit(gtk4::ContentFit::Cover);
        crossfade.set_hexpand(true);
        crossfade.set_vexpand(true);
        crossfade.set_visible(!args.transparent);
        crossfade.set_opacity(0.0);
        let background_layer = Overlay::new();
        background_layer.set_child(Some(&background));
        background_layer.add_overlay(&crossfade);
        let board = FloatingBoard::new(&background_layer);
        board.set_vexpand(true);
        board.set_sim_enabled(true);
        window.set_child(Some(&board));

        let config = Rc::new(RefCell::new(PhotoBookConfig::default()));
        let mut pool = ImagePool::default();
        // Convenience default: the XDG pictures directory is the
        // photo pool until the user picks a folder.
        if let Some(pictures) = gtk4::glib::user_special_dir(gtk4::glib::UserDirectory::Pictures) {
            pool.load(pictures.clone());
            config.borrow_mut().image_folder = Some(pictures);
        }
        let population = Population::new(&config.borrow());
        let shapes = config.borrow().shapes.clone();
        let scene = Self {
            window,
            board,
            background,
            background_path: Rc::new(RefCell::new(None)),
            crossfade,
            crossfade_anim: Rc::new(RefCell::new(None)),
            pool: Rc::new(RefCell::new(pool)),
            population: Rc::new(RefCell::new(population)),
            patrol: Rc::new(RefCell::new(Patrol::default())),
            photos: Rc::new(RefCell::new(HashMap::new())),
            shapes: Rc::new(RefCell::new(shapes)),
            satellites_open: Rc::new(Cell::new(false)),
            config,
            controls_card: Rc::new(RefCell::new(None)),
            rotation: Rc::new(RefCell::new(ProfileRotation::new())),
            profile_switch: Rc::new(RefCell::new(None)),
            transparent: args.transparent,
        };
        {
            let scene = scene.clone();
            let board = scene.board.clone();
            board.connect_closure(
                "card-removed",
                false,
                closure_local!(move |_: FloatingBoard, card: Card| {
                    scene.on_card_removed(&card);
                }),
            );
        }
        scene.window.present();
        scene
    }

    /// Installs the tick driver - patrol, expiry, pie refresh and the
    /// population spawn poll. The governor's warmup holds the first
    /// spawns back, then the initial population trickles in paced.
    pub fn start(&self) {
        let scene = self.clone();
        self.board.add_tick_callback(move |_, _| {
            scene.tick();
            gtk4::glib::ControlFlow::Continue
        });
    }

    /// `card-removed` bookkeeping for photo cards: drop the card from
    /// the live map and its patrol run, then let the governor decide
    /// about the rest-gated respawn.
    fn on_card_removed(&self, card: &Card) {
        let id = card.id();
        // Closing the controls card ends the app - its close chrome
        // removes the card like any other.
        if id.as_str() == "controls" {
            self.window.close();
            return;
        }
        let Some(photo) = self.photos.borrow_mut().remove(&id) else {
            return;
        };
        // The photo goes back to the pool - a new card may draw it
        // again now that its owner is gone.
        if let Some(path) = &photo.path {
            self.pool.borrow_mut().release(path);
        }
        self.patrol.borrow_mut().runs.remove(&id);
        let live_count = self.photos.borrow().len();
        self.population.borrow_mut().on_removed(live_count);
        debug!(card = %id, live_count, "photo card removed");
    }

    /// One driver step: drives the patrol (which handles suspensions
    /// and resumes), expires finished cards, refreshes the lifetime
    /// pies and polls the population governor for due spawns.
    fn tick(&self) {
        let now = Instant::now();
        {
            let mut patrol = self.patrol.borrow_mut();
            let mut photos = self.photos.borrow_mut();
            patrol.tick(self.board.workspace_bounds(), &mut photos);
        }
        // Expired cards leave through `remove_card` so `card-removed`
        // feeds the population governor like any other death.
        let expired: Vec<CardId> = {
            let photos = self.photos.borrow();
            photos.values().filter(|photo| photo.expired(now)).map(|photo| photo.id.clone()).collect()
        };
        for id in expired {
            let _ = self.board.remove_card(&id);
        }
        // The fade writes run after the borrow is released:
        // `Card::set_scale` emits `card-scaled` and its handler needs
        // the `photos` cell.
        let fades: Vec<(Card, gtk4::Overlay, f64)> = {
            let mut photos = self.photos.borrow_mut();
            photos
                .values_mut()
                .filter_map(|photo| {
                    photo.tick_pie(now);
                    photo.fade_step(now)
                })
                .collect()
        };
        for (card, content, ease) in fades {
            card.set_scale(ScaleFactor::new(0.35 + 0.65 * ease));
            content.set_opacity(ease);
        }
        let spawn_due = {
            let live_count = self.photos.borrow().len();
            self.population.borrow_mut().due(live_count)
        };
        if spawn_due {
            spawn_photo_card(self);
        }
        // The profile rotation fires a Select-style switch when due.
        let rotation_due = {
            let names = PhotoBookConfig::stored_names();
            let current = sanitize_name(&self.config.borrow().name);
            self.rotation.borrow_mut().due(now, &names, &current)
        };
        if let Some(name) = rotation_due
            && let Some(switch) = self.profile_switch.borrow().clone()
        {
            debug!(profile = %name, "rotation switch");
            switch(&name);
        }
        self.tick_crossfade(now);
        if self.transparent {
            self.sync_input_region();
        }
    }

    /// Switches the background to `path`. With a previous image and a
    /// visible background, the outgoing image rides the crossfade
    /// overlay at full opacity while the new one settles underneath,
    /// then the overlay fades out - `tick_crossfade` drives the ramp.
    pub fn set_background(&self, path: Option<&PathBuf>) {
        let old = self.background_path.borrow().clone();
        if old.as_deref() == path.map(PathBuf::as_path) {
            return;
        }
        let fade_out = match (&old, path) {
            (Some(old_path), Some(_)) if !self.transparent => Some(old_path.clone()),
            _ => None,
        };
        if let Some(old_path) = fade_out {
            self.crossfade.set_filename(Some(&old_path));
            self.crossfade.set_opacity(1.0);
            let mut animation = TimedAnimation::new(Span::new(1.0, 0.0), BACKGROUND_FADE, EasingFunction::EaseInOut);
            animation.start_at(Instant::now());
            *self.crossfade_anim.borrow_mut() = Some(animation);
        } else {
            *self.crossfade_anim.borrow_mut() = None;
            self.crossfade.set_opacity(0.0);
        }
        self.background.set_filename(path);
        *self.background_path.borrow_mut() = path.cloned();
    }

    /// Drives the running background crossfade; clears the overlay
    /// picture once done so the stale frame's texture is released.
    fn tick_crossfade(&self, now: Instant) {
        let mut anim = self.crossfade_anim.borrow_mut();
        let Some(animation) = anim.as_mut() else {
            return;
        };
        if let Some(opacity) = animation.value_at(now) {
            self.crossfade.set_opacity(opacity);
        }
        if animation.is_complete_at(now) {
            *anim = None;
            self.crossfade.set_opacity(0.0);
            self.crossfade.set_filename(None::<&Path>);
        }
    }

    /// Transparent mode: narrows the surface's input region to the
    /// union of every card's (and visible satellite's) window-space
    /// bounds, so clicks land on cards but pass through to whatever
    /// is below elsewhere - the real fall-through a hidden
    /// background picture cannot provide on its own. Runs every tick
    /// because the drifting cards keep moving.
    fn sync_input_region(&self) {
        let Some(surface) = self.window.surface() else { return };
        let mut rects = Vec::new();
        let mut push = |widget: &gtk4::Widget| {
            if widget.is_visible()
                && let Some(bounds) = widget.compute_bounds(&self.window)
            {
                rects.push(gtk4::cairo::RectangleInt::new(
                    bounds.x().floor() as i32 - 1,
                    bounds.y().floor() as i32 - 1,
                    bounds.width().ceil() as i32 + 2,
                    bounds.height().ceil() as i32 + 2,
                ));
            }
        };
        if let Some(card) = self.controls_card.borrow().as_ref() {
            push(card.upcast_ref());
        }
        for photo in self.photos.borrow().values() {
            push(photo.card.upcast_ref());
            for satellite in &photo.satellites {
                push(satellite);
            }
        }
        surface.set_input_region(Some(&gtk4::cairo::Region::create_rectangles(&rects)));
    }
}
