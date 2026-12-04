use std::fmt::Display;
use std::fmt::Formatter;

/// Index of a slot in a card's
/// [`CardConfig::slots`](crate::widget::CardConfig::slots) list.
///
/// The newtype keeps slot addresses distinct from plain counters at the
/// type level - matching `CardId`/`LinkId`/`CardGroupId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct SlotIndex(pub usize);

impl SlotIndex {
    /// Creates an index into the slot list.
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// The raw list index.
    pub const fn get(self) -> usize {
        self.0
    }
}

impl From<usize> for SlotIndex {
    fn from(index: usize) -> Self {
        Self(index)
    }
}

impl Display for SlotIndex {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(SlotIndex);
