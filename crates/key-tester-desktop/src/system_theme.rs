//! The operating system's light/dark preference (what `prefers-color-scheme` reported
//! to the original).
//!
//! winit reports it, and changes to it, on Windows and macOS. On Linux and the BSDs it
//! comes from the XDG desktop portal's `org.freedesktop.appearance color-scheme`
//! setting, read and then watched on a background thread.

use key_tester_core::ResolvedTheme;
use winit::event_loop::EventLoopProxy;
use winit::window::{Theme, Window};

use crate::UserEvent;

pub fn from_winit(theme: Theme) -> ResolvedTheme {
    match theme {
        Theme::Light => ResolvedTheme::Light,
        Theme::Dark => ResolvedTheme::Dark,
    }
}

/// The theme winit knows at start-up, if any.
pub fn from_window(window: &Window) -> Option<ResolvedTheme> {
    window.theme().map(from_winit)
}

/// The `GTK_THEME` override some desktops use (`Adwaita:dark`).
#[cfg_attr(
    not(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )),
    allow(dead_code)
)]
fn from_gtk_theme_env() -> Option<ResolvedTheme> {
    let theme = std::env::var("GTK_THEME").ok()?;
    Some(if theme.to_ascii_lowercase().contains("dark") {
        ResolvedTheme::Dark
    } else {
        ResolvedTheme::Light
    })
}

/// Starts reporting the platform setting through `proxy` where winit cannot.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub fn watch_platform_setting(proxy: EventLoopProxy<UserEvent>) {
    let spawned = std::thread::Builder::new()
        .name("theme-watch".to_owned())
        .spawn(move || {
            if let Err(err) = zbus::block_on(portal::watch(&proxy)) {
                log::info!("no desktop color-scheme setting ({err}); using GTK_THEME or light");
                let _ = proxy.send_event(UserEvent::SystemTheme(from_gtk_theme_env()));
            }
        });
    if let Err(err) = spawned {
        log::warn!("could not start watching the system theme: {err}");
    }
}

#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
pub fn watch_platform_setting(_proxy: EventLoopProxy<UserEvent>) {}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod portal {
    use futures_lite::StreamExt as _;
    use key_tester_core::ResolvedTheme;
    use winit::event_loop::EventLoopProxy;
    use zbus::zvariant::{OwnedValue, Value};

    use crate::UserEvent;

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    /// `color-scheme`: 0 no preference, 1 prefer dark, 2 prefer light.
    pub(super) fn scheme_to_theme(value: &Value<'_>) -> Option<ResolvedTheme> {
        match value {
            Value::U32(1) => Some(ResolvedTheme::Dark),
            Value::U32(2) => Some(ResolvedTheme::Light),
            // The older `Read` method wraps the value in another variant.
            Value::Value(inner) => scheme_to_theme(inner),
            _ => super::from_gtk_theme_env(),
        }
    }

    pub(super) async fn watch(proxy: &EventLoopProxy<UserEvent>) -> zbus::Result<()> {
        let connection = zbus::Connection::session().await?;
        let settings = zbus::Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )
        .await?;
        // Subscribe before reading so no change is missed in between.
        let mut changes = settings.receive_signal("SettingChanged").await?;
        let reply = match settings.call_method("ReadOne", &(NAMESPACE, KEY)).await {
            Ok(reply) => reply,
            Err(_) => settings.call_method("Read", &(NAMESPACE, KEY)).await?,
        };
        let value: OwnedValue = reply.body().deserialize()?;
        if proxy
            .send_event(UserEvent::SystemTheme(scheme_to_theme(&value)))
            .is_err()
        {
            return Ok(());
        }
        while let Some(message) = changes.next().await {
            let Ok((namespace, key, value)) =
                message.body().deserialize::<(String, String, OwnedValue)>()
            else {
                continue;
            };
            if namespace == NAMESPACE
                && key == KEY
                && proxy
                    .send_event(UserEvent::SystemTheme(scheme_to_theme(&value)))
                    .is_err()
            {
                break;
            }
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn maps_portal_values() {
            assert_eq!(scheme_to_theme(&Value::U32(1)), Some(ResolvedTheme::Dark));
            assert_eq!(scheme_to_theme(&Value::U32(2)), Some(ResolvedTheme::Light));
            assert_eq!(
                scheme_to_theme(&Value::Value(Box::new(Value::U32(1)))),
                Some(ResolvedTheme::Dark)
            );
        }
    }
}
