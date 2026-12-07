//! The monotonic clock shared by input timestamps and frame times.

use std::time::Instant;

use key_tester_core::Timestamp;

/// Milliseconds since the app started, like `performance.now()` in the original.
///
/// Input events are stamped on the event-loop thread the moment they arrive, and
/// frames are stamped on the render thread, both against this one origin.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    origin: Instant,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }

    pub fn now(&self) -> Timestamp {
        self.at(Instant::now())
    }

    pub fn at(&self, instant: Instant) -> Timestamp {
        Timestamp::from_millis(
            instant.saturating_duration_since(self.origin).as_secs_f64() * 1000.0,
        )
    }

    /// Seconds since the origin, for egui's `RawInput::time`.
    pub fn seconds(at: Timestamp) -> f64 {
        at.as_millis() / 1000.0
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

/// Milliseconds since the Unix epoch (`Date.now()`); 0 if the system clock is before 1970.
pub fn wall_clock_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_milliseconds_since_the_origin() {
        let clock = Clock::new();
        let later = Instant::now() + std::time::Duration::from_millis(250);
        let stamp = clock.at(later);
        assert!(
            stamp.as_millis() >= 250.0 && stamp.as_millis() < 260.0,
            "{stamp:?}"
        );
        assert!(clock.now().as_millis() < stamp.as_millis());
        assert!((Clock::seconds(Timestamp::from_millis(1500.0)) - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn instants_before_the_origin_clamp_to_zero() {
        let before = Instant::now();
        let clock = Clock::new();
        assert!(clock.at(before).as_millis().abs() < f64::EPSILON);
    }

    #[test]
    fn wall_clock_is_after_2020() {
        assert!(wall_clock_millis() > 1_577_836_800_000);
    }
}
