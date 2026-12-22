// SPDX-License-Identifier: GPL-3.0-only

//! Display listing and management across COSMIC (`cosmic-randr`), KDE
//! (`kscreen-doctor`), Hyprland (`hyprctl`), Sway (`swaymsg`), niri (`niri`),
//! and generic wlroots (`wlr-randr`).

use serde_json::Value;

use super::{Desktop, commands::on_path, env};
use crate::displays::Display;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayBackend {
    Cosmic,
    Kde,
    Hyprland,
    Sway,
    Niri,
    WlrRandr,
}

pub fn backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<DisplayBackend> {
    match desktop {
        Desktop::Cosmic => Some(DisplayBackend::Cosmic),
        Desktop::Kde if have("kscreen-doctor") => Some(DisplayBackend::Kde),
        Desktop::Hyprland if have("hyprctl") => Some(DisplayBackend::Hyprland),
        Desktop::Sway if have("swaymsg") => Some(DisplayBackend::Sway),
        Desktop::Niri if have("niri") => Some(DisplayBackend::Niri),
        _ if have("wlr-randr") => Some(DisplayBackend::WlrRandr),
        _ => None,
    }
}

pub fn backend() -> Option<DisplayBackend> {
    backend_for(env().desktop, &on_path)
}

pub fn parse_kde(json: &str) -> Vec<Display> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(outputs) = val.get("outputs").and_then(Value::as_array) else {
        return Vec::new();
    };
    outputs
        .iter()
        .filter_map(|o| {
            let name = o.get("name")?.as_str()?.to_string();
            let enabled = o.get("enabled").and_then(Value::as_bool).unwrap_or(false);
            let scale = o.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let pos = (
                o.get("pos").and_then(|p| p.get("x")).and_then(Value::as_i64).unwrap_or(0) as i32,
                o.get("pos").and_then(|p| p.get("y")).and_then(Value::as_i64).unwrap_or(0) as i32,
            );
            let rot = o.get("rotation").and_then(Value::as_u64).unwrap_or(1);
            let rotated = matches!(rot, 2 | 4 | 8 | 16);
            let current_id = o.get("currentModeId").and_then(Value::as_str);
            let mode = o
                .get("modes")
                .and_then(Value::as_array)
                .and_then(|modes| {
                    modes
                        .iter()
                        .find(|m| current_id.is_some() && m.get("id").and_then(Value::as_str) == current_id)
                })
                .and_then(|m| {
                    let size = m.get("size")?;
                    let w = size.get("width")?.as_u64()? as u32;
                    let h = size.get("height")?.as_u64()? as u32;
                    let r = (m.get("refreshRate").and_then(Value::as_f64).unwrap_or(60.0) * 1000.0).round() as u32;
                    Some((w, h, r))
                });
            Some(Display {
                name,
                model: String::new(),
                enabled,
                scale,
                position: pos,
                mode,
                rotated,
                mirroring: None,
            })
        })
        .collect()
}

pub fn parse_hyprland(json: &str) -> Vec<Display> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(monitors) = val.as_array() else {
        return Vec::new();
    };
    monitors
        .iter()
        .filter_map(|m| {
            let name = m.get("name")?.as_str()?.to_string();
            let model = m.get("description").and_then(Value::as_str).unwrap_or_default().to_string();
            let enabled = !m.get("disabled").and_then(Value::as_bool).unwrap_or(false);
            let scale = m.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let position = (
                m.get("x").and_then(Value::as_i64).unwrap_or(0) as i32,
                m.get("y").and_then(Value::as_i64).unwrap_or(0) as i32,
            );
            let w = m.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
            let h = m.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
            let r = (m.get("refreshRate").and_then(Value::as_f64).unwrap_or(60.0) * 1000.0).round() as u32;
            let mode = (w > 0 && h > 0).then_some((w, h, r));
            let transform = m.get("transform").and_then(Value::as_u64).unwrap_or(0);
            let rotated = matches!(transform, 1 | 3 | 5 | 7);
            let mirroring = m
                .get("mirrorOf")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && *s != "none")
                .map(str::to_string);
            Some(Display {
                name,
                model,
                enabled,
                scale,
                position,
                mode,
                rotated,
                mirroring,
            })
        })
        .collect()
}

pub fn parse_sway(json: &str) -> Vec<Display> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(outputs) = val.as_array() else {
        return Vec::new();
    };
    outputs
        .iter()
        .filter_map(|o| {
            let name = o.get("name")?.as_str()?.to_string();
            let make = o.get("make").and_then(Value::as_str).unwrap_or_default();
            let model_str = o.get("model").and_then(Value::as_str).unwrap_or_default();
            let model = [make, model_str]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let enabled = o.get("active").and_then(Value::as_bool).unwrap_or(false);
            let scale = o.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let position = (
                o.get("rect").and_then(|r| r.get("x")).and_then(Value::as_i64).unwrap_or(0) as i32,
                o.get("rect").and_then(|r| r.get("y")).and_then(Value::as_i64).unwrap_or(0) as i32,
            );
            let mode = o.get("current_mode").and_then(|m| {
                Some((
                    m.get("width")?.as_u64()? as u32,
                    m.get("height")?.as_u64()? as u32,
                    m.get("refresh").and_then(Value::as_u64).unwrap_or(60_000) as u32,
                ))
            });
            let transform = o.get("transform").and_then(Value::as_str).unwrap_or_default();
            let rotated = transform.contains("90") || transform.contains("270");
            Some(Display {
                name,
                model,
                enabled,
                scale,
                position,
                mode,
                rotated,
                mirroring: None,
            })
        })
        .collect()
}

pub fn parse_niri(json: &str) -> Vec<Display> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(map) = val.as_object() else {
        return Vec::new();
    };
    map.iter()
        .map(|(name, o)| {
            let make = o.get("make").and_then(Value::as_str).unwrap_or_default();
            let model_str = o.get("model").and_then(Value::as_str).unwrap_or_default();
            let model = [make, model_str]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let logical = o.get("logical");
            let enabled = logical.is_some_and(|v| !v.is_null());
            let scale = logical
                .and_then(|l| l.get("scale"))
                .and_then(Value::as_f64)
                .unwrap_or(1.0) as f32;
            let position = (
                logical.and_then(|l| l.get("x")).and_then(Value::as_i64).unwrap_or(0) as i32,
                logical.and_then(|l| l.get("y")).and_then(Value::as_i64).unwrap_or(0) as i32,
            );
            let transform = logical
                .and_then(|l| l.get("transform"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let rotated = transform.contains("90") || transform.contains("270");
            let mode = o
                .get("current_mode")
                .and_then(Value::as_u64)
                .and_then(|idx| o.get("modes").and_then(Value::as_array)?.get(idx as usize))
                .and_then(|m| {
                    Some((
                        m.get("width")?.as_u64()? as u32,
                        m.get("height")?.as_u64()? as u32,
                        m.get("refresh_rate").and_then(Value::as_u64).unwrap_or(60_000) as u32,
                    ))
                });
            Display {
                name: name.clone(),
                model,
                enabled,
                scale,
                position,
                mode,
                rotated,
                mirroring: None,
            }
        })
        .collect()
}

pub fn parse_wlr_randr(json: &str) -> Vec<Display> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(outputs) = val.as_array() else {
        return Vec::new();
    };
    outputs
        .iter()
        .filter_map(|o| {
            let name = o.get("name")?.as_str()?.to_string();
            let model = o.get("description").and_then(Value::as_str).unwrap_or_default().to_string();
            let enabled = o.get("enabled").and_then(Value::as_bool).unwrap_or(false);
            let scale = o.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let position = (
                o.get("position").and_then(|p| p.get("x")).and_then(Value::as_i64).unwrap_or(0) as i32,
                o.get("position").and_then(|p| p.get("y")).and_then(Value::as_i64).unwrap_or(0) as i32,
            );
            let transform = o.get("transform").and_then(Value::as_str).unwrap_or_default();
            let rotated = transform.contains("90") || transform.contains("270");
            let mode = o
                .get("modes")
                .and_then(Value::as_array)
                .and_then(|modes| modes.iter().find(|m| m.get("current").and_then(Value::as_bool) == Some(true)))
                .and_then(|m| {
                    let w = m.get("width")?.as_u64()? as u32;
                    let h = m.get("height")?.as_u64()? as u32;
                    let r = (m.get("refresh").and_then(Value::as_f64).unwrap_or(60.0) * 1000.0).round() as u32;
                    Some((w, h, r))
                });
            Some(Display {
                name,
                model,
                enabled,
                scale,
                position,
                mode,
                rotated,
                mirroring: None,
            })
        })
        .collect()
}

pub async fn list() -> Option<Vec<Display>> {
    match backend()? {
        DisplayBackend::Cosmic => None, // caller uses cosmic-randr
        DisplayBackend::Kde => crate::host::output("kscreen-doctor", &["--json"], 10)
            .await
            .ok()
            .map(|s| parse_kde(&s)),
        DisplayBackend::Hyprland => crate::host::output("hyprctl", &["-j", "monitors", "all"], 10)
            .await
            .ok()
            .map(|s| parse_hyprland(&s)),
        DisplayBackend::Sway => crate::host::output("swaymsg", &["-t", "get_outputs"], 10)
            .await
            .ok()
            .map(|s| parse_sway(&s)),
        DisplayBackend::Niri => crate::host::output("niri", &["msg", "-j", "outputs"], 10)
            .await
            .ok()
            .map(|s| parse_niri(&s)),
        DisplayBackend::WlrRandr => crate::host::output("wlr-randr", &["--json"], 10)
            .await
            .ok()
            .map(|s| parse_wlr_randr(&s)),
    }
}

pub async fn set_enabled(name: &str, on: bool) -> bool {
    match backend() {
        Some(DisplayBackend::Cosmic) | None => return false,
        Some(DisplayBackend::Kde) => {
            let arg = format!("output.{name}.{}", if on { "enable" } else { "disable" });
            _ = crate::host::output("kscreen-doctor", &[&arg], 10).await;
        }
        Some(DisplayBackend::Hyprland) => {
            let arg = if on {
                format!("{name},preferred,auto,1")
            } else {
                format!("{name},disable")
            };
            _ = crate::host::output("hyprctl", &["keyword", "monitor", &arg], 10).await;
        }
        Some(DisplayBackend::Sway) => {
            let state = if on { "enable" } else { "disable" };
            _ = crate::host::output("swaymsg", &["output", name, state], 10).await;
        }
        Some(DisplayBackend::Niri) => {
            let state = if on { "on" } else { "off" };
            _ = crate::host::output("niri", &["msg", "output", name, state], 10).await;
        }
        Some(DisplayBackend::WlrRandr) => {
            let flag = if on { "--on" } else { "--off" };
            _ = crate::host::output("wlr-randr", &["--output", name, flag], 10).await;
        }
    }
    true
}

pub async fn set_scale(display: &Display, scale: f32) -> bool {
    let scale_str = format!("{scale:.2}");
    match backend() {
        Some(DisplayBackend::Cosmic) | None => return false,
        Some(DisplayBackend::Kde) => {
            let arg = format!("output.{}.scale.{scale_str}", display.name);
            _ = crate::host::output("kscreen-doctor", &[&arg], 10).await;
        }
        Some(DisplayBackend::Hyprland) => {
            let mode = display
                .mode
                .map(|(w, h, r)| format!("{w}x{h}@{:.2}", r as f32 / 1000.0))
                .unwrap_or_else(|| "preferred".into());
            let arg = format!("{},{mode},{}x{},{scale_str}", display.name, display.position.0, display.position.1);
            _ = crate::host::output("hyprctl", &["keyword", "monitor", &arg], 10).await;
        }
        Some(DisplayBackend::Sway) => {
            _ = crate::host::output("swaymsg", &["output", &display.name, "scale", &scale_str], 10).await;
        }
        Some(DisplayBackend::Niri) => {
            _ = crate::host::output("niri", &["msg", "output", &display.name, "scale", &scale_str], 10).await;
        }
        Some(DisplayBackend::WlrRandr) => {
            _ = crate::host::output("wlr-randr", &["--output", &display.name, "--scale", &scale_str], 10).await;
        }
    }
    true
}

pub async fn mirror(name: &str, from: &str) -> bool {
    match backend() {
        Some(DisplayBackend::Hyprland) => {
            let arg = format!("{name},preferred,auto,1,mirror,{from}");
            _ = crate::host::output("hyprctl", &["keyword", "monitor", &arg], 10).await;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_selection() {
        let all = |_: &str| true;
        let only_wlr = |p: &str| p == "wlr-randr";
        assert_eq!(backend_for(Desktop::Cosmic, &|_| false), Some(DisplayBackend::Cosmic));
        assert_eq!(backend_for(Desktop::Kde, &all), Some(DisplayBackend::Kde));
        assert_eq!(backend_for(Desktop::Hyprland, &all), Some(DisplayBackend::Hyprland));
        assert_eq!(backend_for(Desktop::Sway, &all), Some(DisplayBackend::Sway));
        assert_eq!(backend_for(Desktop::Niri, &all), Some(DisplayBackend::Niri));
        assert_eq!(backend_for(Desktop::Labwc, &only_wlr), Some(DisplayBackend::WlrRandr));
        assert_eq!(backend_for(Desktop::Other, &|_| false), None);
    }

    #[test]
    fn parses_all_display_formats() {
        let kde = r#"{"outputs":[{"name":"DP-1","enabled":true,"scale":1.5,"pos":{"x":0,"y":0},"rotation":1,"currentModeId":"1","modes":[{"id":"1","size":{"width":2560,"height":1440},"refreshRate":144.0}]}]}"#;
        let d = parse_kde(kde);
        assert_eq!((d[0].name.as_str(), d[0].enabled, d[0].scale, d[0].mode), ("DP-1", true, 1.5, Some((2560, 1440, 144000))));

        let hypr = r#"[{"name":"eDP-1","description":"Built-in","disabled":false,"scale":1.25,"x":0,"y":0,"width":1920,"height":1200,"refreshRate":60.0,"transform":1,"mirrorOf":"none"}]"#;
        let d = parse_hyprland(hypr);
        assert_eq!((d[0].name.as_str(), d[0].enabled, d[0].rotated, d[0].mirroring.as_deref()), ("eDP-1", true, true, None));

        let sway = r#"[{"name":"HDMI-A-1","make":"Dell","model":"U2720Q","active":true,"scale":2.0,"rect":{"x":1920,"y":0},"current_mode":{"width":3840,"height":2160,"refresh":59997},"transform":"normal"}]"#;
        let d = parse_sway(sway);
        assert_eq!((d[0].name.as_str(), d[0].model.as_str(), d[0].position, d[0].mode), ("HDMI-A-1", "Dell U2720Q", (1920, 0), Some((3840, 2160, 59997))));

        let niri = r#"{"DP-2":{"make":"LG","model":"27GN950","current_mode":0,"modes":[{"width":3840,"height":2160,"refresh_rate":144000}],"logical":{"x":0,"y":0,"scale":1.5,"transform":"Normal"}}}"#;
        let d = parse_niri(niri);
        assert_eq!((d[0].name.as_str(), d[0].enabled, d[0].scale, d[0].mode), ("DP-2", true, 1.5, Some((3840, 2160, 144000))));

        let wlr = r#"[{"name":"DP-3","description":"Acer","enabled":false,"scale":1.0,"position":{"x":0,"y":0},"transform":"90","modes":[{"width":1920,"height":1080,"refresh":60.0,"current":true}]}]"#;
        let d = parse_wlr_randr(wlr);
        assert_eq!((d[0].name.as_str(), d[0].enabled, d[0].rotated, d[0].mode), ("DP-3", false, true, Some((1920, 1080, 60000))));
    }
}
