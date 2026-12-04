use crate::photo_book::Seconds;
use serde::Deserialize;
use serde::Serialize;
use smearor_commons_geometry::Factor;
use smearor_commons_geometry::Pixels;
use std::time::Duration;

/// An inclusive `(min, max)` draw range - serializes as the same
/// two-element JSON array the `(min, max)` tuples used before, so
/// stored configs keep their format.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range<T>(T, T);

impl<T> Range<T> {
    /// Creates a range from its `min` and `max` ends.
    pub const fn new(min: T, max: T) -> Self {
        Self(min, max)
    }
}

impl<T: Copy> Range<T> {
    /// The lower end.
    pub fn min(&self) -> T {
        self.0
    }

    /// The upper end.
    pub fn max(&self) -> T {
        self.1
    }
}

impl Range<Seconds> {
    /// A fresh draw in the range as a `Duration`, clamped up to
    /// `floor`.
    pub fn draw(&self, floor: Seconds) -> Duration {
        Seconds::new(gtk4::glib::random_double_range(self.0.as_f64(), self.1.as_f64()).max(floor.as_f64())).to_duration()
    }
}

impl Range<Factor> {
    /// A fresh draw in the range.
    pub fn draw(&self) -> Factor {
        Factor::new(gtk4::glib::random_double_range(self.0.as_f64(), self.1.as_f64()))
    }
}

impl Range<Pixels<f64>> {
    /// A fresh draw in the range.
    pub fn draw(&self) -> Pixels<f64> {
        Pixels::new(gtk4::glib::random_double_range(self.0.as_raw(), self.1.as_raw()))
    }
}
