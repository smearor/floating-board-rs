use crate::photo_book::PatrolRun;
use crate::photo_book::Range;
use crate::photo_book::Seconds;
use crate::photo_book::photo_card::PhotoCard;
use floating_board::CardId;
use smearor_commons_animation::BezierPath;
use smearor_commons_animation::EasingFunction;
use smearor_commons_animation::Span;
use smearor_commons_animation::TimedAnimation;
use smearor_commons_animation::Trajectory;
use smearor_commons_geometry::Distance;
use smearor_commons_geometry::Factor;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Radians;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Vec2;
use smearor_commons_physics::Speed;
use std::collections::HashMap;
use std::time::Duration;
use std::time::Instant;

/// Patrol speed in workspace pixels per second at slider position 1.0.
const PATROL_SPEED: Speed = Speed::new(60.0);
/// Interior margin keeping patrol waypoints away from the workspace edge.
const PATROL_MARGIN: Distance<Pixels> = Distance::new(200.0);
/// Velocity-servo pull toward the current trajectory point, per second.
const SERVO_GAIN: Factor = Factor::new(3.0);

/// The photo-card patrol: every photo card drifting along randomized
/// bezier paths across the workspace, driven by the board tick
/// callback. Ported from the demo's `AutoPhysics` - velocity-servo +
/// bezier patrol + release-on-bump - reduced to single-card runs since
/// the book has no coupled groups.
pub struct Patrol {
    /// Whether the patrol driver is running - the book starts running.
    pub enabled: bool,
    /// Speed multiplier from the slider - `1.0` is [`PATROL_SPEED`].
    pub speed: Factor,
    /// Spin ramp duration range - the dual-handle slider's bounds for
    /// `spin_animation`.
    pub spin_seconds: Range<Seconds>,
    /// Kick boost multiplier range - the slider's bounds for
    /// `patrol_kick`.
    pub kick_boost: Range<Factor>,
    /// Active patrol runs keyed by card id - created lazily in `tick`.
    pub runs: HashMap<CardId, PatrolRun>,
}

impl Default for Patrol {
    fn default() -> Self {
        Self {
            enabled: true,
            speed: Factor::new(5.0),
            spin_seconds: Range::new(Seconds::new(12.0), Seconds::new(15.0)),
            kick_boost: Range::new(Factor::new(8.0), Factor::new(10.0)),
            runs: HashMap::new(),
        }
    }
}

impl Patrol {
    /// Releases every run's velocity channel - before the patrol stops,
    /// so no card keeps a stale asserted velocity pushing it across
    /// the workspace.
    pub fn release_all(&mut self) {
        for run in self.runs.values() {
            run.card.set_velocity(None, None);
        }
        self.runs.clear();
    }

    /// `card-bumped` bookkeeping: the bumped card's run releases until
    /// it settles again, so patrol legs and sim contacts do not fight
    /// over the same pose.
    pub fn bump(&mut self, id: &CardId) {
        if let Some(run) = self.runs.get_mut(id) {
            run.resting = true;
            run.replan = true;
        }
    }

    /// `card-settled` bookkeeping: the rested run may drive again.
    pub fn settle(&mut self, id: &CardId) {
        if let Some(run) = self.runs.get_mut(id) {
            run.resting = false;
        }
    }

    /// One patrol step: prunes runs of removed cards, creates runs for
    /// new ones, suspends/resumes around user edits, releases bumped
    /// cards into the scatter kick and asserts the servo velocity of
    /// every driving card.
    pub fn tick(&mut self, bounds: Rect<Pixels>, photos: &mut HashMap<CardId, PhotoCard>) {
        let now = Instant::now();
        self.runs.retain(|id, run| photos.contains_key(id) && run.card.board().is_some());
        if !self.enabled {
            return;
        }
        for (id, photo) in photos.iter() {
            if !self.runs.contains_key(id) {
                self.runs
                    .insert(id.clone(), PatrolRun::new(photo.card.clone(), bounds, self.speed, self.spin_seconds));
            }
        }
        let (speed, spin_seconds, kick_boost) = (self.speed, self.spin_seconds, self.kick_boost);
        for (id, run) in self.runs.iter_mut() {
            let Some(photo) = photos.get_mut(id) else { continue };
            // Pinned cards keep their run but are neither driven nor
            // released - the leg simply resumes on unpin.
            if photo.card.sticky() {
                continue;
            }
            if photo.suspended(now) {
                continue;
            }
            // A suspension just ended: fresh leg from wherever the card
            // ended up and the lifetime restarts (`resume`).
            if photo.suspended_until.is_some() {
                photo.resume(now);
                run.replan = true;
                run.resting = false;
                run.kicked = false;
            }
            // A run with an unresolved collision is released: the
            // velocity channel is dropped so the sim can push the card
            // around freely until `card-settled` reports the rest,
            // then a fresh leg starts from wherever it ended up.
            if run.resting {
                // The first resting tick fires the scatter kick; every
                // later tick releases the channel so the card coasts
                // out on the impulse instead of being pinned to it.
                let kick = if run.kicked { None } else { Some(patrol_kick(speed, kick_boost)) };
                photo.card.set_velocity(kick.map(|(velocity, _)| velocity), kick.map(|(_, spin)| spin));
                run.kicked = true;
                continue;
            }
            if run.replan {
                run.replan_leg(bounds, speed, spin_seconds);
            }
            let Some(target) = run.animation.value() else { continue };
            // Velocity servo: the body is asserted a speed toward the
            // current trajectory point every tick instead of being
            // teleported - collisions deflect it for real and partners
            // bounce off its momentum. The eased tumble profile rides
            // along as angular velocity.
            let max_speed = PATROL_SPEED.as_f64() * speed.as_f64().max(0.05);
            let velocity = capped_velocity((target - photo.card.position().0) * SERVO_GAIN.as_f64(), max_speed);
            let spin = run.spin.value().map(Radians::new);
            photo.card.set_velocity(Some(velocity), spin);
            if run.animation.is_complete() {
                run.animation = patrol_animation(target, bounds, speed);
            }
            if run.spin.is_complete() {
                run.spin = spin_animation(speed, spin_seconds);
            }
        }
    }
}

/// A random point between `min` and `max`.
fn random_point_in(min: Vec2<Pixels>, max: Vec2<Pixels>) -> Vec2<Pixels> {
    Vec2::<Pixels>::new(gtk4::glib::random_double_range(min.x, max.x), gtk4::glib::random_double_range(min.y, max.y))
}

/// The interior patrol region: `bounds` shrunk by [`PATROL_MARGIN`]
/// and clamped against tiny workspaces.
fn patrol_region(bounds: Rect<Pixels>) -> (Vec2<Pixels>, Vec2<Pixels>) {
    let inset = Vec2::<Pixels>::new(PATROL_MARGIN.as_f64(), PATROL_MARGIN.as_f64());
    let min = bounds.min + inset;
    let limit = bounds.max() - inset;
    (min, Vec2::<Pixels>::new(limit.x.max(min.x), limit.y.max(min.y)))
}

/// A random interior point inside `bounds` - the spawn-point draw for
/// fresh photo cards.
pub fn random_point(bounds: Rect<Pixels>) -> Vec2<Pixels> {
    let (min, max) = patrol_region(bounds);
    random_point_in(min, max)
}

/// One easing drawn per leg - the spread from Linear through
/// EaseInOutCubic to Overshoot is what makes successive legs read
/// differently: constant drift, soft cruises, hard departures and the
/// occasional overshot arrival that loops back.
fn random_easing() -> EasingFunction {
    match gtk4::glib::random_int_range(0, 4) {
        0 => EasingFunction::Linear,
        1 => EasingFunction::EaseInOut,
        2 => EasingFunction::EaseInOutCubic,
        _ => EasingFunction::Overshoot { overshoot_amount: 1.4 },
    }
}

/// One patrol leg: a bezier from `from` through a random number of
/// interior control points to a random target, on a random easing at a
/// jittered pace. The duration follows the sampled arc length, so the
/// slider means speed, not leg time. Ported from the demo's
/// `auto_patrol_animation`.
pub fn patrol_animation(from: Vec2<Pixels>, bounds: Rect<Pixels>, speed: Factor) -> TimedAnimation<BezierPath<Vec2<Pixels>>> {
    let (min, max) = patrol_region(bounds);
    // 1..4 interior controls before the endpoint: straight-ish legs
    // through deeply hooked wanders.
    let controls = gtk4::glib::random_int_range(1, 4);
    let rest: Vec<Vec2<Pixels>> = (0..=controls).map(|_| random_point_in(min, max)).collect();
    let path = BezierPath::new(from, rest);
    let mut length = 0.0;
    let mut previous = from;
    for step in 1..=16 {
        let point = path.value_at(Fraction::new(step as f64 / 16.0));
        length += (point - previous).magnitude().as_f64();
        previous = point;
    }
    // Leg pace jitters around the slider - dashes and loiters instead
    // of a metronome.
    let leg_speed = PATROL_SPEED.as_f64() * speed.as_f64().max(0.05) * gtk4::glib::random_double_range(0.4, 1.9);
    let duration = Duration::from_secs_f64((length / leg_speed).clamp(4.0, 180.0));
    let mut animation = TimedAnimation::new(path, duration, random_easing());
    animation.start();
    animation
}

/// The tumble profile for one leg: an eased angular-velocity ramp from
/// rest into a random spin rate (sign included - reversals happen).
/// The sim integrates it, so the spin survives bumps. The ramp
/// duration is drawn from the `spin_seconds` slider range. Ported
/// from the demo's `auto_spin_animation`.
pub fn spin_animation(speed: Factor, spin_seconds: Range<Seconds>) -> TimedAnimation<Span<f64>> {
    let rate = gtk4::glib::random_double_range(-1.8, 1.8);
    let mut animation = TimedAnimation::new(Span::new(0.0, rate), spin_seconds.draw(Seconds::ZERO).div_f64(speed.as_f64().max(0.25)), random_easing());
    animation.start();
    animation
}

/// The scatter impulse a bumped card gets on release - a random
/// direction boosted by a factor drawn from the `kick_boost` slider
/// range, plus a random spin, so contacts read as a knock, not a fade.
/// Ported from the demo's `auto_kick`.
fn patrol_kick(speed: Factor, kick_boost: Range<Factor>) -> (Vec2<Pixels>, Radians) {
    let direction = gtk4::glib::random_double_range(0.0, std::f64::consts::TAU);
    let boost = PATROL_SPEED.as_f64() * speed.as_f64().max(0.05) * kick_boost.draw().as_f64();
    (
        Vec2::<Pixels>::new(direction.cos() * boost, direction.sin() * boost),
        Radians::new(gtk4::glib::random_double_range(-2.5, 2.5)),
    )
}

/// Clamps a velocity to `max` magnitude.
fn capped_velocity(velocity: Vec2<Pixels>, max: f64) -> Vec2<Pixels> {
    let magnitude = velocity.magnitude().as_f64();
    if magnitude > max { velocity * (max / magnitude) } else { velocity }
}
