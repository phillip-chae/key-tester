//! Mouse polling-rate estimate (the original `usePollingRate`).
//!
//! During a [`TEST_DURATION_MS`] window, the gaps between consecutive pointer-move
//! events over the test panel are collected; gaps of zero or longer than
//! [`MAX_GAP_MS`] (the mouse briefly stopped) are ignored. The result is the average
//! rate and the peak rate (from the shortest gap). Fewer than [`MIN_SAMPLES`] gaps is
//! reported as "not enough movement" and not recorded.
//!
//! The estimate is only as good as the event timestamps the host supplies: the desktop
//! host stamps each OS event as it arrives, while browsers align mouse-move events to
//! animation frames and so cap the estimate near the display refresh rate.

use crate::{Timestamp, js};

pub const TEST_DURATION_MS: f64 = 3000.0;
/// Ignore pauses where the mouse briefly stopped moving.
pub const MAX_GAP_MS: f64 = 100.0;
pub const MIN_SAMPLES: usize = 5;
/// The shortest gap the peak rate may come from: 8 kHz, the fastest USB polling rate.
///
/// A host that stamps events as the OS delivers them sometimes receives two in one
/// wake-up and stamps them microseconds apart; such a pair says nothing about the
/// mouse. Browser timestamps never produce gaps this short (they are 0 or about a
/// frame), so for them the peak is exactly the original's `1000 / min(gap)`.
pub const MIN_PEAK_GAP_MS: f64 = 0.125;
/// The live readout averages this many of the most recent gaps.
const LIVE_WINDOW: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PollingResult {
    pub avg_hz: f64,
    pub max_hz: f64,
    pub sample_count: usize,
}

impl PollingResult {
    /// Whether there were enough samples for a reading.
    pub fn is_valid(&self) -> bool {
        self.sample_count >= MIN_SAMPLES
    }
}

#[derive(Clone, Debug, Default)]
pub struct PollingRateTest {
    running: Option<Run>,
    result: Option<PollingResult>,
}

#[derive(Clone, Debug)]
struct Run {
    start: Timestamp,
    last_move: Option<Timestamp>,
    intervals: Vec<f64>,
    live_hz: Option<f64>,
}

impl PollingRateTest {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn result(&self) -> Option<PollingResult> {
        self.result
    }

    /// The rate over the most recent gaps, `None` until the first valid gap.
    pub fn live_hz(&self) -> Option<f64> {
        self.running.as_ref().and_then(|run| run.live_hz)
    }

    /// Milliseconds left in the current run.
    pub fn time_left_ms(&self, now: Timestamp) -> f64 {
        match &self.running {
            Some(run) => (TEST_DURATION_MS - (now - run.start)).max(0.0),
            None => TEST_DURATION_MS,
        }
    }

    pub fn next_deadline(&self) -> Option<Timestamp> {
        self.running
            .as_ref()
            .map(|run| run.start.add_millis(TEST_DURATION_MS))
    }

    /// Starts (or restarts) a run, discarding any previous result.
    pub fn start(&mut self, now: Timestamp) {
        self.result = None;
        self.running = Some(Run {
            start: now,
            last_move: None,
            intervals: Vec::with_capacity(1024),
            live_hz: None,
        });
    }

    /// A pointer-move event over the test panel.
    /// Returns a run that finished before this event, if any.
    pub fn pointer_moved(&mut self, at: Timestamp) -> Option<PollingResult> {
        let finished = self.advance_to(at);
        let Some(run) = self.running.as_mut() else {
            return finished;
        };
        if let Some(last) = run.last_move {
            let gap = at - last;
            if gap > 0.0 && gap <= MAX_GAP_MS {
                run.intervals.push(gap);
                let recent = &run.intervals[run.intervals.len().saturating_sub(LIVE_WINDOW)..];
                let avg = recent.iter().sum::<f64>() / recent.len() as f64;
                run.live_hz = Some(js::round(1000.0 / avg));
            }
        }
        run.last_move = Some(at);
        finished
    }

    /// Ends the run once its time is up. Returns the result; the caller records it in
    /// the history only if [`PollingResult::is_valid`].
    pub fn advance_to(&mut self, now: Timestamp) -> Option<PollingResult> {
        let run = self.running.as_ref()?;
        if now - run.start < TEST_DURATION_MS {
            return None;
        }
        let run = self.running.take()?;
        let result = summarize(&run.intervals);
        self.result = Some(result);
        Some(result)
    }
}

fn summarize(samples: &[f64]) -> PollingResult {
    if samples.len() < MIN_SAMPLES {
        return PollingResult {
            avg_hz: 0.0,
            max_hz: 0.0,
            sample_count: samples.len(),
        };
    }
    // Left-to-right sum, like `Array.prototype.reduce`, so results match bit for bit.
    let avg_interval = samples.iter().sum::<f64>() / samples.len() as f64;
    let min_interval = samples
        .iter()
        .copied()
        .filter(|&gap| gap >= MIN_PEAK_GAP_MS)
        .fold(f64::INFINITY, f64::min);
    // Only implausibly short gaps: the average is the best available peak.
    let min_interval = if min_interval.is_finite() {
        min_interval
    } else {
        avg_interval
    };
    PollingResult {
        avg_hz: js::round(1000.0 / avg_interval),
        max_hz: js::round(1000.0 / min_interval),
        sample_count: samples.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: f64) -> Timestamp {
        Timestamp::from_millis(ms)
    }

    #[test]
    fn estimates_a_steady_1000hz_mouse() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        for i in 1..2990 {
            assert_eq!(test.pointer_moved(t(f64::from(i))), None);
        }
        assert_eq!(test.live_hz(), Some(1000.0));
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert_eq!(
            result,
            PollingResult {
                avg_hz: 1000.0,
                max_hz: 1000.0,
                sample_count: 2988
            }
        );
        assert!(result.is_valid());
        assert!(!test.is_running());
    }

    #[test]
    fn ignores_pauses_and_duplicate_timestamps() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        for at in [10.0, 18.0, 18.0, 26.0, 500.0, 504.0, 508.0, 512.0] {
            test.pointer_moved(t(at));
        }
        // Gaps: 8, (0 skipped), 8, (474 skipped), 4, 4, 4.
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert_eq!(result.sample_count, 5);
        assert!((result.avg_hz - js::round(1000.0 / 5.6)).abs() < f64::EPSILON);
        assert!((result.max_hz - 250.0).abs() < f64::EPSILON);
    }

    #[test]
    fn too_few_samples_is_reported_but_invalid() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        test.pointer_moved(t(1.0));
        test.pointer_moved(t(2.0));
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert_eq!(
            result,
            PollingResult {
                avg_hz: 0.0,
                max_hz: 0.0,
                sample_count: 1
            }
        );
        assert!(!result.is_valid());
    }

    #[test]
    fn moves_after_the_deadline_end_the_run_without_counting() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        for i in 0..10 {
            test.pointer_moved(t(2990.0 + f64::from(i)));
        }
        assert!(test.is_running());
        let finished = test.pointer_moved(t(3000.5));
        assert_eq!(finished.map(|r| r.sample_count), Some(9));
        assert!(!test.is_running());
        // Further moves are ignored while idle.
        assert_eq!(test.pointer_moved(t(3001.0)), None);
        assert_eq!(test.result().map(|r| r.sample_count), Some(9));
    }

    #[test]
    fn live_rate_uses_the_last_twenty_gaps() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        let mut at = 0.0;
        for _ in 0..30 {
            at += 8.0;
            test.pointer_moved(t(at));
        }
        for _ in 0..20 {
            at += 2.0;
            test.pointer_moved(t(at));
        }
        assert_eq!(test.live_hz(), Some(500.0));
        assert!((test.time_left_ms(t(1000.0)) - 2000.0).abs() < f64::EPSILON);
        assert_eq!(test.next_deadline(), Some(t(3000.0)));
    }

    #[test]
    fn peak_ignores_events_delivered_together() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        // A 500 Hz mouse whose events sometimes arrive in pairs stamped 10 µs apart.
        let mut at = 0.0;
        for i in 0..100 {
            at += if i % 10 == 9 { 0.01 } else { 2.0 };
            test.pointer_moved(t(at));
        }
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!((result.max_hz - 500.0).abs() < f64::EPSILON, "{result:?}");
        assert_eq!(result.sample_count, 99);
    }

    #[test]
    fn peak_falls_back_to_the_average() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        for i in 0..10 {
            test.pointer_moved(t(f64::from(i) * 0.01));
        }
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!(
            (result.max_hz - result.avg_hz).abs() < f64::EPSILON,
            "{result:?}"
        );
    }

    #[test]
    fn restart_discards_previous_result() {
        let mut test = PollingRateTest::default();
        test.start(t(0.0));
        test.advance_to(t(3000.0));
        assert!(test.result().is_some());
        test.start(t(4000.0));
        assert!(test.result().is_none());
        assert!(test.is_running());
    }
}
