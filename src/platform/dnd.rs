// SPDX-License-Identifier: GPL-3.0-only

//! Do Not Disturb (DND) backend across COSMIC, KDE Plasma
//! (`org.freedesktop.Notifications` Inhibit), swaync, mako, and dunst.

use std::sync::atomic::{AtomicU32, Ordering};

use super::{Desktop, commands::on_path, env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DndBackend {
    Cosmic,
    Kde,
    Xfce,
    SwayNc,
    Mako,
    Dunst,
}

static KDE_INHIBIT_COOKIE: AtomicU32 = AtomicU32::new(0);

pub fn backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<DndBackend> {
    match desktop {
        Desktop::Cosmic => Some(DndBackend::Cosmic),
        Desktop::Kde => Some(DndBackend::Kde),
        Desktop::Xfce if have("xfconf-query") => Some(DndBackend::Xfce),
        _ if have("swaync-client") => Some(DndBackend::SwayNc),
        _ if have("makoctl") => Some(DndBackend::Mako),
        _ if have("dunstctl") => Some(DndBackend::Dunst),
        _ => None,
    }
}

pub fn backend() -> Option<DndBackend> {
    backend_for(env().desktop, &on_path)
}

pub async fn read() -> Option<bool> {
    match backend()? {
        DndBackend::Cosmic => Some(crate::config::DND.get()),
        DndBackend::Kde => {
            let conn = crate::bus::session().await.ok()?;
            let reply = conn
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.DBus.Properties"),
                    "Get",
                    &("org.freedesktop.Notifications", "Inhibited"),
                )
                .await
                .ok()?;
            let val: zbus::OwnedVariant = reply.body().deserialize().ok()?;
            match &*val {
                zbus::Variant::Bool(b) => Some(*b),
                zbus::Variant::Variant(inner) => match inner.as_ref() {
                    zbus::Variant::Bool(b) => Some(*b),
                    _ => None,
                },
                _ => None,
            }
        }
        DndBackend::Xfce => crate::host::output(
            "xfconf-query",
            &["-c", "xfce4-notifyd", "-p", "/do-not-disturb"],
            5,
        )
        .await
        .ok()
        .map(|s| s.trim().eq_ignore_ascii_case("true")),
        DndBackend::SwayNc => crate::host::output("swaync-client", &["-D"], 5)
            .await
            .ok()
            .map(|s| s.trim().eq_ignore_ascii_case("true")),
        DndBackend::Mako => crate::host::output("makoctl", &["mode"], 5)
            .await
            .ok()
            .map(|s| s.lines().any(|l| l.trim() == "do-not-disturb")),
        DndBackend::Dunst => crate::host::output("dunstctl", &["is-paused"], 5)
            .await
            .ok()
            .map(|s| s.trim().eq_ignore_ascii_case("true")),
    }
}

pub async fn set(on: bool) {
    match backend() {
        Some(DndBackend::Cosmic) => crate::config::DND.set(on),
        Some(DndBackend::Kde) => {
            let Ok(conn) = crate::bus::session().await else {
                return;
            };
            if on {
                if KDE_INHIBIT_COOKIE.load(Ordering::SeqCst) != 0 {
                    return;
                }
                let hints: std::collections::HashMap<&str, zbus::Variant<'_>> =
                    std::collections::HashMap::new();
                if let Ok(reply) = conn
                    .call_method(
                        Some("org.freedesktop.Notifications"),
                        "/org/freedesktop/Notifications",
                        Some("org.freedesktop.Notifications"),
                        "Inhibit",
                        &("ctrl-space", "Do Not Disturb", hints),
                    )
                    .await
                    && let Ok(cookie) = reply.body().deserialize::<u32>()
                {
                    KDE_INHIBIT_COOKIE.store(cookie, Ordering::SeqCst);
                }
            } else {
                let cookie = KDE_INHIBIT_COOKIE.swap(0, Ordering::SeqCst);
                if cookie != 0 {
                    _ = conn
                        .call_method(
                            Some("org.freedesktop.Notifications"),
                            "/org/freedesktop/Notifications",
                            Some("org.freedesktop.Notifications"),
                            "UnInhibit",
                            &(cookie,),
                        )
                        .await;
                }
            }
        }
        Some(DndBackend::Xfce) => {
            let state = if on { "true" } else { "false" };
            _ = crate::host::output(
                "xfconf-query",
                &["-c", "xfce4-notifyd", "-p", "/do-not-disturb", "-s", state],
                5,
            )
            .await;
        }
        Some(DndBackend::SwayNc) => {
            let flag = if on { "-dn" } else { "-df" };
            _ = crate::host::output("swaync-client", &[flag], 5).await;
        }
        Some(DndBackend::Mako) => {
            let flag = if on { "-a" } else { "-r" };
            _ = crate::host::output("makoctl", &["mode", flag, "do-not-disturb"], 5).await;
        }
        Some(DndBackend::Dunst) => {
            let state = if on { "true" } else { "false" };
            _ = crate::host::output("dunstctl", &["set-paused", state], 5).await;
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_selection() {
        assert_eq!(backend_for(Desktop::Cosmic, &|_| false), Some(DndBackend::Cosmic));
        assert_eq!(backend_for(Desktop::Kde, &|_| false), Some(DndBackend::Kde));
        assert_eq!(
            backend_for(Desktop::Xfce, &|p| p == "xfconf-query"),
            Some(DndBackend::Xfce)
        );
        assert_eq!(
            backend_for(Desktop::Sway, &|p| p == "swaync-client"),
            Some(DndBackend::SwayNc)
        );
        assert_eq!(
            backend_for(Desktop::Sway, &|p| p == "makoctl"),
            Some(DndBackend::Mako)
        );
        assert_eq!(
            backend_for(Desktop::Hyprland, &|p| p == "dunstctl"),
            Some(DndBackend::Dunst)
        );
        assert_eq!(backend_for(Desktop::Other, &|_| false), None);
    }
}
