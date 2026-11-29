use crate::domain::CardId;
use crate::domain::SlotIndex;
use std::time::Instant;

/// State of a magnetic snap-on-drag: which card is being dragged and the
/// snap candidate currently inside the magnet radius.
///
/// Pure board state - the `CoupleGraph` owns the links; this tracks the
/// gesture side (preview, tear-off progress) while the drag is in flight.
#[derive(Debug, Clone)]
pub(crate) struct SnapDrag {
    /// The dragged card owning the gesture.
    pub dragged: CardId,
    /// The best slot pair inside `SnapConfig::radius`, `None` outside it.
    pub candidate: Option<SnapCandidate>,
    /// The card ripped free of its links: set once the pointer passed the
    /// tear-off radius, so the drag continues as a solo drag.
    pub torn: bool,
    /// Component members pinned as pose-owned for the drag's duration -
    /// a group move drives them kinematically, so the simulation must
    /// not write its stale body poses back over their positions.
    pub peers: Vec<CardId>,
    /// Timestamp of the last snap update - the dt source for the
    /// compliant link's follow speed.
    pub last: Instant,
}

/// The nearest free-slot pair between the dragged card and another card's
/// component, inside the magnet radius.
#[derive(Debug, Clone)]
pub(crate) struct SnapCandidate {
    /// Slot on the dragged card.
    pub slot_a: SlotIndex,
    /// The anchored card the dragged card snaps to.
    pub card_b: CardId,
    /// Slot on `card_b`.
    pub slot_b: SlotIndex,
    /// Slot-pair distance in workspace pixels at evaluation time.
    pub distance: f64,
    /// Inside `SnapConfig::orientation_radius`: the orientation snap
    /// engaged (normals snap antiparallel, not just the positions).
    pub aligned: bool,
}
