// SPDX-License-Identifier: GPL-3.0-only

//! Keyboard layout detection and switching across COSMIC, KDE Plasma,
//! Hyprland, Sway, and niri.

use serde_json::Value;

use super::{Desktop, commands::on_path, env};
use crate::keyboard::Layout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardBackend {
    Cosmic,
    Kde,
    Hyprland,
    Sway,
    Niri,
}

pub fn backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<KeyboardBackend> {
    match desktop {
        Desktop::Cosmic => Some(KeyboardBackend::Cosmic),
        Desktop::Kde => Some(KeyboardBackend::Kde),
        Desktop::Hyprland if have("hyprctl") => Some(KeyboardBackend::Hyprland),
        Desktop::Sway if have("swaymsg") => Some(KeyboardBackend::Sway),
        Desktop::Niri if have("niri") => Some(KeyboardBackend::Niri),
        _ => None,
    }
}

pub fn backend() -> Option<KeyboardBackend> {
    backend_for(env().desktop, &on_path)
}

pub fn parse_hyprland_devices(json: &str) -> (Vec<Layout>, Option<u32>) {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), None);
    };
    let Some(keyboards) = val.get("keyboards").and_then(Value::as_array) else {
        return (Vec::new(), None);
    };
    let kb = keyboards
        .iter()
        .find(|k| k.get("main").and_then(Value::as_bool) == Some(true))
        .or_else(|| keyboards.first());
    let Some(kb) = kb else {
        return (Vec::new(), None);
    };
    let codes = kb.get("layout").and_then(Value::as_str).unwrap_or_default();
    let variants = kb.get("variant").and_then(Value::as_str).unwrap_or_default();
    let active_idx = kb
        .get("active_layout_index")
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    let mut variant_iter = variants.split(',');
    let layouts: Vec<Layout> = codes
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|code| {
            let variant = variant_iter.next().unwrap_or("").trim().to_string();
            let name = if variant.is_empty() {
                code.to_uppercase()
            } else {
                format!("{} ({variant})", code.to_uppercase())
            };
            Layout {
                code: code.to_string(),
                variant,
                name,
            }
        })
        .collect();
    (layouts, active_idx)
}

pub fn parse_sway_inputs(json: &str) -> (Vec<Layout>, Option<u32>) {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), None);
    };
    let Some(inputs) = val.as_array() else {
        return (Vec::new(), None);
    };
    let kb = inputs
        .iter()
        .find(|i| {
            i.get("type").and_then(Value::as_str) == Some("keyboard")
                && i.get("xkb_layout_names")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
        });
    let Some(kb) = kb else {
        return (Vec::new(), None);
    };
    let names = kb
        .get("xkb_layout_names")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let layouts = names
        .iter()
        .filter_map(Value::as_str)
        .map(|name| Layout {
            code: name.chars().take(2).collect::<String>().to_ascii_lowercase(),
            variant: String::new(),
            name: name.to_string(),
        })
        .collect();
    let active = kb
        .get("xkb_active_layout_index")
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    (layouts, active)
}

pub fn parse_niri_layouts(json: &str) -> (Vec<Layout>, Option<u32>) {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), None);
    };
    let names = val
        .get("names")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let layouts = names
        .iter()
        .filter_map(Value::as_str)
        .map(|name| Layout {
            code: name.chars().take(2).collect::<String>().to_ascii_lowercase(),
            variant: String::new(),
            name: name.to_string(),
        })
        .collect();
    let active = val
        .get("current_idx")
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    (layouts, active)
}

pub async fn read() -> (Vec<Layout>, Option<u32>) {
    match backend() {
        Some(KeyboardBackend::Cosmic) => (crate::keyboard::layouts(), None),
        Some(KeyboardBackend::Kde) => {
            let Ok(conn) = crate::bus::session().await else {
                return (Vec::new(), None);
            };
            let list: Vec<(String, String, String)> = conn
                .call_method(
                    Some("org.kde.keyboard"),
                    "/Layouts",
                    Some("org.kde.KeyboardLayouts"),
                    "getLayoutsList",
                    &(),
                )
                .await
                .ok()
                .and_then(|r| r.body().deserialize().ok())
                .unwrap_or_default();
            let active: Option<u32> = conn
                .call_method(
                    Some("org.kde.keyboard"),
                    "/Layouts",
                    Some("org.kde.KeyboardLayouts"),
                    "getLayout",
                    &(),
                )
                .await
                .ok()
                .and_then(|r| r.body().deserialize().ok());
            let layouts = list
                .into_iter()
                .map(|(code, variant, name)| Layout { code, variant, name })
                .collect();
            (layouts, active)
        }
        Some(KeyboardBackend::Hyprland) => crate::host::output("hyprctl", &["-j", "devices"], 5)
            .await
            .map(|s| parse_hyprland_devices(&s))
            .unwrap_or_default(),
        Some(KeyboardBackend::Sway) => crate::host::output("swaymsg", &["-t", "get_inputs"], 5)
            .await
            .map(|s| parse_sway_inputs(&s))
            .unwrap_or_default(),
        Some(KeyboardBackend::Niri) => crate::host::output("niri", &["msg", "-j", "keyboard-layouts"], 5)
            .await
            .map(|s| parse_niri_layouts(&s))
            .unwrap_or_default(),
        None => (Vec::new(), None),
    }
}

pub async fn set_layout(index: u32) {
    let idx = index.to_string();
    match backend() {
        Some(KeyboardBackend::Kde) => {
            if let Ok(conn) = crate::bus::session().await {
                _ = conn
                    .call_method(
                        Some("org.kde.keyboard"),
                        "/Layouts",
                        Some("org.kde.KeyboardLayouts"),
                        "setLayout",
                        &(index,),
                    )
                    .await;
            }
        }
        Some(KeyboardBackend::Hyprland) => {
            _ = crate::host::output("hyprctl", &["switchxkblayout", "all", &idx], 5).await;
        }
        Some(KeyboardBackend::Sway) => {
            _ = crate::host::output("swaymsg", &["input", "type:keyboard", "xkb_switch_layout", &idx], 5).await;
        }
        Some(KeyboardBackend::Niri) => {
            _ = crate::host::output("niri", &["msg", "action", "switch-layout", &idx], 5).await;
        }
        Some(KeyboardBackend::Cosmic) | None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_selection() {
        let all = |_: &str| true;
        assert_eq!(backend_for(Desktop::Cosmic, &|_| false), Some(KeyboardBackend::Cosmic));
        assert_eq!(backend_for(Desktop::Kde, &|_| false), Some(KeyboardBackend::Kde));
        assert_eq!(backend_for(Desktop::Hyprland, &all), Some(KeyboardBackend::Hyprland));
        assert_eq!(backend_for(Desktop::Sway, &|_| false), None);
        assert_eq!(backend_for(Desktop::Niri, &all), Some(KeyboardBackend::Niri));
        assert_eq!(backend_for(Desktop::Other, &all), None);
    }

    #[test]
    fn parses_hyprland_sway_and_niri() {
        let hypr = r#"{"keyboards":[{"name":"k","main":true,"layout":"us,hu","variant":",102_qwerty_dot_nodead","active_layout_index":1}]}"#;
        let (layouts, active) = parse_hyprland_devices(hypr);
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0].code, "us");
        assert_eq!(layouts[1].code, "hu");
        assert_eq!(active, Some(1));

        let sway = r#"[{"type":"keyboard","xkb_layout_names":["English (US)","Hungarian"],"xkb_active_layout_index":0}]"#;
        let (layouts, active) = parse_sway_inputs(sway);
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[1].name, "Hungarian");
        assert_eq!(active, Some(0));

        let niri = r#"{"names":["English (US)","Hungarian"],"current_idx":1}"#;
        let (layouts, active) = parse_niri_layouts(niri);
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0].name, "English (US)");
        assert_eq!(active, Some(1));
    }
}
