// SPDX-License-Identifier: GPL-3.0-only

//! Global shortcut registration outside COSMIC via
//! `org.freedesktop.portal.GlobalShortcuts`.

use std::collections::HashMap;

use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, StreamExt};
use zbus::{MatchRule, MessageStream, OwnedVariant, Variant};

const SHORTCUT_ID: &str = "toggle";

pub fn shortcut_spec() -> (&'static str, &'static str, &'static str) {
    (SHORTCUT_ID, "Toggle Ctrl Space", "CTRL+space")
}

/// Registers Ctrl+Space via `org.freedesktop.portal.GlobalShortcuts` when
/// available; otherwise logs once and parks cleanly with zero polling.
pub fn subscription() -> Subscription<()> {
    Subscription::run_with("portal-global-shortcuts", |_| {
        stream::channel(4, async |mut out: futures::channel::mpsc::Sender<()>| {
            let Ok(conn) = crate::bus::session().await else {
                return futures::future::pending().await;
            };
            let Ok(portal_owner) =
                crate::bus::name_owner(&conn, "org.freedesktop.portal.Desktop").await
            else {
                return futures::future::pending().await;
            };
            let Some(session_rand) = crate::host::hex_random::<8>() else {
                return futures::future::pending().await;
            };
            let session_token = format!("ctrl_space_gs_{session_rand}");
            let mut create_opts: HashMap<&str, Variant<'_>> = HashMap::new();
            create_opts.insert("session_handle_token", Variant::Str(session_token.into()));

            let created = crate::bus::portal(
                "org.freedesktop.portal.GlobalShortcuts",
                "CreateSession",
                |handle_token: String| {
                    let mut opts = create_opts.clone();
                    opts.insert("handle_token", Variant::Str(handle_token.into()));
                    (opts,)
                },
            )
            .await;

            let Ok(Some(results)) = created else {
                tracing::info!("GlobalShortcuts portal unavailable; use `ctrl-space --toggle`");
                return futures::future::pending().await;
            };
            let Some(session_handle) = results.get("session_handle").and_then(|v: &OwnedVariant| match &**v {
                Variant::Str(s) => Some(s.to_string()),
                Variant::ObjectPath(p) => Some(p.as_str().to_string()),
                _ => None,
            }) else {
                return futures::future::pending().await;
            };
            let Ok(session_path) = zbus::ObjectPath::try_from(session_handle.as_str()) else {
                return futures::future::pending().await;
            };

            let (id, desc, trigger) = shortcut_spec();
            let mut shortcut_opts: HashMap<&str, Variant<'_>> = HashMap::new();
            shortcut_opts.insert("description", Variant::Str(desc.into()));
            shortcut_opts.insert("preferred_trigger", Variant::Str(trigger.into()));
            let shortcuts = vec![(id, shortcut_opts)];

            let bind = crate::bus::portal(
                "org.freedesktop.portal.GlobalShortcuts",
                "BindShortcuts",
                |handle_token: String| {
                    let mut opts: HashMap<&str, Variant<'_>> = HashMap::new();
                    opts.insert("handle_token", Variant::Str(handle_token.into()));
                    (session_path.clone(), shortcuts.clone(), "", opts)
                },
            )
            .await;
            if !matches!(bind, Ok(Some(_))) {
                tracing::info!("GlobalShortcuts BindShortcuts declined or unavailable; use `ctrl-space --toggle`");
                return futures::future::pending().await;
            }

            let Ok(rule) = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface("org.freedesktop.portal.GlobalShortcuts")
                .member("Activated")
                .path("/org/freedesktop/portal/desktop")
                .sender(portal_owner.as_str())
                .build()
            else {
                return futures::future::pending().await;
            };
            let Ok(mut stream) =
                MessageStream::for_match_rule(rule, &conn, std::num::NonZero::new(8)).await
            else {
                return futures::future::pending().await;
            };
            while let Some(Ok(msg)) = stream.next().await {
                if let Ok((_session, shortcut_id, _ts, _opts)) = msg
                    .body()
                    .deserialize::<(
                        zbus::ObjectPath<'_>,
                        String,
                        u64,
                        HashMap<String, OwnedVariant>,
                    )>()
                    && shortcut_id == SHORTCUT_ID
                    && out.send(()).await.is_err()
                {
                    break;
                }
            }
            futures::future::pending().await
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_shortcut_spec() {
        let (id, desc, trigger) = shortcut_spec();
        assert_eq!(id, "toggle");
        assert!(!desc.is_empty());
        assert_eq!(trigger, "CTRL+space");
    }
}
