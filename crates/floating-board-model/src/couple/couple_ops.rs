use crate::OpScope;
use crate::SnapConfig;
use smearor_commons_geometry::Pixels;

/// Per-card policy deciding which operations act on the member and which on
/// its [`CardGroup`](crate::CardGroup), configured via
/// [`CardConfig::couple_ops`](crate::widget::CardConfig::couple_ops).
///
/// The defaults follow "group = entity": operations that move a cluster as a
/// whole (drag, rotate, pass, seat, raise) default to `Group`, operations
/// that are intrinsically per-card (scale, fold) default to `Member`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CoupleOps {
    /// `Group`: dragging a member moves the whole group (with tear-off);
    /// `Member`: only the dragged card moves.
    pub move_scope: OpScope,
    /// `Group`: rotating a member rotates the group around its centroid.
    pub rotate_scope: OpScope,
    /// `Group`: scaling a member scales the group around its centroid.
    pub scale_scope: OpScope,
    /// `Group`: pass/goto sends the whole group to the next seat.
    pub pass_scope: OpScope,
    /// `Group`: seat changes assign the whole group.
    pub seat_scope: OpScope,
    /// `Group`: folding a member folds every member.
    pub fold_scope: OpScope,
    /// `Group`: raising a member lifts the group as a block (members keep
    /// their relative z-order).
    pub raise_scope: OpScope,
    /// Whether dragging a coupled card past `tear_off_radius` decouples
    /// it instead of moving the group.
    pub tear_off: bool,
    /// Workspace distance the pointer must travel past the grab point
    /// before a coupled card rips free of its links - the "force
    /// threshold" for `tear_off`.
    pub tear_off_radius: Pixels,
    /// Whether a snap drag may kinematically align this card as the
    /// *target* - rotate and pull it into dock orientation while the
    /// dragged card approaches. `false` makes the card an immovable
    /// anchor: only the dragged card eases into alignment.
    #[serde(default = "default_snap_align_target")]
    pub snap_align_target: bool,
    /// Magnetic snap-on-drag configuration.
    pub snap: SnapConfig,
}

fn default_snap_align_target() -> bool {
    true
}

impl Default for CoupleOps {
    fn default() -> Self {
        Self {
            move_scope: OpScope::Group,
            rotate_scope: OpScope::Group,
            scale_scope: OpScope::Member,
            pass_scope: OpScope::Group,
            seat_scope: OpScope::Group,
            fold_scope: OpScope::Member,
            raise_scope: OpScope::Group,
            tear_off: true,
            tear_off_radius: Pixels::new(128.0),
            snap_align_target: true,
            snap: SnapConfig::default(),
        }
    }
}
