// SPDX-License-Identifier: GPL-3.0-only

//! Desktop widgets daemon (`--widgets`), stack edge-snapping, and D-Bus control.

use std::process::{Command as ProcessCommand, Stdio};

use cosmic::app;
use cosmic::iced::platform_specific::shell::commands::layer_surface::Layer;
use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, StreamExt, channel::mpsc};

use crate::config::WidgetLayer;
use crate::notifications::{self, Notification};

const NAME: &str = "io.github.danielhanzs.CosmicExtAppletCtrlSpace.Widgets";
const PATH: &str = "/io/github/danielhanzs/CosmicExtAppletCtrlSpace/Widgets";
pub const SNAP_THRESHOLD: i32 = 18;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    ToggleEdit,
    ToggleFullscreen(bool),
    CloseFullscreen,
    Sync,
    PopupOpen(bool),
    Notifications(Vec<Notification>),
}

/// Signals emitted by the `--widgets` daemon and heard by the panel applet,
/// which owns the private `COSMIC_NOTIFICATIONS` socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppletEvent {
    NotificationsWanted,
    NotificationCommand { kind: String, key: u64, arg: String },
}

struct WidgetsService {
    tx: mpsc::Sender<Command>,
}

#[zbus::interface(name = "io.github.danielhanzs.CosmicExtAppletCtrlSpace.Widgets")]
impl WidgetsService {
    async fn toggle_edit(&mut self) {
        _ = self.tx.try_send(Command::ToggleEdit);
    }

    async fn toggle_fullscreen(&mut self, keyed: bool) {
        _ = self.tx.try_send(Command::ToggleFullscreen(keyed));
    }

    async fn close_fullscreen(&mut self) {
        _ = self.tx.try_send(Command::CloseFullscreen);
    }

    async fn sync(&mut self) {
        _ = self.tx.try_send(Command::Sync);
    }

    async fn set_popup_open(&mut self, open: bool) {
        _ = self.tx.try_send(Command::PopupOpen(open));
    }

    async fn set_notifications(&mut self, json: String) {
        if let Some(list) = notifications::decode_sync(&json) {
            _ = self.tx.try_send(Command::Notifications(list));
        }
    }

    async fn ping(&self) -> bool {
        true
    }
}

pub fn to_wlr_layer(layer: WidgetLayer) -> Layer {
    match layer {
        WidgetLayer::Bottom => Layer::Bottom,
        WidgetLayer::Top => Layer::Top,
        WidgetLayer::Overlay => Layer::Overlay,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SafeInsets {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

/// Computes non-autohide COSMIC panel/dock insets for `output_name` from an
/// already-loaded `CosmicPanelContainerConfig`.
pub fn panel_insets_from(
    panels: &cosmic::applet::cosmic_panel_config::CosmicPanelContainerConfig,
    output_name: &str,
) -> SafeInsets {
    use cosmic::applet::cosmic_panel_config::PanelAnchor;
    let configs: Vec<_> = if output_name.is_empty() {
        panels.config_list.iter().collect()
    } else {
        panels.configs_for_output(output_name)
    };
    let mut insets = SafeInsets::default();
    for p in configs {
        if p.autohide_enabled() {
            continue;
        }
        let thickness = (2 * p.padding_override.unwrap_or(4)
            + p.size.get_applet_icon_size_with_padding(false)
            + p.get_effective_anchor_gap()) as i32;
        match p.anchor {
            PanelAnchor::Top => insets.top += thickness,
            PanelAnchor::Bottom => insets.bottom += thickness,
            PanelAnchor::Left => insets.left += thickness,
            PanelAnchor::Right => insets.right += thickness,
        }
    }
    insets
}

/// Reads enabled non-autohide COSMIC panels/docks for the active output.
pub fn read_panel_insets(output_name: &str) -> SafeInsets {
    let panels = cosmic::applet::cosmic_panel_config::CosmicPanelContainerConfig::load()
        .unwrap_or_else(|(_, partial)| partial);
    panel_insets_from(&panels, output_name)
}

/// Returns the single fixed monitor connector hosting Ctrl Space's panel (or all
/// panels if Ctrl Space isn't listed), or `None` when panels span multiple/all
/// outputs so the active monitor should be used instead.
pub fn fullscreen_output_from(
    panels: &cosmic::applet::cosmic_panel_config::CosmicPanelContainerConfig,
) -> Option<String> {
    use cosmic::applet::cosmic_panel_config::{CosmicPanelConfig, CosmicPanelOuput};
    let has_ctrl_space = |p: &&CosmicPanelConfig| {
        p.plugins_center.as_ref().is_some_and(|v| v.iter().any(|id| id == crate::APP_ID))
            || p.plugins_wings
                .as_ref()
                .is_some_and(|(a, b)| a.iter().chain(b.iter()).any(|id| id == crate::APP_ID))
    };
    let ctrl_space_panels: Vec<_> = panels.config_list.iter().filter(has_ctrl_space).collect();
    let candidates = if ctrl_space_panels.is_empty() {
        panels.config_list.iter().collect()
    } else {
        ctrl_space_panels
    };
    let mut pinned: Option<&str> = None;
    for p in candidates {
        match &p.output {
            CosmicPanelOuput::Name(name) if !name.is_empty() => match pinned {
                None => pinned = Some(name.as_str()),
                Some(prev) if prev == name => {}
                Some(_) => return None,
            },
            CosmicPanelOuput::All | CosmicPanelOuput::Active => return None,
            _ => {}
        }
    }
    pinned.map(str::to_string)
}

/// Preferred output connector for fullscreen mode, or `None` for the active output.
pub fn fullscreen_output_name() -> Option<String> {
    let panels = cosmic::applet::cosmic_panel_config::CosmicPanelContainerConfig::load()
        .unwrap_or_else(|(_, partial)| partial);
    fullscreen_output_from(&panels)
}

/// Clamps a stack's `(x, y)` inside the COSMIC safe work area with uniform `gap` edge inset.
pub fn clamp_stack_pos(
    screen: (u32, u32),
    insets: SafeInsets,
    gap: u16,
    width: u32,
    x: i32,
    y: i32,
) -> (i32, i32) {
    let sw = screen.0.max(640) as i32;
    let sh = screen.1.max(480) as i32;
    let g = gap as i32;
    let min_x = insets.left + g;
    let min_y = insets.top + g;
    let max_x = (sw - insets.right - width as i32 - g).max(min_x);
    let max_y = (sh - insets.bottom - 80 - g).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

/// The candidate nearest `v` within the snap threshold (the first of equals), or `v`.
fn snap_axis(v: i32, cands: impl IntoIterator<Item = i32>) -> i32 {
    cands
        .into_iter()
        .filter(|c| (v - c).abs() <= SNAP_THRESHOLD)
        .min_by_key(|c| (v - c).abs())
        .unwrap_or(v)
}

/// Magnetically snaps a stack's `(x, y)` to safe work-area edges (at `gap` inset) or sibling stacks.
pub fn snap_stack_pos(
    screen: (u32, u32),
    insets: SafeInsets,
    gap: u16,
    width: u32,
    x: i32,
    y: i32,
    others: &[(i32, i32, u32)],
) -> (i32, i32) {
    let sw = screen.0.max(640) as i32;
    let g = gap as i32;
    let w = width as i32;
    let left_edge = insets.left + g;
    let right_edge = (sw - insets.right - w - g).max(left_edge);
    let top_edge = insets.top + g;

    let sx = snap_axis(
        x,
        [left_edge, right_edge]
            .into_iter()
            .chain(others.iter().flat_map(|&(ox, _, ow)| [ox, ox + ow as i32 + g, ox - w - g])),
    );
    let sy = snap_axis(y, std::iter::once(top_edge).chain(others.iter().map(|&(_, oy, _)| oy)));

    clamp_stack_pos(screen, insets, gap, width, sx, sy)
}

/// Name flags for the widgets D-Bus service:
/// - Standalone mode queues for the name without taking it (so COSMIC's applet
///   widgets daemon and `--standalone` can coexist while testing/measuring).
/// - Dedicated `--widgets` daemon fails with `NameTaken` instead of queueing.
pub fn name_flags_for(standalone: bool) -> zbus::fdo::RequestNameFlags {
    if standalone {
        zbus::fdo::RequestNameFlags::empty()
    } else {
        zbus::fdo::RequestNameFlags::DO_NOT_QUEUE
    }
}

/// Refused while another daemon has it (zbus 6's default would take it).
#[cfg(test)]
fn name_flags() -> zbus::fdo::RequestNameFlags {
    name_flags_for(false)
}

#[cfg(test)]
static SPAWNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
pub fn spawned_for_test() -> bool {
    SPAWNED.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn subscription(standalone: bool) -> Subscription<Command> {
    Subscription::run_with(standalone, |&standalone| {
        stream::channel(8, async move |mut out: mpsc::Sender<Command>| {
            let (tx, mut rx) = mpsc::channel(8);
            let served = async {
                let bus = crate::bus::session().await?;
                bus.object_server().at(PATH, WidgetsService { tx }).await?;
                bus.request_name_with_flags(NAME, name_flags_for(standalone)).await?;
                zbus::Result::Ok(())
            }
            .await;
            match served {
                Ok(()) if !standalone => {
                    if let Ok(bus) = crate::bus::session().await {
                        _ = bus
                            .emit_signal(None::<zbus::names::BusName<'_>>, PATH, NAME, "NotificationsWanted", &())
                            .await;
                    }
                }
                Ok(()) => {}
                // Started while another was starting: one daemon draws the widgets, not two.
                Err(zbus::Error::NameTaken) if !standalone => std::process::exit(0),
                Err(err) => tracing::warn!("desktop widgets bus unavailable: {err}"),
            }
            while let Some(cmd) = rx.next().await {
                _ = out.send(cmd).await;
            }
            futures::future::pending().await
        })
    })
}

/// Subscription for the panel applet to hear notification sync requests and
/// forwarded user actions from the `--widgets` daemon.
pub fn applet_subscription() -> Subscription<AppletEvent> {
    Subscription::run_with("widgets-applet", |_| {
        stream::channel(32, async |mut out| {
            let Ok(bus) = crate::bus::session().await else {
                return futures::future::pending().await;
            };
            let Ok(rule) = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface(NAME)
                .path(PATH)
                .build()
            else {
                return futures::future::pending().await;
            };
            let Ok(mut stream) =
                zbus::MessageStream::for_match_rule(rule, &bus, std::num::NonZero::new(32)).await
            else {
                return futures::future::pending().await;
            };
            while let Some(Ok(msg)) = stream.next().await {
                let header = msg.header();
                let event = match header.member().map(|m| m.as_str()) {
                    Some("NotificationsWanted") => Some(AppletEvent::NotificationsWanted),
                    Some("NotificationCommand") => msg
                        .body()
                        .deserialize::<(String, u64, String)>()
                        .ok()
                        .map(|(kind, key, arg)| AppletEvent::NotificationCommand { kind, key, arg }),
                    _ => None,
                };
                if let Some(event) = event {
                    if out.send(event).await.is_err() {
                        return;
                    }
                }
            }
            futures::future::pending().await
        })
    })
}

/// One call to the daemon, waited for 600 ms at most: whether it answered.
fn try_call<B: zbus::zvariant::Type + serde::Serialize>(method: &str, body: &B) -> bool {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return false;
    };
    rt.block_on(async {
        let call = async {
            let bus = zbus::Connection::session().await?;
            bus.call_method(Some(NAME), PATH, Some(NAME), method, body).await?;
            zbus::Result::Ok(())
        };
        matches!(tokio::time::timeout(std::time::Duration::from_millis(600), call).await, Ok(Ok(())))
    })
}

/// Tells the `--widgets` daemon whether the applet's panel popup is currently open,
/// reusing Ctrl Space's shared session D-Bus connection without spawning a thread/runtime.
pub async fn send_popup_open(open: bool) {
    let call = async {
        let bus = crate::bus::session().await?;
        bus.call_method(Some(NAME), PATH, Some(NAME), "SetPopupOpen", &(open,)).await?;
        zbus::Result::Ok(())
    };
    _ = tokio::time::timeout(std::time::Duration::from_millis(600), call).await;
}

/// Mirrors the panel applet's live notifications snapshot to the `--widgets` daemon.
pub async fn send_notifications(json: String) {
    let call = async {
        let bus = crate::bus::session().await?;
        bus.call_method(Some(NAME), PATH, Some(NAME), "SetNotifications", &(json,)).await?;
        zbus::Result::Ok(())
    };
    _ = tokio::time::timeout(std::time::Duration::from_millis(600), call).await;
}

/// Forwards a notification action from the `--widgets` daemon back to the panel applet.
pub async fn emit_notification_command(kind: &'static str, key: u64, arg: String) {
    if let Ok(bus) = crate::bus::session().await {
        _ = bus
            .emit_signal(
                None::<zbus::names::BusName<'_>>,
                PATH,
                NAME,
                "NotificationCommand",
                &(kind, key, arg),
            )
            .await;
    }
}

fn spawn_daemon(open_edit: bool, open_fullscreen: bool, keyed: bool) {
    #[cfg(test)]
    SPAWNED.store(true, std::sync::atomic::Ordering::SeqCst);
    let Ok(exe) = std::env::current_exe() else {
        tracing::warn!("cannot determine current executable to launch widgets daemon");
        return;
    };
    let mut cmd = ProcessCommand::new(exe);
    cmd.env_remove("WAYLAND_SOCKET");
    // The applet's own connection to the compositor (see `workspaces::run`):
    // two processes on one would end it for both.
    cmd.env_remove("X_PRIVILEGED_WAYLAND_SOCKET");
    // Private p2p socket owned exclusively by the panel applet; notifications
    // are mirrored over D-Bus instead.
    cmd.env_remove("COSMIC_NOTIFICATIONS");
    // The applet runs under forced tiny-skia inside cosmic-panel, but --widgets
    // talks directly to the compositor and needs full GPU rendering (`wgpu`).
    if crate::FORCED_TINY_SKIA.load(std::sync::atomic::Ordering::Relaxed) {
        cmd.env_remove("ICED_BACKEND");
    }
    cmd.arg("--widgets");
    if open_edit {
        cmd.arg("--edit");
    }
    if open_fullscreen {
        cmd.arg("--fullscreen");
    }
    if keyed {
        cmd.arg("--keyed");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Err(err) = cmd.spawn() {
        tracing::warn!("failed to spawn desktop widgets daemon: {err}");
    }
}

/// Ensures the `--widgets` daemon is running; if `open_edit` is true, asks it to toggle the editor.
pub fn ensure_running(open_edit: bool) {
    // Its windows couldn't be placed: a Flatpak's own Wayland socket has no
    // layer shell, and the panel's privileged one is the applet's alone.
    if crate::host::in_flatpak() {
        return;
    }
    std::thread::spawn(move || {
        if !try_call(if open_edit { "ToggleEdit" } else { "Ping" }, &()) {
            spawn_daemon(open_edit, false, false);
        }
    });
}

/// Toggles the GPU fullscreen layer-shell popup on the `--widgets` daemon,
/// spawning the daemon if it isn't running yet.
pub async fn toggle_fullscreen(keyed: bool) {
    let call = async {
        let bus = crate::bus::session().await?;
        bus.call_method(Some(NAME), PATH, Some(NAME), "ToggleFullscreen", &(keyed,)).await?;
        zbus::Result::Ok(())
    };
    if !matches!(tokio::time::timeout(std::time::Duration::from_millis(600), call).await, Ok(Ok(()))) {
        spawn_daemon(false, true, keyed);
    }
}

/// Puts the daemon's full screen popup away, if it's up: no daemon, nothing to close.
pub async fn close_fullscreen() {
    let call = async {
        let bus = crate::bus::session().await?;
        bus.call_method(Some(NAME), PATH, Some(NAME), "CloseFullscreen", &()).await?;
        zbus::Result::Ok(())
    };
    _ = tokio::time::timeout(std::time::Duration::from_millis(600), call).await;
}

/// Entrypoint for `--widgets` (and optional `--edit` / `--fullscreen` / `--keyed`).
pub fn run_or_signal(open_edit: bool, open_fullscreen: bool, keyed: bool) -> cosmic::iced::Result {
    if open_edit {
        if try_call("ToggleEdit", &()) {
            return Ok(());
        }
    } else if open_fullscreen {
        if try_call("ToggleFullscreen", &(keyed,)) {
            return Ok(());
        }
    } else if try_call("Sync", &()) {
        return Ok(());
    }

    let settings = app::Settings::default()
        .no_main_window(true)
        .is_daemon(true)
        .exit_on_close(false)
        .transparent(true)
        .client_decorations(false);

    app::run::<crate::app::App>(
        settings,
        crate::app::Flags::Widgets {
            open_edit,
            open_fullscreen,
            keyed,
        },
    )
}

/// Entrypoint for `--standalone`: tray icon + layer-shell popup outside COSMIC.
pub fn run_standalone() -> cosmic::iced::Result {
    if !crate::platform::env().layer_shell() {
        let msg = crate::i18n::T.standalone_unsupported;
        eprintln!("{msg}");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok();
        if let Some(rt) = rt {
            rt.block_on(async {
                _ = crate::desktop::notify("Ctrl Space".into(), msg.to_string()).await;
            });
        }
        std::process::exit(1);
    }
    if crate::shortcut::send() == 0 {
        return Ok(());
    }
    let settings = app::Settings::default()
        .no_main_window(true)
        .is_daemon(true)
        .exit_on_close(false)
        .transparent(true)
        .client_decorations(false);
    app::run::<crate::app::App>(settings, crate::app::Flags::Standalone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_owner_waits() {
        assert!(!name_flags_for(true).contains(zbus::fdo::RequestNameFlags::DO_NOT_QUEUE));
    }

    #[tokio::test]
    async fn a_second_widgets_daemon_is_refused_the_name() {
        let Some(bus) = crate::bus::PrivateBus::start() else { return };
        let first = bus.connect().await;
        let second = bus.connect().await;
        first.request_name_with_flags(NAME, name_flags()).await.unwrap();
        assert!(matches!(second.request_name_with_flags(NAME, name_flags()).await, Err(zbus::Error::NameTaken)));
        let dbus = zbus::fdo::DBusProxy::new(&second).await.unwrap();
        let owner = dbus.get_name_owner(NAME.try_into().unwrap()).await.unwrap();
        assert_eq!(Some(owner.as_str()), first.unique_name().map(|n| n.as_str()));
    }

    #[test]
    fn snap_and_clamp_stack_edges_and_neighbors() {
        let screen = (3440, 1440);
        let insets = SafeInsets {
            top: 36,
            bottom: 44,
            left: 60,
            right: 0,
        };
        let gap = 8;
        let w = 380;

        // Snaps to left & top safe edges within SNAP_THRESHOLD.
        assert_eq!(snap_stack_pos(screen, insets, gap, w, 78, 52, &[]), (68, 44));

        // Snaps to right edge at exact gap inset.
        let right = 3440 - 380 - 8;
        assert_eq!(snap_stack_pos(screen, insets, gap, w, right - 10, 48, &[]), (right, 44));

        // Snaps right beside another stack with exact `gap` spacing.
        let neighbor = (right, 44, 380);
        assert_eq!(
            snap_stack_pos(screen, insets, gap, w, right - 380 - 8 + 12, 50, &[neighbor]),
            (right - 380 - 8, 44)
        );

        // Out-of-bounds values clamp strictly inside safe area (respecting Bottom panel).
        assert_eq!(
            clamp_stack_pos(screen, insets, gap, w, -50, 2000),
            (68, 1440 - 44 - 80 - 8)
        );
    }

    #[test]
    fn fullscreen_output_prefers_ctrl_space_panel_single_monitor() {
        use cosmic::applet::cosmic_panel_config::{
            CosmicPanelConfig, CosmicPanelContainerConfig, CosmicPanelOuput,
        };
        let mut panel = CosmicPanelConfig::default();
        panel.name = "Panel".into();
        panel.output = CosmicPanelOuput::Name("HDMI-A-1".into());
        panel.plugins_wings = Some((vec![], vec![crate::APP_ID.into()]));

        let mut dock = CosmicPanelConfig::default();
        dock.name = "Dock".into();
        dock.output = CosmicPanelOuput::All;

        // Ctrl Space is on a panel fixed to HDMI-A-1 (even though Dock is on All) -> HDMI-A-1.
        let cfg = CosmicPanelContainerConfig {
            config_list: vec![panel.clone(), dock.clone()],
        };
        assert_eq!(fullscreen_output_from(&cfg).as_deref(), Some("HDMI-A-1"));

        // Ctrl Space's panel spans All outputs -> None (use active monitor).
        let mut all_panel = panel.clone();
        all_panel.output = CosmicPanelOuput::All;
        let cfg_all = CosmicPanelContainerConfig {
            config_list: vec![all_panel, dock],
        };
        assert_eq!(fullscreen_output_from(&cfg_all), None);
    }
}
