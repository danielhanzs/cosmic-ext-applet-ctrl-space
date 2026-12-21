# Önálló Ctrl Space — 1. rész: mag — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `cosmic-ext-applet-ctrl-space --standalone` fusson tálcaikonnal és layer-shell popuppal bármely layer-shellt adó Wayland compositoron, a COSMIC applet változatlan maradjon, és minden környezetfüggő döntés egy `src/platform/` factory-n menjen át.

**Architecture:** Induláskor egyszer `platform::env()` felismeri a környezetet (`XDG_CURRENT_DESKTOP` + Wayland globalok). Képességenként egy factory (`platform::caps()`, `platform::commands::resolve`, brightness, theme, notifications source) adja a backendet; ahol nincs, a csempe/gomb rejtve. Az `App` a `mode_widgets: bool` helyett `Mode` enumot kap (Applet / Widgets / Standalone); a Standalone mód a mai widget-démon indulását (`src/widgets.rs`) és a popup logikát egyesíti egy folyamatban.

**Tech Stack:** Rust 2024, libcosmic/iced (layer-shell: `cosmic::iced::platform_specific`), cctk/sctk, zbus 6, tokio.

**Spec:** `docs/superpowers/specs/2026-12-21-standalone-ctrl-space-design.md`

**A teljes munka részei** (mindegyik külön terv, a végén működő szoftver):
1. **Mag** — ez a dokumentum.
2. VM tesztkörnyezet (KVM/libvirt: Fedora KDE + wlroots compositorok, Arch, Ubuntu 24.04) és az 1. rész végigtesztelése.
3. Környezetenkénti backendek: KDE, Hyprland, Sway, niri, labwc, Wayfire, river — billentyűzetkiosztás, compositor-beállítások, DND, sötét mód írása, kijelzők (wlr-output-management / kscreen-doctor), a11y, gyorsbillentyű-regisztráció (GlobalShortcuts portal).
4. Csomagok: .rpm, AUR, Nix, tarball, AppImage (a .deb autostart része itt, a 13. feladatban).

## Global Constraints

- Az applet (argumentum nélküli indítás) viselkedése COSMIC-on **semmiben nem változhat**; minden COSMIC backend a mai kód, áthelyezve.
- Környezetet (`Desktop`) csak `src/platform/` kérdezhet; `app.rs`, kártyák, `settings.rs` csak `platform::caps()` / factory eredményét látják.
- Nem használt backend nem indul: nincs szál, D-Bus kapcsolat, Wayland bind olyan képességhez, amit a factory `None`-nak adott.
- Eseményvezérelt; új időzítős lekérdezés (polling) nem kerülhet be.
- Új függőség nem kerülhet be (zbus, cctk/sctk, wayland-protocols-wlr/-plasma már a Cargo.lock-ban).
- Új felhasználói szöveg minden `i18n/*/cosmic_ext_applet_ctrl_space.ftl` fájlba (~80); `cargo test` ezt ellenőrzi. Meglévő azonosítót újrahasznosíts, ahol van.
- `cargo test` és `cargo build --release` zöld minden feladat végén.
- Commit: minden feladat végén, `standalone` ágon, üzenet végén `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Push nincs.

**Szándékos eltérés a spectől (felülvizsgálandó):** a vágólapnál a spec ext-data-control → wlr-data-control sorrendet ír. Minden célkörnyezet (KDE, Hyprland, Sway, niri, labwc, Wayfire, river) tudja a wlr-data-controlt, amit `src/clipboard.rs` már használ, ezért az ext változat kimarad, amíg egy célkörnyezet el nem hagyja a wlr-t.

## Review Focus

1. **Popup bezárása kattintásra máshova** layer-shellen (nincs xdg_popup grab): a felhasználó azt várja, hogy a popup bezár, ha máshova kattint vagy Esc-et nyom — a 9. feladat `Unfocused` és Esc tesztje.
2. **Több monitor, kattintás a második monitoron lévő tálcán:** a popup azon a monitoron nyíljon, a tálca mellett, ne lógjon le a képernyőről — a 8. feladat `place_on_second_output` és `clamps_inside_output` tesztje.
3. **Nincs StatusNotifierWatcher** (pl. Hyprland tálca nélkül, vagy a Waybar később indul): a program nem omolhat össze, és ha a watcher később megjelenik, az ikon regisztrálódjon — a 10. feladat `registers_when_watcher_appears` tesztje.
4. **Applet és önálló mód egyszerre fut COSMIC-on** (mérésnél): a `--toggle` és a widget D-Bus név ütközése ne fagyassza le egyiket sem — a 11. feladat `second_owner_waits` tesztje.
5. **COSMIC ikonnevek más ikontémában** (`cosmic-applet-battery-display-brightness-*-symbolic`): más környezetben ne üres ikon legyen — az 5. feladat `brightness_icon_falls_back` tesztje.

---

### Task 1: Környezetfelismerés (`platform::env`)

**Files:**
- Create: `src/platform/mod.rs`
- Modify: `src/main.rs` (`mod platform;`)

**Interfaces:**
- Produces:
  - `pub enum Desktop { Cosmic, Kde, Hyprland, Sway, Niri, Labwc, Wayfire, River, Gnome, Other }` (`Clone, Copy, Debug, PartialEq, Eq`)
  - `pub fn desktop_from(xdg_current_desktop: &str) -> Desktop`
  - `pub struct Env { pub desktop: Desktop, globals: std::collections::BTreeSet<String> }`
  - `impl Env { pub fn has(&self, interface: &str) -> bool; pub fn layer_shell(&self) -> bool }` (`layer_shell` = `has("zwlr_layer_shell_v1")`)
  - `pub fn env() -> &'static Env` (`OnceLock`; globalok egyszer, `crate::workspaces::compositor()` kapcsolaton `registry_queue_init` + `globals.contents().clone_list()` interfészneveiből; hiba → üres halmaz)
  - `#[cfg(test)] pub fn env_for(desktop: Desktop, globals: &[&str]) -> Env`

- [ ] **Step 1: Write the failing test** (`src/platform/mod.rs`, `#[cfg(test)] mod tests`)

```rust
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
    assert_eq!(desktop_from("LXQt"), Desktop::Other);
    assert_eq!(desktop_from(""), Desktop::Other);
}

#[test]
fn layer_shell_from_globals() {
    assert!(env_for(Desktop::Kde, &["zwlr_layer_shell_v1"]).layer_shell());
    assert!(!env_for(Desktop::Gnome, &["wl_compositor"]).layer_shell());
}
```

- [ ] **Step 2:** `cargo test platform::` → FAIL (nincs modul).
- [ ] **Step 3:** Implementáld. `desktop_from`: `:` mentén darabol, kis-nagybetű-független, az első felismert elem nyer.
- [ ] **Step 4:** `cargo test platform::` → PASS.
- [ ] **Step 5:** Commit: `Platform: detect the desktop and its Wayland globals once`.

---

### Task 2: `Mode` az `App`-ban (csak átnevezés, viselkedés nem változik)

**Files:**
- Modify: `src/app.rs` (`Flags`, `mode_widgets` mező és ~45 használat), `src/app/*.rs` ahol `mode_widgets` szerepel, `src/widgets.rs:444`

**Interfaces:**
- Produces:
  - `pub enum Flags { Applet, Widgets { open_edit: bool, open_fullscreen: bool, keyed: bool }, Standalone }`
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Mode { Applet, Widgets, Standalone }`
  - `impl Mode { pub fn has_panel(self) -> bool /* Applet */; pub fn hosts_widgets(self) -> bool /* Widgets | Standalone */; pub fn owns_session(self) -> bool /* Applet | Standalone: titkos ügynök, --toggle, vágólap, értesítések mentése, jelenetek */ }`
  - `App::mode: Mode` a `mode_widgets` helyén.

Szabály minden mai `self.mode_widgets` helyre: ha a feltétel panelt / panelgombot / panel-popupot érint → `!mode.has_panel()` vagy `mode.has_panel()`; ha a widgetek, teljes képernyő vagy pinned kártyák kiszolgálását → `mode.hosts_widgets()`; ha a session-tulajdonos feladatait (agent, shortcut, clipboard, notifications load/tidy, AppPoll) → `mode.owns_session()`. A `Standalone` ág ebben a feladatban még sehonnan nem érhető el.

- [ ] **Step 1: Write the failing test** (`src/app.rs` tesztmodul)

```rust
#[test]
fn mode_roles() {
    assert!(Mode::Applet.has_panel() && Mode::Applet.owns_session() && !Mode::Applet.hosts_widgets());
    assert!(!Mode::Widgets.has_panel() && !Mode::Widgets.owns_session() && Mode::Widgets.hosts_widgets());
    assert!(!Mode::Standalone.has_panel() && Mode::Standalone.owns_session() && Mode::Standalone.hosts_widgets());
}
```

- [ ] **Step 2:** `cargo test mode_roles` → FAIL.
- [ ] **Step 3:** Implementáld; cseréld le mind a `mode_widgets` használatot a szabály szerint.
- [ ] **Step 4:** `cargo test` → PASS (a headless/smoke render tesztek változatlan képet adnak: `CTRL_SPACE_SHOTS=/tmp/ctrl-space-shots cargo test smoke` lefut hiba nélkül).
- [ ] **Step 5:** Commit: `App: a Mode instead of mode_widgets (no change in behaviour)`.

---

### Task 3: Képességek (`platform::caps`) és a csempék/kártyák szűrése

**Files:**
- Create: `src/platform/caps.rs`
- Modify: `src/app.rs:3536` (`App::available`), a COSMIC-comp kapcsolók nézete (`desktop::ACTIVE_HINT`, `FOCUS_FOLLOWS_CURSOR`, `CURSOR_FOLLOWS_FOCUS`, autotile, hint/gap — `src/app.rs` ~3460–3510 és a hozzájuk tartozó nézet), az amplify kapcsolók, `src/settings.rs` ahol ugyanezek megjelennek

**Interfaces:**
- Consumes: `platform::Env`, `Desktop` (Task 1)
- Produces:
  - `pub struct Caps { pub cosmic_config: bool, pub tiling: bool, pub workspaces: bool, pub keyboard_layout: bool, pub windows: bool, pub window_actions: bool, pub thumbnails: bool, pub clipboard: bool, pub dnd: bool, pub dark_write: bool, pub amplify: bool, pub compositor_settings: bool, pub a11y: bool, pub touchpad: bool, pub displays: bool }`
  - `pub fn caps_for(env: &Env) -> Caps`
  - `pub fn caps() -> &'static Caps` (`OnceLock`, `caps_for(env())`)

Értékek: COSMIC-on minden `true` (regressziómentesség). Máshol: `cosmic_config`, `dnd`, `dark_write`, `amplify`, `compositor_settings`, `a11y`, `touchpad`, `displays`, `keyboard_layout`, `tiling` = `false` (a 3. rész tölti fel); `workspaces` = `has("ext_workspace_manager_v1")`; `windows` = `has("ext_foreign_toplevel_list_v1")`; `window_actions` = `has("zcosmic_toplevel_manager_v1") || has("zwlr_foreign_toplevel_manager_v1")`; `thumbnails` = `has("ext_image_copy_capture_manager_v1") && has("ext_foreign_toplevel_image_capture_source_manager_v1")`; `clipboard` = `has("zwlr_data_control_manager_v1")`.

`App::available`: `Tile::Dnd → caps.dnd`, `Tile::Tiling → caps.tiling`, `Tile::Workspaces → commands::resolve(Overview).is_some()` (Task 4 után; addig `caps.cosmic_config`), `Tile::Keyboard → caps.keyboard_layout`, `Tile::Touchpad → caps.touchpad`, `Tile::Displays → caps.displays`, `Tile::Magnifier | InvertColors | HighContrast | ScreenReader → caps.a11y`, a többi a mai szabály. A Windows-kártya: `caps.windows`; bezár/aktivál gombok: `caps.window_actions`; bélyegkép: `caps.thumbnails`; vágólapkártya: `caps.clipboard`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn cosmic_has_everything() {
    let c = caps_for(&env_for(Desktop::Cosmic, &[]));
    assert!(c.cosmic_config && c.dnd && c.dark_write && c.amplify && c.compositor_settings && c.a11y && c.touchpad && c.displays && c.keyboard_layout && c.tiling);
}

#[test]
fn others_go_by_globals() {
    let c = caps_for(&env_for(Desktop::Sway, &["ext_foreign_toplevel_list_v1", "zwlr_foreign_toplevel_manager_v1", "zwlr_data_control_manager_v1"]));
    assert!(c.windows && c.window_actions && c.clipboard);
    assert!(!c.workspaces && !c.thumbnails && !c.cosmic_config && !c.dnd && !c.amplify);
}
```

- [ ] **Step 2:** `cargo test platform::caps` → FAIL.
- [ ] **Step 3:** Implementáld `caps.rs`-t, majd kösd be az `available`-be és a nézetekbe.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit: `Platform: capabilities hide what the desktop can't do`.

---

### Task 4: Parancsok factory (`platform::commands`)

**Files:**
- Create: `src/platform/commands.rs`
- Modify: `src/app.rs` (`Message::Spawn("cosmic-…")` hívások: 1696, 1756, 1757, 2450, 2484, 2496–2500, 4249–4253 környéke), `src/app/pages.rs:75`, `src/apps.rs:261` (terminál), `src/services.rs:116`, `src/dev.rs:92`, `src/tailscale.rs:183`

**Interfaces:**
- Consumes: `Desktop`, `env()` (Task 1)
- Produces:
  - `pub enum Action { Terminal, Settings(&'static [&'static str]), Files, TextEditor, AppStore, Screenshot, Overview, LogOut, Restart, ShutDown }` (`Clone, Copy, Debug, PartialEq`)
  - `pub fn resolve_for(desktop: Desktop, action: Action, have: &dyn Fn(&str) -> bool) -> Option<Vec<String>>` — tiszta függvény, `have(program)` = van-e a `PATH`-on
  - `pub fn resolve(action: Action) -> Option<Vec<String>>` (`resolve_for(env().desktop, action, &on_path)`)
  - `pub fn in_terminal(argv: &[&str]) -> Option<Vec<String>>` (a terminál-argv + `-e` + `argv`)
  - `Message::Run(Action)` az `App`-ban; a gomb/csempe csak ha `resolve(..).is_some()`

Táblázat (COSMIC sor = a mai parancsok, változatlanul):

| Action | COSMIC | KDE | többi |
|---|---|---|---|
| Terminal | `cosmic-term` | `konsole` | `xdg-terminal-exec` → `x-terminal-emulator` → `foot` → `kitty` → `alacritty` (első, ami `have`) |
| Settings(page) | `cosmic-settings <page…>` | `systemsettings` (oldal nélkül) | `None` |
| Files | `cosmic-files` | `dolphin` | `xdg-open ~` |
| TextEditor | `cosmic-edit` | `kate` | `None` |
| AppStore | `cosmic-store` | `plasma-discover` | `None` |
| Screenshot | `cosmic-screenshot` | `spectacle` | `grim` + `slurp` ha mindkettő van (`sh -c 'grim -g "$(slurp)"'`), különben `None` |
| Overview | `cosmic-workspaces` | `qdbus6 org.kde.kglobalaccel /component/kwin invokeShortcut Overview` | `None` |
| LogOut | `cosmic-osd log-out` | `qdbus6 org.kde.Shutdown /Shutdown logout` | Hyprland `hyprctl dispatch exit`, Sway `swaymsg exit`, niri `niri msg action quit`, labwc `labwc --exit`, river `riverctl exit`, Wayfire/Other `None` |
| Restart | `cosmic-osd restart` | `qdbus6 org.kde.Shutdown /Shutdown logoutAndReboot` | `systemctl reboot` |
| ShutDown | `cosmic-osd shutdown` | `qdbus6 org.kde.Shutdown /Shutdown logoutAndShutdown` | `systemctl poweroff` |

Minden nem-COSMIC sor csak ha `have(program)`; különben `None`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn cosmic_keeps_its_commands() {
    let all = |_: &str| true;
    assert_eq!(resolve_for(Desktop::Cosmic, Action::Settings(&["vpn"]), &all), Some(vec!["cosmic-settings".into(), "vpn".into()]));
    assert_eq!(resolve_for(Desktop::Cosmic, Action::LogOut, &all), Some(vec!["cosmic-osd".into(), "log-out".into()]));
}

#[test]
fn terminal_falls_back_in_order() {
    let only_foot = |p: &str| p == "foot";
    assert_eq!(resolve_for(Desktop::Sway, Action::Terminal, &only_foot), Some(vec!["foot".into()]));
    assert_eq!(resolve_for(Desktop::Sway, Action::Terminal, &|_| false), None);
}

#[test]
fn missing_program_hides_action() {
    assert_eq!(resolve_for(Desktop::Kde, Action::AppStore, &|_| false), None);
    assert_eq!(resolve_for(Desktop::Wayfire, Action::LogOut, &|_| true), None);
}
```

- [ ] **Step 2:** `cargo test platform::commands` → FAIL.
- [ ] **Step 3:** Implementáld; cseréld a hívási helyeket `Message::Run`/`in_terminal`-ra; a `Tile::Workspaces` elérhetőség most `resolve(Action::Overview).is_some()`.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit: `Platform: desktop commands through one factory`.

---

### Task 5: Fényerő és ikon-visszaesés

**Files:**
- Create: `src/platform/brightness.rs`
- Modify: `src/sys.rs:804-819` (`brightness`, `set_brightness`), `src/sys.rs:851` (a `CosmicSettingsDaemon` figyelés csak COSMIC-on), `src/app.rs:4187-4190` (ikonnevek)

**Interfaces:**
- Produces:
  - `pub enum Brightness { Cosmic, Backlight { device: String } }`
  - `pub fn backend() -> Option<&'static Brightness>` — COSMIC → `Cosmic`; máshol az első `/sys/class/backlight/*` (`raw` típus előnyben, aztán `platform`, aztán `firmware`); nincs → `None`
  - `pub fn read_backlight(dir: &std::path::Path) -> Option<f32>` (`actual_brightness / max_brightness`)
  - `pub async fn set_backlight(device: &str, level: f32) -> zbus::Result<()>` — logind `Session.SetBrightness("backlight", device, (level*max).round().max(1))`, ahogy `sys::set_keyboard_light` csinálja
  - `pub fn backlight_changes(device: &str) -> Subscription<()>` — blokkoló szálon `poll()` `POLLPRI|POLLERR`-rel az `actual_brightness` fájlon (a kernel `sysfs_notify`-t küld); nincs timer
  - `sys::brightness()` / `sys::set_brightness()` a `backend()` szerint ágazik; `None` → fényerő-csúszka rejtve
  - `pub fn brightness_icon(level: f32, cosmic_icons: bool) -> &'static str` az `app.rs`-ben; nem-COSMIC: `display-brightness-symbolic` (és `-low`/`-medium`/`-high` ha az ikontéma tartalmazza — egyszerűség kedvéért mindig `display-brightness-symbolic`)

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn reads_sysfs_backlight() {
    let dir = std::env::temp_dir().join(format!("ctrl-space-bl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("max_brightness"), "200\n").unwrap();
    std::fs::write(dir.join("actual_brightness"), "50\n").unwrap();
    assert_eq!(read_backlight(&dir), Some(0.25));
    std::fs::write(dir.join("max_brightness"), "0\n").unwrap();
    assert_eq!(read_backlight(&dir), None);
}

#[test]
fn brightness_icon_falls_back() {
    assert_eq!(brightness_icon(0.5, true), "cosmic-applet-battery-display-brightness-medium-symbolic");
    assert_eq!(brightness_icon(0.5, false), "display-brightness-symbolic");
}
```

- [ ] **Step 2:** `cargo test reads_sysfs_backlight brightness_icon` → FAIL.
- [ ] **Step 3:** Implementáld; `sys.rs` figyelőlistájában a `CosmicSettingsDaemon` sor csak `Brightness::Cosmic` esetén; `Backlight` esetén `backlight_changes` adja a `Source::Brightness` frissítést.
- [ ] **Step 4:** `cargo test` → PASS. Kézi ellenőrzés a valódi gépen: `ICED_BACKEND= XDG_CURRENT_DESKTOP=Other cargo run --release -- --standalone` (Task 9 után), csúszka mozgatása állítja a kijelzőt, gombbal változtatva a csúszka követi.
- [ ] **Step 5:** Commit: `Platform: brightness through logind and sysfs outside COSMIC`.

---

### Task 6: Téma COSMIC nélkül

**Files:**
- Create: `src/platform/theme.rs`
- Modify: `src/app.rs` (`dark: DARK.get()` olvasás és a `Tile::Dark` kapcsolás), `src/config.rs:2157` (`watch` lista)

**Interfaces:**
- Produces:
  - `pub fn color_scheme() -> Subscription<bool>` — `org.freedesktop.portal.Settings.ReadOne("org.freedesktop.appearance", "color-scheme")` induláskor, majd `SettingChanged` jelzés; `1` → sötét. Csak nem-COSMIC-on fut.
  - Az `App` nem-COSMIC-on ezt használja a `dark` mezőre, és a libcosmic témát ennek megfelelően váltja (`cosmic::theme::Theme::dark()` / `light()` a `cosmic::command::set_theme`-mel). Ha a libcosmic `xdg-portal` feature-je ezt már magától csinálja, azt kapcsold be helyette, és ez a feladat csak a `dark` mezőt köti.
  - `Tile::Dark` nem-COSMIC-on: `caps.dark_write == false` → csak jelző, nem kapcsoló (a csempe rejtve).

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn portal_color_scheme_values() {
    assert_eq!(is_dark(1), Some(true));
    assert_eq!(is_dark(2), Some(false));
    assert_eq!(is_dark(0), None); // nincs preferencia: a libcosmic alapja marad
}
```
(`fn is_dark(value: u32) -> Option<bool>` a `theme.rs`-ben.)

- [ ] **Step 2:** `cargo test portal_color_scheme_values` → FAIL.
- [ ] **Step 3:** Implementáld.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit: `Platform: follow the portal's dark style outside COSMIC`.

---

### Task 7: Értesítésközpont D-Bus monitorral, és ablakműveletek wlr-rel

**Files:**
- Modify: `src/notifications.rs` (`subscription`, 315–), `src/workspaces.rs` (`State`, `activate_window`, `close_window`, `run`)

**Interfaces:**
- Produces:
  - `notifications::subscription()` ugyanazt az `Event`-et adja; ha nincs `COSMIC_NOTIFICATIONS` socket: monitor kapcsolat a session buszon, `org.freedesktop.DBus.Monitoring.BecomeMonitor` két szabállyal:
    `type='method_call',interface='org.freedesktop.Notifications',member='Notify'` és
    `type='method_return',sender='<a GetNameOwner("org.freedesktop.Notifications") eredménye>'`;
    a hívás serialját a válasz `reply_serial`-jével párosítja → id; `NotificationClosed` a mai módon. A daemon tulajdonosának változásakor (`NameOwnerChanged`) a szabály újraépül.
  - `fn notification_from_call(body: &zbus::message::Body) -> Option<Notification>` — a mai `receive_notify` feldolgozás közös része, mindkét út ezt hívja.
  - `workspaces.rs`: ha `ToplevelManagerState::try_new` `None` és van `zwlr_foreign_toplevel_manager_v1`: bindold, tartsd `Vec<(ZwlrForeignToplevelHandleV1, app_id, title)>`; `activate_window(id)` / `close_window(id)` az ext lista azonos `app_id`+`title` párosához tartozó wlr handle-t használja (az első egyezőt).
    `// ponytail: app_id+title párosítás, két azonos című ablaknál az elsőt találja; pontos párosítás ha egy compositor ext handle-t ad a wlr mellé`
  - A „panel kimenete” (`output_name`) önálló módban üres: ekkor a munkaterület-lista az első workspace-csoportét mutatja.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn notify_call_becomes_notification() {
    // Notify(app_name, replaces_id, app_icon, summary, body, actions, hints, timeout)
    let msg = zbus::Message::method_call("/org/freedesktop/Notifications", "Notify").unwrap()
        .interface("org.freedesktop.Notifications").unwrap()
        .build(&("Mail", 0u32, "mail", "Hi", "Body", vec!["open", "Open"], std::collections::HashMap::<&str, zbus::zvariant::Value>::new(), -1i32))
        .unwrap();
    let n = notification_from_call(&msg.body()).expect("parsed");
    assert_eq!((n.app_name.as_str(), n.summary.as_str(), n.body.as_str()), ("Mail", "Hi", "Body"));
    assert_eq!(n.actions, vec![("open".to_string(), "Open".to_string())]);
}

#[test]
fn wlr_match_picks_first_same_app_and_title() {
    let list = [("firefox", "A"), ("kitty", "B"), ("kitty", "B")];
    assert_eq!(match_index(&list, "kitty", "B"), Some(1));
    assert_eq!(match_index(&list, "foot", "B"), None);
}
```
(Mezőneveket igazítsd a meglévő `Notification` structhoz; `fn match_index(list: &[(&str, &str)], app_id: &str, title: &str) -> Option<usize>` a `workspaces.rs`-ben.)

- [ ] **Step 2:** `cargo test notify_call_becomes_notification wlr_match` → FAIL.
- [ ] **Step 3:** Implementáld.
- [ ] **Step 4:** `cargo test` → PASS. Kézi: önálló módban `notify-send hello` megjelenik a kártyán; bezárás gomb eltünteti.
- [ ] **Step 5:** Commit: `Notifications and window actions outside COSMIC`.

---

### Task 8: Popup elhelyezése (tiszta függvény) és sarok-beállítás

**Files:**
- Create: `src/platform/placement.rs`
- Modify: `src/config.rs` (`Prefs`: `popup_corner: Corner`, `#[serde(default)]`), `src/settings.rs` (választó), `i18n/*/cosmic_ext_applet_ctrl_space.ftl` (új azonosítók: `popup-corner`, `corner-top-left`, `corner-top-right`, `corner-bottom-left`, `corner-bottom-right` — ha COSMIC Settings / cosmic-applets fordítás van rájuk, azt vedd át)

**Interfaces:**
- Produces:
  - `pub enum Corner { TopLeft, #[default] TopRight, BottomLeft, BottomRight }` (`serde`, `Default`)
  - `pub struct OutputRect { pub position: (i32, i32), pub size: (u32, u32) }`
  - `pub struct Placement { pub output: usize, pub top: bool, pub left: bool, pub margin: (i32, i32) /* vízszintes, függőleges a horgonyzott széltől */ }`
  - `pub fn place(click: Option<(i32, i32)>, outputs: &[OutputRect], corner: Corner, popup: (u32, u32), gap: i32) -> Option<Placement>`
    - `click` `Some` és nem `(0, 0)`: az a kimenet, amelyik tartalmazza; függőlegesen a kattintás felé eső szélhez horgonyoz (felső fél → top), vízszintesen a popup bal széle a kattintásnál, úgy tolva, hogy a kimeneten belül maradjon (`gap` távolság a szélektől).
    - Különben: az első kimenet, `corner` sarka, `gap` margó.
    - Nincs kimenet → `None`.

- [ ] **Step 1: Write the failing test**

```rust
const A: OutputRect = OutputRect { position: (0, 0), size: (1920, 1080) };
const B: OutputRect = OutputRect { position: (1920, 0), size: (2560, 1440) };

#[test]
fn corner_without_click() {
    let p = place(None, &[A], Corner::TopRight, (400, 600), 8).unwrap();
    assert_eq!((p.output, p.top, p.left, p.margin), (0, true, false, (8, 8)));
}

#[test]
fn place_on_second_output() {
    let p = place(Some((1920 + 2000, 1430)), &[A, B], Corner::TopRight, (400, 600), 8).unwrap();
    assert_eq!((p.output, p.top), (1, false));
}

#[test]
fn clamps_inside_output() {
    let p = place(Some((1910, 5)), &[A, B], Corner::TopRight, (400, 600), 8).unwrap();
    assert_eq!((p.output, p.top, p.left), (0, true, true));
    assert_eq!(p.margin.0, 1920 - 400 - 8);
}

#[test]
fn zero_click_means_corner() {
    let p = place(Some((0, 0)), &[A], Corner::BottomLeft, (400, 600), 8).unwrap();
    assert_eq!((p.top, p.left), (false, true));
}
```

- [ ] **Step 2:** `cargo test platform::placement` → FAIL.
- [ ] **Step 3:** Implementáld; `Prefs`-be a mező; beállítás-választó csak önálló módban látszik (`!Mode::has_panel` a futó módra — a settings ablak a `platform::env().desktop != Desktop::Cosmic` alapján dönt); fordítások.
- [ ] **Step 4:** `cargo test` → PASS (az i18n teszt is).
- [ ] **Step 5:** Commit: `Standalone: where the popup opens`.

---

### Task 9: `--standalone` mód, popup layer-shellen

**Files:**
- Modify: `src/main.rs` (új ág a `--widgets` mintájára), `src/widgets.rs` (`pub fn run_standalone() -> cosmic::iced::Result`), `src/app.rs` (`open()` 1850–2010: popup layer-surface ág; bezárás; `init` Standalone ág)

**Interfaces:**
- Consumes: `Mode` (Task 2), `place` + `Corner` (Task 8), `env().layer_shell()` (Task 1)
- Produces:
  - `widgets::run_standalone()`: ha a `env().layer_shell()` hamis → `desktop::notify` lefordított üzenettel (új azonosító: `standalone-unsupported`, minden ftl-be) + stderr, kilépési kód 1. Különben single-instance: ha már fut (`--toggle` D-Bus név foglalt) → `shortcut::send()` és kilép; egyébként `app::run::<App>` a `--widgets` beállításaival (`no_main_window`, `is_daemon`, `exit_on_close(false)`, `transparent`), `Flags::Standalone`.
  - Standalone `open()`: `get_layer_surface` `SctkLayerSurfaceSettings { layer: Layer::Top, keyboard_interactivity: KeyboardInteractivity::OnDemand, anchor: place() szerint TOP/BOTTOM + LEFT/RIGHT, output: a kiválasztott `WlOutput` (`desktop_outputs`-ból), margin: place() margója, size: None (a mai `Layout::Dropdown` méretkorlátai), namespace: "ctrl-space-popup", exclusive_zone: 0 }`. A `Layout::Fullscreen` a mai teljes képernyős ágat használja.
  - Bezárás: Esc (a mai kezelő), és layer `Unfocused` esemény a popup felületén → `Message::Close` (ugyanaz, amit a panel-popup bezárás küld).
  - `App::open_at: Option<(i32, i32)>` — a következő megnyitás kattintási pontja (Task 10 tölti; `--toggle` → `None`).
  - Standalone-ban a panel nézet (`view`) üres, a `widgets::ensure_running` hívások egyelőre maradnak (a widgetek külön `--widgets` démonban; Task 11 vonja össze).

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn standalone_closes_on_unfocus() {
    let mut app = App::for_test(Flags::Standalone);
    let _ = app.update(Message::Toggle);
    assert!(app.popup.is_some());
    let id = app.popup.unwrap();
    let _ = app.update(Message::LayerUnfocused(id));
    assert!(app.popup.is_none() || app.closing.is_some());
}
```
(`App::for_test` = a meglévő headless/smoke tesztek konstruktora; ha más a neve, azt használd. `Message::LayerUnfocused(window::Id)` új üzenet, a subscription a layer `Unfocused` eseményből képzi.)

- [ ] **Step 2:** `cargo test standalone_closes_on_unfocus` → FAIL.
- [ ] **Step 3:** Implementáld.
- [ ] **Step 4:** `cargo test` → PASS. Kézi COSMIC-on (layer-shell van): `cargo run --release -- --standalone &` majd `cargo run --release -- --toggle` → popup a jobb felső sarokban; máshova kattintás és Esc bezárja; második `--standalone` nem indít új példányt. Kézi GNOME-szimuláció nincs itt — a 2. rész VM-jében.
- [ ] **Step 5:** Commit: `Standalone: --standalone with the popup on a layer surface`.

---

### Task 10: Tálcaikon (StatusNotifierItem + dbusmenu)

**Files:**
- Create: `src/tray.rs`
- Modify: `src/main.rs` (`mod tray;`), `src/app.rs` (subscription Standalone-ban; `Message::Tray(tray::Event)`)

**Interfaces:**
- Produces:
  - `pub enum Event { Activate { x: i32, y: i32 }, Settings, EditWidgets, Quit }`
  - `pub fn subscription() -> Subscription<Event>` — saját busznév `org.kde.StatusNotifierItem-<pid>-1`, objektum `/StatusNotifierItem` (`org.kde.StatusNotifierItem`: `Category="SystemServices"`, `Id="ctrl-space"`, `Title="Ctrl Space"`, `Status="Active"`, `IconName=` az alkalmazás ikonja (`crate::APP_ID`), `ItemIsMenu=false`, `Menu="/MenuBar"`; `Activate(x,y)`, `SecondaryActivate(x,y)` → `Activate`, `ContextMenu` → semmi, a menü a dbusmenu-ből jön).
  - `/MenuBar` `com.canonical.dbusmenu`: `Version=3`, `GetLayout`, `GetGroupProperties`, `Event(id, "clicked", …)`, `AboutToShow → false`; három elem: Beállítások (1), Widgetek szerkesztése (2), Kilépés (3) — meglévő fordítási azonosítókkal (`settings`, a widget-szerkesztés gomb szövege, kilépés/`quit` ha van; ha nincs, új azonosító minden ftl-be).
  - `fn menu_layout() -> (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>))` — tiszta, tesztelhető.
  - Regisztráció: `org.kde.StatusNotifierWatcher.RegisterStatusNotifierItem(busnév)`; ha nincs watcher: `tracing::warn!` egyszer, és `NameOwnerChanged` figyelés `org.kde.StatusNotifierWatcher`-re → megjelenéskor regisztrál.
  - App: `Activate{x,y}` → `open_at = Some((x,y))`, `Message::Toggle`; `Settings` → `--settings` indítása (mai `Message` ami a beállítás ablakot nyitja); `EditWidgets` → a mai widget-szerkesztés; `Quit` → kilépés.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn menu_has_three_items() {
    let (_rev, (root, _props, children)) = menu_layout();
    assert_eq!(root, 0);
    assert_eq!(children.len(), 3);
}

#[tokio::test]
async fn registers_when_watcher_appears() {
    // Saját p2p/peer busz nélkül: indíts egy privát session buszt
    // (`dbus-daemon --session --print-address --fork`), ha nincs a gépen, `#[ignore]`.
    // 1) tray::serve(conn) watcher nélkül → nem hibázik
    // 2) fake watcher objektum regisztrálja magát `org.kde.StatusNotifierWatcher` néven
    // 3) 2 mp-en belül megkapja a RegisterStatusNotifierItem hívást
}
```
(A második teszt testét a fenti három lépés szerint írd meg; a `tray::serve(conn: zbus::Connection) -> impl Stream<Item = Event>` belső függvényt a `subscription` is használja.)

- [ ] **Step 2:** `cargo test tray::` → FAIL.
- [ ] **Step 3:** Implementáld.
- [ ] **Step 4:** `cargo test` → PASS. Kézi COSMIC-on: önálló módban az ikon megjelenik a COSMIC tálcájában (status area applet), bal klikk nyit/zár a kattintás mellett, jobb klikk menü három elemmel.
- [ ] **Step 5:** Commit: `Standalone: tray icon with its menu`.

---

### Task 11: Egy folyamat — widgetek az önálló példányban

**Files:**
- Modify: `src/app.rs` (a `widgets::send_popup_open`, `send_notifications`, `emit_notification_command`, `toggle_fullscreen`, `close_fullscreen`, `ensure_running` hívások), `src/widgets.rs` (`subscription` szolgálja ki a widget D-Bus nevet Standalone-ban is; `run_or_signal`)

**Interfaces:**
- Consumes: `Mode::hosts_widgets`, `Mode::owns_session` (Task 2)
- Produces:
  - Standalone-ban az applet↔démon üzenetek helyben futnak: minden fenti `widgets::*` hívás helyén `if self.mode == Mode::Standalone` → a megfelelő helyi `Message` (pl. `toggle_fullscreen(keyed)` → `self.update(Message::Toggle…)` a widgets-mód kezelőjével azonos ágon); `ensure_running` Standalone-ban nem indít folyamatot.
  - A Standalone folyamat a `widgets::subscription()`-t is futtatja, így a `--widgets --edit` / `--fullscreen` hívások hozzá érkeznek (`run_or_signal` `try_call` sikerül, nem indul második folyamat).
  - Ha a név foglalt (COSMIC-on fut az applet démonja is): a második tulajdonos vár a névre (a `shortcut::subscription` mintájára), nem lép ki és nem fagy le.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn standalone_spawns_no_widget_daemon() {
    let mut app = App::for_test(Flags::Standalone);
    app.prefs.desktop_stacks = vec![Default::default()];
    let _ = app.update(Message::PrefsChanged);
    assert!(!crate::widgets::spawned_for_test());
}

#[test]
fn second_owner_waits() {
    // a név-kérés flagjei: AllowReplacement nélkül, DoNotQueue NÉLKÜL (sorba áll)
    assert!(!crate::widgets::name_flags().contains(zbus::fdo::RequestNameFlags::DoNotQueue));
}
```
(`widgets::spawned_for_test()` = `#[cfg(test)]` számláló az `ensure_running` spawn ágán; `widgets::name_flags()` a névkéréshez használt flagek.)

- [ ] **Step 2:** `cargo test standalone_spawns_no_widget_daemon second_owner_waits` → FAIL.
- [ ] **Step 3:** Implementáld.
- [ ] **Step 4:** `cargo test` → PASS. Kézi COSMIC-on önálló módban: `pgrep -fc cosmic-ext-applet-ctrl-space` csak az önálló + (ha fut) az applet; asztali widget megjelenik; `cargo run --release -- --widgets --edit` a futó példányban nyitja a szerkesztőt.
- [ ] **Step 5:** Commit: `Standalone: desktop widgets in the same process`.

---

### Task 12: Autostart és `ctrl-space` név a .deb-ben

**Files:**
- Create: `data/io.github.danielhanzs.CtrlSpace.Standalone.desktop`
- Modify: `scripts/build-deb.sh`

**Interfaces:**
- Produces: autostart fájl: `Type=Application`, `Name=Ctrl Space`, `Exec=cosmic-ext-applet-ctrl-space --standalone`, `NotShowIn=COSMIC;GNOME;`, `X-GNOME-Autostart-enabled=true`, `NoDisplay=true`; telepítés: `/etc/xdg/autostart/`. Symlink: `/usr/bin/ctrl-space → cosmic-ext-applet-ctrl-space`.

- [ ] **Step 1:** `desktop-file-validate data/io.github.danielhanzs.CtrlSpace.Standalone.desktop` → hiba nélkül (ha nincs telepítve: `apt list --installed desktop-file-utils` ellenőrzés; hiányában a lépés kimarad, jelezd).
- [ ] **Step 2:** Módosítsd a `build-deb.sh`-t; `scripts/build-deb.sh` lefut.
- [ ] **Step 3:** `dpkg-deb -c <a kész .deb>` listában szerepel `./etc/xdg/autostart/io.github.danielhanzs.CtrlSpace.Standalone.desktop` és `./usr/bin/ctrl-space -> cosmic-ext-applet-ctrl-space`.
- [ ] **Step 4:** Commit: `Deb: start Ctrl Space standalone outside COSMIC`.

---

### Task 13: Teljesítménymérés és dokumentáció

**Files:**
- Modify: `docs/development.md` (új szakasz: „Önálló mód”), `README.md` (rövid: más asztali környezetek, `--standalone`, `--toggle` gyorsbillentyűhöz)

- [ ] **Step 1:** Valódi gépen, COSMIC alatt, ugyanazokkal a kártyákkal, popup zárva, 60 mp üresjárat: mérd a CPU-időt és RSS-t (a perf-mérési jegyzet módszerével: `/proc/<pid>/stat` utime+stime különbség, `VmRSS`) (a) applet + `--widgets` démon együtt, (b) csak `--standalone` (az applet a panelről ideiglenesen eltávolítva vagy leállítva — ne fusson egyszerre a kettő).
- [ ] **Step 2:** Elfogadás: (b) CPU ≤ (a) CPU és (b) RSS ≤ (a) RSS összege. Ha nem teljesül: állj meg, és jelezd a felhasználónak a számokkal (ne optimalizálj terven kívül).
- [ ] **Step 3:** Írd be az eredményt és a mérés módját a `docs/development.md`-be; README frissítés.
- [ ] **Step 4:** Commit: `Docs: standalone mode and its measured cost`.
