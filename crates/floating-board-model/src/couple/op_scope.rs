/// Whether an operation on a coupled card acts on the member alone or on
/// its whole [`CardGroup`](crate::CardGroup).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::Enum))]
pub enum OpScope {
    /// The operation affects only the card it was invoked on.
    Member,
    /// The operation affects every card in the member's group.
    #[default]
    Group,
}
