use smearor_commons_geometry::Distance;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Pixels;
use smearor_commons_physics::Damping;
use smearor_commons_physics::Friction;
use smearor_commons_physics::Material;
use smearor_commons_physics::Speed;
use std::time::Duration;

/// Programmatic tuning of the impulse-simulation substrate: which
/// aspects get physics (master switch, bounds walls, release
/// momentum) and how they feel (materials, pointer sampling, step
/// budget). Applied live - changing materials or flags updates
/// existing bodies and rebuilds the wall ring on the next sim tick.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SimConfig {
    /// Master switch: when off, all bodies are torn down and card
    /// poses are purely consumer-driven.
    pub enabled: bool,
    /// `Static` wall ring along the non-sticky clamp bounds - cards
    /// bounce off the board edge instead of only being hard-clamped.
    pub walls: bool,
    /// Release momentum: a card let go at `throw_min_speed` or more
    /// keeps gliding (and knocks others) instead of stopping dead.
    pub throw: bool,
    /// Minimum release speed for a throw - slower drops settle the
    /// card where it was let go, so micro-flicks don't fling it.
    pub throw_min_speed: Speed,
    /// Cap on the measured pointer velocity fed into the kinematic
    /// state and released as the throw.
    pub max_pointer_velocity: Speed,
    /// EMA smoothing factor applied to each fresh pointer sample -
    /// single event bursts spike raw deltas on flicky moves.
    pub pointer_smoothing: Fraction,
    /// Surface material of card bodies - restitution tunes the bounce,
    /// friction the tangential loss, damping how far a throw glides.
    pub card_material: Material,
    /// Surface material of the wall bodies - raise its restitution for
    /// bouncy edges.
    pub wall_material: Material,
    /// Wall thickness - deep enough that a capped-velocity throw
    /// cannot tunnel through a wall within `max_frame_dt`.
    pub wall_thickness: Distance<Pixels>,
    /// Longest `dt` one sim tick integrates - frame stalls beyond this
    /// are dropped instead of tunneling cards through each other.
    pub max_frame_dt: Duration,
    /// Shortest interval between two sim steps - frames arriving
    /// faster are skipped. `Duration::ZERO` (default) steps every
    /// frame; a nonzero value caps the step rate, which quantizes
    /// pose write-backs - and with them the repaint frequency - to
    /// that ceiling.
    #[serde(default)]
    pub min_frame_dt: Duration,
}

impl Default for SimConfig {
    /// "Paper on a table" defaults: weak bounce, visible glide, walls
    /// on, throws on, a small release dead-zone so micro-flicks don't
    /// fling cards.
    fn default() -> Self {
        Self {
            enabled: false,
            walls: true,
            throw: true,
            throw_min_speed: Speed::new(200.0),
            max_pointer_velocity: Speed::new(6000.0),
            pointer_smoothing: Fraction::new(0.4),
            card_material: Material::new(Fraction::new(0.3), Friction::new(0.5), Damping::new(2.5)),
            wall_material: Material::new(Fraction::new(0.3), Friction::new(0.5), Damping::ZERO),
            wall_thickness: Distance::new(400.0),
            max_frame_dt: Duration::from_millis(50),
            min_frame_dt: Duration::ZERO,
        }
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(SimConfig);
