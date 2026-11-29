/// Whether an operation on a coupled card acts on the member alone or on
/// its whole [`CardGroup`](crate::domain::CardGroup).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "kebab-case"))]
pub enum OpScope {
    /// The operation affects only the card it was invoked on.
    Member,
    /// The operation affects every card in the member's group.
    #[default]
    Group,
}
