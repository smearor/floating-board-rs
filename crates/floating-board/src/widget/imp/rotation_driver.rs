//! The eased driver of a board-driven rotation tween - wraps the
//! `TimedAnimation` trajectory variants so both `AnimationKind`
//! programs share one slot in [`RotationTween`](super::rotation_tween::RotationTween).

use smearor_commons_animation::RotationAnimation;
use smearor_commons_animation::RotationZoomAnimation;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::ScaleFactor;

/// The tween driver - `TimedAnimation` is a concrete generic, so the
/// two `AnimationKind` trajectories share one slot through this enum.
pub enum RotationDriver {
    /// Rotation on the shortest arc plus the three-phase zoom
    /// (out, hold, back in).
    Zoom(RotationZoomAnimation),
    /// Rotation on the shortest arc, no zoom.
    Plain(RotationAnimation),
}

impl RotationDriver {
    /// Arms the eased program's start time - call before the first tick.
    pub fn start(&mut self) {
        match self {
            Self::Zoom(animation) => animation.start(),
            Self::Plain(animation) => animation.start(),
        }
    }

    /// The eased pose for the current frame: `(rotation, zoom)`.
    pub fn value(&self) -> Option<(RotationRad, ScaleFactor)> {
        match self {
            Self::Zoom(animation) => animation.value(),
            Self::Plain(animation) => animation.value().map(|rotation| (rotation, ScaleFactor::ONE)),
        }
    }

    /// Whether the eased program reached its final frame.
    pub fn is_complete(&self) -> bool {
        match self {
            Self::Zoom(animation) => animation.is_complete(),
            Self::Plain(animation) => animation.is_complete(),
        }
    }
}
