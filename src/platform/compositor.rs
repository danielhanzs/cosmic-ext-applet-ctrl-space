// SPDX-License-Identifier: GPL-3.0-only

//! Compositor settings (gaps, focus follows cursor, cursor follows focus) and
//! touchpad toggle across COSMIC, Hyprland, and Sway.

use serde_json::Value;

use super::{Desktop, commands::on_path, env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositorBackend {
    Cosmic,
    Hyprland,
    Sway,
}

pub fn backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<CompositorBackend> {
    match desktop {
        Desktop::Cosmic => Some(CompositorBackend::Cosmic),
        Desktop::Hyprland if have("hyprctl") => Some(CompositorBackend::Hyprland),
        Desktop::Sway if have("swaymsg") => Some(CompositorBackend::Sway),
        _ => None,
    }
}

pub fn backend() -> Option<CompositorBackend> {
    backend_for(env().desktop, &on_path)
}

pub fn parse_sway_touchpad(json: &str) -> Option<bool> {
    let val: Value = serde_json::from_str(json).ok()?;
    let inputs = val.as_array()?;
    let tp = inputs
        .iter()
        .find(|i| i.get("type").and_then(Value::as_str) == Some("touchpad"))?;
    let send_events = tp
        .get("libinput")
        .and_then(|l| l.get("send_events"))
        .and_then(Value::as_str)
        .unwrap_or("enabled");
    Some(send_events != "disabled")
}

pub async fn read_touchpad() -> Option<bool> {
    match backend()? {
        CompositorBackend::Cosmic => crate::desktop::touchpad(),
        CompositorBackend::Sway => crate::host::output("swaymsg", &["-t", "get_inputs"], 5)
            .await
            .ok()
            .and_then(|s| parse_sway_touchpad(&s)),
        CompositorBackend::Hyprland => Some(true),
    }
}

pub async fn set_touchpad(on: bool) {
    match backend() {
        Some(CompositorBackend::Cosmic) => crate::desktop::set_touchpad(on),
        Some(CompositorBackend::Sway) => {
            let state = if on { "enabled" } else { "disabled" };
            _ = crate::host::output("swaymsg", &["input", "type:touchpad", "events", state], 5).await;
        }
        Some(CompositorBackend::Hyprland) => {
            let state = if on { "true" } else { "false" };
            _ = crate::host::output("hyprctl", &["keyword", "device[touchpad]:enabled", state], 5).await;
        }
        None => {}
    }
}

pub async fn set_gap(gap: u32) {
    let g = gap.to_string();
    match backend() {
        Some(CompositorBackend::Hyprland) => {
            _ = crate::host::output("hyprctl", &["keyword", "general:gaps_out", &g], 5).await;
        }
        Some(CompositorBackend::Sway) => {
            _ = crate::host::output("swaymsg", &["gaps", "outer", "all", "set", &g], 5).await;
        }
        Some(CompositorBackend::Cosmic) | None => {}
    }
}

pub async fn set_focus_follows_cursor(on: bool) {
    match backend() {
        Some(CompositorBackend::Hyprland) => {
            let v = if on { "1" } else { "2" };
            _ = crate::host::output("hyprctl", &["keyword", "input:follow_mouse", v], 5).await;
        }
        Some(CompositorBackend::Sway) => {
            let v = if on { "yes" } else { "no" };
            _ = crate::host::output("swaymsg", &["focus_follows_mouse", v], 5).await;
        }
        Some(CompositorBackend::Cosmic) | None => {}
    }
}

pub async fn set_cursor_follows_focus(on: bool) {
    match backend() {
        Some(CompositorBackend::Hyprland) => {
            let v = if on { "false" } else { "true" };
            _ = crate::host::output("hyprctl", &["keyword", "cursor:no_warps", v], 5).await;
        }
        Some(CompositorBackend::Sway) => {
            let v = if on { "container" } else { "none" };
            _ = crate::host::output("swaymsg", &["mouse_warping", v], 5).await;
        }
        Some(CompositorBackend::Cosmic) | None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_selection() {
        let all = |_: &str| true;
        assert_eq!(backend_for(Desktop::Cosmic, &|_| false), Some(CompositorBackend::Cosmic));
        assert_eq!(backend_for(Desktop::Hyprland, &all), Some(CompositorBackend::Hyprland));
        assert_eq!(backend_for(Desktop::Sway, &all), Some(CompositorBackend::Sway));
        assert_eq!(backend_for(Desktop::Sway, &|_| false), None);
        assert_eq!(backend_for(Desktop::Kde, &all), None);
    }

    #[test]
    fn parses_sway_touchpad() {
        let on = r#"[{"type":"touchpad","libinput":{"send_events":"enabled"}}]"#;
        let off = r#"[{"type":"touchpad","libinput":{"send_events":"disabled"}}]"#;
        assert_eq!(parse_sway_touchpad(on), Some(true));
        assert_eq!(parse_sway_touchpad(off), Some(false));
        assert_eq!(parse_sway_touchpad(r#"[{"type":"keyboard"}]"#), None);
    }
}
