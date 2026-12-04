/// The group context a [`SlotCondition`](crate::SlotCondition)
/// is evaluated against - the card's place in its couple group.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "GroupContextInput"))]
pub struct GroupContext {
    /// Whether the card belongs to a group.
    pub in_group: bool,
    /// Whether the card is its group's master.
    pub group_master: bool,
    /// Whether the card's group is tear-locked.
    pub group_locked: bool,
}
