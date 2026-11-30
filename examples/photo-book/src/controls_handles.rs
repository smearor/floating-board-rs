use crate::photo_book::RangeSlider;
use floating_board::CardShape;
use gtk4::Entry;
use gtk4::Scale;
use gtk4::ToggleButton;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

/// The controls card's live widget handles - the bundle a config load
/// needs to sync the widgets back to the loaded values.
#[derive(Clone)]
pub struct ControlsHandles {
    /// The config name entry.
    pub name_entry: Entry,
    /// The patrol speed slider.
    pub speed_scale: Scale,
    /// The photo-count range slider (min/max live cards).
    pub count_slider: RangeSlider,
    /// The card size range slider in pixels (min/max bbox edge).
    pub size_slider: RangeSlider,
    /// The lifetime range slider in seconds.
    pub lifetime_slider: RangeSlider,
    /// The rest delay range slider in seconds.
    pub rest_slider: RangeSlider,
    /// The tumble (spin ramp duration) range slider in seconds.
    pub tumble_slider: RangeSlider,
    /// The collision kick boost range slider.
    pub kick_slider: RangeSlider,
    /// The shape toggles in spawn order.
    pub shape_toggles: Rc<RefCell<Vec<(CardShape, ToggleButton)>>>,
    /// `true` while a config load rewrites toggle states - the
    /// change handler skips its non-empty guard then.
    pub suppress: Rc<Cell<bool>>,
}
