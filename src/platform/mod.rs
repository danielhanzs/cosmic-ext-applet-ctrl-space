// SPDX-License-Identifier: GPL-3.0-only

//! Desktop environment detection and platform capability factories.
//!
//! Only modules under `src/platform/` inspect `Desktop` / `XDG_CURRENT_DESKTOP`;
//! the rest of the app consumes `caps()` and factory outputs.

pub mod a11y;
pub mod brightness;
pub mod caps;
pub mod commands;
pub mod compositor;
pub mod displays;
pub mod dnd;
pub mod keyboard;
pub mod placement;
pub mod shortcuts;
pub mod theme;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use cosmic::cctk::wayland_client::globals::registry_queue_init;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    Cosmic,
    Kde,
    Hyprland,
    Sway,
    Niri,
    Labwc,
    Wayfire,
    River,
    Xfce,
    Lxqt,
    Budgie,
    Gnome,
    Other,
}

/// Parses `XDG_CURRENT_DESKTOP` (colon-separated, case-insensitive).
/// The first recognized entry wins.
pub fn desktop_from(xdg_current_desktop: &str) -> Desktop {
    for part in xdg_current_desktop.split(':') {
        match part.trim().to_ascii_lowercase().as_str() {
            "cosmic" => return Desktop::Cosmic,
            "kde" => return Desktop::Kde,
            "hyprland" => return Desktop::Hyprland,
            "sway" => return Desktop::Sway,
            "niri" => return Desktop::Niri,
            "labwc" => return Desktop::Labwc,
            "wayfire" => return Desktop::Wayfire,
            "river" => return Desktop::River,
            "xfce" => return Desktop::Xfce,
            "lxqt" => return Desktop::Lxqt,
            "budgie" => return Desktop::Budgie,
            "gnome" => return Desktop::Gnome,
            _ => {}
        }
    }
    Desktop::Other
}

pub struct Env {
    pub desktop: Desktop,
    globals: BTreeSet<String>,
}

impl Env {
    pub fn has(&self, interface: &str) -> bool {
        self.globals.contains(interface)
    }

    pub fn layer_shell(&self) -> bool {
        self.has("zwlr_layer_shell_v1")
    }
}

fn read_globals() -> BTreeSet<String> {
    let Ok(conn) = crate::workspaces::compositor() else {
        return BTreeSet::new();
    };
    let Ok((globals, _event_queue)) = registry_queue_init::<Probe>(&conn) else {
        return BTreeSet::new();
    };
    globals
        .contents()
        .clone_list()
        .into_iter()
        .map(|g| g.interface)
        .collect()
}

struct Probe;

impl cosmic::cctk::wayland_client::Dispatch<
    cosmic::cctk::wayland_client::protocol::wl_registry::WlRegistry,
    cosmic::cctk::wayland_client::globals::GlobalListContents,
> for Probe
{
    fn event(
        _state: &mut Self,
        _proxy: &cosmic::cctk::wayland_client::protocol::wl_registry::WlRegistry,
        _event: cosmic::cctk::wayland_client::protocol::wl_registry::Event,
        _data: &cosmic::cctk::wayland_client::globals::GlobalListContents,
        _conn: &cosmic::cctk::wayland_client::Connection,
        _qh: &cosmic::cctk::wayland_client::QueueHandle<Self>,
    ) {
    }
}

/// Detects the current desktop and its advertised Wayland globals once.
pub fn env() -> &'static Env {
    static ENV: OnceLock<Env> = OnceLock::new();
    ENV.get_or_init(|| {
        let xdg = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Env {
            desktop: desktop_from(&xdg),
            globals: read_globals(),
        }
    })
}

#[cfg(test)]
pub fn env_for(desktop: Desktop, globals: &[&str]) -> Env {
    Env {
        desktop,
        globals: globals.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_xdg_current_desktop() {
        assert_eq!(desktop_from("COSMIC"), Desktop::Cosmic);
        assert_eq!(desktop_from("KDE"), Desktop::Kde);
        assert_eq!(desktop_from("Hyprland"), Desktop::Hyprland);
        assert_eq!(desktop_from("sway"), Desktop::Sway);
        assert_eq!(desktop_from("niri"), Desktop::Niri);
        assert_eq!(desktop_from("labwc:wlroots"), Desktop::Labwc);
        assert_eq!(desktop_from("Wayfire"), Desktop::Wayfire);
        assert_eq!(desktop_from("river"), Desktop::River);
        assert_eq!(desktop_from("ubuntu:GNOME"), Desktop::Gnome);
        assert_eq!(desktop_from("XFCE"), Desktop::Xfce);
        assert_eq!(desktop_from("LXQt"), Desktop::Lxqt);
        assert_eq!(desktop_from("Budgie:GNOME"), Desktop::Budgie);
        assert_eq!(desktop_from(""), Desktop::Other);
    }

    #[test]
    fn layer_shell_from_globals() {
        assert!(env_for(Desktop::Kde, &["zwlr_layer_shell_v1"]).layer_shell());
        assert!(!env_for(Desktop::Gnome, &["wl_compositor"]).layer_shell());
    }
}
