use crate::GroupEvent;
use crate::LinkId;

/// What [`CoupleGraph::couple`](crate::couple::CoupleGraph::couple)
/// committed: the new link plus the group events to signal.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupleOutcome {
    /// Identifier of the inserted link.
    pub link: LinkId,
    /// Group events caused by the insert (`Formed` or `Merged`).
    pub events: Vec<GroupEvent>,
}
