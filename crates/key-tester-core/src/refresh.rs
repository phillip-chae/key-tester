//! Display refresh-rate estimate (the original `useRefreshRate`).
//!
//! Frame timestamps are sampled for [`TEST_DURATION_MS`]; the first
//! [`WARMUP_FRAMES`] and the last frame are dropped, the frame-to-frame deltas are
//! sorted and the outer 10 % on each side trimmed, and the mean delta gives the raw
//! rate, which is then snapped to the nearest common refresh rate.

use crate::{Timestamp, js};

pub const TEST_DURATION_MS: f64 = 2000.0;
pub const COMMON_RATES: [f64; 10] = [
    30.0, 60.0, 75.0, 90.0, 120.0, 144.0, 165.0, 180.0, 240.0, 360.0,
];
pub const WARMUP_FRAMES: usize = 5;
/// Fewer usable frames than this is reported as "couldn't get a clean reading".
pub const MIN_FRAMES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefreshResult {
    /// Measured rate rounded to one decimal place.
    pub raw_hz: f64,
    /// The nearest entry of [`COMMON_RATES`].
    pub snapped_hz: f64,
    /// Frames used for the estimate (after dropping warm-up and the last frame).
    pub frame_count: usize,
}

impl RefreshResult {
    pub fn is_valid(&self) -> bool {
        self.frame_count >= MIN_FRAMES
    }
}

/// Nearest common rate; on a tie the lower rate wins (the original's strict `<`).
pub fn snap_to_common_rate(hz: f64) -> f64 {
    COMMON_RATES[1..]
        .iter()
        .fold(COMMON_RATES[0], |closest, &rate| {
            if (rate - hz).abs() < (closest - hz).abs() {
                rate
            } else {
                closest
            }
        })
}

#[derive(Clone, Debug, Default)]
pub struct RefreshRateTest {
    running: Option<Run>,
    progress: f64,
    result: Option<RefreshResult>,
}

#[derive(Clone, Debug)]
struct Run {
    start: Timestamp,
    frames: Vec<f64>,
}

impl RefreshRateTest {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Fraction of the sampling window elapsed, `0.0..=1.0`.
    pub fn progress(&self) -> f64 {
        self.progress
    }

    pub fn result(&self) -> Option<RefreshResult> {
        self.result
    }

    pub fn start(&mut self, now: Timestamp) {
        self.result = None;
        self.progress = 0.0;
        self.running = Some(Run {
            start: now,
            frames: Vec::with_capacity(1024),
        });
    }

    /// Records the timestamp of a displayed frame (the `requestAnimationFrame` time).
    /// Returns the result when this frame completes the sampling window.
    pub fn on_frame(&mut self, frame_time: Timestamp) -> Option<RefreshResult> {
        let run = self.running.as_mut()?;
        run.frames.push(frame_time.as_millis());
        let elapsed = frame_time - run.start;
        self.progress = (elapsed / TEST_DURATION_MS).clamp(0.0, 1.0);
        if elapsed < TEST_DURATION_MS {
            return None;
        }
        let run = self.running.take()?;
        self.progress = 1.0;
        let result = summarize(&run.frames);
        self.result = Some(result);
        Some(result)
    }
}

fn summarize(all_frames: &[f64]) -> RefreshResult {
    // `frames.slice(WARMUP_FRAMES, -1)`
    let frames = if all_frames.len() > WARMUP_FRAMES + 1 {
        &all_frames[WARMUP_FRAMES..all_frames.len() - 1]
    } else {
        &[]
    };
    if frames.len() < MIN_FRAMES {
        return RefreshResult {
            raw_hz: 0.0,
            snapped_hz: 0.0,
            frame_count: frames.len(),
        };
    }
    let mut deltas: Vec<f64> = frames.windows(2).map(|w| w[1] - w[0]).collect();
    deltas.sort_by(f64::total_cmp);
    let trim = deltas.len() / 10;
    let trimmed = &deltas[trim..deltas.len() - trim];
    let avg_delta = trimmed.iter().sum::<f64>() / trimmed.len() as f64;
    let raw_hz = 1000.0 / avg_delta;
    RefreshResult {
        raw_hz: js::round(raw_hz * 10.0) / 10.0,
        snapped_hz: snap_to_common_rate(raw_hz),
        frame_count: frames.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with_period(period: f64, jitter: impl Fn(usize) -> f64) -> RefreshResult {
        let mut test = RefreshRateTest::default();
        test.start(Timestamp::from_millis(0.0));
        let mut i = 0;
        loop {
            i += 1;
            let at = Timestamp::from_millis(i as f64 * period + jitter(i));
            if let Some(result) = test.on_frame(at) {
                return result;
            }
            assert!(test.progress() < 1.0);
        }
    }

    #[test]
    fn snaps_to_common_rates() {
        assert!((snap_to_common_rate(59.94) - 60.0).abs() < f64::EPSILON);
        assert!((snap_to_common_rate(143.2) - 144.0).abs() < f64::EPSILON);
        assert!((snap_to_common_rate(0.0) - 30.0).abs() < f64::EPSILON);
        assert!((snap_to_common_rate(1000.0) - 360.0).abs() < f64::EPSILON);
        // Exactly between 60 and 75: the earlier entry wins.
        assert!((snap_to_common_rate(67.5) - 60.0).abs() < f64::EPSILON);
    }

    #[test]
    fn measures_a_60hz_display() {
        let result = run_with_period(1000.0 / 60.0, |_| 0.0);
        assert!((result.snapped_hz - 60.0).abs() < f64::EPSILON);
        assert!((result.raw_hz - 60.0).abs() < f64::EPSILON);
        // 120 frames sampled; drop 5 warm-up frames and the last one.
        assert_eq!(result.frame_count, 114);
    }

    #[test]
    fn trims_outliers_from_a_jittery_144hz_display() {
        // Every 25th frame is late by most of a frame (a dropped/coalesced frame).
        let result = run_with_period(1000.0 / 144.0, |i| if i % 25 == 0 { 6.0 } else { 0.0 });
        assert!(
            (result.snapped_hz - 144.0).abs() < f64::EPSILON,
            "{result:?}"
        );
        assert!(result.is_valid());
    }

    #[test]
    fn too_few_frames_is_reported_but_invalid() {
        // A stalled display: one frame every half second.
        let result = run_with_period(500.0, |_| 0.0);
        assert_eq!(
            result,
            RefreshResult {
                raw_hz: 0.0,
                snapped_hz: 0.0,
                frame_count: 0
            }
        );
        assert!(!result.is_valid());
    }

    #[test]
    fn frames_are_ignored_when_idle() {
        let mut test = RefreshRateTest::default();
        assert_eq!(test.on_frame(Timestamp::from_millis(1.0)), None);
        assert!(!test.is_running());
    }
}
