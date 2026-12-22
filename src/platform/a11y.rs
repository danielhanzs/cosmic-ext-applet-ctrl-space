// SPDX-License-Identifier: GPL-3.0-only

//! Cross-desktop Orca screen reader toggle via AT-SPI `org.a11y.Status`.

#[cfg(test)]
use super::Desktop;

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yBackend {
    Cosmic,
    AtSpi,
}

#[cfg(test)]
pub fn backend_for(desktop: Desktop) -> A11yBackend {
    match desktop {
        Desktop::Cosmic => A11yBackend::Cosmic,
        _ => A11yBackend::AtSpi,
    }
}

pub async fn read_screen_reader() -> Option<bool> {
    let conn = crate::bus::session().await.ok()?;
    let reply = conn
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/status",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.a11y.Status", "ScreenReaderEnabled"),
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

pub async fn set_screen_reader(on: bool) {
    let Ok(conn) = crate::bus::session().await else {
        return;
    };
    _ = conn
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/status",
            Some("org.freedesktop.DBus.Properties"),
            "Set",
            &(
                "org.a11y.Status",
                "ScreenReaderEnabled",
                zbus::Variant::Bool(on),
            ),
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a11y_backend_selection() {
        assert_eq!(backend_for(Desktop::Cosmic), A11yBackend::Cosmic);
        assert_eq!(backend_for(Desktop::Kde), A11yBackend::AtSpi);
        assert_eq!(backend_for(Desktop::Sway), A11yBackend::AtSpi);
    }
}
