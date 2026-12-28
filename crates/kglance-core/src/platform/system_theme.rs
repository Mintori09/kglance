//! Detects whether the desktop prefers a dark or light colour scheme.
//!
//! Startup reads KDE's `kdeglobals` directly, which is a cheap file read with
//! no DBus round trip. Live changes come from the freedesktop settings portal,
//! which every major desktop (KDE, GNOME, ...) implements.

use iced::futures::{SinkExt, Stream, StreamExt};
use zbus::{OwnedVariant, Variant};

const PORTAL_DEST: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_IFACE: &str = "org.freedesktop.portal.Settings";
const APPEARANCE_NS: &str = "org.freedesktop.appearance";
const COLOR_SCHEME_KEY: &str = "color-scheme";

/// Returns `Some(true)` when the system uses a dark colour scheme, based on
/// the window background colour in `kdeglobals`. `None` if it cannot be read.
pub fn detect_dark() -> Option<bool> {
    let path = dirs::config_dir()?.join("kdeglobals");
    let content = std::fs::read_to_string(path).ok()?;
    kdeglobals_is_dark(&content)
}

fn kdeglobals_is_dark(content: &str) -> Option<bool> {
    let mut in_window_colors = false;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_window_colors = line == "[Colors:Window]";
            continue;
        }
        if in_window_colors && let Some(rgb) = line.strip_prefix("BackgroundNormal=") {
            return rgb_is_dark(rgb);
        }
    }
    None
}

/// Parses `r,g,b` and reports whether its relative luminance is below half.
fn rgb_is_dark(rgb: &str) -> Option<bool> {
    let mut parts = rgb.split(',').map(|c| c.trim().parse::<f32>().ok());
    let r = parts.next()??;
    let g = parts.next()??;
    let b = parts.next()??;
    let luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
    Some(luminance < 0.5)
}

/// Maps the portal `color-scheme` value: 1 = prefer dark, 2 = prefer light,
/// 0 = no preference (fall back to `kdeglobals`).
fn scheme_is_dark(value: &Variant<'_>) -> Option<bool> {
    match value {
        Variant::U32(1) => Some(true),
        Variant::U32(2) => Some(false),
        Variant::U32(_) => detect_dark(),
        Variant::Variant(inner) => scheme_is_dark(inner),
        _ => None,
    }
}

/// Emits the current dark/light preference once, then again on every change.
/// Ends silently if the portal is unavailable.
pub fn color_scheme_changes() -> impl Stream<Item = bool> {
    iced::stream::channel(
        4,
        |mut output: iced::futures::channel::mpsc::Sender<bool>| async move {
            let Some(proxy) = portal_proxy().await else {
                return;
            };
            let Ok(mut signals) = proxy.receive_signal("SettingChanged").await else {
                return;
            };

            let initial = proxy
                .call::<_, _, OwnedVariant>("ReadOne", &(APPEARANCE_NS, COLOR_SCHEME_KEY))
                .await
                .ok()
                .and_then(|value| scheme_is_dark(&value));
            if let Some(is_dark) = initial
                && output.send(is_dark).await.is_err()
            {
                return;
            }

            while let Some(msg) = signals.next().await {
                let Ok((namespace, key, value)) =
                    msg.body().deserialize::<(String, String, OwnedVariant)>()
                else {
                    continue;
                };
                if namespace != APPEARANCE_NS || key != COLOR_SCHEME_KEY {
                    continue;
                }
                if let Some(is_dark) = scheme_is_dark(&value)
                    && output.send(is_dark).await.is_err()
                {
                    return;
                }
            }
        },
    )
}

async fn portal_proxy() -> Option<zbus::Proxy<'static>> {
    let conn = zbus::Connection::session().await.ok()?;
    zbus::Proxy::new(&conn, PORTAL_DEST, PORTAL_PATH, PORTAL_IFACE)
        .await
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breeze_light_is_light() {
        let ini = "[Colors:View]\nBackgroundNormal=20,20,20\n\n[Colors:Window]\nBackgroundNormal=239,240,241\n";
        assert_eq!(kdeglobals_is_dark(ini), Some(false));
    }

    #[test]
    fn breeze_dark_is_dark() {
        let ini = "[Colors:Window]\nBackgroundAlternate=49,54,59\nBackgroundNormal=32,35,38\n";
        assert_eq!(kdeglobals_is_dark(ini), Some(true));
    }

    #[test]
    fn missing_window_section_is_unknown() {
        assert_eq!(
            kdeglobals_is_dark("[General]\nColorScheme=BreezeDark\n"),
            None
        );
        assert_eq!(rgb_is_dark("12,abc,4"), None);
    }

    #[test]
    fn portal_values_map_to_scheme() {
        assert_eq!(scheme_is_dark(&Variant::U32(1)), Some(true));
        assert_eq!(scheme_is_dark(&Variant::U32(2)), Some(false));
        let nested = Variant::Variant(Box::new(Variant::U32(1)));
        assert_eq!(scheme_is_dark(&nested), Some(true));
    }
}
