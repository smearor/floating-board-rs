use crate::CardId;
use crate::SlotIndex;

/// One endpoint of a [`Link`](crate::Link): a card plus the index
/// into its [`CardConfig::slots`](crate::widget::CardConfig::slots).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "SlotRefInput"))]
pub struct SlotRef {
    /// The card the slot belongs to.
    pub card: CardId,
    /// Index into the card's slot list.
    pub slot: SlotIndex,
}
