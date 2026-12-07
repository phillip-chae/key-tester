//! The five tools and their static metadata (the original `routes.tsx`).

/// Per-tool accent colour slot (the original `ToolAccent` union).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolAccent {
    Timer,
    Keyboard,
    Click,
    Polling,
    Refresh,
}

/// One of the app's tools, in navigation order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    ReactionTimer,
    KeyboardTester,
    ClickSpeed,
    PollingRate,
    RefreshRate,
}

impl Tool {
    /// All tools in sidebar order. The first one is the default route.
    pub const ALL: [Tool; 5] = [
        Tool::ReactionTimer,
        Tool::KeyboardTester,
        Tool::ClickSpeed,
        Tool::PollingRate,
        Tool::RefreshRate,
    ];

    /// Tools that keep a run history, in storage order.
    pub const WITH_HISTORY: [Tool; 4] = [
        Tool::ReactionTimer,
        Tool::ClickSpeed,
        Tool::PollingRate,
        Tool::RefreshRate,
    ];

    pub const DEFAULT: Tool = Tool::ReactionTimer;

    /// The original hash-route path (`#/reaction-timer`), also used as a stable id.
    pub const fn path(self) -> &'static str {
        match self {
            Tool::ReactionTimer => "/reaction-timer",
            Tool::KeyboardTester => "/keyboard-tester",
            Tool::ClickSpeed => "/click-speed",
            Tool::PollingRate => "/polling-rate",
            Tool::RefreshRate => "/refresh-rate",
        }
    }

    /// Resolves a route path; unknown paths fall back to the default tool, exactly
    /// like the original `<Route path="*">` redirect.
    pub fn from_path(path: &str) -> Tool {
        let path = path.trim_start_matches('#');
        Tool::ALL
            .into_iter()
            .find(|tool| tool.path() == path)
            .unwrap_or(Tool::DEFAULT)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Tool::ReactionTimer => "Reaction Timer",
            Tool::KeyboardTester => "Keyboard Tester",
            Tool::ClickSpeed => "Click Speed",
            Tool::PollingRate => "Polling Rate",
            Tool::RefreshRate => "Refresh Rate",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Tool::ReactionTimer => "Measure how fast you react to a visual cue.",
            Tool::KeyboardTester => "Press any key to confirm it registers correctly.",
            Tool::ClickSpeed => "Clicks per second and double-click interval.",
            Tool::PollingRate => "Estimate your mouse's report rate in Hz.",
            Tool::RefreshRate => "Estimate your display's refresh rate in Hz.",
        }
    }

    pub const fn accent(self) -> ToolAccent {
        match self {
            Tool::ReactionTimer => ToolAccent::Timer,
            Tool::KeyboardTester => ToolAccent::Keyboard,
            Tool::ClickSpeed => ToolAccent::Click,
            Tool::PollingRate => ToolAccent::Polling,
            Tool::RefreshRate => ToolAccent::Refresh,
        }
    }

    /// Whether the sidebar shows a "New" badge.
    pub const fn is_new(self) -> bool {
        matches!(
            self,
            Tool::ClickSpeed | Tool::PollingRate | Tool::RefreshRate
        )
    }

    /// The `localStorage` key of this tool's history, if it keeps one.
    pub const fn history_key(self) -> Option<&'static str> {
        match self {
            Tool::ReactionTimer => Some("keytester.reactionTimer.history"),
            Tool::ClickSpeed => Some("keytester.clickSpeed.history"),
            Tool::PollingRate => Some("keytester.pollingRate.history"),
            Tool::RefreshRate => Some("keytester.refreshRate.history"),
            Tool::KeyboardTester => None,
        }
    }

    /// The plural noun shown next to the history count ("2 attempts").
    pub const fn history_unit_label(self) -> &'static str {
        match self {
            Tool::ReactionTimer => "attempts",
            _ => "runs",
        }
    }

    /// Formats a history value for display (`"245 ms"`, `"7.4 CPS"`, `"60 Hz"`).
    pub fn format_history_value(self, value: f64) -> String {
        let number = crate::js::number_to_string(value);
        match self {
            Tool::ReactionTimer => format!("{number} ms"),
            Tool::ClickSpeed => format!("{number} CPS"),
            Tool::PollingRate | Tool::RefreshRate | Tool::KeyboardTester => format!("{number} Hz"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_round_trip_and_unknown_paths_redirect() {
        for tool in Tool::ALL {
            assert_eq!(Tool::from_path(tool.path()), tool);
            assert_eq!(Tool::from_path(&format!("#{}", tool.path())), tool);
        }
        assert_eq!(Tool::from_path("/nope"), Tool::ReactionTimer);
        assert_eq!(Tool::from_path(""), Tool::ReactionTimer);
    }

    #[test]
    fn formats_values_like_the_template_literals() {
        assert_eq!(Tool::ReactionTimer.format_history_value(245.0), "245 ms");
        assert_eq!(Tool::ClickSpeed.format_history_value(7.4), "7.4 CPS");
        assert_eq!(Tool::ClickSpeed.format_history_value(8.0), "8 CPS");
        assert_eq!(Tool::PollingRate.format_history_value(1000.0), "1000 Hz");
    }

    #[test]
    fn every_history_tool_has_a_key() {
        for tool in Tool::WITH_HISTORY {
            assert!(tool.history_key().is_some());
        }
    }
}
