// SPDX-License-Identifier: GPL-3.0-only

//! What the current desktop environment supports, computed once from `Env`.

use std::sync::OnceLock;

use super::{Desktop, Env, env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub cosmic_config: bool,
    pub tiling: bool,
    pub workspaces: bool,
    pub keyboard_layout: bool,
    pub windows: bool,
    pub window_actions: bool,
    pub thumbnails: bool,
    pub clipboard: bool,
    pub dnd: bool,
    pub dark_write: bool,
    pub amplify: bool,
    pub compositor_settings: bool,
    pub a11y: bool,
    pub screen_reader: bool,
    pub touchpad: bool,
    pub displays: bool,
}

pub fn caps_for(e: &Env) -> Caps {
    if e.desktop == Desktop::Cosmic {
        return Caps {
            cosmic_config: true,
            tiling: true,
            workspaces: true,
            keyboard_layout: true,
            windows: true,
            window_actions: true,
            thumbnails: true,
            clipboard: true,
            dnd: true,
            dark_write: true,
            amplify: true,
            compositor_settings: true,
            a11y: true,
            screen_reader: true,
            touchpad: true,
            displays: true,
        };
    }
    Caps {
        cosmic_config: false,
        tiling: false,
        workspaces: e.has("ext_workspace_manager_v1"),
        keyboard_layout: super::keyboard::backend_for(e.desktop, &super::commands::on_path).is_some(),
        windows: e.has("ext_foreign_toplevel_list_v1"),
        window_actions: e.has("zcosmic_toplevel_manager_v1") || e.has("zwlr_foreign_toplevel_manager_v1"),
        thumbnails: e.has("ext_image_copy_capture_manager_v1")
            && e.has("ext_foreign_toplevel_image_capture_source_manager_v1"),
        clipboard: e.has("zwlr_data_control_manager_v1"),
        dnd: super::dnd::backend_for(e.desktop, &super::commands::on_path).is_some(),
        dark_write: super::theme::write_backend_for(e.desktop, &super::commands::on_path).is_some(),
        amplify: false,
        compositor_settings: super::compositor::backend_for(e.desktop, &super::commands::on_path).is_some(),
        a11y: false,
        screen_reader: true,
        touchpad: super::compositor::backend_for(e.desktop, &super::commands::on_path).is_some(),
        displays: super::displays::backend_for(e.desktop, &super::commands::on_path).is_some(),
    }
}

pub fn caps() -> &'static Caps {
    static CAPS: OnceLock<Caps> = OnceLock::new();
    CAPS.get_or_init(|| caps_for(env()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::env_for;

    #[test]
    fn cosmic_has_everything() {
        let c = caps_for(&env_for(Desktop::Cosmic, &[]));
        assert!(
            c.cosmic_config
                && c.dnd
                && c.dark_write
                && c.amplify
                && c.compositor_settings
                && c.a11y
                && c.touchpad
                && c.displays
                && c.keyboard_layout
                && c.tiling
        );
    }

    #[test]
    fn others_go_by_globals() {
        let c = caps_for(&env_for(
            Desktop::Sway,
            &[
                "ext_foreign_toplevel_list_v1",
                "zwlr_foreign_toplevel_manager_v1",
                "zwlr_data_control_manager_v1",
            ],
        ));
        assert!(c.windows && c.window_actions && c.clipboard);
        assert!(!c.workspaces && !c.thumbnails && !c.cosmic_config && !c.dnd && !c.amplify);
    }
}
