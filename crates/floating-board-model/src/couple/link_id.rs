use std::fmt::Display;
use std::fmt::Formatter;

/// Stable identifier of a [`Link`](crate::Link), handed out by
/// `FloatingBoard::couple` and taken by `decouple`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct LinkId(pub u64);

impl LinkId {
    /// Creates a link identifier.
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    /// The next identifier - the running counter's step.
    pub(crate) fn incremented(&self) -> Self {
        Self(self.0 + 1)
    }
}

impl Display for LinkId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "link-{}", self.0)
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(LinkId);
