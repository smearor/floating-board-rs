//! The live state behind [`BoardSurfaceBackend`]: the widgets the
//! applies act on plus the armed clock/provider bookkeeping.

use crate::FloatingBoard;
use crate::widget::css;
use glib::SignalHandlerId;
use glib::WeakRef;
use glib::prelude::*;
use gtk4::CssProvider;
use gtk4::Widget;
use gtk4::Window;
use gtk4::gdk::Display;
use gtk4::gdk::FrameClock;
use gtk4::gdk::RGBA;
use gtk4::prelude::*;
use smearor_translucency::SmearorTranslucency;
use std::cell::Cell;
use std::cell::RefCell;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::rc::Rc;

/// The live pieces: the board whose geometry feeds the region, the
/// window carrying the surface, the contract widget reported back to,
/// and the armed clock/provider bookkeeping. All references that could
/// form a `window -> translucency -> backend -> window` cycle are weak.
pub(super) struct BackendState {
    /// The board computing card footprints (strong - widgets outlive
    /// the backend via the widget tree anyway).
    board: FloatingBoard,
    /// The window owning the surface (`WeakRef` - the widget tree
    /// owns the backend, which must not own the window back).
    window: WeakRef<Window>,
    /// The contract widget receiving `set_click_through_region`.
    widget: WeakRef<SmearorTranslucency>,
    /// App chrome beyond board cards contributing input rects
    /// (photo-book's card satellites come and go - hence a query
    /// closure, not a snapshot).
    extras: Box<dyn Fn() -> Vec<Widget>>,
    /// The armed `layout`-phase clock + handler while click-through
    /// is on (`WeakRef` - the surface owns the clock).
    clock: RefCell<Option<(WeakRef<FrameClock>, SignalHandlerId)>>,
    /// The child-background provider installed on the board display.
    provider: RefCell<Option<CssProvider>>,
    /// The display `provider` was installed on, for removal.
    provider_display: RefCell<Option<Display>>,
    /// The `Hidden` pick sink - the app's visibility funnel
    /// (`SetVisibility`-style command dispatch). `None` leaves the
    /// widget's built-in `set_visible` apply in charge.
    hidden_sink: RefCell<Option<HiddenSink>>,
    /// `true` while [`BoardSurfaceBackend::sync_hidden`] writes the
    /// pspec back from the funnel's own state - skips the sink so the
    /// sync does not re-dispatch the command it mirrors.
    syncing_hidden: Cell<bool>,
}

impl BackendState {
    /// Captures the live widgets; upstream and downstream references
    /// that could cycle are stored weak.
    pub(super) fn new(board: &FloatingBoard, window: &impl IsA<Window>, widget: &SmearorTranslucency, extras: impl Fn() -> Vec<Widget> + 'static) -> Self {
        Self {
            board: board.clone(),
            window: window.clone().upcast::<Window>().downgrade(),
            widget: widget.downgrade(),
            extras: Box::new(extras),
            clock: RefCell::new(None),
            provider: RefCell::new(None),
            provider_display: RefCell::new(None),
            hidden_sink: RefCell::new(None),
            syncing_hidden: Cell::new(false),
        }
    }

    /// Applies the `ClickThrough` flag: `true` narrows the surface
    /// input region to the cards (+ chrome, + extras) and arms the
    /// `layout`-phase resync, `false` restores the full region and
    /// disarms the tick.
    pub(super) fn apply_input_region(self: &Rc<Self>, click_through: bool) {
        if click_through {
            self.sync_now();
            self.arm_clock();
        } else {
            self.disarm();
            if let Some(surface) = self.window.upgrade().and_then(|window| window.surface()) {
                surface.set_input_region(None);
            }
            // The region no longer narrows - the reported footprint
            // resets to empty instead of going stale.
            if let Some(widget) = self.widget.upgrade() {
                widget.set_click_through_region(&gtk4::cairo::Region::create());
            }
        }
    }

    /// Installs the `Hidden` pick sink (see
    /// [`BoardSurfaceBackend::set_hidden_sink`]).
    pub(super) fn set_hidden_sink(&self, sink: impl Fn(bool) + 'static) {
        self.hidden_sink.replace(Some(Box::new(sink) as HiddenSink));
    }

    /// Applies the `Hidden` flag: the installed sink gets the pick -
    /// the app's funnel unmaps the surface through board state. Also
    /// claimed while [`BoardSurfaceBackend::sync_hidden`] writes the
    /// pspec back, so the sync does not re-dispatch the command it
    /// mirrors. `false` without a sink - the widget's built-in
    /// `set_visible` apply runs then.
    pub(super) fn apply_hidden(&self, hidden: bool) -> bool {
        if self.syncing_hidden.get() {
            return true;
        }
        let sink = self.hidden_sink.borrow();
        let Some(sink) = sink.as_ref() else {
            return false;
        };
        sink(hidden);
        true
    }

    /// Writes the `Hidden` pspec back after the app's own visibility
    /// state moved (an MCP/dbus `SetVisibility`, a persisted pick):
    /// the pspec and its `PropertiesChanged` report stay the
    /// contract's truth, but under the guard the apply skips the
    /// sink: a snapshot-driven sync does not re-dispatch the command
    /// it mirrors.
    pub(super) fn sync_hidden(&self, hidden: bool) {
        self.syncing_hidden.set(true);
        if let Some(widget) = self.widget.upgrade() {
            widget.set_hidden(hidden);
        }
        self.syncing_hidden.set(false);
    }

    /// Repaints the card chrome at `opacity`/`color` through a
    /// display-level provider; the rest state (`None`, `1.0`) drops
    /// the rule again. `false` when the window is gone or the rest
    /// state applies - the widget's blanket rule takes over then.
    pub(super) fn apply_child_background(&self, color: Option<RGBA>, opacity: f64) -> bool {
        if color.is_none() && opacity >= 1.0 {
            self.drop_child_provider();
            return false;
        }
        let Some(window) = self.window.upgrade() else {
            return false;
        };
        let css = child_chrome_css(color, opacity);
        let mut provider_slot = self.provider.borrow_mut();
        match provider_slot.as_mut() {
            Some(provider) => provider.load_from_string(&css),
            None => {
                let display = gtk4::prelude::WidgetExt::display(&window);
                let provider = CssProvider::new();
                provider.load_from_string(&css);
                gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
                self.provider_display.replace(Some(display));
                *provider_slot = Some(provider);
            }
        }
        true
    }

    /// Computes the cards+chrome region, applies it to the surface and
    /// reports it to the contract widget - the layout tick's job.
    fn sync_now(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let region = self.board.cards_input_region(&window, (self.extras)());
        if let Some(surface) = window.surface() {
            surface.set_input_region(Some(&region));
        }
        if let Some(widget) = self.widget.upgrade() {
            widget.set_click_through_region(&region);
        }
    }

    /// Re-applies [`Self::sync_now`] after every `layout` phase:
    /// window chrome rewrites the region inside `size_allocate`, so
    /// the last write before the frame commits must be ours. Arms
    /// once; a missing surface simply skips until the widget's realize
    /// re-calls `apply_input_region`.
    fn arm_clock(self: &Rc<Self>) {
        if self.clock.borrow().is_some() {
            return;
        }
        let Some(frame_clock) = self.window.upgrade().and_then(|window| window.surface()).map(|surface| surface.frame_clock()) else {
            return;
        };
        let weak = Rc::downgrade(self);
        let handler = frame_clock.connect_local("layout", true, move |_| {
            if let Some(state) = weak.upgrade() {
                state.sync_now();
            }
            None
        });
        *self.clock.borrow_mut() = Some((frame_clock.downgrade(), handler));
    }

    /// Disconnects the `layout` handler and forgets the clock.
    fn disarm(&self) {
        if let Some((clock, handler)) = self.clock.borrow_mut().take()
            && let Some(clock) = clock.upgrade()
        {
            clock.disconnect(handler);
        }
    }

    /// Removes the child-background provider from its display.
    fn drop_child_provider(&self) {
        if let (Some(provider), Some(display)) = (self.provider.borrow_mut().take(), self.provider_display.borrow_mut().take()) {
            gtk4::style_context_remove_provider_for_display(&display, &provider);
        }
    }
}

/// The `Hidden` pick sink [`BackendState::hidden_sink`] carries - the
/// app's visibility funnel (`SetVisibility`-style command dispatch).
type HiddenSink = Box<dyn Fn(bool)>;

impl Debug for BackendState {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackendState")
            .field("board", &self.board)
            .field("clock_armed", &self.clock.borrow().is_some())
            .finish()
    }
}

impl Drop for BackendState {
    fn drop(&mut self) {
        self.disarm();
        self.drop_child_provider();
    }
}

/// The child-chrome rule: the card plate and header painted with the
/// explicit child color scaled by `opacity`, or the theme's window
/// color at that alpha (the widget rule's `color-mix` fallback
/// cascade). Content widgets keep their own backgrounds.
fn child_chrome_css(color: Option<RGBA>, opacity: f64) -> String {
    let declarations = match color {
        Some(color) => {
            let alpha = color.alpha() * opacity as f32;
            format!("background-color: {};", RGBA::new(color.red(), color.green(), color.blue(), alpha))
        }
        None => format!(
            "background-color: transparent; background-color: color-mix(in srgb, white {percent}%, transparent); background-color: color-mix(in srgb, @theme_bg_color {percent}%, transparent); background-color: color-mix(in srgb, @window_bg_color {percent}%, transparent);",
            percent = opacity * 100.0
        ),
    };
    format!(
        ".{} , .{} , .{} , .{} {{ {} }}",
        css::CLASS_CARD,
        css::CLASS_CARD_FACE,
        css::CLASS_HEADER,
        css::CLASS_SATELLITE_CHROME,
        declarations
    )
}
