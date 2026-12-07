//! Theme preference (the original `ThemeProvider`).

/// The user's colour-scheme choice. Persisted as the bare string `light`, `dark`
/// or `system` (not JSON), exactly as the original stored it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

/// The colour scheme actually in effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ThemePreference {
    pub const fn as_str(self) -> &'static str {
        match self {
            ThemePreference::Light => "light",
            ThemePreference::Dark => "dark",
            ThemePreference::System => "system",
        }
    }

    /// Parses a stored value. Anything unrecognised means "system", matching the
    /// original `readStoredPreference`.
    pub fn parse_stored(value: Option<&str>) -> Self {
        match value {
            Some("light") => ThemePreference::Light,
            Some("dark") => ThemePreference::Dark,
            _ => ThemePreference::System,
        }
    }

    /// Resolves against the OS scheme. `system_theme` is `None` when the platform
    /// cannot tell, in which case light is used (the browser default).
    pub fn resolve(self, system_theme: Option<ResolvedTheme>) -> ResolvedTheme {
        match self {
            ThemePreference::Light => ResolvedTheme::Light,
            ThemePreference::Dark => ResolvedTheme::Dark,
            ThemePreference::System => system_theme.unwrap_or(ResolvedTheme::Light),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_like_the_original() {
        assert_eq!(
            ThemePreference::parse_stored(Some("dark")),
            ThemePreference::Dark
        );
        assert_eq!(
            ThemePreference::parse_stored(Some("light")),
            ThemePreference::Light
        );
        assert_eq!(
            ThemePreference::parse_stored(Some("system")),
            ThemePreference::System
        );
        assert_eq!(
            ThemePreference::parse_stored(Some("\"dark\"")),
            ThemePreference::System
        );
        assert_eq!(ThemePreference::parse_stored(None), ThemePreference::System);
        for pref in [
            ThemePreference::Light,
            ThemePreference::Dark,
            ThemePreference::System,
        ] {
            assert_eq!(ThemePreference::parse_stored(Some(pref.as_str())), pref);
        }
    }

    #[test]
    fn resolves_system_preference() {
        let sys = ThemePreference::System;
        assert_eq!(sys.resolve(Some(ResolvedTheme::Dark)), ResolvedTheme::Dark);
        assert_eq!(sys.resolve(None), ResolvedTheme::Light);
        assert_eq!(
            ThemePreference::Dark.resolve(Some(ResolvedTheme::Light)),
            ResolvedTheme::Dark
        );
    }
}
