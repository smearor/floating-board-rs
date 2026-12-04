use crate::photo_book::RotationMode;
use std::time::Duration;
use std::time::Instant;

/// The shortest rotation interval - the slider's lower end (5 min).
pub const MIN_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// The longest rotation interval - the slider's upper end (24 h).
pub const MAX_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// The automatic profile rotation: a timer polled by the tick driver
/// that switches the stored profile like a Select-button press -
/// random pick or sequential cycle, at the slider's interval.
pub struct ProfileRotation {
    /// Whether the rotation timer is armed.
    pub enabled: bool,
    /// Random pick vs. sequential cycle.
    pub mode: RotationMode,
    /// The interval between automatic switches.
    pub interval: Duration,
    /// The armed switch instant - `None` while disabled.
    next_switch: Option<Instant>,
}

impl ProfileRotation {
    /// A rotation off at start: sequential, half-hourly.
    pub fn new() -> Self {
        Self {
            enabled: false,
            mode: RotationMode::Next,
            interval: Duration::from_secs(30 * 60),
            next_switch: None,
        }
    }

    /// Arms (`true`) or disarms (`false`) the timer - arming
    /// schedules the first switch one `interval` out.
    pub fn set_enabled(&mut self, enabled: bool, now: Instant) {
        self.enabled = enabled;
        self.next_switch = enabled.then_some(now + self.interval);
    }

    /// The new interval - re-arms a running timer from `now`.
    pub fn set_interval(&mut self, interval: Duration, now: Instant) {
        self.interval = interval.clamp(MIN_INTERVAL, MAX_INTERVAL);
        if self.enabled {
            self.next_switch = Some(now + self.interval);
        }
    }

    /// Sets the pick mode - the armed schedule stays untouched.
    pub fn set_mode(&mut self, mode: RotationMode) {
        self.mode = mode;
    }

    /// The profile to switch to at `now`, if a switch is due; the
    /// timer re-arms on fire either way. `names` are the stored
    /// profiles in pick order; `current` is the active profile's
    /// name - `Next` cycles from it, `Random` never re-picks it (a
    /// switch onto the active profile is wasted motion). An enabled
    /// rotation with no armed instant arms itself lazily here - the
    /// toggle's `set_active` before `connect_toggled` never reaches
    /// `set_enabled`.
    pub fn due(&mut self, now: Instant, names: &[String], current: &str) -> Option<String> {
        if !self.enabled || names.is_empty() {
            return None;
        }
        if self.next_switch.is_none() {
            self.next_switch = Some(now + self.interval);
        }
        if self.next_switch.is_some_and(|at| now < at) {
            return None;
        }
        self.next_switch = Some(now + self.interval);
        match self.mode {
            RotationMode::Next => {
                let index = names
                    .iter()
                    .position(|name| name == current)
                    .map(|index| (index + 1) % names.len())
                    .unwrap_or(0);
                Some(names[index].clone())
            }
            RotationMode::Random => (0..4 * names.len() as i32)
                .map(|_| &names[gtk4::glib::random_int_range(0, names.len() as i32) as usize])
                .find(|name| name.as_str() != current)
                .cloned(),
        }
    }
}
