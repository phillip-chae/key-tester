//! Click speed test (the original `useClickTracking`).
//!
//! The first click on the pad starts a 5 s or 10 s run; every click (including the
//! first) is counted; the result is clicks per second rounded to one decimal. After a
//! run ends, clicks are ignored for [`COOLDOWN_MS`] so a click thrown in the middle of a
//! fast rhythm doesn't immediately start (and pollute) a new run.
//!
//! Refinement over the original: the run ends exactly at its deadline, measured on the
//! clicks' own timestamps. The original polled with a 50 ms `setInterval`, so clicks
//! landing up to 50 ms after the deadline were still counted.
//!
//! Preserved quirk: `last_interval_ms` is not cleared when a new run starts, so the
//! previous run's last gap stays visible until the new run's second click.

use crate::{Timestamp, js};

/// Clicks are ignored for this long after a run ends.
pub const COOLDOWN_MS: f64 = 600.0;

/// Run length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TestDuration {
    #[default]
    Five,
    Ten,
}

impl TestDuration {
    pub const ALL: [TestDuration; 2] = [TestDuration::Five, TestDuration::Ten];

    pub const fn seconds(self) -> u32 {
        match self {
            TestDuration::Five => 5,
            TestDuration::Ten => 10,
        }
    }

    /// Segmented-control label.
    pub const fn label(self) -> &'static str {
        match self {
            TestDuration::Five => "5s",
            TestDuration::Ten => "10s",
        }
    }
}

/// A finished run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickResult {
    /// Clicks per second, rounded to one decimal place.
    pub cps: f64,
    pub clicks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    start: Timestamp,
    last_click: Option<Timestamp>,
}

#[derive(Clone, Debug, Default)]
pub struct ClickSpeedTest {
    duration: TestDuration,
    run: Option<Run>,
    click_count: u32,
    last_interval_ms: Option<f64>,
    result: Option<ClickResult>,
    cooldown_until: Option<Timestamp>,
}

impl ClickSpeedTest {
    pub fn duration(&self) -> TestDuration {
        self.duration
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn is_cooling_down(&self, now: Timestamp) -> bool {
        self.cooldown_until.is_some_and(|until| now < until)
    }

    pub fn click_count(&self) -> u32 {
        self.click_count
    }

    pub fn last_interval_ms(&self) -> Option<f64> {
        self.last_interval_ms
    }

    pub fn result(&self) -> Option<ClickResult> {
        self.result
    }

    /// Seconds left in the current run (the full duration when not running).
    pub fn time_left_secs(&self, now: Timestamp) -> f64 {
        let total = f64::from(self.duration.seconds());
        match self.run {
            Some(run) => (total - (now - run.start) / 1000.0).max(0.0),
            None => total,
        }
    }

    /// The next time at which the state changes on its own (run end or cooldown end).
    pub fn next_deadline(&self, now: Timestamp) -> Option<Timestamp> {
        if let Some(run) = self.run {
            return Some(self.deadline_of(run));
        }
        self.cooldown_until.filter(|&until| until > now)
    }

    /// Ends the run if its time is up. Returns the finished run, which the caller
    /// records in the history.
    pub fn advance_to(&mut self, now: Timestamp) -> Option<ClickResult> {
        let run = self.run?;
        let deadline = self.deadline_of(run);
        if now < deadline {
            return None;
        }
        self.run = None;
        let seconds = f64::from(self.duration.seconds());
        let cps = js::round(f64::from(self.click_count) / seconds * 10.0) / 10.0;
        let result = ClickResult {
            cps,
            clicks: self.click_count,
        };
        self.result = Some(result);
        self.cooldown_until = Some(deadline.add_millis(COOLDOWN_MS));
        Some(result)
    }

    /// A click on the pad at `at`. Returns a run that finished before this click, if any
    /// (the caller records it); a click after the deadline never counts towards it.
    pub fn register_click(&mut self, at: Timestamp) -> Option<ClickResult> {
        let finished = self.advance_to(at);
        if self.is_cooling_down(at) {
            return finished;
        }
        let run = self.run.get_or_insert_with(|| {
            self.result = None;
            self.click_count = 0;
            Run {
                start: at,
                last_click: None,
            }
        });
        if let Some(last) = run.last_click {
            self.last_interval_ms = Some(js::round(at - last));
        }
        run.last_click = Some(at);
        self.click_count += 1;
        finished
    }

    /// Switches the run length; ignored while a run is in progress.
    pub fn change_duration(&mut self, duration: TestDuration) {
        if self.is_running() {
            return;
        }
        self.duration = duration;
        self.result = None;
    }

    fn deadline_of(&self, run: Run) -> Timestamp {
        run.start
            .add_millis(f64::from(self.duration.seconds()) * 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: f64) -> Timestamp {
        Timestamp::from_millis(ms)
    }

    #[test]
    fn counts_clicks_and_rounds_cps_like_the_original() {
        let mut test = ClickSpeedTest::default();
        for i in 0..37 {
            assert_eq!(test.register_click(t(f64::from(i) * 100.0)), None);
        }
        assert!(test.is_running());
        assert_eq!(test.click_count(), 37);
        assert_eq!(test.last_interval_ms(), Some(100.0));
        let result = test.advance_to(t(5000.0)).expect("finished");
        // 37 / 5 * 10 = 74.00000000000001 in IEEE doubles; Math.round → 74 → 7.4.
        assert_eq!(
            result,
            ClickResult {
                cps: 7.4,
                clicks: 37
            }
        );
        assert!(!test.is_running());
        assert_eq!(test.result(), Some(result));
    }

    #[test]
    fn clicks_after_the_deadline_do_not_count_and_hit_the_cooldown() {
        let mut test = ClickSpeedTest::default();
        test.register_click(t(0.0));
        test.register_click(t(4999.0));
        // Arrives after the deadline but before any frame ran: finishes the run first.
        let finished = test.register_click(t(5010.0));
        assert_eq!(
            finished,
            Some(ClickResult {
                cps: 0.4,
                clicks: 2
            })
        );
        assert!(!test.is_running());
        assert!(test.is_cooling_down(t(5599.0)));
        assert!(!test.is_cooling_down(t(5600.0)));
        // Cooldown over: the next click starts a fresh run.
        assert_eq!(test.register_click(t(5600.0)), None);
        assert!(test.is_running());
        assert_eq!(test.click_count(), 1);
        assert_eq!(test.result(), None);
    }

    #[test]
    fn keeps_last_interval_across_runs_like_the_original() {
        let mut test = ClickSpeedTest::default();
        test.register_click(t(0.0));
        test.register_click(t(123.4));
        test.advance_to(t(5000.0));
        test.register_click(t(9000.0));
        assert_eq!(test.last_interval_ms(), Some(123.0));
    }

    #[test]
    fn duration_changes_only_when_idle() {
        let mut test = ClickSpeedTest::default();
        test.change_duration(TestDuration::Ten);
        assert_eq!(test.duration(), TestDuration::Ten);
        assert!((test.time_left_secs(t(0.0)) - 10.0).abs() < f64::EPSILON);
        test.register_click(t(0.0));
        test.change_duration(TestDuration::Five);
        assert_eq!(test.duration(), TestDuration::Ten);
        assert!((test.time_left_secs(t(2500.0)) - 7.5).abs() < 1e-9);
        assert_eq!(test.next_deadline(t(2500.0)), Some(t(10_000.0)));
        let result = test.advance_to(t(10_000.0)).expect("finished");
        assert!((result.cps - 0.1).abs() < f64::EPSILON);
        assert_eq!(test.next_deadline(t(10_000.0)), Some(t(10_600.0)));
        test.change_duration(TestDuration::Five);
        assert_eq!(test.result(), None);
        assert_eq!(test.next_deadline(t(10_700.0)), None);
    }
}
