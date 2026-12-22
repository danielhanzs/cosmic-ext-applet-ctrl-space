// SPDX-License-Identifier: GPL-3.0-only

//! Screen brightness backend: COSMIC Settings Daemon on COSMIC,
//! sysfs + logind `Session.SetBrightness` elsewhere.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use cosmic::iced::{Subscription, stream};
use futures::SinkExt;

use super::{Desktop, env};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Brightness {
    Cosmic,
    Backlight { device: String },
    KdePowerDevil,
}

pub fn backend_for(desktop: Desktop, backlight: Option<String>) -> Option<Brightness> {
    if desktop == Desktop::Cosmic {
        return Some(Brightness::Cosmic);
    }
    if let Some(device) = backlight {
        return Some(Brightness::Backlight { device });
    }
    if desktop == Desktop::Kde {
        return Some(Brightness::KdePowerDevil);
    }
    None
}

fn type_rank(kind: &str) -> u8 {
    match kind.trim() {
        "raw" => 0,
        "platform" => 1,
        "firmware" => 2,
        _ => 3,
    }
}

fn pick_backlight_device(root: &Path) -> Option<String> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut best: Option<(u8, String)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let dir = entry.path();
        if !dir.join("max_brightness").is_file() || !dir.join("actual_brightness").is_file() {
            continue;
        }
        let kind = std::fs::read_to_string(dir.join("type")).unwrap_or_default();
        let rank = type_rank(&kind);
        if best.as_ref().is_none_or(|(r, n)| (rank, &name) < (*r, n)) {
            best = Some((rank, name));
        }
    }
    best.map(|(_, name)| name)
}

pub fn backend() -> Option<&'static Brightness> {
    static BACKEND: OnceLock<Option<Brightness>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let desktop = env().desktop;
            let bl = if desktop == Desktop::Cosmic {
                None
            } else {
                pick_backlight_device(Path::new("/sys/class/backlight"))
            };
            backend_for(desktop, bl)
        })
        .as_ref()
}

pub async fn read_kde_powerdevil() -> Option<f32> {
    let conn = crate::bus::session().await.ok()?;
    let max: i32 = conn
        .call_method(
            Some("org.kde.Solid.PowerManagement"),
            "/org/kde/Solid/PowerManagement/Actions/BrightnessControl",
            Some("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
            "brightnessMax",
            &(),
        )
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    if max <= 0 {
        return None;
    }
    let cur: i32 = conn
        .call_method(
            Some("org.kde.Solid.PowerManagement"),
            "/org/kde/Solid/PowerManagement/Actions/BrightnessControl",
            Some("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
            "brightness",
            &(),
        )
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    Some((cur as f32 / max as f32).clamp(0.0, 1.0))
}

pub async fn set_kde_powerdevil(level: f32) -> zbus::Result<()> {
    let conn = crate::bus::session().await?;
    let max: i32 = conn
        .call_method(
            Some("org.kde.Solid.PowerManagement"),
            "/org/kde/Solid/PowerManagement/Actions/BrightnessControl",
            Some("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
            "brightnessMax",
            &(),
        )
        .await?
        .body()
        .deserialize()?;
    if max <= 0 {
        return Ok(());
    }
    let val = (level.clamp(0.0, 1.0) * max as f32).round().max(1.0) as i32;
    conn.call_method(
        Some("org.kde.Solid.PowerManagement"),
        "/org/kde/Solid/PowerManagement/Actions/BrightnessControl",
        Some("org.kde.Solid.PowerManagement.Actions.BrightnessControl"),
        "setBrightness",
        &(val,),
    )
    .await
    .map(drop)
}

pub fn read_backlight(dir: &Path) -> Option<f32> {
    let max: f32 = std::fs::read_to_string(dir.join("max_brightness"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if max <= 0.0 {
        return None;
    }
    let actual: f32 = std::fs::read_to_string(dir.join("actual_brightness"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some((actual / max).clamp(0.0, 1.0))
}

pub fn read_device(device: &str) -> Option<f32> {
    read_backlight(&Path::new("/sys/class/backlight").join(device))
}

pub async fn set_backlight(device: &str, level: f32) -> zbus::Result<()> {
    let dir = PathBuf::from("/sys/class/backlight").join(device);
    let max: f32 = std::fs::read_to_string(dir.join("max_brightness"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0.0);
    if max <= 0.0 {
        return Ok(());
    }
    let value = (level.clamp(0.0, 1.0) * max).round().max(1.0) as u32;
    let conn = crate::bus::system().await?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1/session/auto",
        Some("org.freedesktop.login1.Session"),
        "SetBrightness",
        &("backlight", device, value),
    )
    .await
    .map(drop)
}

/// Watches `/sys/class/backlight/<device>/actual_brightness` via `poll(POLLPRI | POLLERR)`.
/// Event-driven via kernel `sysfs_notify`; no timer polling.
pub fn backlight_changes(device: &str) -> Subscription<()> {
    let device = device.to_string();
    Subscription::run_with(format!("backlight-{device}"), move |id| {
        let device = id.trim_start_matches("backlight-").to_string();
        stream::channel(4, move |mut out: futures::channel::mpsc::Sender<()>| async move {
            let (tx, mut rx) = tokio::sync::mpsc::channel::<()>(4);
            std::thread::Builder::new()
                .name("ctrl-space-backlight".into())
                .spawn(move || {
                    use std::os::fd::AsRawFd;
                    let path = Path::new("/sys/class/backlight")
                        .join(&device)
                        .join("actual_brightness");
                    let Ok(file) = std::fs::File::open(&path) else {
                        return;
                    };
                    let fd = file.as_raw_fd();
                    // Initial read clears any pending sysfs notify state.
                    let mut buf = [0u8; 32];
                    let _ = unsafe { libc::pread(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
                    let mut pfd = libc::pollfd {
                        fd,
                        events: libc::POLLPRI | libc::POLLERR,
                        revents: 0,
                    };
                    loop {
                        let rc = unsafe { libc::poll(&mut pfd, 1, -1) };
                        if rc < 0 {
                            let err = std::io::Error::last_os_error();
                            if err.kind() == std::io::ErrorKind::Interrupted {
                                continue;
                            }
                            break;
                        }
                        if rc > 0 {
                            let _ = unsafe { libc::pread(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
                            if tx.blocking_send(()).is_err() {
                                break;
                            }
                        }
                    }
                })
                .ok();
            while rx.recv().await.is_some() {
                if out.send(()).await.is_err() {
                    break;
                }
            }
            futures::future::pending::<()>().await;
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sysfs_backlight() {
        let dir = std::env::temp_dir().join(format!("ctrl-space-bl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("max_brightness"), "200\n").unwrap();
        std::fs::write(dir.join("actual_brightness"), "50\n").unwrap();
        assert_eq!(read_backlight(&dir), Some(0.25));
        std::fs::write(dir.join("max_brightness"), "0\n").unwrap();
        assert_eq!(read_backlight(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kde_falls_back_to_powerdevil_without_backlight() {
        assert_eq!(backend_for(Desktop::Cosmic, None), Some(Brightness::Cosmic));
        assert_eq!(
            backend_for(Desktop::Kde, None),
            Some(Brightness::KdePowerDevil)
        );
        assert_eq!(
            backend_for(Desktop::Kde, Some("intel_backlight".into())),
            Some(Brightness::Backlight {
                device: "intel_backlight".into()
            })
        );
        assert_eq!(backend_for(Desktop::Sway, None), None);
    }
}
