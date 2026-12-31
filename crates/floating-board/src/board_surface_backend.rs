//! The [`SurfaceBackend`] implementation binding a
//! [`SmearorTranslucency`] contract widget to a [`FloatingBoard`]
//! surface: `ClickThrough` narrows the window's input region to the
//! card footprints plus chrome every frame, and
//! `ChildBackground{Color,Opacity}` style the card chrome instead of a
//! blanket descendant rule.

use crate::FloatingBoard;
use crate::backend_state::BackendState;
use glib::prelude::*;
use gtk4::Widget;
use gtk4::Window;
use gtk4::gdk::RGBA;
use smearor_translucency::SmearorTranslucency;
use smearor_translucency::SurfaceBackend;
use std::rc::Rc;

/// A [`SurfaceBackend`] wiring `io.smearor.Surface1`'s board-shaped
/// applies onto a [`FloatingBoard`]:
///
/// - `ClickThrough` (`apply_input_region`): on `true` the surface's
///   input region is narrowed to
///   [`FloatingBoard::cards_input_region`] - card footprints plus
///   window chrome plus the app's `extras` - immediately and after the
///   frame clock's `layout` phase (CSD rewrites the region inside
///   `size_allocate`, so the last write wins). `false` restores the
///   full region and stops the tick. Every applied region is also
///   reported to the widget's `click-through-region` pspec, feeding
///   `PropertiesChanged` on the bus.
/// - `ChildBackground{Color,Opacity}` (`apply_child_background`): a
///   `STYLE_PROVIDER_PRIORITY_USER` provider on the board's display
///   that repaints the card chrome classes (`.floating-card`,
///   `.floating-card-face`, `.floating-card-header`, satellite chrome)
///   instead of the widget's blanket descendant rule.
/// - `Hidden` (`apply_hidden`): with [`Self::set_hidden_sink`] the
///   pick lands in the app's own visibility funnel - daemon boards
///   keep their `SetVisibility`-style state the single truth instead
///   of letting the widget unmap the window directly.
///
/// Install via [`BoardSurfaceBackend::install`]; the widget keeps the
/// backend alive for its own lifetime.
#[derive(Debug)]
pub struct BoardSurfaceBackend {
    /// Shared state the frame-clock closure upgrades to.
    state: Rc<BackendState>,
}

impl BoardSurfaceBackend {
    /// Wires `widget` to a fresh backend and hands the surface's input
    /// region to it: `widget.input_region_managed = false` (the widget
    /// delegates `ClickThrough` applies here) and
    /// `board.set_input_region_managed(true)` (the board stops
    /// restoring the full region on its allocation pass). The returned
    /// `Rc` is shared with the widget - dropping it does not detach
    /// the backend.
    pub fn install(widget: &SmearorTranslucency, board: &FloatingBoard, window: &impl IsA<Window>, extras: impl Fn() -> Vec<Widget> + 'static) -> Rc<Self> {
        let backend = Rc::new(Self {
            state: Rc::new(BackendState::new(board, window, widget, extras)),
        });
        widget.set_backend(Some(backend.clone()));
        widget.set_input_region_managed(false);
        board.set_input_region_managed(true);
        backend
    }

    /// Installs the `Hidden` apply sink: contract writes (`Set
    /// Hidden`, `IO_SMEAROR_SURFACE_HIDDEN`) land in the app's own
    /// visibility funnel - a `SetVisibility`-style dispatch that
    /// unmaps the surface through board state - instead of the
    /// widget's built-in `set_visible`. Apps without a funnel leave it
    /// unset and keep the built-in apply.
    pub fn set_hidden_sink(&self, sink: impl Fn(bool) + 'static) {
        self.state.set_hidden_sink(sink);
    }

    /// Writes the `Hidden` pspec back once the app's own visibility
    /// state moved (an MCP/dbus `SetVisibility`, a persisted pick):
    /// the pspec and its `PropertiesChanged` report stay the
    /// contract's truth, while the apply under the hood skips the
    /// sink - a snapshot-driven sync does not re-dispatch the command
    /// it mirrors.
    pub fn sync_hidden(&self, hidden: bool) {
        self.state.sync_hidden(hidden);
    }
}

impl SurfaceBackend for BoardSurfaceBackend {
    fn apply_input_region(&self, click_through: bool) -> bool {
        self.state.apply_input_region(click_through);
        true
    }

    fn apply_child_background(&self, color: Option<RGBA>, opacity: f64) -> bool {
        self.state.apply_child_background(color, opacity)
    }

    fn apply_hidden(&self, hidden: bool) -> bool {
        self.state.apply_hidden(hidden)
    }
}
