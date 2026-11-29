use crate::domain::GroupEvent;
use crate::domain::Link;

/// What a `decouple` removed: the link plus the group events to signal.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DecoupleOutcome {
    /// The removed link (its endpoints take the `card-decoupled` signal).
    pub link: Link,
    /// Group events caused by the removal (`Split` per resulting component).
    pub events: Vec<GroupEvent>,
}
