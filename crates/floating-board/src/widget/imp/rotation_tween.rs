//! Runtime state of a board-driven rotation tween on a card entry:
//! `set_card_rotation_animated` lands the model `rotation` on the
//! target immediately - contract readers and `card-rotated` see the
//! final value at once - while the rendered pose tweens into it. The
//! occupied slot doubles as the guard that keeps the per-frame
//! `notify::rotation` write-back out of the model, and the eased
//! pose lives in the `tween_render_rotation`/`tween_render_zoom`
//! excursion cells so `render_transform`/`sync_rendered_transform`
//! recompose it on every allocation pass - the same pattern
//! [`FoldAnimation`](super::fold_animation::FoldAnimation) uses for
//! its pose excursions.

use crate::widget::imp::rotation_driver::RotationDriver;

/// One in-flight rotation tween: the eased `(rotation, zoom)` pair is
/// folded into the excursion cells per frame; `sync_rendered_transform`
/// poses `rotation_widget`/`scaling` from them.
pub struct RotationTween {
    /// The eased driver - the same trajectory the widget's own
    /// `set_rotation_with_animation` runs (`AnimationKind::Rotation`
    /// tweens rotation only, `RotationZoom` adds the three-phase zoom).
    pub driver: RotationDriver,
}
