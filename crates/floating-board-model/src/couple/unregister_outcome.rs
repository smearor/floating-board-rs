use crate::GroupEvent;
use crate::Link;

/// What unregistering a card tore down: every incident link plus the group
/// events to signal.
#[derive(Debug, Clone, PartialEq)]
pub struct UnregisterOutcome {
    /// The links the card took part in.
    pub links: Vec<Link>,
    /// Group events caused by the removal (`Split` per resulting component).
    pub events: Vec<GroupEvent>,
}
