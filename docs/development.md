# Developing Ctrl Space

## Building and testing

```sh
cargo build --release
cargo test
./install.sh            # installs into ~/.local
sudo ./install.sh /usr  # or system wide
```

Rust 1.93 or newer is needed, as libcosmic asks.

Among the tests, `src/app/smoke.rs` and `src/settings/smoke.rs` build and
draw every view with no display, in the software renderer the panel runs the
applet with: each card (and the moves of its demo), page, layout, tile style,
the panel's button, the desktop's stacks and their editor, every page of the
settings window. A view that an update of libcosmic or iced breaks panics
there. To look at what they draw, keep the pictures:

```sh
CTRL_SPACE_SHOTS=/tmp/ctrl-space-shots cargo test smoke
```

A test is a preview (see Screenshots below): what it shows is made up, the
settings are the defaults, and nothing of yours is read, started or saved.

## Where things are

| File | What it does |
|------|--------------|
| `src/app.rs` | the applet: its state and messages, the panel button, popup layouts, tiles |
| `src/app/cards.rs` | the popup's cards |
| `src/app/desktop_widgets.rs` | desktop widget stack surfaces, GPU `StackBoard` layout editor and layer reconciliation |
| `src/app/pages.rs` | the pages behind the tiles' arrows, the password prompt |
| `src/app/search.rs` | popup search, accented folding, and settings hits |
| `src/settings.rs` | the settings window: its pages, categorized card picker, profiles, desktop widgets, scenes and export/import |
| `src/profiles.rs` | built-in starter layouts and saved Popup/Desktop profiles |
| `src/recent_files.rs` | strictly offline recent user files scanner (XDG user dirs and `recently-used.xbel`) |
| `src/widgets.rs` | `--widgets` desktop daemon entrypoint, D-Bus IPC, COSMIC panel/dock safe insets and edge snapping |
| `src/calc.rs` | inline calculator, base conversion, and unit converter in popup search |
| `src/autoscene.rs` | automatic scene trigger evaluation (time, camera, meetings, battery, Wi-Fi) |
| `src/alarms.rs` | named timers, daily/weekday alarms, and next-ring calculation |
| `src/checklist.rs` | note checklist parsing, completion counts, and toggling |
| `src/script.rs` | custom script card command execution and JSON/text parsing |
| `src/capture.rs` | screen recording (`gpu-screen-recorder`) and color picker |
| `src/phone.rs` | KDE Connect phone status, battery, ringing, and notifications |
| `src/air.rs` | Open-Meteo air quality and pollen readings and alerts |
| `src/weather_alerts.rs` | upcoming precipitation, hail, and ice weather alerts |
| `src/moon.rs` | moon phase calculation and illumination |
| `src/sky.rs`, `src/tilefx.rs`, `src/flourish.rs` | animated card backdrops, tile ripple effects, and visual flourishes |
| `src/shift.rs`, `src/shortcut.rs` | layout-preserving slide animation widget; `--toggle` IPC |
| `src/sys.rs` | NetworkManager (incl. DNS, details, hotspot), BlueZ, UPower, power profiles, brightness, drives, the user, change signals |
| `src/agent.rs` | NetworkManager secret agent and keyring access |
| `src/audio.rs` | volume, outputs, microphone and camera use |
| `src/media.rs` | MPRIS player, cover art, seeking |
| `src/calendar.rs` | Evolution Data Server events, adding events |
| `src/tasks.rs` | Evolution Data Server to-dos |
| `src/weather.rs` | Open-Meteo weather and place search |
| `src/notifications.rs` | the notification center's feed and history |
| `src/system.rs` | processor, memory and network use |
| `src/ddc.rs` | external monitors' brightness over DDC/CI |
| `src/displays.rs` | displays through cosmic-randr |
| `src/usage.rs` | the AI coding assistants' usage limits (Claude Code, Codex, Antigravity), their forecast and history |
| `src/frost.rs` | the popup's blur asked for behind its surfaces only |
| `src/dev.rs` | SSH hosts, listening ports, the busiest processes, libvirt's machines |
| `src/services.rs` | systemd's services through systemctl, and their journal |
| `src/docker.rs` | Docker's Compose stacks and containers, their logs and shells |
| `src/keyboard.rs` | the keyboard layouts set, and their names |
| `src/workspaces.rs` | tiling and the keyboard layout in use, from the compositor |
| `src/desktop.rs` | accessibility, touchpad, keep awake, tiling, Game Mode, notifications sent |
| `src/pomodoro.rs` | the pomodoro timer |
| `src/updates.rs` | counting updates |
| `src/config.rs` | saved preferences, your tiles and note, COSMIC settings |
| `src/check.rs` | `--check`: what Ctrl Space finds on this system |
| `src/headless.rs` | tests only: a view drawn with no display, and its picture |
| `src/i18n.rs` | loading translations, date formats |
| `src/icons.rs`, `src/style.rs` | drawn icons and QR codes; tile and button styles |
| `src/swipe.rs` | lets sideways swipes reach sideways lists inside the popup |
| `src/host.rs`, `src/bus.rs` | host programs and files (from a Flatpak too); shared D-Bus connections |
| `src/platform/` | desktop & Wayland global detection (`env`), capability gating (`caps`), desktop command factory (`commands`), keyboard layouts (`keyboard`), displays (`displays`), DND (`dnd`), sysfs/logind brightness (`brightness`), portal color scheme & dark write (`theme`), GlobalShortcuts portal (`shortcuts`), and standalone popup placement (`placement`) |
| `src/tray.rs` | StatusNotifierItem tray icon and `com.canonical.dbusmenu` menu for `--standalone` |
| `i18n/<language>/cosmic_ext_applet_ctrl_space.ftl` | the words, one file per language |

Ctrl Space listens to NetworkManager, BlueZ, UPower, power-profiles-daemon,
PipeWire, the compositor and COSMIC's own settings, so changes made anywhere
else show up at once.

Connections whose password is stored "for this user only" (agent-owned) can
only connect while a NetworkManager secret agent answers for them. COSMIC
Settings is one, but only while it's open. Ctrl Space registers as a secret agent
itself: it looks the password up in the keyring (Secret Service), unlocking it
with the keyring's own dialog if needed, and otherwise asks in the popup. Only
NetworkManager itself may ask Ctrl Space for secrets; other callers are refused.

## Flatpak

```sh
flatpak install --user flathub org.flatpak.Builder org.freedesktop.Sdk//25.08 \
    org.freedesktop.Sdk.Extension.rust-stable//25.08 com.system76.Cosmic.BaseApp//stable
flatpak run org.flatpak.Builder --user --install --force-clean \
    flatpak/build flatpak/local.json
```

`flatpak/local.json` builds the working tree, fetching crates as it builds.
`flatpak/io.github.danielhanzs.CosmicExtAppletCtrlSpace.json` is the manifest
for the COSMIC Flatpak repository: it builds the release tag offline, from
`flatpak/cargo-sources.json`, which `flatpak/generate-sources.sh` makes from
`Cargo.lock`.

In the sandbox Ctrl Space runs `wpctl`, `pactl`, `curl`, `cosmic-randr`,
`ddcutil`, `cosmic-settings`… on the host through `flatpak-spawn --host`,
as COSMIC applets in Flatpak do.

## Debian package

```sh
scripts/build-deb.sh    # -> target/debian/cosmic-ext-applet-ctrl-space_<version>_<arch>.deb
```

It asks for the glibc of the system it was built on, or newer. A release's
.deb is built on Ubuntu 24.04 by `.github/workflows/deb.yml` when its tag is
pushed, so that it installs on Pop!_OS 24.04 too, and attached to the GitHub
release.

## apt repository

`.github/workflows/pages.yml` puts the last three releases' .debs together
as an apt repository at https://ctrlspace.dhanzs.dev/apt/
(`scripts/build-apt-repo.sh`), with the AppStream data COSMIC Store lists
it from, and signs it. The .deb brings `data/apt/ctrl-space.sources` and the
public key, so once it's installed, updates come through apt and the Store.

The signing key, made once (keep `~/ctrl-space-apt-private.asc` somewhere safe and offline, then delete it:
without it, everyone who installed the .deb would need a new key):

```sh
export GNUPGHOME=$(mktemp -d)
gpg --batch --passphrase '' --quick-gen-key "Ctrl Space apt repository" ed25519 sign never
gpg --armor --export > data/apt/ctrl-space.asc
gpg --armor --export-secret-keys > ~/ctrl-space-apt-private.asc
gh secret set APT_SIGNING_KEY < ~/ctrl-space-apt-private.asc
rm -r "$GNUPGHOME"
```

Then commit `data/apt/ctrl-space.asc`. Without the secret the site goes up
without `apt/`; without the public key the release workflow stops.

To try it from a checkout (with `appstream-compose` and `apt-utils`
installed, and a key in your keyring):

```sh
scripts/build-apt-repo.sh target/debian /tmp/apt-repo <fingerprint>
```

## Debug logging

Set `RUST_LOG=cosmic_ext_applet_ctrl_space=debug` in the environment the panel
starts with, then follow the log:

```sh
journalctl --user -f | grep CosmicExtAppletCtrlSpace
```

## Screenshots

`CTRL_SPACE_PREVIEW` starts Ctrl Space with its popup open by itself, set for that run
only (nothing is saved), framed in magenta to cut it out of a screenshot:

```sh
LC_ALL=en_GB.UTF-8 CTRL_SPACE_PREVIEW=dropdown,islands,calendar,weather ./target/release/cosmic-ext-applet-ctrl-space
```

Nothing of your own shows in a preview (its screenshots go public) unless
`user` is among the options: not your name and picture, what plays, your
notifications, to-dos, note, events' names, the apps using the camera or
microphone, or processes (a few made up instead), nor where you live (the
weather is Vienna's); the AI usage, the to-dos, the services, the SSH hosts
and the apps in the mixer are made up too.

Options:
- layout: `dropdown`, `side`, `fullscreen`; `islands`, `single`; `1`, `2`,
  `3` (columns); `medium`, `low` (tile styles); `compact` (the cards not
  pinned under "More"), `more` (that, with what's under it shown)
- cards open or added: `calendar`, `weather`, `audio`, `system`, `tasks`,
  `clocks`, `notes`, `docker` (its first stack open), `services`, `ssh`,
  `ports`, `vms`, `usage`;
  `find:<text>` searches the services card for that
- `weeks`: the calendar's week of the year and week numbers; `weekends`:
  its Saturdays and Sundays in red; `left`: the AI usage card showing what's
  left; `history`: its last 24 hours as curves; `dense`: tight spacing; `calm`: reduced animations;
  `panel`, `zipper`, `diagonal`, `columns`: how the cards come in; `spring`: with a bounce
- a page: `displays`, `network`, `bluetooth-page`, `keepawake`
- `demo:<card>` (`demo:tasks`, `demo:calendar`, …): that card alone, in a
  frame as tall as the screen allows, and a hand's moves played on it once
  the popup is open (see below)

`CTRL_SPACE_MONTH=1`…`12` shows that month's picture behind the calendar's head
(snow in January, hearts in February, … shooting stars in August), whatever
the date.

The settings window is its own: `cosmic-ext-applet-ctrl-space --settings [page]`,
where the page is `tiles` or a card's name (`weather`, `clocks`, `usage`,
`controls`).
With `CTRL_SPACE_PREVIEW` set (to anything), it shows its page alone, without the
side bar, in a magenta line to cut it out by; click it first, so no other
window covers part of it.
- `user`: your name and picture in the header

### Animated card demos

The `.gif` (GitHub `README.md`) and `.webp` (`site/index.html`) of each card
show it alone and at work: `CTRL_SPACE_PREVIEW=…,demo:<card>` opens the popup with
that card only and plays on it what a hand would do (a note typed and ticked,
months turned, a stack opened), from made-up data. The moves are in
`src/app/demo.rs`, as the card's own messages, so a clip shows what a click
does; only ones that stay in the applet or that the next move undoes (do not
disturb, keeping awake): nothing of yours is started, stopped, sent or
written.

```sh
cargo build --release
./scripts/record-demos.sh capture            # every card; or: capture notes calendar
```

`capture` needs no recorder: it takes `cosmic-screenshot`s of each demo
fifteen times a second, cuts them to the card (found by the magenta frame,
then by what isn't background) and writes `data/demos/*.{gif,webp}`. It uses
`ffmpeg`, or the one in Kooha's Flatpak (`io.github.seadve.Kooha`). Leave the
mouse and keyboard alone meanwhile: a click closes a popup. About a minute a
card.

For what isn't a card's demo (the desktop widgets), record with Kooha:

```sh
./scripts/record-demos.sh record                  # plays each card while Kooha records WebM
./scripts/record-demos.sh build ~/Videos/*.webm   # auto-crops & generates data/demos/*.{gif,webp}
./scripts/record-demos.sh convert ~/Videos/stack.webm desktop_stacks --no-crop --start 1 --duration 6
```

Each of these syncs the demo galleries in `README.md` and `site/index.html`.

## Releasing

```sh
./release.sh 0.8.0 "What changed, in a sentence or two."
./release.sh --dry-run 0.8.0 "..."   # shows what it would do, changes nothing
FLATPAK_BRANCH=cosmic-ext-applet-ctrl-space-v0.7.0 ./release.sh 0.8.0 "..."   # updates that open pull request
```

Bumps the version (Cargo, AppStream metainfo with the notes, the Flatpak
manifest), regenerates `flatpak/cargo-sources.json`, runs the tests, commits,
tags and pushes, then updates the cosmic-flatpak fork in `../cosmic-flatpak`
(a new update branch, or the one named), where you write that commit's
message, and prints the links for the GitHub release and the pull request.

## Standalone mode

Outside COSMIC, `cosmic-ext-applet-ctrl-space --standalone` (symlinked as
`ctrl-space --standalone` in the `.deb` package) runs as a single process
hosting:

- a layer-shell popup (`zwlr_layer_shell_v1`, `Layer::Top`, closes on `Esc` or
  `LayerEvent::Unfocused`), anchored to the tray click coordinates or the
  configured screen corner (`popup_corner`),
- a StatusNotifierItem tray icon and `com.canonical.dbusmenu` context menu
  (Settings, Edit widgets, Quit), re-registering if a watcher appears later,
- the `--toggle` D-Bus listener and desktop widgets in the same process.

If `zwlr_layer_shell_v1` is not advertised by the compositor (e.g. GNOME or
X11), `--standalone` sends a desktop notification, prints a message to stderr,
and exits with status `1`.

### Platform backends (`src/platform/`)

- `Desktop` detection: `Cosmic`, `Kde`, `Hyprland`, `Sway`, `Niri`, `Labwc`,
  `Wayfire`, `River`, `Xfce`, `Lxqt`, `Budgie`, `Gnome`, `Other`.
- Dedicated per-DE backends: commands (`commands.rs`), DND (`dnd.rs`: COSMIC,
  KDE `Inhibit`/`UnInhibit`, Xfce `xfconf-query`, `swaync`, `mako`, `dunst`),
  color scheme & icon theme auto-detection (`theme.rs`: GTK4/GTK3/KDE/LXQt
  configs, `plasma-apply-colorscheme`, `xfconf-query`, `gsettings`), displays,
  keyboard layouts, compositor settings, brightness (sysfs + PowerDevil),
  Orca screen reader (`a11y.rs`), and `GlobalShortcuts` portal.
- Multi-candidate icon fallback chain (`src/icons.rs`): tries the active theme
  first, then Breeze / Adwaita / Freedesktop alternate names, then a cached
  Adwaita symbolic SVG safety net.

### Multi-DE VM verification

Tested in Ubuntu 26.04.1 LTS KVM VMs (headless + virtio-GPU) with real
Wayland compositors and icon themes (`Adwaita`, `Papirus-Dark`, `breeze-dark`):
Sway 1.11, Wayfire 0.10, labwc 0.9.3, KWin Wayland (KDE), and GNOME
(unsupported exit `rc=1`) all passed with zero panics, working `--toggle`
open/close, live D-Bus `BecomeMonitor` notification capture, and ~39–41 MiB RSS.
Hyprland 0.53.3 requires a full DRM/GPU backend beyond the headless VM
(`CBackend::create() failed!`).

### Measured idle cost (COSMIC, 60 s, popup closed)

Measured using `/proc/<pid>/stat` (`utime + stime` delta divided by `CLK_TCK`)
and `/proc/<pid>/status` (`VmRSS`), pausing the panel applet with `SIGSTOP`
while measuring `--standalone` and resuming it with `SIGCONT` afterwards:

| Mode | CPU / 60 s | CPU % | VmRSS | Notes |
|---|---:|---:|---:|---|
| Live COSMIC panel applet (`PID 2667775`) | 0.330 s | 0.55% | 28.35 MiB | No `--widgets` daemon running; `VmSwap: 6.11 MiB` (~34.46 MiB total) |
| `--standalone` (default `wgpu`, before opt) | 0.290 s | 0.48% | 42.52 MiB | Fresh release binary |
| `--standalone` (`ICED_BACKEND=tiny-skia`) | 0.320 s | 0.53% | 43.21 MiB | Fresh release binary |

After sharing the tray D-Bus session connection (`crate::bus::session()`),
slowing idle ticks in standalone/widgets mode from 1 s to 15 s (`tick_interval`),
gating `CheckCamera` to open popup or pinned Island, and capping `usage_reading`
spinners at 60 Hz instead of 125 Hz (30 s idle, private session bus):

| Standalone phase | CPU | Wakeups (`vcs`) | VmRSS | PSS |
|---|---:|---:|---:|---:|
| Before (30 s idle) | 0.140 s (0.47%) | 46 (1.5/s) | 43.61 MiB | 40.43 MiB |
| After (30 s idle) | 0.010 s (0.03%) | 34 (1.1/s) | 42.12 MiB | 38.45 MiB |
| After (15 s open GPU popup) | 2.050 s (13.67%) | 4996 (333.1/s) | 200.60 MiB | 126.96 MiB |

Default `wgpu` beat both the panel applet and `tiny-skia` on idle CPU; after
optimization, standalone idle CPU dropped by 93% (to 0.03%). When the GPU popup
is open, RSS matches COSMIC's separate `--widgets --fullscreen` process
(~200.1 MiB) while hosting everything in one process.

### Multi-distro packaging & VM test harness

```sh
scripts/build-deb.sh          # Debian/Ubuntu/Pop!_OS (.deb)
scripts/build-tarball.sh      # Portable tarball (.tar.gz) with install.sh
scripts/build-rpm.sh          # Fedora/openSUSE (.rpm, needs rpm-build)
scripts/build-appimage.sh     # AppImage (stages AppDir; packs if appimagetool is installed)
scripts/vm-test.sh smoke      # Local non-COSMIC unsupported-environment & platform checks
scripts/vm-test.sh create fedora-kde /path/to/fedora-kde.iso
```

AUR recipes live in `packaging/aur/` (`PKGBUILD`, `PKGBUILD-bin`), the RPM
spec in `packaging/rpm/ctrl-space.spec`, the Nix flake in `flake.nix`, and
release CI builds in `.github/workflows/packages.yml` alongside `deb.yml`.

## Translations

The words live in [Fluent](https://projectfluent.org) files,
`i18n/<language>/cosmic_ext_applet_ctrl_space.ftl`, one `id = text` per line, as
in COSMIC's own applets. `cargo test` checks that every file has every id and
loads. Dates, month and day names, the first day of the week and the 12/24-hour
clock follow the region format (`LC_TIME`) through ICU, as COSMIC's own clock
does.
