// SPDX-License-Identifier: GPL-3.0-only

//! The to-dos of the task lists synced to the system (Evolution Data
//! Server: Google Tasks, Nextcloud, local lists…), the open ones, and
//! ticking them off.

use jiff::civil;
use zbus::OwnedObjectPath;

use crate::config::{TaskGroup, TaskNode, TaskSort};

#[derive(Debug, Clone)]
pub struct Task {
    /// Its own id, which stays as lists are read again.
    pub uid: String,
    pub summary: String,
    pub due: Option<civil::Date>,
    /// When it was added, as its list wrote it ("20261110T120000Z"): later
    /// ones sort after. Empty when the list didn't say.
    created: String,
    /// Its list's own id and name; empty: of no list (made up).
    list_id: String,
    list_name: String,
    /// Its list, and itself as EDS gave it, to write back done.
    list: (String, OwnedObjectPath),
    ics: String,
}

/// A made-up to-do for previews, its id what it says: of no list, and
/// never written (a preview adds to and ticks off its own list only).
pub fn made_up(summary: &str, due: Option<civil::Date>) -> Task {
    Task { uid: summary.into(), summary: summary.into(), due, created: String::new(), list_id: String::new(), list_name: String::new(), list: (String::new(), OwnedObjectPath::try_from("/").expect("a path")), ics: String::new() }
}

/// Made-up to-dos for previews: no one's own.
pub fn preview(today: civil::Date) -> Vec<Task> {
    let day = |days: i64| Some(today.saturating_add(jiff::Span::new().days(days)));
    [("Book the train tickets", day(0)), ("Water the plants", day(1)), ("Send the invoice", day(3)), ("Renew the library card", None)]
        .into_iter()
        .map(|(summary, due)| made_up(summary, due))
        .collect()
}

/// The open to-dos, the soonest due first; None: no task service.
pub async fn open() -> Option<Vec<Task>> {
    read().await.inspect_err(|err| tracing::info!("tasks: {err}")).ok()
}

async fn read() -> zbus::Result<Vec<Task>> {
    let conn = crate::bus::session().await?;
    let mut tasks = Vec::new();
    for (list, list_id, list_name) in crate::calendar::open_named(&conn, "Task List", "OpenTaskList").await? {
        let reply = conn
            .call_method(Some(list.0.as_str()), &list.1, Some(CALENDAR), "GetObjectList", &("#t",))
            .await
            .and_then(|r| r.body().deserialize::<Vec<String>>().map_err(Into::into));
        match reply {
            Ok(objects) => tasks.extend(objects.into_iter().filter_map(|ics| {
                let open = parse(&ics)?;
                Some(Task {
                    uid: open.uid,
                    summary: open.summary,
                    due: open.due,
                    created: open.created,
                    list_id: list_id.clone(),
                    list_name: list_name.clone(),
                    list: list.clone(),
                    ics,
                })
            })),
            Err(err) => tracing::warn!("task list: {err}"),
        }
    }
    sort(&mut tasks, TaskSort::Due);
    Ok(tasks)
}

/// The to-dos put in the order asked for. Ones whose list didn't say when
/// they were added count as the oldest; equal ones stay as they were.
pub fn sort(tasks: &mut [Task], by: TaskSort) {
    match by {
        // Undated ones last.
        TaskSort::Due => tasks.sort_by(|a, b| (a.due.is_none(), a.due, &a.summary).cmp(&(b.due.is_none(), b.due, &b.summary))),
        TaskSort::Newest => tasks.sort_by(|a, b| b.created.cmp(&a.created)),
        TaskSort::Oldest => tasks.sort_by(|a, b| a.created.cmp(&b.created)),
        TaskSort::Name => tasks.sort_by_cached_key(|t| t.summary.to_lowercase()),
    }
}

/// A row of the to-dos' card.
#[derive(Clone, Copy)]
pub enum Row<'a> {
    Task(&'a Task),
    Group(&'a TaskGroup),
    /// A task list, the group of its own to-dos.
    List { id: &'a str, name: &'a str, closed: bool },
}

impl Row<'_> {
    pub fn node(&self) -> TaskNode {
        match self {
            Row::Task(task) => TaskNode::Task(task.uid.clone()),
            Row::Group(group) => TaskNode::Group(group.id),
            Row::List { id, .. } => TaskNode::List(id.to_string()),
        }
    }
}

/// The card's rows from the top, each with how deep it sits: the groups
/// (as made), the task lists (by name, when there's more than one; `lists`:
/// the folded ones' ids, None: not shown) and then the to-dos (as sorted), under each its own the same
/// way. A to-do put nowhere sits under its list. What a folded group holds
/// is left out; one whose parent is gone (ticked off elsewhere) or leads
/// back to itself sits where it would by itself.
pub fn tree<'a>(tasks: &'a [Task], groups: &'a [TaskGroup], under: &[(TaskNode, TaskNode)], lists: Option<&[String]>) -> Vec<(u8, Row<'a>)> {
    use std::collections::HashMap;
    let mut homes: Vec<(&str, &str)> = match lists {
        Some(_) => tasks.iter().filter(|t| !t.list_id.is_empty()).map(|t| (t.list_name.as_str(), t.list_id.as_str())).collect(),
        None => Vec::new(),
    };
    homes.sort_unstable();
    homes.dedup();
    // One list alone needs no row to tell it from the others.
    if homes.len() < 2 {
        homes.clear();
    }
    let homes = homes.into_iter().map(|(name, id)| Row::List { id, name, closed: lists.is_some_and(|closed| closed.iter().any(|c| c == id)) });
    let rows: Vec<Row> = groups.iter().map(Row::Group).chain(homes).chain(tasks.iter().map(Row::Task)).collect();
    let nodes: Vec<TaskNode> = rows.iter().map(Row::node).collect();
    let at: HashMap<&TaskNode, usize> = nodes.iter().enumerate().map(|(i, node)| (node, i)).collect();
    let home: HashMap<&str, usize> = rows.iter().enumerate().filter_map(|(i, row)| if let Row::List { id, .. } = row { Some((*id, i)) } else { None }).collect();
    let mut parent: Vec<Option<usize>> = rows.iter().map(|row| if let Row::Task(task) = row { home.get(task.list_id.as_str()).copied() } else { None }).collect();
    for (child, over) in under {
        if let (Some(&child), Some(&over)) = (at.get(child), at.get(over)) {
            parent[child] = Some(over);
        }
    }
    // A ring (a hand-edited file) is cut where it is met.
    for i in 0..rows.len() {
        let (mut up, mut steps) = (parent[i], 0);
        while let Some(p) = up {
            steps += 1;
            if p == i || steps > rows.len() {
                parent[i] = None;
                break;
            }
            up = parent[p];
        }
    }
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); rows.len()];
    let mut tops = Vec::new();
    for (i, over) in parent.iter().enumerate() {
        match over {
            Some(over) => kids[*over].push(i),
            None => tops.push(i),
        }
    }
    let mut out = Vec::with_capacity(rows.len());
    let mut stack: Vec<(u8, usize)> = tops.into_iter().rev().map(|i| (0, i)).collect();
    while let Some((depth, i)) = stack.pop() {
        out.push((depth, rows[i]));
        if !matches!(rows[i], Row::Group(TaskGroup { closed: true, .. }) | Row::List { closed: true, .. }) {
            stack.extend(kids[i].iter().rev().map(|k| (depth.saturating_add(1), *k)));
        }
    }
    out
}

/// Puts `node` under `over` (None: back at the top). Not under itself or
/// what's under it: that stays as it was.
pub fn put_under(under: &mut Vec<(TaskNode, TaskNode)>, node: TaskNode, over: Option<TaskNode>) {
    if let Some(over) = &over {
        // Up from where it would go: meeting itself there is a ring.
        let (mut up, mut steps) = (Some(over), 0);
        while let Some(at) = up {
            if *at == node || steps > under.len() {
                return;
            }
            steps += 1;
            up = under.iter().find(|(child, _)| child == at).map(|(_, parent)| parent);
        }
    }
    under.retain(|(child, _)| *child != node);
    if let Some(over) = over {
        under.push((node, over));
    }
}

/// Takes `node` out of the tree (ticked off, or a group deleted): what was
/// under it moves up to where it was.
pub fn take_out(under: &mut Vec<(TaskNode, TaskNode)>, node: &TaskNode) {
    let over = under.iter().find(|(child, _)| child == node).map(|(_, parent)| parent.clone());
    under.retain(|(child, _)| child != node);
    match over {
        Some(over) => under.iter_mut().filter(|(_, parent)| parent == node).for_each(|(_, parent)| *parent = over.clone()),
        None => under.retain(|(_, parent)| parent != node),
    }
}

const CALENDAR: &str = "org.gnome.evolution.dataserver.Calendar";

/// Ticks a to-do off in its list.
pub async fn complete(task: Task) {
    let now = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string();
    let ics = done(&task.ics, &now);
    let conn = match crate::bus::session().await {
        Ok(conn) => conn,
        Err(err) => return tracing::warn!("task: {err}"),
    };
    let reply = conn
        .call_method(Some(task.list.0.as_str()), &task.list.1, Some(CALENDAR), "ModifyObjects", &(vec![ics], "this", 0u32))
        .await;
    if let Err(err) = reply {
        tracing::warn!("task done: {err}");
    }
}

/// Adds a to-do, to the user's account's list if there is one.
pub async fn add(summary: String) -> zbus::Result<()> {
    let now = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string();
    let ics = format!(
        "BEGIN:VTODO\r\nUID:{}\r\nDTSTAMP:{now}\r\nCREATED:{now}\r\nSUMMARY:{}\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO",
        crate::calendar::new_uid()?,
        crate::calendar::escape(summary.trim())
    );
    crate::calendar::add("Task List", "OpenTaskList", ics).await
}

/// Long lines go on in lines that start with a space or a tab.
fn unfold(ics: &str) -> String {
    ics.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", "").replace("\n\t", "").replace('\r', "")
}

struct Open {
    uid: String,
    summary: String,
    due: Option<civil::Date>,
    created: String,
}

/// An open to-do; None: done, or not a to-do. Only the VTODO's own lines
/// count, not those of what's inside it (alarms).
fn parse(ics: &str) -> Option<Open> {
    let (mut uid, mut summary, mut due, mut done, mut todo) = (String::new(), None, None, false, false);
    // When it was added; else when it was last written, which every one has.
    let (mut created, mut stamped) = (None, None);
    let mut inner = 0;
    for line in unfold(ics).lines() {
        match line {
            "BEGIN:VTODO" => todo = true,
            "END:VTODO" => break,
            _ if !todo => {}
            _ if line.starts_with("BEGIN:") => inner += 1,
            _ if line.starts_with("END:") => inner -= 1,
            _ if inner > 0 => {}
            _ => {
                let Some((name, value)) = line.split_once(':') else { continue };
                match name.split(';').next().unwrap_or(name) {
                    "UID" => uid = value.to_string(),
                    "SUMMARY" => summary = Some(value.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ")),
                    "STATUS" => done |= value == "COMPLETED" || value == "CANCELLED",
                    "COMPLETED" => done = true,
                    "DUE" => due = due_day(value),
                    "CREATED" => created = Some(value.to_string()),
                    "DTSTAMP" => stamped = Some(value.to_string()),
                    _ => {}
                }
            }
        }
    }
    (todo && !done).then(|| Open { uid, summary: summary.unwrap_or_default(), due, created: created.or(stamped).unwrap_or_default() })
}

/// "20261110", or "20261110T120000" (floating), or "…Z" (UTC, so the day
/// here may differ).
fn due_day(value: &str) -> Option<civil::Date> {
    if let Some(utc) = value.strip_suffix('Z') {
        let at = civil::DateTime::strptime("%Y%m%dT%H%M%S", utc).ok()?;
        return Some(at.to_zoned_datetime(jiff::tz::TimeZone::UTC).ok()?.with_time_zone(jiff::tz::TimeZone::system()).date());
    }
    civil::Date::strptime("%Y%m%d", value.get(..8)?).ok()
}

/// The to-do marked done at `now` (UTC, "20261110T120000Z"): its own
/// status lines replaced, wherever the VTODO sits.
fn done(ics: &str, now: &str) -> String {
    let mut out = Vec::new();
    let (mut todo, mut inner) = (false, 0);
    for line in unfold(ics).lines() {
        let own = todo && inner == 0;
        match line {
            "BEGIN:VTODO" => todo = true,
            "END:VTODO" => {
                out.extend(["STATUS:COMPLETED".to_string(), format!("COMPLETED:{now}"), "PERCENT-COMPLETE:100".to_string()]);
                todo = false;
            }
            _ if todo && line.starts_with("BEGIN:") => inner += 1,
            _ if todo && line.starts_with("END:") => inner -= 1,
            _ => {}
        }
        let name = line.split([':', ';']).next().unwrap_or("");
        if !(own && matches!(name, "STATUS" | "COMPLETED" | "PERCENT-COMPLETE")) {
            out.push(line.to_string());
        }
    }
    out.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODO: &str = "BEGIN:VTODO\r\nUID:1\r\nSUMMARY:Buy milk\\, \r\n eggs\r\nDUE;VALUE=DATE:20261112\r\n\
                        STATUS:NEEDS-ACTION\r\nBEGIN:VALARM\r\nSTATUS:X\r\nEND:VALARM\r\nEND:VTODO";

    #[test]
    fn reads_and_ticks_off() {
        let open = parse(TODO).unwrap();
        assert_eq!((open.uid.as_str(), open.summary.as_str(), open.due), ("1", "Buy milk, eggs", Some(civil::date(2026, 11, 12))));
        let ticked = done(TODO, "20261110T080000Z");
        assert!(ticked.contains("STATUS:COMPLETED\r\nCOMPLETED:20261110T080000Z\r\nPERCENT-COMPLETE:100\r\nEND:VTODO"));
        assert!(!ticked.contains("NEEDS-ACTION"));
        // The alarm's own lines stay.
        assert!(ticked.contains("BEGIN:VALARM\r\nSTATUS:X\r\nEND:VALARM"));
        assert!(parse(&ticked).is_none());
        // Inside a calendar too.
        let wrapped = format!("BEGIN:VCALENDAR\r\n{TODO}\r\nEND:VCALENDAR");
        assert!(parse(&wrapped).is_some());
        assert!(parse(&done(&wrapped, "20261110T080000Z")).is_none());
        assert!(parse("BEGIN:VEVENT\r\nSUMMARY:x\r\nEND:VEVENT").is_none());
    }

    #[test]
    fn sorts_as_asked() {
        let task = |summary: &str, due: Option<i8>, created: &str| Task {
            created: created.into(),
            ..made_up(summary, due.map(|day| civil::date(2026, 11, day)))
        };
        let mut tasks = vec![task("b", None, "20261103T000000Z"), task("C", Some(12), "20261101T000000Z"), task("a", Some(10), "")];
        let names = |tasks: &[Task]| tasks.iter().map(|t| t.summary.clone()).collect::<Vec<_>>().join("");
        sort(&mut tasks, TaskSort::Due);
        assert_eq!(names(&tasks), "aCb");
        sort(&mut tasks, TaskSort::Newest);
        assert_eq!(names(&tasks), "bCa");
        sort(&mut tasks, TaskSort::Oldest);
        assert_eq!(names(&tasks), "aCb");
        sort(&mut tasks, TaskSort::Name);
        assert_eq!(names(&tasks), "abC");
        // When it was added, or else when it was last written.
        assert_eq!(parse("BEGIN:VTODO\r\nDTSTAMP:2\r\nCREATED:1\r\nEND:VTODO").unwrap().created, "1");
        assert_eq!(parse("BEGIN:VTODO\r\nDTSTAMP:2\r\nEND:VTODO").unwrap().created, "2");
    }

    #[test]
    fn the_tree_is_laid_out_and_kept_whole() {
        use TaskNode::{Group, Task as T};
        let t = |uid: &str| T(uid.to_string());
        let tasks = vec![made_up("a", None), made_up("b", None), made_up("c", None)];
        let mut groups = vec![TaskGroup { id: 1, name: "Home".into(), closed: false }];
        let mut under = Vec::new();
        let shown = |groups: &[TaskGroup], under: &[(TaskNode, TaskNode)]| {
            tree(&tasks, groups, under, None)
                .iter()
                .map(|(depth, row)| match row {
                    Row::Task(task) => format!("{depth}{}", task.summary),
                    Row::Group(group) => format!("{depth}{}", group.name),
                    Row::List { name, .. } => format!("{depth}{name}"),
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        // Each list the group of its own, by name; one put elsewhere leaves
        // it, a folded one hides its own, and one of no list stays out.
        let of = |summary: &str, id: &str, name: &str| Task { list_id: id.into(), list_name: name.into(), ..made_up(summary, None) };
        let listed = vec![of("x", "2", "Work"), of("y", "1", "Home"), of("z", "2", "Work"), made_up("w", None)];
        let lines = |under: &[(TaskNode, TaskNode)], closed: &[String]| {
            tree(&listed, &[], under, Some(closed)).iter().map(|(depth, row)| format!("{depth}{:?}", row.node())).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(lines(&[], &[]), r#"0List("1") 1Task("y") 0List("2") 1Task("x") 1Task("z") 0Task("w")"#);
        assert_eq!(lines(&[(t("z"), t("y"))], &["2".to_string()]), r#"0List("1") 1Task("y") 2Task("z") 0List("2") 0Task("w")"#);
        assert_eq!(tree(&listed, &[], &[], None).len(), 4);
        assert_eq!(tree(&listed[1..2], &[], &[], Some(&[])).len(), 1);
        assert_eq!(shown(&groups, &under), "0Home 0a 0b 0c");
        put_under(&mut under, t("b"), Some(Group(1)));
        put_under(&mut under, t("c"), Some(t("b")));
        assert_eq!(shown(&groups, &under), "0Home 1b 2c 0a");
        // Not under what's under it, nor itself.
        put_under(&mut under, t("b"), Some(t("c")));
        put_under(&mut under, t("b"), Some(t("b")));
        assert_eq!(shown(&groups, &under), "0Home 1b 2c 0a");
        // Folded: its own out of sight.
        groups[0].closed = true;
        assert_eq!(shown(&groups, &under), "0Home 0a");
        groups[0].closed = false;
        // Ticked off: what was under it moves up into its place.
        take_out(&mut under, &t("b"));
        assert_eq!(under, vec![(t("c"), Group(1))]);
        // Back at the top; and a parent that's gone leaves it there.
        put_under(&mut under, t("c"), None);
        assert!(under.is_empty());
        assert_eq!(shown(&groups, &[(t("a"), t("gone"))]), "0Home 0a 0b 0c");
        // A ring from a hand-edited file: both still shown.
        assert_eq!(tree(&tasks, &groups, &[(t("a"), t("b")), (t("b"), t("a"))], None).len(), 4);
        // A group deleted at the top: its own back at the top.
        let mut under = vec![(t("a"), Group(1))];
        take_out(&mut under, &Group(1));
        assert!(under.is_empty());
    }

    #[test]
    fn handles_empty_and_missing_fields() {
        assert!(parse("").is_none());
        let minimal = parse("BEGIN:VTODO\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO").unwrap();
        assert_eq!((minimal.uid.as_str(), minimal.summary.as_str(), minimal.due), ("", "", None));
        let cancelled = "BEGIN:VTODO\r\nUID:2\r\nSUMMARY:Old\r\nSTATUS:CANCELLED\r\nEND:VTODO";
        assert!(parse(cancelled).is_none());
    }
}
