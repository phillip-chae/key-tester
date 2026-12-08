//! `Date.prototype.toLocaleTimeString()` for the history lists.
//!
//! Browsers format with the user's locale; this covers the two shapes nearly every
//! locale uses for times: a 12-hour clock with an AM/PM marker (`5:06:15 PM`, as in
//! `en-US`) and a 24-hour clock (`17:06:15`). Hosts pick one from the system locale.

use chrono::{DateTime, Local, TimeZone, Timelike};

/// The locale's clock convention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HourCycle {
    /// `h:mm:ss AM` (`en-US`, `en-AU`, `en-IN`, …).
    #[default]
    H12,
    /// `HH:mm:ss` (most of the world).
    H23,
}

impl HourCycle {
    /// Picks the convention for a BCP 47 locale tag such as `en-US` or `de_DE.UTF-8`.
    pub fn for_locale(tag: &str) -> Self {
        let tag = tag
            .split(['.', '@'])
            .next()
            .unwrap_or_default()
            .replace('_', "-");
        let mut parts = tag.split('-');
        let language = parts.next().unwrap_or_default().to_ascii_lowercase();
        let region = parts
            .find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))
            .map(str::to_ascii_uppercase);
        match (language.as_str(), region.as_deref()) {
            // English: the US and many others use 12-hour; the UK, Ireland and much of
            // Europe-facing English use 24-hour.
            (
                "en",
                Some(
                    "GB" | "IE" | "MT" | "ZA" | "DK" | "DE" | "NL" | "SE" | "FI" | "BE" | "CH"
                    | "AT" | "IL",
                ),
            ) => HourCycle::H23,
            (
                "en" | "hi" | "bn" | "ur" | "fil" | "ar" | "ko" | "ta" | "te" | "mr" | "gu" | "kn"
                | "ml" | "pa" | "el" | "sq",
                _,
            )
            | (
                "es",
                Some("US" | "MX" | "CO" | "VE" | "PH" | "HN" | "SV" | "NI" | "PR" | "DO" | "PA"),
            )
            | ("zh", Some("TW" | "HK")) => HourCycle::H12,
            _ => HourCycle::H23,
        }
    }
}

/// Formats a wall-clock time of day.
pub fn format_time_of_day(hour: u32, minute: u32, second: u32, cycle: HourCycle) -> String {
    match cycle {
        HourCycle::H12 => {
            let (h, marker) = match hour {
                0 => (12, "AM"),
                1..=11 => (hour, "AM"),
                12 => (12, "PM"),
                _ => (hour - 12, "PM"),
            };
            // CLDR now asks for a narrow no-break space before the marker, but V8 (and
            // so Chromium and Node) keeps an ordinary space for web compatibility.
            format!("{h}:{minute:02}:{second:02} {marker}")
        }
        HourCycle::H23 => format!("{hour:02}:{minute:02}:{second:02}"),
    }
}

/// Formats a `Date.now()`-style timestamp as a local time of day.
pub fn format_local_time(epoch_ms: i64, cycle: HourCycle) -> String {
    let local: Option<DateTime<Local>> = Local.timestamp_millis_opt(epoch_ms).single();
    match local {
        Some(t) => format_time_of_day(t.hour(), t.minute(), t.second(), cycle),
        // Out of range: what `toLocaleTimeString` prints for an invalid date.
        None => "Invalid Date".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_hour_clock_matches_en_us() {
        assert_eq!(format_time_of_day(17, 6, 15, HourCycle::H12), "5:06:15 PM");
        assert_eq!(format_time_of_day(0, 0, 0, HourCycle::H12), "12:00:00 AM");
        assert_eq!(format_time_of_day(12, 30, 5, HourCycle::H12), "12:30:05 PM");
        assert_eq!(format_time_of_day(9, 5, 59, HourCycle::H12), "9:05:59 AM");
    }

    #[test]
    fn twenty_four_hour_clock() {
        assert_eq!(format_time_of_day(17, 6, 15, HourCycle::H23), "17:06:15");
        assert_eq!(format_time_of_day(0, 7, 3, HourCycle::H23), "00:07:03");
    }

    #[test]
    fn locale_tags() {
        assert_eq!(HourCycle::for_locale("en-US"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("en_US.UTF-8"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("en-GB"), HourCycle::H23);
        assert_eq!(HourCycle::for_locale("en-SG"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("en-ZA"), HourCycle::H23);
        assert_eq!(HourCycle::for_locale("el-GR"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("de-DE"), HourCycle::H23);
        assert_eq!(HourCycle::for_locale("fr"), HourCycle::H23);
        assert_eq!(HourCycle::for_locale("ko-KR"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("zh-Hant-TW"), HourCycle::H12);
        assert_eq!(HourCycle::for_locale("zh-CN"), HourCycle::H23);
        assert_eq!(HourCycle::for_locale(""), HourCycle::H23);
    }

    #[test]
    fn invalid_dates() {
        assert_eq!(format_local_time(i64::MAX, HourCycle::H12), "Invalid Date");
    }
}
