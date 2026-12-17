// SPDX-License-Identifier: GPL-3.0-only

//! The applet's views, each built and drawn with no display (see
//! `crate::headless`): every card, page, layout and tile, the panel's
//! button and the desktop's stacks. A test is a preview, so what they show
//! is made up, and nothing of the user's is read, started or saved.

use super::*;
use crate::config::PanelIcons;
use crate::headless::{Shot, draw, shoot, themes};

/// The applet as it starts, its popup open and come to rest.
fn app() -> App {
    let (mut app, _) = App::init(app::Core::default(), Flags::Applet);
    app.popup = Some(window::Id::unique());
    settle(&mut app);
    app
}

/// Past the popup's way in: what's drawn is what stays.
fn settle(app: &mut App) {
    let past = Instant::now().checked_sub(Duration::from_secs(30)).expect("thirty seconds since the system started");
    app.opened = past;
    app.paged = past;
    // Nothing folding: the popup at its own height, not held at its tallest.
    app.toggled = None;
    app.notified = None;
}

/// The size a popup is drawn at: its own width, and a screen's height.
fn room(app: &App) -> (f32, f32) {
    match app.prefs.layout {
        Layout::Dropdown => (app.main_width().max(WIDTH) + 60.0, 1080.0),
        _ => (1920.0, 1080.0),
    }
}

fn popup(app: &App, name: &str, theme: &cosmic::Theme) -> Shot {
    shoot(name, app.view_window(app.popup.expect("an open popup")), room(app), theme)
}

/// A card as its demo stages it: alone, with what's made up for it.
fn staged(section: Section) -> App {
    let mut app = app();
    app.stage(section);
    made_up(&mut app);
    app
}

/// What a demo has no need to stage, its card reading it as the popup
/// opens: the weather, the assistants' limits, the system's last minute,
/// a battery.
fn made_up(app: &mut App) {
    app.weather = Some(weather::sample(app.now.date()));
    _ = app.update(Message::Usage(usage::preview()));
    app.cpu_history = (0..60).map(|n| 0.5 + 0.4 * (n as f32 / 6.0).sin()).collect();
    app.net_history = (0..60).map(|n| 2e6 * (1.0 + (n as f64 / 4.0).cos())).collect();
    app.load = system::Load { cpu: 0.42, down: 3.2e6, up: 4.1e5 };
    app.battery = Some(BatteryState { percent: 64.0, charging: false, filling: false, left: Some(Duration::from_secs(3 * 3600)) });
    // What the pages list: networks, devices, outputs, screens.
    let path = |name: &str| zbus::OwnedObjectPath::try_from(format!("/made/up/{name}")).expect("a path");
    let network = |ssid: &str, strength, active| AccessPoint { ssid: ssid.into(), path: path(ssid), strength, secure: true, active, saved: active.then(|| path("saved")) };
    app.net = Network {
        wifi_enabled: true,
        wifi_device: Some(path("wifi")),
        primary: Some(sys::Primary { name: "Home".into(), wired: false }),
        access_points: vec![network("Home", 82, true), network("Cafe", 55, false), network("Guest", 20, false)],
        vpns: vec![
            sys::Vpn { name: "Work".into(), path: path("work"), last_used: 2, active: Some((path("up"), true)) },
            sys::Vpn { name: "Abroad".into(), path: path("abroad"), last_used: 1, active: None },
        ],
        hotspot: None,
    };
    let device = |name: &str, icon: &str, connected, battery| sys::BtDevice { path: path(name), name: name.into(), icon: icon.into(), connected, battery, headphones: icon == "audio-headphones" };
    app.bt = Bluetooth {
        adapter: Some(path("adapter")),
        powered: true,
        discovering: true,
        devices: vec![device("Headphones", "audio-headphones", true, Some(12)), device("Mouse", "input-mouse", false, None)],
        found: vec![device("Speaker", "audio-card", false, None)],
    };
    app.profiles = Profiles { active: "performance".into(), available: vec!["power-saver".into(), "balanced".into(), "performance".into()] };
    let output = |name: &str, default, headphones| audio::Output { name: name.into(), description: name.into(), default, headphones };
    app.audio = Audio {
        volume: 0.6,
        muted: false,
        mic_muted: true,
        mic_volume: 0.4,
        outputs: vec![output("Speakers", true, false), output("Headphones", false, true)],
        inputs: vec![output("Microphone", true, false), output("Webcam", false, false)],
        streams: vec![audio::Stream { index: 1, app: "Music".into(), icon: "audio-x-generic-symbolic".into(), volume: 0.8, muted: false }],
        recording: vec!["Meet".into()],
    };
    app.brightness = Some(0.7);
    app.keyboard_light = Some(("made-up".into(), 2, 3));
    app.monitors = vec![
        ddc::Monitor { bus: 5, name: "DELL U2723QE".into(), level: 40, max: 100 },
        ddc::Monitor { bus: 6, name: "LG HDR 4K".into(), level: 75, max: 100 },
    ];
    let display = |name: &str, x, enabled| displays::Display {
        name: name.into(),
        model: "Made Up 27".into(),
        enabled,
        scale: 1.0,
        position: (x, 0),
        mode: Some((2560, 1440, 60_000)),
        rotated: false,
        mirroring: None,
    };
    app.displays = vec![display("eDP-1", 0, true), display("HDMI-A-1", 2560, true), display("DP-3", 5120, false)];
    app.peripherals = vec![sys::Peripheral { name: "Mouse".into(), icon: "input-mouse-symbolic", percent: 12.0 }];
    app.updates = 3;
}

/// Every card at once, each with what's made up for it, and all that folds open.
fn everything(app: &mut App) {
    for section in Section::ALL {
        app.stage(section);
    }
    made_up(app);
    let prefs = &mut app.prefs;
    prefs.sections = Section::ALL.to_vec();
    prefs.calendar_open = true;
    prefs.weather_open = true;
    prefs.mixer_open = true;
    prefs.notifications_open = true;
    prefs.recent_files_open = true;
    app.clipboard_open = true;
    app.tailscale_open = true;
}

#[test]
fn every_card_is_drawn() {
    for section in Section::ALL {
        let app = staged(section);
        assert!(app.section(section).is_some(), "{section:?} has a card");
        for (theme_name, theme) in themes() {
            let shot = popup(&app, &format!("card-{section:?}-{theme_name}").to_lowercase(), &theme);
            assert!(shot.colors() > 1, "{section:?} drawn in {theme_name}: {} colors", shot.colors());
        }
    }
}

/// What a hand does on each card in its demo, a move at a time, the card
/// drawn after each. Not the controls': their moves switch do not disturb
/// and keeping awake for real.
#[test]
fn every_card_plays_its_demo() {
    let theme = cosmic::Theme::dark();
    for section in Section::ALL.into_iter().filter(|s| *s != Section::Controls) {
        let mut app = staged(section);
        let id = app.popup.expect("an open popup");
        for (_, message) in app.script(section) {
            _ = app.update(message);
            draw(app.view_window(id), room(&app), &theme);
        }
        settle(&mut app);
        let shot = popup(&app, &format!("demo-{section:?}").to_lowercase(), &theme);
        assert!(shot.colors() > 1, "{section:?} drawn after its demo: {} colors", shot.colors());
    }
}

#[test]
fn every_page_is_drawn() {
    let mut app = app();
    made_up(&mut app);
    app.prefs.custom.push(crate::config::Custom { id: 7, name: "Deploy".into(), command: "true".into(), confirm: true, ..Default::default() });
    // Three workspaces, the second in use and floating; the window hint on.
    app.spaces = (1..=3).map(|n| workspaces::Space { id: n, name: n.to_string(), tiling: n != 2, active: n == 2 }).collect();
    app.windowing = desktop::Windowing { new_tiled: true, hint: true, hint_size: 2, gap: 4, ..Default::default() };
    let pages = [
        Page::Wifi,
        Page::Bluetooth,
        Page::Vpn,
        Page::Power,
        Page::Sound,
        Page::Hotspot,
        Page::Pomodoro,
        Page::Keyboard,
        Page::Dns,
        Page::KeepAwake,
        Page::Network,
        Page::Displays,
        Page::Drives,
        Page::Tiling,
        Page::Confirm(7),
        Page::Password,
    ];
    for page in pages {
        app.page = page;
        for (theme_name, theme) in themes() {
            let shot = popup(&app, &format!("page-{page:?}-{theme_name}").to_lowercase(), &theme);
            assert!(shot.colors() > 1, "{page:?} drawn in {theme_name}: {} colors", shot.colors());
        }
    }
}

/// Every card at once in each layout: as islands and on one surface, in
/// one to three columns, loose and dense.
#[test]
fn every_layout_is_drawn() {
    let theme = cosmic::Theme::dark();
    let mut app = app();
    everything(&mut app);
    let id = app.popup.expect("an open popup");
    for layout in [Layout::Dropdown, Layout::Side, Layout::SideLeft, Layout::Fullscreen] {
        app.prefs.layout = layout;
        for islands in [true, false] {
            app.prefs.islands = islands;
            for columns in 1..=3 {
                app.prefs.columns = Some(columns);
                for dense in [false, true] {
                    app.prefs.dense = dense;
                    draw(app.view_window(id), room(&app), &theme);
                }
            }
        }
        app.prefs.columns = Some(3);
        app.prefs.islands = true;
        app.prefs.dense = false;
        let shot = popup(&app, &format!("layout-{layout:?}").to_lowercase(), &theme);
        assert!(shot.colors() > 1, "{layout:?} drawn: {} colors", shot.colors());
    }
    // The cards tucked under "More", shut and open.
    app.prefs.layout = Layout::Dropdown;
    app.prefs.columns = Some(1);
    app.prefs.compact = true;
    for more in [false, true] {
        app.prefs.more_open = more;
        draw(app.view_window(id), room(&app), &theme);
    }
}

/// The popup on its way in: every entrance, at its start and half-way.
#[test]
fn the_popup_is_drawn_as_it_opens() {
    let theme = cosmic::Theme::dark();
    let mut app = app();
    everything(&mut app);
    let id = app.popup.expect("an open popup");
    for entrance in [Entrance::None, Entrance::Whole, Entrance::Panel, Entrance::Zipper, Entrance::Diagonal, Entrance::Columns] {
        app.prefs.entrance = entrance;
        for layout in [Layout::Dropdown, Layout::Side] {
            app.prefs.layout = layout;
            for spring in [false, true] {
                app.prefs.spring = spring;
                for since in [0, 300] {
                    app.opened = Instant::now().checked_sub(Duration::from_millis(since)).expect("a moment ago");
                    draw(app.view_window(id), room(&app), &theme);
                }
            }
        }
    }
}

#[test]
fn every_tile_is_drawn_in_every_style() {
    let mut app = app();
    app.prefs.sections = vec![Section::Controls];
    app.prefs.custom.push(crate::config::Custom { id: 1, name: "Deploy".into(), command: "true".into(), ..Default::default() });
    app.prefs.scenes.push(crate::config::Scene { id: 1, name: "Focus".into(), ..Default::default() });
    app.prefs.tiles = Tile::ALL.into_iter().chain([Tile::Custom(1), Tile::Scene(1)]).collect();
    for tile in app.prefs.tiles.clone() {
        // Each has a name, an icon and a state to show, here or not.
        let view = app.tile(tile);
        assert!(!view.title.is_empty(), "{tile:?} has a name");
    }
    for style in [crate::config::TileStyle::High, crate::config::TileStyle::Medium, crate::config::TileStyle::Low] {
        app.prefs.tile_style = style;
        for small in [false, true] {
            app.prefs.small = if small { app.prefs.tiles.clone() } else { Vec::new() };
            for (theme_name, theme) in themes() {
                let shot = popup(&app, &format!("tiles-{style:?}-{}-{theme_name}", if small { "small" } else { "wide" }).to_lowercase(), &theme);
                assert!(shot.colors() > 1, "tiles drawn {style:?} in {theme_name}: {} colors", shot.colors());
            }
        }
    }
}

/// What's typed in the open popup: the calculator, units, a timer, apps.
#[test]
fn the_search_is_drawn() {
    let theme = cosmic::Theme::dark();
    for query in ["2+2*3", "10 km in mi", "0xff in dec", "5 tea", "wifi", "zzzz nothing"] {
        let mut app = app();
        for letter in query.chars() {
            _ = app.update(Message::SearchType(letter.to_string()));
        }
        assert_eq!(app.query, query);
        let name: String = query.chars().filter(|c| c.is_alphanumeric()).collect();
        let shot = popup(&app, &format!("search-{name}"), &theme);
        assert!(shot.colors() > 1, "\"{query}\" drawn: {} colors", shot.colors());
        _ = app.update(Message::SearchMove { delta: 1, vertical: true });
        _ = app.update(Message::SearchBack);
        draw(app.view_window(app.popup.expect("an open popup")), room(&app), &theme);
    }
}

/// The panel's button: no icons, the ones on, all of them; along a
/// horizontal panel and a vertical one.
#[test]
fn the_panel_button_is_drawn() {
    use cosmic::applet::cosmic_panel_config::PanelAnchor;
    let mut app = app();
    everything(&mut app);
    app.popup = None;
    app.prefs.tiles = Tile::ALL.to_vec();
    for anchor in [PanelAnchor::Top, PanelAnchor::Left] {
        app.core.applet.anchor = anchor;
        let size = if anchor == PanelAnchor::Top { (900.0, 64.0) } else { (64.0, 900.0) };
        for icons in [PanelIcons::None, PanelIcons::Active, PanelIcons::All] {
            app.prefs.panel_icons = icons;
            for grouped in [false, true] {
                app.prefs.group_icons = grouped;
                for (theme_name, theme) in themes() {
                    let name = format!("panel-{anchor:?}-{icons:?}-{}-{theme_name}", if grouped { "grouped" } else { "apart" }).to_lowercase();
                    let shot = shoot(&name, app.view(), size, &theme);
                    assert!(shot.colors() > 1, "the panel's button drawn ({name}): {} colors", shot.colors());
                }
            }
        }
        // In an order set: the clock first, the rest turned round.
        app.prefs.panel_order = PanelItem::default_order(true).into_iter().rev().collect();
        for (theme_name, theme) in themes() {
            let name = format!("panel-{anchor:?}-ordered-{theme_name}").to_lowercase();
            let shot = shoot(&name, app.view(), size, &theme);
            assert!(shot.colors() > 1, "the panel's button drawn ({name}): {} colors", shot.colors());
        }
        app.prefs.panel_order.clear();
    }
}

/// Each thing on the panel as set: with nothing going on, the ones that
/// come and go are there only when set to always be (and a tile that's not
/// on the controls' card too); set never to, nothing is.
#[test]
fn each_thing_stands_on_the_panel_as_set() {
    use crate::config::PanelShow;
    let mut app = app();
    app.popup = None;
    app.notifications.clear();
    app.prefs.tiles.clear();
    let size = (1400.0, 48.0);
    let found = |app: &App| -> Vec<Solo> {
        let mut solos = Vec::new();
        for message in crate::headless::clicks(app.view(), size, iced::mouse::Button::Right, 6.0) {
            if let Message::Solo(solo, _) = message
                && !solos.contains(&solo)
            {
                solos.push(solo);
            }
        }
        solos
    };
    let idle = [Solo::Card(Section::Notifications), Solo::Page(Page::Vpn), Solo::Page(Page::Bluetooth), Solo::Page(Page::Pomodoro)];
    let as_it_comes = found(&app);
    for solo in idle {
        assert!(!as_it_comes.contains(&solo), "{solo:?} isn't there with nothing going on");
    }
    // A tile with a page behind it, not on the card.
    let tile = Tile::ALL.into_iter().find(|t| !t.has_status_icon() && app.available(*t) && app.tile(*t).page.is_some()).expect("a tile with a page");
    let page = Solo::Page(app.tile(tile).page.expect("its page"));
    assert!(!as_it_comes.contains(&page));
    for item in PanelItem::default_order(false) {
        app.prefs.set_panel_show(item, PanelShow::Always);
    }
    app.prefs.set_tile_show(tile, PanelShow::Always);
    let always = found(&app);
    for solo in idle.into_iter().chain([page]) {
        assert!(always.contains(&solo), "{solo:?} is always there: {always:?}");
    }
    for (theme_name, theme) in themes() {
        let shot = shoot(&format!("panel-always-{theme_name}"), app.view(), size, &theme);
        assert!(shot.colors() > 1, "the panel's button drawn in {theme_name}: {} colors", shot.colors());
    }
    // A tile that only does something: a right click does it.
    app.prefs.set_tile_show(Tile::Screenshot, PanelShow::Always);
    let done = crate::headless::clicks(app.view(), size, iced::mouse::Button::Right, 6.0);
    assert!(done.iter().any(|m| matches!(m, Message::TileClick(Tile::Screenshot))), "a right click takes the screenshot");
    app.prefs.set_tile_show(Tile::Screenshot, PanelShow::Never);
    // Never: none of them, and the button still opens the popup.
    for item in PanelItem::default_order(false) {
        app.prefs.set_panel_show(item, PanelShow::Never);
    }
    app.prefs.set_tile_show(tile, PanelShow::Never);
    assert_eq!(found(&app), Vec::new());
    assert!(crate::headless::clicks(app.view(), size, iced::mouse::Button::Left, 6.0).iter().any(|m| matches!(m, Message::Toggle)));
}

/// The left button anywhere on the panel's button opens the whole popup;
/// the right one over an icon, that icon's own, and nothing else.
#[test]
fn a_right_click_on_a_panel_icon_opens_its_own_popup() {
    use iced::mouse::Button;
    let mut app = app();
    everything(&mut app);
    app.popup = None;
    app.prefs.tiles = Tile::ALL.to_vec();
    app.prefs.panel_icons = PanelIcons::All;
    let size = (1400.0, 48.0);
    // (Hovering says more: the tooltips coming and going.)
    let clicks = |button| -> Vec<Message> {
        crate::headless::clicks(app.view(), size, button, 6.0).into_iter().filter(|m| !matches!(m, Message::Surface(_))).collect()
    };
    let left = clicks(Button::Left);
    assert!(left.iter().any(|m| matches!(m, Message::Toggle)), "the left button toggles the popup");
    if let Some(other) = left.iter().find(|m| !matches!(m, Message::Toggle)) {
        panic!("the left button only toggles the popup: {other:?}");
    }
    let right = clicks(Button::Right);
    let mut solos: Vec<Solo> = Vec::new();
    for message in &right {
        match message {
            // Laid out somewhere: the popup opens by it.
            Message::Solo(solo, at) => {
                assert!(at.width >= 1.0 && at.height >= 1.0, "{solo:?} at {at:?}");
                if !solos.contains(solo) {
                    solos.push(*solo);
                }
            }
            other => panic!("the right button says only which icon: {other:?}"),
        }
    }
    // The readouts' cards, and the pages behind the tiles that have one.
    for solo in [Solo::Card(Section::Audio), Solo::Card(Section::Usage), Solo::Card(Section::Calendar), Solo::Page(Page::Bluetooth), Solo::Page(Page::Power)] {
        assert!(solos.contains(&solo), "{solo:?} among {solos:?}");
    }
    // A tile with no page behind it (Do not disturb) opens nothing: with
    // its icon there, a right click finds no more to open than without it.
    let found = |app: &App| -> Vec<Solo> {
        let mut solos = Vec::new();
        for message in crate::headless::clicks(app.view(), size, Button::Right, 6.0) {
            if let Message::Solo(solo, _) = message
                && !solos.contains(&solo)
            {
                solos.push(solo);
            }
        }
        solos
    };
    assert!(app.tile(Tile::Dnd).page.is_none() && app.available(Tile::Dnd));
    app.prefs.tiles = Vec::new();
    let without = found(&app);
    app.prefs.tiles = vec![Tile::Dnd];
    assert_eq!(found(&app), without);
    // One with a page opens it.
    let paged = Tile::ALL.into_iter().find(|t| !t.has_status_icon() && app.available(*t) && app.tile(*t).page.is_some_and(|p| !without.contains(&Solo::Page(p))));
    let paged = paged.expect("a tile with a page of its own");
    app.prefs.tiles = vec![paged];
    assert!(found(&app).contains(&Solo::Page(app.tile(paged).page.expect("its page"))));
}

/// What a right click sets off: the icon's popup, put away by the same
/// click again or by the way back from its page, and giving way to the
/// whole popup at a left click.
#[test]
fn an_icons_own_popup_opens_and_gives_way() {
    let mut app = app();
    everything(&mut app);
    app.popup = None;
    app.core.set_main_window_id(Some(window::Id::unique()));
    let at = iced::Rectangle::new(iced::Point::new(10.0, 4.0), iced::Size::new(16.0, 16.0));
    // A card: open, unfolded, dropped down whatever the layout set.
    app.prefs.layout = Layout::Side;
    app.prefs.weather_open = false;
    (app.keys, app.shown) = (5, 2);
    _ = app.update(Message::Solo(Solo::Card(Section::Weather), at));
    assert!(app.popup.is_some());
    assert_eq!((app.solo, app.page, app.layout(), app.solo_at), (Some(Solo::Card(Section::Weather)), Page::Main, Layout::Dropdown, at));
    // Shown unfolded there, the setting left as it was.
    assert!(!app.prefs.weather_open && app.unfolded(Section::Weather, app.prefs.weather_open));
    // Only its card's is read: the slow cards' turn isn't used up.
    assert!(app.slow_at.is_none());
    // The same icon again puts it away; what came meanwhile stays unread.
    _ = app.update(Message::Solo(Solo::Card(Section::Weather), at));
    assert!(app.popup.is_none());
    assert_eq!(app.shown, 2);
    // A page: the way back from it closes the popup, there being no main page behind.
    _ = app.update(Message::Solo(Solo::Page(Page::Bluetooth), at));
    assert!(app.popup.is_some());
    assert_eq!(app.page, Page::Bluetooth);
    // Back from the password prompt: to the page, not to a main page.
    app.page = Page::Password;
    _ = app.update(Message::PasswordCancel);
    assert_eq!(app.page, Page::Bluetooth);
    _ = app.update(Message::Page(Page::Main));
    assert!(app.popup.is_none());
    // Another icon while one's is open: that one's instead.
    _ = app.update(Message::Solo(Solo::Page(Page::Power), at));
    _ = app.update(Message::Solo(Solo::Card(Section::Audio), at));
    assert_eq!((app.solo, app.page), (Some(Solo::Card(Section::Audio)), Page::Main));
    assert!(app.popup.is_some());
    // The left button: the whole popup in its place, as it's set.
    app.prefs.layout = Layout::Dropdown;
    _ = app.update(Message::Toggle);
    assert!(app.popup.is_some());
    assert_eq!((app.solo, app.layout()), (None, Layout::Dropdown));
    _ = app.update(Message::Toggle);
    assert!(app.popup.is_none());
    assert_eq!(app.shown, 5);
}

/// An icon's own popup: its card alone, or its page, by the icon.
#[test]
fn an_icons_own_popup_is_drawn() {
    let mut app = app();
    everything(&mut app);
    for islands in [false, true] {
        app.prefs.islands = islands;
        for solo in [
            Solo::Card(Section::Notifications),
            Solo::Card(Section::Calendar),
            Solo::Card(Section::Audio),
            Solo::Card(Section::System),
            Solo::Card(Section::Usage),
            Solo::Card(Section::Weather),
            Solo::Page(Page::Wifi),
            Solo::Page(Page::Bluetooth),
            Solo::Page(Page::Vpn),
            Solo::Page(Page::Power),
            Solo::Page(Page::Pomodoro),
        ] {
            // Whatever the whole popup's layout: an icon's own drops down.
            app.prefs.layout = Layout::Fullscreen;
            app.solo = Some(solo);
            app.page = match solo {
                Solo::Page(page) => page,
                Solo::Card(_) => Page::Main,
            };
            assert_eq!(app.layout(), Layout::Dropdown);
            assert_eq!(app.columns(), 1);
            for (theme_name, theme) in themes() {
                let name = format!("solo-{solo:?}-{islands}-{theme_name}").to_lowercase().replace(['(', ')'], "-");
                let shot = shoot(&name, app.view_window(app.popup.expect("an open popup")), (app.main_width().max(WIDTH) + 60.0, 1080.0), &theme);
                assert!(shot.colors() > 1, "{solo:?} drawn in {theme_name}: {} colors", shot.colors());
            }
        }
    }
    // The card of a column made wide comes as wide alone.
    app.prefs.columns = Some(3);
    app.prefs.column_slots = [2, 5, 2];
    app.prefs.placement = vec![(Section::Weather, 1)];
    app.solo = Some(Solo::Card(Section::Weather));
    assert_eq!(app.main_width(), column_width(5) + GUTTER);
    app.solo = Some(Solo::Page(Page::Wifi));
    assert_eq!(app.column_widths(), vec![WIDTH]);
}

/// More to-dos than the card shows at once: the rest scroll, in any order.
#[test]
fn many_tasks_scroll() {
    use crate::config::TaskSort;
    let mut app = staged(Section::Tasks);
    let today = app.now.date();
    app.tasks = Some((0..30).map(|n| tasks::made_up(&format!("To-do {n}"), (n % 3 == 0).then_some(today))).collect());
    for sort in [TaskSort::Due, TaskSort::Newest, TaskSort::Oldest, TaskSort::Name] {
        _ = app.update(Message::TaskSort(sort));
        assert_eq!(app.prefs.task_sort, sort);
        for (theme_name, theme) in themes() {
            let shot = popup(&app, &format!("tasks-many-{sort:?}-{theme_name}").to_lowercase(), &theme);
            assert!(shot.colors() > 1, "the to-dos drawn in {theme_name}: {} colors", shot.colors());
        }
    }
    assert_eq!(app.tasks.as_ref().map(Vec::len), Some(30));
}

/// The to-dos' tree: a group made, a to-do dragged under it and back out,
/// the group folded with a click and deleted; the card drawn on the way,
/// and its rows answering the pointer.
#[test]
fn the_tasks_tree_is_dragged_together() {
    use crate::config::TaskNode;
    let mut app = staged(Section::Tasks);
    app.tasks = Some((0..12).map(|n| tasks::made_up(&format!("To-do {n}"), None)).collect());
    app.task_input = "Home".into();
    _ = app.update(Message::AddTaskGroup);
    let group = TaskNode::Group(app.prefs.task_groups[0].id);
    let todo = |n: u8| TaskNode::Task(format!("To-do {n}"));
    let drag = |app: &mut App, node: TaskNode, over: Option<TaskNode>| {
        _ = app.update(Message::TaskDrag(node));
        _ = app.update(Message::TaskDragOver(over.clone()));
        _ = app.update(Message::TaskDrop(over));
        // (Heard by all, after the row's own word.)
        _ = app.update(Message::TaskDragEnd);
    };
    drag(&mut app, todo(1), Some(group.clone()));
    drag(&mut app, todo(2), Some(todo(1)));
    assert_eq!(app.prefs.task_under, vec![(todo(1), group.clone()), (todo(2), todo(1))]);
    // Held over the head, last seen there, and let go outside every row
    // (a list that scrolls never says the pointer left): nothing moves.
    _ = app.update(Message::TaskDrag(todo(2)));
    _ = app.update(Message::TaskDragOver(None));
    for (theme_name, theme) in themes() {
        let shot = popup(&app, &format!("tasks-tree-{theme_name}"), &theme);
        assert!(shot.colors() > 1, "the tree drawn in {theme_name}: {} colors", shot.colors());
    }
    _ = app.update(Message::TaskDragEnd);
    assert_eq!(app.prefs.task_under.len(), 2);
    assert!(app.task_drag.is_none() && app.task_over.is_none());
    // Onto the head: out again.
    drag(&mut app, todo(2), None);
    assert_eq!(app.prefs.task_under, vec![(todo(1), group.clone())]);
    // The rows take the press; and with one held, they and the head the
    // release. With none held a passing pointer says nothing.
    let sweep = |app: &App| crate::headless::clicks(app.view_window(app.popup.expect("an open popup")), room(app), iced::mouse::Button::Left, 8.0);
    let said = sweep(&app);
    assert!(said.iter().any(|m| matches!(m, Message::TaskDrag(TaskNode::Task(_)))), "a to-do is picked up");
    assert!(said.iter().any(|m| matches!(m, Message::TaskDrag(TaskNode::Group(_)))), "a group is picked up");
    assert!(!said.iter().any(|m| matches!(m, Message::TaskDragOver(_) | Message::TaskDragOut(_) | Message::TaskDrop(_))), "nothing held, nothing heard");
    app.task_drag = Some(todo(3));
    let said = sweep(&app);
    assert!(said.iter().any(|m| matches!(m, Message::TaskDrop(Some(TaskNode::Task(_))))), "let go on a to-do");
    assert!(said.iter().any(|m| matches!(m, Message::TaskDrop(None))), "and on the head");
    _ = app.update(Message::TaskDragEnd);
    // Ticked off (here a preview's, gone at once): out of the tree, what
    // was under it in its place.
    drag(&mut app, todo(2), Some(todo(1)));
    _ = app.update(Message::CompleteTask("To-do 1".into()));
    assert_eq!(app.prefs.task_under, vec![(todo(2), group.clone())]);
    // A click on the group folds it.
    drag(&mut app, group.clone(), Some(group.clone()));
    assert!(app.prefs.task_groups[0].closed);
    assert_eq!(tasks::tree(app.tasks.as_deref().unwrap(), &app.prefs.task_groups, &app.prefs.task_under, None).len(), 11);
    _ = app.update(Message::RemoveTaskGroup(app.prefs.task_groups[0].id));
    assert!(app.prefs.task_groups.is_empty() && app.prefs.task_under.is_empty());
}

#[test]
fn the_header_menus_are_drawn() {
    let app = app();
    for which in [HeaderMenu::Account, HeaderMenu::Power] {
        for (theme_name, theme) in themes() {
            let shot = shoot(&format!("menu-{which:?}-{theme_name}").to_lowercase(), app.menu_view(which, window::Id::unique()), (320.0, 320.0), &theme);
            assert!(shot.colors() > 1, "{which:?} drawn in {theme_name}: {} colors", shot.colors());
        }
    }
}

/// The desktop's stacks: every card pinned, each stack drawn, and the
/// editor over them.
#[test]
fn every_card_is_drawn_on_the_desktop() {
    let (mut app, _) = App::init(
        app::Core::default(),
        Flags::Widgets {
            open_edit: false,
            open_fullscreen: false,
            keyed: false,
        },
    );
    everything(&mut app);
    app.prefs.desktop_stacks.clear();
    for section in Section::ALL {
        app.prefs.pin_card(section, (1920, 1080), widgets::SafeInsets::default());
    }
    assert!(!app.prefs.desktop_stacks.is_empty());
    for stack in app.prefs.desktop_stacks.clone() {
        for (theme_name, theme) in themes() {
            let name = format!("desktop-stack-{}-{theme_name}", stack.id);
            let shot = shoot(&name, app.desktop_stack_view(stack.id), (stack.width as f32 + 20.0, 1080.0), &theme);
            assert!(shot.colors() > 1, "stack {} ({:?}) drawn in {theme_name}: {} colors", stack.id, stack.cards, shot.colors());
        }
    }
    for (theme_name, theme) in themes() {
        let shot = shoot(&format!("desktop-editor-{theme_name}"), app.grid_overlay_view(), (1920.0, 1080.0), &theme);
        assert!(shot.colors() > 1, "the editor drawn in {theme_name}: {} colors", shot.colors());
    }
}
