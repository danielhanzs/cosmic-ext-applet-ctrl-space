// SPDX-License-Identifier: GPL-3.0-only

//! StatusNotifierItem tray icon and `com.canonical.dbusmenu` context menu for
//! `--standalone` mode, using `zbus` with no extra dependencies.

use std::collections::HashMap;

use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, Stream, StreamExt, channel::mpsc};
use zbus::{MatchRule, MessageStream, OwnedVariant, Variant};

const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";

const ID_SETTINGS: i32 = 1;
const ID_EDIT_WIDGETS: i32 = 2;
const ID_QUIT: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Activate { x: i32, y: i32 },
    Settings,
    EditWidgets,
    Quit,
}

type MenuItemTuple = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);

fn menu_item(id: i32, label: &str) -> OwnedVariant {
    let mut props: HashMap<String, OwnedVariant> = HashMap::new();
    props.insert(
        "label".into(),
        OwnedVariant::try_from(Variant::Str(label.to_string().into())).expect("string variant"),
    );
    props.insert("enabled".into(), OwnedVariant::from(true));
    props.insert("visible".into(), OwnedVariant::from(true));
    let tuple: MenuItemTuple = (id, props, Vec::new());
    OwnedVariant::try_from(Variant::from(tuple)).expect("menu item variant")
}

/// Pure dbusmenu layout builder with the three tray menu items.
pub fn menu_layout() -> (u32, MenuItemTuple) {
    let t = &*crate::i18n::T;
    let children = vec![
        menu_item(ID_SETTINGS, t.ctrl_space_settings),
        menu_item(ID_EDIT_WIDGETS, t.edit_widgets),
        menu_item(ID_QUIT, t.quit),
    ];
    let mut root_props = HashMap::new();
    root_props.insert(
        "children-display".into(),
        OwnedVariant::try_from(Variant::Str("submenu".to_string().into())).expect("string variant"),
    );
    (1, (0, root_props, children))
}

struct StatusNotifierItem {
    tx: mpsc::Sender<Event>,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl StatusNotifierItem {
    #[zbus(property)]
    fn category(&self) -> &str {
        "SystemServices"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "ctrl-space"
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        "Ctrl Space"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        crate::APP_ID
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> zbus::ObjectPath<'static> {
        zbus::ObjectPath::from_static_str_unchecked(MENU_PATH)
    }

    async fn activate(&mut self, x: i32, y: i32) {
        let _ = self.tx.try_send(Event::Activate { x, y });
    }

    async fn secondary_activate(&mut self, x: i32, y: i32) {
        let _ = self.tx.try_send(Event::Activate { x, y });
    }

    async fn context_menu(&mut self, _x: i32, _y: i32) {
        // Menu is provided via `com.canonical.dbusmenu` at `/MenuBar`.
    }
}

struct DbusMenu {
    tx: mpsc::Sender<Event>,
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl DbusMenu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    fn get_layout(&self, _parent_id: i32, _recursion_depth: i32, _property_names: Vec<String>) -> (u32, MenuItemTuple) {
        menu_layout()
    }

    fn get_group_properties(
        &self,
        _ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedVariant>)> {
        Vec::new()
    }

    async fn event(&mut self, id: i32, event_id: String, _data: OwnedVariant, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let ev = match id {
            ID_SETTINGS => Event::Settings,
            ID_EDIT_WIDGETS => Event::EditWidgets,
            ID_QUIT => Event::Quit,
            _ => return,
        };
        let _ = self.tx.try_send(ev);
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
}

async fn register(conn: &zbus::Connection, service_name: &str) -> zbus::Result<()> {
    conn.call_method(
        Some(WATCHER_NAME),
        WATCHER_PATH,
        Some(WATCHER_NAME),
        "RegisterStatusNotifierItem",
        &(service_name,),
    )
    .await
    .map(drop)
}

/// Registers the SNI item and dbusmenu on `conn`, re-registering whenever
/// `org.kde.StatusNotifierWatcher` appears on the bus.
pub fn serve(conn: zbus::Connection) -> impl Stream<Item = Event> {
    let (tx, rx) = mpsc::channel(16);
    tokio::spawn(async move {
        let service_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        let item = StatusNotifierItem { tx: tx.clone() };
        let menu = DbusMenu { tx };
        if let Err(err) = conn.object_server().at(ITEM_PATH, item).await {
            tracing::warn!("tray: cannot export StatusNotifierItem: {err}");
            return;
        }
        if let Err(err) = conn.object_server().at(MENU_PATH, menu).await {
            tracing::warn!("tray: cannot export dbusmenu: {err}");
            return;
        }
        if let Err(err) = conn.request_name(service_name.as_str()).await {
            tracing::warn!("tray: cannot request bus name {service_name}: {err}");
            return;
        }
        if let Err(err) = register(&conn, &service_name).await {
            tracing::warn!("tray: StatusNotifierWatcher unavailable ({err}); will register when it appears");
        }
        let Ok(rule) = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")
            .interface("org.freedesktop.DBus")
            .member("NameOwnerChanged")
            .arg(0, WATCHER_NAME)
            .build()
        else {
            return;
        };
        let Ok(mut stream) = MessageStream::for_match_rule(rule, &conn, std::num::NonZero::new(4)).await else {
            return;
        };
        while let Some(Ok(msg)) = stream.next().await {
            if let Ok((_name, _old, new_owner)) = msg.body().deserialize::<(String, String, String)>()
                && !new_owner.is_empty()
                && let Err(err) = register(&conn, &service_name).await
            {
                tracing::warn!("tray: re-register failed: {err}");
            }
        }
    });
    rx
}

pub fn subscription() -> Subscription<Event> {
    Subscription::run_with("tray", |_| {
        stream::channel(16, |mut out: mpsc::Sender<Event>| async move {
            let Ok(conn) = zbus::Connection::session().await else {
                return futures::future::pending().await;
            };
            let mut events = std::pin::pin!(serve(conn));
            while let Some(ev) = events.next().await {
                if out.send(ev).await.is_err() {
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
    use std::sync::Arc;
    use tokio::sync::Notify;

    #[test]
    fn menu_has_three_items() {
        let (_rev, (root, _props, children)) = menu_layout();
        assert_eq!(root, 0);
        assert_eq!(children.len(), 3);
    }

    struct FakeWatcher {
        registered: Arc<Notify>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl FakeWatcher {
        async fn register_status_notifier_item(&self, _service: String) {
            self.registered.notify_one();
        }
    }

    #[tokio::test]
    async fn registers_when_watcher_appears() {
        let Some(bus) = crate::bus::PrivateBus::start() else { return };
        let client_conn = bus.connect().await;
        let _events = serve(client_conn);
        // Give serve() a moment to run without a watcher and install its match rule.
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;

        let watcher_conn = bus.connect().await;
        let registered = Arc::new(Notify::new());
        watcher_conn
            .object_server()
            .at(
                WATCHER_PATH,
                FakeWatcher {
                    registered: registered.clone(),
                },
            )
            .await
            .unwrap();
        watcher_conn.request_name(WATCHER_NAME).await.unwrap();

        tokio::time::timeout(std::time::Duration::from_secs(2), registered.notified())
            .await
            .expect("tray should register when watcher appears");
    }
}
