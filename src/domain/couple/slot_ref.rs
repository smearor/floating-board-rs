use crate::domain::CardId;
use crate::domain::SlotIndex;

/// One endpoint of a [`Link`](crate::domain::Link): a card plus the index
/// into its [`CardConfig::slots`](crate::widget::CardConfig::slots).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SlotRef {
    /// The card the slot belongs to.
    pub card: CardId,
    /// Index into the card's slot list.
    pub slot: SlotIndex,
}
