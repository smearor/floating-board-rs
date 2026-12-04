use crate::photo_book::Range;
use crate::photo_book::Seconds;
use crate::photo_book::config::PhotoBookConfig;
use smearor_commons_geometry::Pixels;
use std::time::Duration;
use std::time::Instant;

/// Startup grace without any spawns - the book breathes a moment
/// before the first card drifts in.
const WARMUP: Duration = Duration::from_millis(4000);
/// Minimum spacing between two spawns - the cards appear one after
/// another instead of bursting in at once.
const SPAWN_GAP: Duration = Duration::from_millis(600);

/// The population governor: lifetime draws, respawn rest timers and
/// the min/max bounds of the live photo-card population.
///
/// A card's death (lifetime expiry, close satellite) schedules a
/// rest-gated respawn; a live count at `max` skips the respawn
/// entirely, while a count under `min` interrupts the timer. Spawns
/// are paced: nothing spawns during [`WARMUP`], and [`SPAWN_GAP`]
/// separates one spawn from the next. The governor is tick-driven -
/// `due` is polled from the board's tick callback.
pub struct Population {
    /// The live-card bounds - a deficit under `min` spawns
    /// immediately, respawns are skipped at `max`.
    pub count: Range<usize>,
    /// The lifetime draw range.
    pub lifetime: Range<Seconds>,
    /// The rest delay draw range between a death and the gated
    /// respawn.
    pub rest: Range<Seconds>,
    /// The card size draw range - the spawned card's larger bounding
    /// box edge in pixels.
    pub card_size: Range<Pixels>,
    /// The scheduled respawn instant after a rest delay, if any.
    next_spawn: Option<Instant>,
    /// The construction instant - [`WARMUP`] holds off every spawn
    /// before it.
    started_at: Instant,
    /// The last accepted spawn - [`SPAWN_GAP`] paces the next one.
    last_spawn: Option<Instant>,
    /// A spawn was accepted and waits for a prefetched image -
    /// `due` holds the next one until it lands, so only one card
    /// ever spawns at a time. The `Instant` marks when the spawn was
    /// accepted (`spawn_started` for the profile line). Set by the
    /// scene tick, cleared by `finish_spawn`.
    pub pending: Option<Instant>,
}

impl Population {
    /// A governor around the initial config ranges.
    pub fn new(config: &PhotoBookConfig) -> Self {
        Self {
            count: config.photo_count,
            lifetime: config.lifetime_seconds,
            rest: config.rest_seconds,
            card_size: config.card_size,
            next_spawn: None,
            started_at: Instant::now(),
            last_spawn: None,
            pending: None,
        }
    }

    /// A fresh lifetime draw - never under one second.
    pub fn draw_lifetime(&self) -> Duration {
        self.lifetime.draw(Seconds::ONE)
    }

    /// Records a card leaving the population (`live_count` is the count
    /// after the removal): schedules a rest-gated respawn unless the
    /// population is at the max already.
    pub fn on_removed(&mut self, live_count: usize) {
        if live_count >= self.count.max() {
            self.next_spawn = None;
            return;
        }
        self.next_spawn = Some(Instant::now() + self.rest.draw(Seconds::ZERO));
    }

    /// Whether a spawn is due now: a population under `min` or an
    /// elapsed rest timer wants one - gated by [`WARMUP`] at startup,
    /// serialized by `pending` while a spawn waits for a prefetched
    /// image and paced by [`SPAWN_GAP`] between spawns. A pending
    /// timer is dropped while the population is at `max` already.
    pub fn due(&mut self, live_count: usize) -> bool {
        let now = Instant::now();
        if live_count >= self.count.max() {
            self.next_spawn = None;
            return false;
        }
        if self.pending.is_some() {
            return false;
        }
        if now < self.started_at + WARMUP {
            return false;
        }
        if live_count >= self.count.min() && self.next_spawn.is_none_or(|at| now < at) {
            return false;
        }
        if self.last_spawn.is_some_and(|at| now < at + SPAWN_GAP) {
            return false;
        }
        self.last_spawn = Some(now);
        self.next_spawn = None;
        true
    }
}
