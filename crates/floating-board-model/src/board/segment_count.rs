/// Vertices sampling an approximated curve for a collider - a
/// tessellation detail count, not a semantic quantity. The newtype
/// keeps loop bounds and angular steps honest: a `SegmentCount`
/// cannot be mistaken for a pixel distance or a vertex index.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct SegmentCount(pub usize);

impl SegmentCount {
    /// A count of `n` segments.
    pub const fn new(count: usize) -> Self {
        Self(count)
    }

    /// The count as a plain `usize` - loop bounds, index arithmetic.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl From<SegmentCount> for f64 {
    /// The count as `f64` - angular-step denominators.
    fn from(count: SegmentCount) -> f64 {
        count.0 as f64
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(SegmentCount);
