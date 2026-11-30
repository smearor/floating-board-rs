use crate::photo_book::Range;
use crate::photo_book::Seconds;
use crate::photo_book::config::PhotoBookConfig;
use smearor_commons_geometry::Pixels;
use std::time::Duration;
use std::time::Instant;

/// The population governor: lifetime draws, respawn rest timers and
/// the min/max bounds of the live photo-card population.
///
/// A card's death (lifetime expiry, close satellite) schedules a
/// rest-gated respawn; a live count at `max` skips the respawn
/// entirely, while a count under `min` interrupts the timer and spawns
/// immediately. The governor is tick-driven - `due` is polled from the
/// board's tick callback.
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

    /// Whether a spawn is due now: immediately while `live_count` is
    /// under `min`, otherwise once the rest timer elapsed. A pending
    /// spawn is skipped while the population is at `max` already.
    /// Consumes the schedule.
    pub fn due(&mut self, live_count: usize) -> bool {
        if live_count < self.count.min() {
            self.next_spawn = None;
            return true;
        }
        if live_count >= self.count.max() {
            self.next_spawn = None;
            return false;
        }
        match self.next_spawn {
            Some(at) if Instant::now() >= at => {
                self.next_spawn = None;
                true
            }
            _ => false,
        }
    }
}
