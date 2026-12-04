use std::time::Duration;

/// A frame-clock timestamp in microseconds - what
/// `gdk::FrameClock::frame_time` reports. The newtype keeps the
/// wrapped `i64` honest at the type level: sim code derives `dt`
/// from the delta of two stamps and treats `0` as "no tick yet".
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct FrameStamp(pub i64);

impl FrameStamp {
    /// No frame has run yet - the initial stamp.
    pub const ZERO: Self = Self(0);

    /// Wraps a `frame_clock.frame_time()` value.
    pub const fn new(micros: i64) -> Self {
        Self(micros)
    }

    /// The raw microseconds.
    pub const fn as_i64(self) -> i64 {
        self.0
    }

    /// The delta to an earlier stamp clamped to `0..=max` - negative
    /// deltas (clock adjustments, wraps) collapse to zero.
    pub fn duration_since(self, earlier: FrameStamp, max: Duration) -> Duration {
        let delta = (self.0 - earlier.0).clamp(0, i64::try_from(max.as_micros()).unwrap_or(i64::MAX));
        Duration::from_micros(u64::try_from(delta).unwrap_or(0))
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(FrameStamp);
