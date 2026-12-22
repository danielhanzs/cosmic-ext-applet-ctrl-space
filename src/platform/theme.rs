// SPDX-License-Identifier: GPL-3.0-only

//! Color scheme tracking outside COSMIC via `org.freedesktop.portal.Settings`.

use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, StreamExt};
use zbus::{MatchRule, MessageStream, OwnedVariant, Variant};

use super::{Desktop, commands::on_path, env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DarkWriteBackend {
    Cosmic,
    Kde,
    Xfce,
    Gsettings,
}

pub fn write_backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<DarkWriteBackend> {
    match desktop {
        Desktop::Cosmic => Some(DarkWriteBackend::Cosmic),
        Desktop::Kde if have("plasma-apply-colorscheme") => Some(DarkWriteBackend::Kde),
        Desktop::Xfce if have("xfconf-query") => Some(DarkWriteBackend::Xfce),
        _ if have("gsettings") => Some(DarkWriteBackend::Gsettings),
        _ => None,
    }
}

pub fn write_backend() -> Option<DarkWriteBackend> {
    write_backend_for(env().desktop, &on_path)
}

pub async fn set_dark(dark: bool) {
    match write_backend() {
        Some(DarkWriteBackend::Cosmic) => crate::config::DARK.set(dark),
        Some(DarkWriteBackend::Kde) => {
            let scheme = if dark { "BreezeDark" } else { "BreezeLight" };
            _ = crate::host::output("plasma-apply-colorscheme", &[scheme], 10).await;
        }
        Some(DarkWriteBackend::Xfce) => {
            let theme = if dark { "Adwaita-dark" } else { "Adwaita" };
            _ = crate::host::output(
                "xfconf-query",
                &["-c", "xsettings", "-p", "/Net/ThemeName", "-s", theme],
                10,
            )
            .await;
        }
        Some(DarkWriteBackend::Gsettings) => {
            let value = if dark { "prefer-dark" } else { "prefer-light" };
            _ = crate::host::output(
                "gsettings",
                &["set", "org.gnome.desktop.interface", "color-scheme", value],
                10,
            )
            .await;
        }
        None => {}
    }
}

/// Converts `org.freedesktop.appearance.color-scheme` portal value:
/// `1` = prefer dark, `2` = prefer light, `0` / other = no preference.
pub fn is_dark(value: u32) -> Option<bool> {
    match value {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn variant_to_u32(v: &OwnedVariant) -> Option<u32> {
    let inner: &Variant<'_> = v;
    match inner {
        Variant::U32(n) => Some(*n),
        Variant::Variant(b) => match b.as_ref() {
            Variant::U32(n) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

pub fn color_scheme() -> Subscription<bool> {
    Subscription::run(|| {
        stream::channel(4, async |mut out: futures::channel::mpsc::Sender<bool>| {
            let Ok(conn) = crate::bus::session().await else {
                return futures::future::pending().await;
            };
            let owner = crate::bus::name_owner(&conn, "org.freedesktop.portal.Desktop").await.ok();
            if let Ok(reply) = conn
                .call_method(
                    Some("org.freedesktop.portal.Desktop"),
                    "/org/freedesktop/portal/desktop",
                    Some("org.freedesktop.portal.Settings"),
                    "ReadOne",
                    &("org.freedesktop.appearance", "color-scheme"),
                )
                .await
                && let Ok(val) = reply.body().deserialize::<OwnedVariant>()
                && let Some(n) = variant_to_u32(&val)
                && let Some(dark) = is_dark(n)
            {
                _ = out.send(dark).await;
            }
            let rule = {
                let mut builder = MatchRule::builder()
                    .msg_type(zbus::message::Type::Signal)
                    .interface("org.freedesktop.portal.Settings")
                    .member("SettingChanged")
                    .path("/org/freedesktop/portal/desktop");
                if let Some(ref o) = owner {
                    builder = builder.sender(o.as_str());
                }
                builder.build()
            };
            let Ok(rule) = rule else {
                return futures::future::pending().await;
            };
            let Ok(mut stream) = MessageStream::for_match_rule(rule, &conn, std::num::NonZero::new(8)).await else {
                return futures::future::pending().await;
            };
            while let Some(Ok(msg)) = stream.next().await {
                if let Ok((ns, key, val)) = msg.body().deserialize::<(String, String, OwnedVariant)>()
                    && ns == "org.freedesktop.appearance"
                    && key == "color-scheme"
                    && let Some(n) = variant_to_u32(&val)
                    && let Some(dark) = is_dark(n)
                    && out.send(dark).await.is_err()
                {
                    break;
                }
            }
            futures::future::pending().await
        })
    })
}

/// Parses `gtk-icon-theme-name=...` from the `[Settings]` section of a GTK `settings.ini`.
pub fn parse_gtk_icon_theme(text: &str) -> Option<String> {
    let mut in_settings = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_settings = line == "[Settings]";
            continue;
        }
        if in_settings && let Some((k, v)) = line.split_once('=') && k.trim() == "gtk-icon-theme-name" {
            let val = v.trim().trim_matches('"');
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Parses `Theme=...` from the `[Icons]` section of `~/.config/kdeglobals`.
pub fn parse_kde_icon_theme(text: &str) -> Option<String> {
    let mut in_icons = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_icons = line == "[Icons]";
            continue;
        }
        if in_icons && let Some((k, v)) = line.split_once('=') && k.trim() == "Theme" {
            let val = v.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Parses `icon_theme=...` from the `[General]` section of `~/.config/lxqt/lxqt.conf`.
pub fn parse_lxqt_icon_theme(text: &str) -> Option<String> {
    let mut in_general = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_general = line == "[General]";
            continue;
        }
        if in_general && let Some((k, v)) = line.split_once('=') && k.trim() == "icon_theme" {
            let val = v.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn icon_theme_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        dirs.push(std::path::PathBuf::from(data_home).join("icons"));
    } else if let Some(ref h) = home {
        dirs.push(h.join(".local/share/icons"));
    }
    if let Some(ref h) = home {
        dirs.push(h.join(".icons"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    for entry in data_dirs.split(':').filter(|e| !e.is_empty()) {
        dirs.push(std::path::PathBuf::from(entry).join("icons"));
    }
    dirs
}

fn theme_exists(name: &str, dirs: &[std::path::PathBuf]) -> bool {
    dirs.iter().any(|d| d.join(name).join("index.theme").is_file())
}

fn pick_icon_theme(desktop: Desktop, candidates: &[String], exists: impl Fn(&str) -> bool) -> Option<String> {
    if let Some(found) = candidates.iter().find(|t| exists(t)) {
        return Some(found.clone());
    }
    let fallbacks: &[&str] = match desktop {
        Desktop::Kde => &["breeze-dark", "breeze", "Papirus-Dark", "Papirus", "Adwaita", "Yaru", "Pop", "Cosmic"],
        _ => &["Adwaita", "breeze-dark", "breeze", "Papirus-Dark", "Papirus", "Yaru", "Pop", "Cosmic"],
    };
    fallbacks.iter().find(|t| exists(t)).map(|t| (*t).to_string())
}

/// Selects the user's system icon theme when running outside COSMIC so
/// `libcosmic` does not fall back to the missing `Cosmic` theme.
pub fn init_icon_theme() {
    if super::caps::caps().cosmic_config {
        return;
    }
    let desktop = env().desktop;
    let config_dir = crate::host::config_dir();
    let read_kde = || {
        config_dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("kdeglobals")).ok())
            .and_then(|s| parse_kde_icon_theme(&s))
    };
    let read_lxqt = || {
        config_dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("lxqt/lxqt.conf")).ok())
            .and_then(|s| parse_lxqt_icon_theme(&s))
    };
    let read_gtk = |ver: &str| {
        config_dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join(ver).join("settings.ini")).ok())
            .and_then(|s| parse_gtk_icon_theme(&s))
    };
    let mut candidates = Vec::new();
    match desktop {
        Desktop::Kde => {
            candidates.extend(read_kde());
            candidates.extend(read_gtk("gtk-4.0"));
            candidates.extend(read_gtk("gtk-3.0"));
        }
        Desktop::Lxqt => {
            candidates.extend(read_lxqt());
            candidates.extend(read_kde());
            candidates.extend(read_gtk("gtk-4.0"));
            candidates.extend(read_gtk("gtk-3.0"));
        }
        _ => {
            candidates.extend(read_gtk("gtk-4.0"));
            candidates.extend(read_gtk("gtk-3.0"));
            candidates.extend(read_kde());
        }
    }
    let dirs = icon_theme_dirs();
    if let Some(theme) = pick_icon_theme(desktop, &candidates, |t| theme_exists(t, &dirs)) {
        cosmic::icon_theme::set_default(theme);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_color_scheme_values() {
        assert_eq!(is_dark(1), Some(true));
        assert_eq!(is_dark(2), Some(false));
        assert_eq!(is_dark(0), None);
    }

    #[test]
    fn dark_write_backend_selection() {
        assert_eq!(write_backend_for(Desktop::Cosmic, &|_| false), Some(DarkWriteBackend::Cosmic));
        assert_eq!(
            write_backend_for(Desktop::Kde, &|p| p == "plasma-apply-colorscheme"),
            Some(DarkWriteBackend::Kde)
        );
        assert_eq!(
            write_backend_for(Desktop::Xfce, &|p| p == "xfconf-query"),
            Some(DarkWriteBackend::Xfce)
        );
        assert_eq!(
            write_backend_for(Desktop::Sway, &|p| p == "gsettings"),
            Some(DarkWriteBackend::Gsettings)
        );
        assert_eq!(write_backend_for(Desktop::Sway, &|_| false), None);
    }

    #[test]
    fn parses_gtk_kde_and_lxqt_icon_themes() {
        let gtk = "# comment\n[Other]\ngtk-icon-theme-name=Wrong\n[Settings]\ngtk-theme-name=Adwaita-dark\ngtk-icon-theme-name=\"Papirus-Dark\"\n";
        assert_eq!(parse_gtk_icon_theme(gtk).as_deref(), Some("Papirus-Dark"));
        assert_eq!(parse_gtk_icon_theme("[Settings]\ngtk-icon-theme-name=\n"), None);

        let kde = "[General]\nTheme=IgnoreMe\n[Icons]\nTheme=breeze-dark\n";
        assert_eq!(parse_kde_icon_theme(kde).as_deref(), Some("breeze-dark"));
        assert_eq!(parse_kde_icon_theme("[Icons]\nColor=red\n"), None);

        let lxqt = "[Other]\nicon_theme=Wrong\n[General]\nicon_theme=Papirus\n";
        assert_eq!(parse_lxqt_icon_theme(lxqt).as_deref(), Some("Papirus"));
        assert_eq!(parse_lxqt_icon_theme("[General]\ntheme=ambiance\n"), None);
    }

    #[test]
    fn icon_theme_fallback_order() {
        assert_eq!(
            pick_icon_theme(Desktop::Sway, &["Missing".into()], |t| t == "Adwaita").as_deref(),
            Some("Adwaita")
        );
        assert_eq!(
            pick_icon_theme(Desktop::Kde, &[], |t| t == "breeze-dark" || t == "Adwaita").as_deref(),
            Some("breeze-dark")
        );
        assert_eq!(
            pick_icon_theme(Desktop::Sway, &["Custom".into()], |t| t == "Custom" || t == "Adwaita").as_deref(),
            Some("Custom")
        );
    }
}
