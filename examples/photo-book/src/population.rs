use crate::photo_book::config::PhotoBookConfig;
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
    /// Minimum live cards - a deficit spawns immediately.
    pub min: usize,
    /// Maximum live cards - respawns are skipped at or above it.
    pub max: usize,
    /// The lifetime draw range in seconds `(min, max)`.
    pub lifetime: (f64, f64),
    /// The rest delay draw range in seconds `(min, max)` between a
    /// death and the gated respawn.
    pub rest: (f64, f64),
    /// The scheduled respawn instant after a rest delay, if any.
    next_spawn: Option<Instant>,
}

impl Population {
    /// A governor around the initial config ranges.
    pub fn new(config: &PhotoBookConfig) -> Self {
        Self {
            min: config.photo_count.0,
            max: config.photo_count.1,
            lifetime: config.lifetime_seconds,
            rest: config.rest_seconds,
            next_spawn: None,
        }
    }

    /// A fresh lifetime draw - never under one second.
    pub fn draw_lifetime(&self) -> Duration {
        Duration::from_secs_f64(gtk4::glib::random_double_range(self.lifetime.0, self.lifetime.1).max(1.0))
    }

    /// Records a card leaving the population (`live_count` is the count
    /// after the removal): schedules a rest-gated respawn unless the
    /// population is at the max already.
    pub fn on_removed(&mut self, live_count: usize) {
        if live_count >= self.max {
            self.next_spawn = None;
            return;
        }
        self.next_spawn = Some(Instant::now() + self.draw_rest());
    }

    /// Whether a spawn is due now: immediately while `live_count` is
    /// under `min`, otherwise once the rest timer elapsed. A pending
    /// spawn is skipped while the population is at `max` already.
    /// Consumes the schedule.
    pub fn due(&mut self, live_count: usize) -> bool {
        if live_count < self.min {
            self.next_spawn = None;
            return true;
        }
        if live_count >= self.max {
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

    /// A fresh rest draw.
    fn draw_rest(&self) -> Duration {
        Duration::from_secs_f64(gtk4::glib::random_double_range(self.rest.0, self.rest.1).max(0.0))
    }
}
