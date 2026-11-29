use crate::domain::CardGroupId;
use crate::domain::CardId;

/// How a `couple`/`decouple` changed the group landscape - the board maps
/// each event onto its `group-*` signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupEvent {
    /// A new group came into existence. Carries the new group's id.
    Formed(CardGroupId),
    /// Two groups merged into one. Carries the surviving group's id.
    Merged(CardGroupId),
    /// A decouple partitioned a group. Emitted once per resulting
    /// component; `master` is that component's master (its group master,
    /// or the card itself for a singleton).
    Split {
        /// The component's master card.
        master: CardId,
        /// The component's group, `None` for a singleton.
        group: Option<CardGroupId>,
    },
}
