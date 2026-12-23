# Changelog

## 2.5.1 — 2026-12-23

- **Performance, 60 fps & lower resource usage.**
  - Cached all icon lookups (replaced 124 uncached `icon::from_name` calls with
    `icons::named`/`any`/`app_icon`, split symbolic/app caches for zero-alloc
    lookups, and cached `icons::battery`).
  - **3-level motion tuning:** **Full** animates every icon and ambient effect
    at smooth **60 fps**; **Calm** runs ambient motion at ~30 fps (quantized to
    24 fps) with only the hero weather icon animated; **Off** disables all
    animations.
  - Replaced layout-thrashing `.padding(...)` slide animations with `moved(...)`,
    converted `equalizer()` to a fixed-size canvas, fixed animated
    `Shadow::blur_radius` re-rasterization, and backed `sky::Curve` with
    `Arc<[f32]>`.
  - **Lower idle CPU & memory:** fixed eager task construction in `read_slow()`,
    added lightweight `audio::read_panel()` when the popup is closed (3 commands
    instead of 8), filtered `/AccessPoint/` D-Bus churn, slowed idle camera
    polling to 10 s and idle tick to 15 s, aligned `clock_seconds` to exact
    second boundaries, cached and downscaled MPRIS cover art to 96×96 RGBA,
    cleared thumbnail caches on popup close in panel mode, bounded notification
    icon cache, and added 30 s TTL + pre-filtering for recent files.
  - **Leaner runtime & binary:** capped Tokio worker pool (`TOKIO_WORKER_THREADS=2`),
    replaced the dedicated backlight polling thread with epoll `AsyncFd`,
    read `/proc/<pid>/comm` and avatars directly outside Flatpak, trimmed
    unused Tokio features, and enabled `codegen-units = 1` + `strip = "symbols"`
    (**53 MB → 37 MB**, **37 → 15 OS threads**, **VSZ 2.5 GB → 1.0 GB**).
- **Dependency updates.** Merged Dependabot bumps for `libc` (0.2.192),
  `tracing` (0.1.45), `zbus` (6.8.0), `libcosmic`/`iced` (`19129b6`),
  `actions/upload-artifact` (7.0.2), `actions/download-artifact` (8.0.2), and
  `actions/upload-pages-artifact` (5.0.1).

## 2.5.0 — 2026-12-22

- **Standalone Wayland desktop support (`--standalone`).** Outside COSMIC, Ctrl
  Space now runs as a single process with a StatusNotifierItem tray icon,
  `zwlr_layer_shell_v1` popup, D-Bus `BecomeMonitor` notifications,
  `GlobalShortcuts` portal support, and desktop widgets across any compatible
  Wayland compositor. Dedicated backends cover **KDE Plasma 6 (Wayland)**,
  **Sway**, **Hyprland**, **niri**, **Xfce 4.20+ (Wayland)**, **LXQt 2.x
  (Wayland)**, **Budgie (Wayland)**, **labwc**, and **river**; **Wayfire** and
  other wlroots compositors work automatically.
- **Automatic system icon theme & cross-DE fallbacks.** Outside COSMIC, Ctrl
  Space detects GTK4/GTK3, KDE (`kdeglobals`), and LXQt (`lxqt.conf`) icon
  themes automatically and adds a multi-candidate Breeze / Adwaita symbolic
  fallback chain plus a cached Adwaita symbolic safety net.
- **Multi-distro packaging & automated publishing.** Unified release workflow
  building `.deb`, `.rpm`, portable `.tar.gz`, and `.AppImage` with
  `SHA256SUMS.txt`, plus AUR (`ctrl-space` / `ctrl-space-bin`), Fedora COPR,
  openSUSE OBS, Nix flake (`flake.nix`), and Flathub auto-update metadata.
- **93% lower standalone idle CPU.** Shared tray D-Bus connection, 15 s idle
  tick interval, camera polling gated to open popup/pinned Island, and 60 Hz
  spinner cap.

## 2.4.6 — 2026-12-21

- **Ctrl+Space and the Super key open Ctrl Space again.** Since 2.2.4 a
  Ctrl Space starting next to a running one (a restart, a second panel)
  could take the panel's keyboard-shortcut name over and leave with it, and
  the shortcut then reached no one until the applet restarted. It now waits
  in line for the name instead. Likewise a second desktop-widgets daemon is
  turned away again rather than taking over from the first.

## 2.4.5 — 2026-12-21

- **A new icon.** A switch, a terminal tile and a space bar, in a bright
  terminal green, in the panel, the COSMIC Store and on the website.
- **The About page's hidden animation plays with it.** Click the icon five
  times quickly: the switch slides to and fro, the two tiles take turns being
  on, and the space bar is pressed.

## 2.4.4 — 2026-12-21

- **Notifications work in Fullscreen mode and on the desktop.** The fullscreen
  view and desktop widgets run in a separate process that couldn't share the
  panel's private notifications socket, so the card showed *All caught up* even
  when the panel had unread notifications (#33). The panel applet now mirrors
  live notifications over D-Bus and handles actions (open, dismiss, snooze,
  clear, mute) on their behalf.
- **Window thumbnails in Fullscreen mode.** The Windows card now captures live
  previews when opened in Fullscreen mode even if it isn't pinned to the
  desktop.
- **No duplicate background alerts.** Meeting, battery charge, AI usage,
  weather, and pollen alerts now fire only from the panel applet, not a second
  time from the desktop widgets process.

## 2.4.3 — 2026-12-19

- **The .deb is here.** 2.4.2's release went up without it; this one has it,
  and Ctrl Space's apt repository with it. Nothing else changed since 2.4.2.

## 2.4.2 — 2026-12-19

- **Clipboard history works in the Flatpak.** It used to stay empty there
  unless `wl-clipboard` was installed on the system, and nothing said so. It
  now reads the clipboard through the connection the panel gives Ctrl Space,
  with nothing to install. Where that isn't available either, the card says
  what's missing.
- **Ctrl Space as a .deb.** Each release now comes with a `.deb` for Pop!_OS
  24.04 and later; open it and the COSMIC Store installs it. It adds Ctrl
  Space's apt repository, so updates come with the system's and the Store
  shows Ctrl Space's page.
- **Desktop widgets need the .deb.** The Flatpak's sandbox can't place
  windows on the desktop, so there its Desktop settings page says so and the
  popup's widgets button is gone.

## 2.4.1 — 2026-12-18

- **Orbit is now Ctrl Space.** New name, new icon and a new website at
  [ctrlspace.dhanzs.dev](https://ctrlspace.dhanzs.dev/). The binary is
  `cosmic-ext-applet-ctrl-space` and the app ID
  `io.github.danielhanzs.CosmicExtAppletCtrlSpace`. Your settings move over the
  first time it starts; `./install.sh` also hands Orbit's place on the panel to
  Ctrl Space and removes Orbit's files.
- **Ctrl+Space opens the popup**, on by default. What the keys did before is
  kept, and comes back when it's turned off in the settings. This replaces the
  *Open with Super key* switch: if Orbit had the Super key, it gets back what
  it did before.
- Settings exported from Orbit still import; a Claude Code status line set up
  by Orbit keeps working.

## 2.4.0 — 2026-12-17

### Panel

- **Every panel icon is set on its own.** Each indicator (notifications, next
  meeting, camera, microphone, screen recording, pomodoro, VPN, Bluetooth, AI
  usage) has three states: *Off*, *When active*, or *Always shown*. Network,
  network speed, volume, battery, weather and the clock are simply on or off.
- **Tile icons are set one by one too**, replacing the single
  None / Active / All setting. A tile's icon can stand on the panel even when
  the tile is not on the controls card. Tiles you have not touched keep
  following the old setting, so nothing changes by itself after the update.
- **Always shown, faint while idle.** An icon set to always show keeps its
  place and dims while there is nothing to it, so the panel no longer shifts
  as icons come and go.
- **Order the icons by dragging them on the preview.** The panel preview in
  the settings is now the place to reorder: drag an icon to where it should
  stand. A *Default* button brings back Orbit's own order. This replaces the
  deprecated "clock in the middle" option.
- **Right-click an icon to open only its card or page.** Bluetooth, sound,
  calendar, weather, AI usage, the pomodoro and so on open alone under the
  icon, and close on a click outside. A left click still opens the whole
  popup; scrolling and middle click still change and mute the volume.
- **Right-click runs action tiles.** On a screenshot, workspaces, color picker
  or OCR icon, a right click does the thing at once.
- **AI usage on the panel without its card.** Set to *Always shown*, the meter
  is read and shown even if the card is not in use.
- The pomodoro on the panel now shows its icon beside the time left.
- If everything is turned off, Orbit's own icon stays, so there is still a
  button to open the popup with.

### Tasks

- **Groups and a tree.** Make groups, drag to-dos into them and under each
  other, and fold a group with a click.
- **Task lists as groups.** With more than one task list (Google, Nextcloud
  and others through Evolution Data Server), each list shows as a group by
  itself. Ticking a to-do off still writes back to its account.
- **Scrolls after a set number of rows.** The card keeps a fixed height and
  scrolls past the number of rows you choose (3 to 30, 8 by default).
- **Sorting.** By due date, newest, oldest or name, with a default you set.

### Settings

- The Panel page is shorter: the preview, one row leading to *Show on the
  panel* (its own page, with the preview on top), then the clock, icon spacing
  and grouping, alerts and the keyboard shortcut.
- The Tasks card has its own page: rows shown, default sort, lists as groups.
- New settings are found by the settings search.

### Fixes

- The fullscreen layout no longer runs into a top panel when a dock is
  present as well.
- A right-click popup no longer leaves cards unfolded in the full popup
  afterwards.
- A right click on an icon is ignored while a Wi-Fi password is being asked
  for.
- A task list's name from a remote account is capped in length.
- Hovering the tasks card no longer redraws it needlessly.

### Other

- All new strings are translated in all 76 languages.
- Website: a "New in 2.4" section with four clips.
- Dependencies: libcosmic and iced at `7990803`, tokio 1.54.2.

### Notes

- In a right-click popup, the keyboard (Esc, text fields) responds after a
  click inside it.
- Icons of tiles that are not on the controls card refresh some of their
  state (DNS, Game Mode, keyboard backlight) when the popup opens.
- User-made tiles and scenes do not run on a right click.

## 2.3.0 — 2026-12-14

### Fullscreen

- **Drawn on the GPU.** The fullscreen layout runs on a direct GPU (wgpu)
  layer-shell surface with the keyboard to itself, so opened with the Super
  key it is ready to type in at once.
- It opens on the monitor the panel is set to, when that is a single output.
- No dark backdrop and whole-screen blur any more: the cards are frosted on
  their own, as in the other layouts, which is lighter to draw.
- The GPU helper process exits after 30 seconds when no desktop widgets are
  pinned, and thumbnail caches that are no longer pinned are dropped on close.

### Sound

- **Volume up to 150%.** Overamplification for the output and the
  microphone, in step with the setting in COSMIC Settings, with a stop at
  100% on the sliders; the app mixer's streams follow it too.

### Search

- **All four arrow keys.** Left and right move through the results as well,
  and up and down follow the grid.

### Fixes

- Typing to search works straight after opening the popup with a click: the
  popup no longer asks for a grab, and the panel button opens on release.
- Smoother entrance: coarse blur rectangles while the cards come in, exact
  rounded corners once they have settled.
