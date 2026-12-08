//! Monotonic timestamps.

use std::ops::Sub;

/// A point on a monotonic clock, in (fractional) milliseconds.
///
/// This is the Rust counterpart of the `DOMHighResTimeStamp` values the original app
/// read from `performance.now()`. Hosts decide the clock's origin (process start on
/// desktop, the page's time origin on the web); only differences are meaningful.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Timestamp(f64);

impl Timestamp {
    /// Creates a timestamp from milliseconds since the host's clock origin.
    pub const fn from_millis(ms: f64) -> Self {
        Self(ms)
    }

    /// Milliseconds since the host's clock origin.
    pub const fn as_millis(self) -> f64 {
        self.0
    }

    /// Returns this timestamp shifted forward by `ms` milliseconds.
    #[must_use]
    pub fn add_millis(self, ms: f64) -> Self {
        Self(self.0 + ms)
    }

    /// The later of two timestamps.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        if other.0 > self.0 { other } else { self }
    }
}

impl Sub for Timestamp {
    /// The elapsed time in milliseconds (may be negative).
    type Output = f64;

    fn sub(self, rhs: Self) -> f64 {
        self.0 - rhs.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        let a = Timestamp::from_millis(100.5);
        let b = a.add_millis(20.0);
        assert!((b - a - 20.0).abs() < f64::EPSILON);
        assert_eq!(a.max(b), b);
        assert_eq!(b.max(a), b);
    }
}
