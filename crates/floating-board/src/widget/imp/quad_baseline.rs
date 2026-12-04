use crate::domain::CardId;
use crate::domain::CardPosition;
use crate::domain::ScaleFactor;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Vec2;

/// Snapshot of the card geometry and quad points taken when a quad
/// transform (re-)activates; refreshed whenever the point count changes so
/// adding or lifting fingers never causes a jump.
pub(crate) struct QuadBaseline {
    /// Card center when the baseline was taken (workspace coordinates).
    pub position: CardPosition,
    /// Scale factor at baseline.
    pub scale: ScaleFactor,
    /// Rotation at baseline.
    pub rotation: RotationRad,
    /// Workspace point per active quad slot at baseline.
    pub points: Vec<Vec2<Pixels>>,
    /// Whether the transform already changed the position.
    pub moved: bool,
    /// Whether the transform already changed the rotation.
    pub rotated: bool,
    /// Whether the transform already changed the scale.
    pub scaled: bool,
    /// The angle applied by the most recent transform update, used to
    /// detect degenerate finger crossings (~180° flips between frames).
    pub applied_angle: RotationRad,
    /// Baseline snapshot per linked component member the transform
    /// fans out to - empty while every relevant `CoupleOps` scope
    /// resolves to `Member`, so the quad stays a single-card op.
    pub members: Vec<QuadMemberBaseline>,
}

/// A linked member's geometry at baseline time plus the change flags
/// the release turns into signals.
pub(crate) struct QuadMemberBaseline {
    /// The member card id.
    pub card: CardId,
    /// Card center at baseline (workspace coordinates).
    pub position: CardPosition,
    /// Scale factor at baseline.
    pub scale: ScaleFactor,
    /// Rotation at baseline.
    pub rotation: RotationRad,
    /// Whether the transform already changed the position.
    pub moved: bool,
    /// Whether the transform already changed the rotation.
    pub rotated: bool,
    /// Whether the transform already changed the scale.
    pub scaled: bool,
}
