//! Mouse polling-rate estimate (the original `usePollingRate`).
//!
//! During a [`TEST_DURATION_MS`] window, the gaps between consecutive pointer-move
//! events over the test panel are collected; gaps of zero or longer than
//! [`MAX_GAP_MS`] (the mouse briefly stopped) are ignored. The result is the average
//! rate and a peak rate (see [`PeakEstimate`]). Fewer than [`MIN_SAMPLES`] gaps is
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
/// The live readout averages this many of the most recent gaps.
pub const LIVE_WINDOW: usize = 20;
/// [`PeakEstimate::Sustained`] reports the fastest stretch of at least this long.
pub const PEAK_SPAN_MS: f64 = 200.0;

/// How the peak rate is derived from the gaps between events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeakEstimate {
    /// `1000 / shortest gap`, as in the original. Right for browser timestamps, which
    /// are aligned to animation frames.
    #[default]
    ShortestGap,
    /// The fastest average rate over any stretch of at least [`PEAK_SPAN_MS`] of
    /// movement. Right for timestamps taken as the OS delivers events: a late event
    /// followed by an on-time one can be stamped microseconds apart, and a stalled
    /// event loop hands over a burst, either of which reads as thousands of Hz from
    /// single gaps. Over a fixed span a stall of `s` ms inflates the rate by at most
    /// `s / PEAK_SPAN_MS`, whatever the polling rate. Runs shorter than the span
    /// report the average.
    Sustained,
}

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
    peak: PeakEstimate,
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
    pub fn new(peak: PeakEstimate) -> Self {
        Self {
            peak,
            ..Self::default()
        }
    }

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
        let result = summarize(&run.intervals, self.peak);
        self.result = Some(result);
        Some(result)
    }
}

fn summarize(samples: &[f64], peak: PeakEstimate) -> PollingResult {
    if samples.len() < MIN_SAMPLES {
        return PollingResult {
            avg_hz: 0.0,
            max_hz: 0.0,
            sample_count: samples.len(),
        };
    }
    // Left-to-right sum, like `Array.prototype.reduce`, so results match bit for bit.
    let avg_interval = samples.iter().sum::<f64>() / samples.len() as f64;
    let min_interval = match peak {
        // Every recorded gap is positive, so this is finite.
        PeakEstimate::ShortestGap => samples.iter().copied().fold(f64::INFINITY, f64::min),
        PeakEstimate::Sustained => shortest_sustained_gap(samples).unwrap_or(avg_interval),
    };
    PollingResult {
        avg_hz: js::round(1000.0 / avg_interval),
        max_hz: js::round(1000.0 / min_interval),
        sample_count: samples.len(),
    }
}

/// The shortest mean gap over any run of consecutive gaps spanning at least
/// [`PEAK_SPAN_MS`]; `None` if all the gaps together span less.
fn shortest_sustained_gap(samples: &[f64]) -> Option<f64> {
    // Prefix sums: elapsed movement time before each gap.
    let mut prefix = Vec::with_capacity(samples.len() + 1);
    let mut total = 0.0;
    prefix.push(total);
    for gap in samples {
        total += gap;
        prefix.push(total);
    }
    let mut best: Option<f64> = None;
    let mut end = 0;
    for start in 0..samples.len() {
        while end < samples.len() && prefix[end] - prefix[start] < PEAK_SPAN_MS {
            end += 1;
        }
        let span = prefix[end] - prefix[start];
        if span < PEAK_SPAN_MS {
            break;
        }
        let mean = span / (end - start) as f64;
        best = Some(best.map_or(mean, |b: f64| b.min(mean)));
    }
    best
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

    /// A 1000 Hz mouse whose events reach the app up to 0.9 ms late: a late event
    /// followed by an on-time one is stamped 0.1 ms after it.
    fn jittered_1000hz(test: &mut PollingRateTest) {
        test.start(t(0.0));
        for i in 1..2900 {
            let late = f64::from(i % 7) * 0.15;
            test.pointer_moved(t(f64::from(i) + late));
        }
    }

    #[test]
    fn shortest_gap_peak_is_the_original_formula() {
        let mut test = PollingRateTest::new(PeakEstimate::ShortestGap);
        jittered_1000hz(&mut test);
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!((result.avg_hz - 1000.0).abs() < f64::EPSILON, "{result:?}");
        assert!((result.max_hz - 10000.0).abs() < f64::EPSILON, "{result:?}");
    }

    #[test]
    fn sustained_peak_is_not_fooled_by_delivery_jitter() {
        let mut test = PollingRateTest::new(PeakEstimate::Sustained);
        jittered_1000hz(&mut test);
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!((result.avg_hz - 1000.0).abs() < f64::EPSILON, "{result:?}");
        // Jitter can only move the two ends of a 200 ms span, by at most 0.9 ms.
        assert!((1000.0..=1005.0).contains(&result.max_hz), "{result:?}");
    }

    #[test]
    fn sustained_peak_absorbs_a_stalled_event_loop() {
        let mut test = PollingRateTest::new(PeakEstimate::Sustained);
        test.start(t(0.0));
        // 1000 Hz, but every 500 ms the app stalls for 20 ms and then receives the
        // 20 queued events within 0.2 ms, just before the next one is due.
        for i in 20..2900_u32 {
            let phase = i % 500;
            let at = if phase < 20 {
                f64::from(i - phase) + 19.8 + f64::from(phase) * 0.01
            } else {
                f64::from(i)
            };
            test.pointer_moved(t(at));
        }
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!((result.avg_hz - 1000.0).abs() < f64::EPSILON, "{result:?}");
        // At most 20 ms / 200 ms = 10 % high.
        assert!((1000.0..=1100.0).contains(&result.max_hz), "{result:?}");
    }

    #[test]
    fn sustained_peak_finds_the_fastest_stretch() {
        let mut test = PollingRateTest::new(PeakEstimate::Sustained);
        test.start(t(0.0));
        let mut at = 0.0;
        for i in 0..500 {
            at += if (100..400).contains(&i) { 1.0 } else { 4.0 };
            test.pointer_moved(t(at));
        }
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert!((result.max_hz - 1000.0).abs() < f64::EPSILON, "{result:?}");
    }

    #[test]
    fn sustained_peak_with_few_samples_is_the_average() {
        let mut test = PollingRateTest::new(PeakEstimate::Sustained);
        test.start(t(0.0));
        for at in [0.0, 2.0, 3.0, 7.0, 8.0, 12.0, 16.0] {
            test.pointer_moved(t(at));
        }
        let result = test.advance_to(t(3000.0)).expect("finished");
        assert_eq!(result.sample_count, 6);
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
