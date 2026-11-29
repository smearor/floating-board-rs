use std::fmt::Display;
use std::fmt::Formatter;

/// Stable identifier of a [`CardGroup`](crate::domain::CardGroup), created by
/// the first `couple` between two cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
pub struct CardGroupId(pub u64);

impl CardGroupId {
    /// Creates a group identifier.
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    /// The next identifier - the running counter's step.
    pub(crate) fn incremented(&self) -> Self {
        Self(self.0 + 1)
    }
}

impl Display for CardGroupId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "group-{}", self.0)
    }
}
