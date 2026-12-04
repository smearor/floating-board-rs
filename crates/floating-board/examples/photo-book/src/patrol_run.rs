use crate::photo_book::Range;
use crate::photo_book::Seconds;
use crate::photo_book::patrol;
use floating_board::Card;
use smearor_commons_animation::BezierPath;
use smearor_commons_animation::Span;
use smearor_commons_animation::TimedAnimation;
use smearor_commons_geometry::Factor;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Vec2;

/// One photo card's patrol run: the eased bezier leg it rides plus the
/// collision-release bookkeeping. Ported from the demo's
/// `AutoPhysicsRun`, reduced to a single member - photo-book has no
/// coupled groups.
pub struct PatrolRun {
    /// The card the run drives.
    pub card: Card,
    /// The eased bezier leg the card is riding.
    pub animation: TimedAnimation<BezierPath<Vec2<Pixels>>>,
    /// The eased tumble profile asserted as angular velocity while
    /// driving - the sim integrates it, so the spin survives bumps.
    pub spin: TimedAnimation<Span<f64>>,
    /// Set by `card-bumped`, cleared by `card-settled`: while resting
    /// the run does not drive, so the sim can resolve the contact
    /// freely.
    pub resting: bool,
    /// Whether the scatter kick was already delivered - the first
    /// resting tick asserts a scatter impulse, later ticks release the
    /// channel so the card coasts with real momentum.
    pub kicked: bool,
    /// Set when the run was released by a collision or resumed from a
    /// suspension - the next driving tick re-plans a leg from wherever
    /// the card ended up.
    pub replan: bool,
}

impl PatrolRun {
    /// A run starting a fresh leg at the card's current position.
    pub fn new(card: Card, bounds: Rect<Pixels>, speed: Factor, spin_seconds: Range<Seconds>) -> Self {
        Self {
            animation: patrol::patrol_animation(card.position().0, bounds, speed),
            spin: patrol::spin_animation(speed, spin_seconds),
            card,
            resting: false,
            kicked: false,
            replan: false,
        }
    }

    /// Re-plans leg and tumble from the card's live position.
    pub fn replan_leg(&mut self, bounds: Rect<Pixels>, speed: Factor, spin_seconds: Range<Seconds>) {
        self.animation = patrol::patrol_animation(self.card.position().0, bounds, speed);
        self.spin = patrol::spin_animation(speed, spin_seconds);
        self.replan = false;
        self.kicked = false;
    }
}
