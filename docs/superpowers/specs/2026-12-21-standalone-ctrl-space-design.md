# Önálló Ctrl Space — más asztali környezetekre

Dátum: 2026-12-21 · Állapot: tervezet, jóváhagyásra vár

## Szándék, miért

A Ctrl Space ma csak COSMIC panel-appletként fut. Cél: ugyanaz a program
önállóan is fusson minden olyan Wayland asztali környezetben, ahol ez
technikailag lehetséges (KDE Plasma, Hyprland, Sway, niri, labwc/LXQt/XFCE
Wayland stb.), az eddigi összes funkcióval, ahol a környezet engedi. A
COSMIC applet megmarad, egy kódbázisból. A kód maradjon átlátható: minden
környezetfüggő rész egy helyen, factory mögött. **A sebesség és az alacsony
erőforrás-használat kemény követelmény.**

## Célok

- Célkörnyezetek (mind az első kiadásban, a felhasználó döntése):
  **COSMIC, KDE Plasma, Hyprland, Sway, niri, labwc (LXQt/XFCE Wayland),
  Wayfire, river.** Minden képességhez minden célkörnyezet saját backendet
  kap, ahol a környezet ad rá API-t; ahol nem, a szabványos protokoll
  backend fedi le, különben rejtett. A tervben fázisolva: először factory-k
  + szabványos protokollok, utána környezetenként a saját backendek.
- Egy bináris, két belépési mód: a mostani COSMIC applet (változatlanul),
  és új önálló mód (`--standalone`).
- Önálló módban: tálcaikon (StatusNotifierItem) → kattintásra lenyíló popup
  layer-shell felületen; `--toggle` gyorsbillentyűhöz kötve ugyanígy nyit/zár.
- Popup pozíció: ahol a tálca a kattintás koordinátáját átadja (SNI
  `Activate(x, y)`), ott nyílik; ahol nem (gyorsbillentyű, koordináta 0,0),
  a beállításokban választható sarokban, alapból jobb felül.
- Asztali widgetek és GPU-s teljes képernyő (`--widgets`) önálló módban is.
- Funkciónkénti factory: minden környezetfüggő képességhez egy factory adja
  a backendet — szabványos protokoll először, környezetfüggő megoldás
  másodszor, különben nincs backend és a kártya/kapcsoló rejtve marad.
- Teljesítmény: zárt popupnál ~0 CPU üresjáratban; csak a kiválasztott
  backendek indulnak; minden eseményvezérelt, nincs lekérdezgetés (polling)
  ott, ahol esemény elérhető; felismerés egyszer, induláskor.
  Mérce: önálló mód nem rosszabb CPU-ban és memóriában, mint az applet
  ugyanazon a gépen, ugyanazokkal a kártyákkal (mérés: lásd
  `docs/development.md` és a perf-mérési jegyzet).

## Nem célok (most)

- Flathub. (A Flatpak sandbox socketjén nincs layer-shell, data control,
  toplevel, workspace — mértük COSMIC-on: 40 global a 63-ból.)
- GNOME: nincs layer-shell, toplevel-protokoll, data control. GNOME Shell
  bővítmény külön projekt lenne. Önálló mód GNOME-on: lásd „Nem támogatott
  környezet”.
- Saját sáv (Waybar/eww-szerű bar).
- KDE plasmoid, Waybar `custom/` modul snippet — később, opcionálisan
  (a felhasználó jóváhagyta: most tálcaikon, a natív panel-beépülés később).
- X11.
- Fork vagy külön repó.

## Anti-célok (kudarc, még ha működik is)

- Az önálló mód érezhetően lassabb vagy több erőforrást eszik az appletnél.
- Bármilyen regresszió a COSMIC appletben.
- Környezetfüggő `if desktop == …` elágazások szétszórva `app.rs`-ben és a
  kártyákban. Környezetet csak a factory-k kérdezhetnek.
- Nem használt backend inicializálódik vagy háttérszálat/kapcsolatot nyit.

## Korlátok

- Rust, libcosmic/iced marad (a UI-t nem írjuk át). Témát COSMIC nélkül a
  libcosmic alapértelmezettje adja; sötét/világos és kiemelőszín a
  `org.freedesktop.portal.Settings` (`org.freedesktop.appearance`
  `color-scheme`, `accent-color`) alapján.
- Csak egy folyamat használhatja a COSMIC panel privilegizált socketjét
  (`workspaces::compositor()`); önálló módban nincs ilyen, a sima
  `WAYLAND_DISPLAY` socket kell. Natív (nem Flatpak) futás ott minden
  globalt lát.
- Az értesítésközpont (`src/notifications.rs`) COSMIC-on a
  cosmic-notifications panel-socketjéből jön. Más környezetben nincs
  szabványos előzmény-API, ezért ott a session buszon figyelünk:
  `org.freedesktop.DBus.Monitoring.BecomeMonitor` szűk match rule-lal a
  `Notify` hívásokra (eseményvezérelt, olcsó). Bezárás a szabványos
  `CloseNotification`-nel megy; az értesítés-akciók (gombok) csak
  részben működnek, mert azokat a DE saját démona küldi az alkalmazásnak.
  *(Az én hívásom: „minden funkció, ahol lehetséges” elv alapján.)*
- Új szöveg minden ~80 `.ftl` fájlba kell (i18n szabály); ahol lehet,
  meglévő COSMIC Settings / cosmic-applets fordítás újrahasználata.
- A COSMIC applet szoftveres renderelése (`ICED_BACKEND=tiny-skia`) a
  panel beágyazott szervere miatt van; önálló módban ez nem kötelező.

## Megközelítések

1. **Funkciónkénti factory — VÁLASZTOTT.** Induláskor egyszer felismerés
   (`XDG_CURRENT_DESKTOP` + Wayland globals). Képességenként egy factory a
   legjobb backendet adja: szabványos protokoll → környezetfüggő → nincs.
   Egy bináris mindenhol; kevés duplikáció, mert a compositorok nagy része
   ugyanazokat a szabványos protokollokat tudja; egy képesség összes
   backendje egy fájlban.
2. Környezetenkénti factory (`CosmicDesktop`, `KdeDesktop`, …): DE-szinten
   átlátható, de ugyanaz a protokollkód 3–4 helyen, új DE = mindent újra.
   Elvetve.
3. Külön build környezetenként (Cargo feature-ök): pár MB-tal kisebb
   bináris, futásidőben nem gyorsabb, csomagolás DE-nként. Elvetve.

Belépési pont önálló módban: tálcaikon + gyorsbillentyű (választott).
Elvetve: saját sáv (nagy munka, versenyez a DE paneljével), csak
gyorsbillentyű (nem felfedezhető).

## Felépítés (eldöntve)

### Belépési módok

- `cosmic-ext-applet-ctrl-space` (argumentum nélkül): COSMIC applet, mint ma.
- `--standalone`: új `app::Flags::Standalone`. Ugyanúgy indul, mint a
  `--widgets` démon (`src/widgets.rs` `run_or_signal`: `no_main_window`,
  `is_daemon`), a popup layer-shell felület (ahogy a desktop widgetek
  `src/app/desktop_widgets.rs`-ben). Single-instance: második indítás csak
  jelez a futónak.
- `--toggle`: változatlan D-Bus hívás (`src/shortcut.rs`), önálló módban a
  standalone példány válaszol rá.
- `--widgets`, `--settings`: mindkét módban működik. Önálló módban a
  widgetek és a teljes képernyő **ugyanabban a folyamatban** futnak, mint a
  popup (egy libcosmic példány, egy Wayland kapcsolat, közös adatfeliratkozások);
  a `--widgets` ott csak jelez a futó `--standalone` példánynak. A COSMIC
  applet melletti külön `--widgets` démon marad, mint ma. *(Az én hívásom: az
  alacsony erőforrásigény miatt.)*

### Factory-k

Új modul: `src/platform/` (név a builderé).

- `Desktop::detect()` — egyszer fut (`OnceLock`), eredménye: melyik
  környezet (COSMIC / KDE / Hyprland / Sway / niri / egyéb wlroots /
  ismeretlen) és mely Wayland globalok érhetők el.
- Képességenként egy factory függvény, ami `Option<Backend>`-et ad;
  `None` → kártya/kapcsoló rejtve. Javasolt forma: `enum` backend +
  `match` (nincs heap, nincs vtable, a fordító ellenőrzi a teljességet);
  trait object csak ha egy képesség backendjei nagyon eltérő állapotot
  hordoznak. (Builder dönthet, a lényeg: egy factory, egy fájl / képesség.)
- Ami ma COSMIC-specifikus, az lesz a COSMIC backend, viselkedése
  változatlan.

Képességek és a mai COSMIC-függő hely:

| Képesség | Ma (COSMIC) | Önálló mód backend-sorrend |
|---|---|---|
| Munkaterületek, tiling | `src/workspaces.rs` zcosmic workspace v2 | ext-workspace-v1 → Hyprland IPC / Sway IPC → nincs |
| Ablaklista, aktiválás, bezárás | zcosmic toplevel info/manager | ext-foreign-toplevel-list + wlr-foreign-toplevel-management → KDE plasma-window-management → nincs |
| Ablak-bélyegképek | screencopy (cctk) | ext-image-copy-capture → nincs (lista bélyegkép nélkül) |
| Billentyűzetkiosztás | zcosmic keyboard layout + `src/keyboard.rs` cosmic_config xkb | Hyprland IPC / Sway IPC / KDE `org.kde.keyboard` D-Bus → nincs |
| Vágólap | `src/clipboard.rs` wlr-data-control | ext-data-control-v1 → wlr-data-control → nincs |
| Fényerő | `src/sys.rs` CosmicSettingsDaemon | logind `Session.SetBrightness` + sysfs backlight → KDE PowerDevil D-Bus → nincs |
| Sötét mód | `config::DARK` cosmic_config | olvasás: portal `color-scheme`; írás: KDE/… DE-specifikus → csak olvasás |
| Ne zavarjanak (DND) | `config::DND` cosmic_config | KDE `org.freedesktop.Notifications` inhibit / DE-specifikus → nincs |
| Hangerő-erősítés | `config::AMPLIFY_*` CosmicAudio | nincs (kártyaelem rejtve) |
| Compositor-beállítások (autotile, active hint, focus/cursor follows, gap, touchpad) | `src/desktop.rs` CosmicComp | Hyprland/Sway IPC ahol van megfelelője → nincs |
| Akadálymentesség (nagy kontraszt, képernyőolvasó) | cosmic-settings a11y crate-ek | a11y bus (Orca) ahol van → nincs |
| Gyorsbillentyű regisztrálása | `src/shortcut.rs` COSMIC custom shortcuts | `org.freedesktop.portal.GlobalShortcuts` → csak `--toggle` dokumentálva |
| Óra formátum | `CosmicAppletTime` | locale alapján |
| Terminál indítása | `cosmic-term` (`src/apps.rs`, `services.rs`, `dev.rs`, `tailscale.rs`) | `xdg-terminal-exec` → `x-terminal-emulator` → DE-ismert terminál |
| Rendszerbeállítások megnyitása | `cosmic-settings <page>` (`app.rs`, `pages.rs`) | `systemsettings` (KDE) / DE-ismert → gomb rejtve |
| Értesítésközpont | cosmic-notifications panel socket | D-Bus monitor a `Notify` hívásokra |
| Kijelzők (felbontás, elrendezés) | `src/displays.rs` cosmic-randr | wlr-output-management → KDE `kscreen-doctor` → nincs |
| Panel pozíció / popup horgony | `cosmic_panel_config` (`app.rs`) | SNI kattintási pont → beállított sarok |

A „→ nincs” azt jelenti: a kártya vagy kapcsoló nem jelenik meg; nem
hibaüzenet, nem szürke gomb.

### Tálcaikon

StatusNotifierItem a meglévő zbus-szal (új függőség nélkül).
`Activate(x, y)` → popup nyit/zár a ponton; jobb klikk menü: Beállítások,
Widgetek szerkesztése, Kilépés. Ha nincs StatusNotifierWatcher a buszon
(pl. tálca nélküli Hyprland): figyelmeztetés a logba, `--toggle` működik.

### Indulás bejelentkezéskor

XDG autostart `.desktop` (`--standalone`, `NotShowIn=COSMIC;GNOME;`) a
.deb-ben. COSMIC-on a panel indítja az appletet, mint ma.

### Nem támogatott környezet

Ha nincs `zwlr_layer_shell_v1` (GNOME, X11): `--standalone` értesítést és
stderr üzenetet ad („ez a környezet nem támogatja…”), és kilép. A
`--settings` ablak továbbra is megnyitható.

## Tesztkörnyezet (eldöntve)

- KVM/libvirt a felhasználó gépén (`virsh`, `virt-install`, `virt-manager`
  telepítve, a felhasználó a `kvm` és `libvirt` csoport tagja). A builder
  állítja be.
- VM-ek (javaslat, builder pontosíthat): Fedora KDE (rá Sway, niri, labwc,
  Wayfire, river, Hyprland COPR-ból — munkamenet-választó a belépésnél);
  Arch (Hyprland, AUR csomag tesztje); Ubuntu 24.04 (.deb teszt).
  virtio-gpu + virgl a GPU-s utakhoz.
- Amit VM-ben nem lehet tesztelni: fényerő (nincs backlight). A logind/sysfs
  fényerő-backend szabványos, a felhasználó valódi gépén (COSMIC) is
  ellenőrizhető önálló módban.
- Teljesítmény-mérés: valódi gépen, COSMIC alatt (lásd lent), nem VM-ben.

## Csomagok (eldöntve: minden, ami lehetséges)

.deb (meglévő `scripts/build-deb.sh`, CI Ubuntu 24.04), .rpm (Fedora,
openSUSE), AUR (`PKGBUILD`, `-bin` és forrásból), Nix (flake), előre
fordított tarball, AppImage. Kizárva: Flathub és Snap (szigorú
sandboxban ugyanúgy nincs layer-shell / data control; Snap „classic”
módhoz kézi store-jóváhagyás kell).

## Ami a builderre marad

- Pontos támogatási mátrix: melyik compositor melyik protokollt tudja
  ténylegesen (ext-workspace, ext-foreign-toplevel, ext-image-copy-capture,
  ext/wlr-data-control, wlr-foreign-toplevel-management). Első lépés egy
  gyors próba (spike) KDE-n és legalább egy wlroots-alapún (Sway vagy
  Hyprland); a táblázat sorrendje ehhez igazítandó.
- Melyik renderer (tiny-skia vs wgpu) az olcsóbb önálló módban — mérni.
- Modul- és típusnevek, a `src/platform/` belső felosztása.
- A beállítások oldal hogyan jelzi, mi nem érhető el az adott környezetben.
- A meglévő headless render tesztek (`src/headless.rs`) zölden tartása;
  minden factory-hez legalább egy teszt, ami a felismerésből a várt
  backendet adja.
- .deb: autostart fájl, esetleg `ctrl-space` symlink a hosszú bináris név
  mellé.

## Hívások, amiket én hoztam (ellenőrizendő)

- Önálló módban egy folyamat: popup + widgetek + teljes képernyő.
- Értesítésközpont más környezetben D-Bus monitorral (akciók részben).
- Önálló mód COSMIC-on: nem támogatott üzemmód (autostart nem indítja), de
  futtatható; a teljesítmény-mérce ezen a beállításon mérendő az appletek
  ellen, azonos gépen, azonos kártyákkal. Ha mindkettő fut, a `--toggle`
  D-Bus név az elsőé — mérésnél csak az egyik fusson.

- `--standalone` kapcsoló ugyanabban a binárisban, nem külön bináris.
- Backend-forma: `enum` + `match` javasolt a factory-k mögött.
- Nem támogatott környezetben az önálló mód kilép, nem sima ablakként fut.
- Értesítésközpont, hangerő-erősítés: más környezetben nincs.
- Autostart `NotShowIn=COSMIC;GNOME;`.
- Rendszerbeállítás- és terminálgombok: DE-ismert parancs, különben rejtve.
