use crate::domain::CardId;
use crate::domain::SlotIndex;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Vec2;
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
    /// When the drag started - the tear window closes
    /// `TEAR_LOCK_AFTER` into the drag: ripping is decided at the
    /// start, a formation underway long enough is committed.
    pub grabbed: Instant,
    /// The dragged card's group is locked: no pull tears its links -
    /// the stretch may grow, `torn` stays `false`.
    pub locked: bool,
    /// The follow velocity the formation has worked up to so far -
    /// the kinematic compliant-follow state: bounded *acceleration*
    /// (`COUPLE_FOLLOW_ACCEL`), not bounded speed, so a smoothly
    /// ramped-up drag is tracked at any speed while a yank outruns
    /// the follow and opens the tear stretch.
    pub follow_velocity: Vec2<Pixels>,
    /// The simulation counterpart of `follow_velocity`: the speed
    /// budget the link constraint may spend on the dragged
    /// component's links, grown at bounded acceleration per tick.
    pub follow_budget: f64,
    /// The gesture ended while a snap candidate rode the dock servo:
    /// the pull-in outlives the drag and commits when the pair
    /// physically seats - `SNAP_PULL_TIMEOUT` caps the grace period.
    pub released: Option<Instant>,
    /// The gesture delta last applied to the dragged card - needed to
    /// re-anchor `drag_start` when a mid-drag pull-in commits, so the
    /// card does not teleport back to the pointer.
    pub last_delta: Vec2<Pixels>,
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
