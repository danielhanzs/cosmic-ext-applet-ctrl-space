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
    Gsettings,
}

pub fn write_backend_for(desktop: Desktop, have: &dyn Fn(&str) -> bool) -> Option<DarkWriteBackend> {
    match desktop {
        Desktop::Cosmic => Some(DarkWriteBackend::Cosmic),
        Desktop::Kde if have("plasma-apply-colorscheme") => Some(DarkWriteBackend::Kde),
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
            write_backend_for(Desktop::Sway, &|p| p == "gsettings"),
            Some(DarkWriteBackend::Gsettings)
        );
        assert_eq!(write_backend_for(Desktop::Sway, &|_| false), None);
    }
}
