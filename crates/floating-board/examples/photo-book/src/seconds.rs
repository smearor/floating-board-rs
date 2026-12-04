use serde::Deserialize;
use serde::Serialize;
use std::time::Duration;

/// A duration in seconds (`f64`-backed) - the unit the dual-handle
/// sliders and the JSON config speak; [`Self::to_duration`] bridges to
/// `Duration` where the governor and the patrol consume time.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Seconds(pub f64);

impl Seconds {
    /// Zero seconds.
    pub const ZERO: Self = Self::new(0.0);
    /// One second.
    pub const ONE: Self = Self::new(1.0);

    /// Creates a seconds value.
    pub const fn new(seconds: f64) -> Self {
        Self(seconds)
    }

    /// The numeric seconds.
    pub const fn as_f64(self) -> f64 {
        self.0
    }

    /// The same duration as a `std::time::Duration`.
    pub fn to_duration(self) -> Duration {
        Duration::from_secs_f64(self.0)
    }
}
