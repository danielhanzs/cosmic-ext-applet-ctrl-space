// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard shortcut: `--toggle` asks the Ctrl Space on the panel, over the
//! session bus, to open or close its popup, as a click on its button does.

use cosmic::iced::{Subscription, stream};
use futures::{SinkExt, StreamExt, channel::mpsc};

/// A name under the app's own, which a Flatpak may own and call.
const NAME: &str = "io.github.danielhanzs.CosmicExtAppletCtrlSpace.Applet";
const PATH: &str = "/io/github/danielhanzs/CosmicExtAppletCtrlSpace";

struct Applet {
    toggles: mpsc::Sender<()>,
}

#[zbus::interface(name = "io.github.danielhanzs.CosmicExtAppletCtrlSpace.Applet")]
impl Applet {
    async fn toggle(&mut self) {
        _ = self.toggles.try_send(());
    }
}

/// Every toggle asked for. cosmic-panel can run one Ctrl Space per screen: the
/// first answers, the others wait in line for the name in case it goes.
pub fn subscription() -> Subscription<()> {
    Subscription::run(|| {
        stream::channel(4, async |mut out| {
            let (tx, mut rx) = mpsc::channel(4);
            let served = async {
                let bus = crate::bus::session().await?;
                bus.object_server().at(PATH, Applet { toggles: tx }).await?;
                bus.request_name_with_flags(NAME, name_flags()).await?;
                zbus::Result::Ok(())
            }
            .await;
            if let Err(err) = served {
                tracing::warn!("no keyboard shortcut: {err}");
            }
            while rx.next().await.is_some() {
                _ = out.send(()).await;
            }
            futures::future::pending().await
        })
    })
}

/// In line for the name, never taking it: zbus 6's default (replace the
/// owner, allow being replaced, don't queue) let a later Ctrl Space take the
/// name, then leave with it, and the shortcut reached no one till a restart.
fn name_flags() -> zbus::fdo::RequestNameFlags {
    zbus::fdo::RequestNameFlags::empty()
}

/// `--toggle`: the call, without a window of our own. 1 when no Ctrl Space answers.
pub fn send() -> i32 {
    send_impl(false)
}

/// Same D-Bus toggle call as [`send`], without printing to stderr when no owner answers.
pub fn try_send() -> bool {
    send_impl(true) == 0
}

fn send_impl(quiet: bool) -> i32 {
    let call = async {
        let bus = zbus::Connection::session().await?;
        bus.call_method(Some(NAME), PATH, Some(NAME), "Toggle", &()).await?;
        zbus::Result::Ok(())
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    match runtime.block_on(async { tokio::time::timeout(std::time::Duration::from_secs(5), call).await }) {
        Ok(Ok(())) => 0,
        Ok(Err(err)) => {
            if !quiet {
                eprintln!("No Ctrl Space on the panel to open: {err}");
            }
            1
        }
        Err(_) => {
            if !quiet {
                eprintln!("Ctrl Space on the panel didn't answer.");
            }
            1
        }
    }
}

// ---------------------------------------------------------------- Ctrl+Space

/// Ctrl Space's own toggle, as COSMIC may run it: as installed, and as a Flatpak.
fn toggle_commands() -> [String; 2] {
    ["cosmic-ext-applet-ctrl-space --toggle".to_string(), format!("flatpak run {} --toggle", crate::APP_ID)]
}

/// What the app put on the Super key while it was called Orbit (up to 2.4).
const ORBIT_COMMANDS: [&str; 2] =
    ["cosmic-ext-applet-orbit --toggle", "flatpak run io.github.danielhanzs.CosmicExtAppletOrbit --toggle"];

/// Command COSMIC runs to toggle Ctrl Space's popup from a keyboard shortcut.
pub fn toggle_command() -> String {
    let [installed, flatpak] = toggle_commands();
    if crate::host::in_flatpak() { flatpak } else { installed }
}

/// The binding Ctrl Space puts in COSMIC's custom shortcuts.
const CTRL_SPACE: &str = "(modifiers: [Ctrl], key: \"space\")";

/// What Ctrl+Space did before Ctrl Space took it, kept in its own folder:
/// put back when the keys are given back.
const KEPT: &str = "ctrl-space-key";
/// What the Super key did before Orbit took it (Orbit's folder, moved here).
const KEPT_SUPER: &str = "super-key";
/// There once Ctrl+Space was given to Ctrl Space by default: turned off
/// after that, it stays off.
const DEFAULTED: &str = "ctrl-space-default";

const MAX_SHORTCUTS_BYTES: u64 = 256 * 1024;

fn custom_shortcuts_path() -> Option<std::path::PathBuf> {
    crate::host::config_dir().map(|dir| dir.join("cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom"))
}

/// Whether COSMIC's Ctrl+Space is currently bound to toggle Ctrl Space.
pub fn ctrl_space_enabled() -> bool {
    let Some(path) = custom_shortcuts_path() else { return false };
    let Ok(text) = crate::config::read_regular_string(&path, MAX_SHORTCUTS_BYTES) else { return false };
    has_own(&text, is_ctrl_space)
}

/// Binds (or unbinds) Ctrl+Space to Ctrl Space's `--toggle` command in
/// `com.system76.CosmicSettings.Shortcuts/v1/custom`, preserving all other
/// custom shortcuts. What the keys did before is kept aside, and unbinding
/// puts it back.
pub fn set_ctrl_space(enabled: bool) -> Result<(), String> {
    change(KEPT, |existing, kept| apply(existing, enabled, &toggle_command(), kept, is_ctrl_space, CTRL_SPACE))
}

/// Once, on the panel: the Super key Orbit took is given back, and
/// Ctrl+Space is given to Ctrl Space, the default.
pub fn set_default() {
    if crate::config::previewing() {
        return;
    }
    let Some(marker) = crate::config::private(DEFAULTED) else { return };
    if marker.exists() {
        return;
    }
    let done = change(KEPT_SUPER, |existing, kept| apply(existing, false, "", kept, is_bare_super_key, ""))
        .and_then(|()| set_ctrl_space(true));
    match done {
        Ok(()) => _ = crate::config::write_private(&marker, b""),
        // Tried again at the next start.
        Err(err) => tracing::warn!("cannot give Ctrl+Space to Ctrl Space: {err}"),
    }
}

/// COSMIC's custom shortcuts read, changed by `edit` and written back, with
/// what `edit` sets aside kept in Ctrl Space's own file `kept`.
fn change(kept: &str, edit: impl Fn(Option<&str>, &str) -> Result<(String, Option<String>), String>) -> Result<(), String> {
    let path = custom_shortcuts_path().ok_or("no COSMIC config directory")?;
    let kept = crate::config::private(kept).ok_or("no folder of Ctrl Space's own")?;
    if let Ok(meta) = std::fs::symlink_metadata(&path)
        && meta.file_type().is_symlink()
    {
        return Err("refusing to overwrite symlinked shortcuts file".into());
    }
    let read = || match crate::config::read_regular_string(&path, MAX_SHORTCUTS_BYTES) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.to_string()),
    };
    // ponytail: no lock is shared with COSMIC's settings. A change of theirs
    // between the read and the rename is seen, and the work done again.
    for _ in 0..3 {
        let existing = read()?;
        let before = crate::config::read_regular_string(&kept, MAX_SHORTCUTS_BYTES).unwrap_or_default();
        let (updated, aside) = edit(existing.as_deref(), &before)?;
        if read()? != existing {
            continue;
        }
        // Nothing to change: the file is left as it was (or not made at all).
        if existing.as_deref().and_then(split_map_entries).unwrap_or_default() == split_map_entries(&updated).unwrap_or_default() {
            return Ok(());
        }
        // Aside first: what the keys did is not to be lost between the two.
        if let Some(aside) = aside {
            crate::config::write_private(&kept, aside.as_bytes()).map_err(|e| e.to_string())?;
        }
        // Written atomically via O_CREAT | O_EXCL temp file for cosmic-comp.
        return crate::config::write_atomic(&path, updated.as_bytes(), false).map_err(|e| e.to_string());
    }
    Err("COSMIC's shortcuts kept changing".into())
}

/// Whether `text` has Ctrl Space's (or Orbit's) toggle on a binding `is_key` knows.
fn has_own(text: &str, is_key: fn(&str) -> bool) -> bool {
    split_map_entries(text).is_some_and(|entries| entries.iter().any(|(k, v)| is_key(k) && is_own_toggle(v)))
}

/// COSMIC's custom shortcuts with the binding `is_key` knows (written as
/// `key`) given to Ctrl Space (`cmd`), or given back. With them, when the
/// binding is taken: what was on it, to keep aside. `kept` is that, when
/// the binding is given back.
fn apply(
    existing: Option<&str>,
    enabled: bool,
    cmd: &str,
    kept: &str,
    is_key: fn(&str) -> bool,
    key: &str,
) -> Result<(String, Option<String>), String> {
    let mut entries = match existing {
        Some(text) if !text.trim().is_empty() => split_map_entries(text).ok_or("could not parse COSMIC custom shortcuts")?,
        _ => Vec::new(),
    };
    let ours = |(k, v): &(String, String)| is_key(k) && is_own_toggle(v);
    let had = entries.iter().any(ours);
    let mut aside = None;
    if enabled && !had {
        let (before, rest): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(k, _)| is_key(k));
        aside = Some(emit(&before));
        entries = rest;
        entries.push((key.to_string(), format!("Spawn({cmd:?})")));
    } else if !enabled && had {
        entries.retain(|entry| !ours(entry));
        // Back to what had it, unless COSMIC's settings gave it to something since.
        if !entries.iter().any(|(k, _)| is_key(k)) {
            entries.extend(split_map_entries(kept).unwrap_or_default().into_iter().filter(|(k, _)| is_key(k)));
        }
    }
    Ok((emit(&entries), aside))
}

/// The pairs as a RON map again.
fn emit(entries: &[(String, String)]) -> String {
    if entries.is_empty() {
        return "{}\n".to_string();
    }
    let lines: String = entries.iter().map(|(k, v)| format!("    {k}: {v},\n")).collect();
    format!("{{\n{lines}}}\n")
}

/// `text` cut at each `at` that stands outside strings and brackets. None:
/// a string or a bracket left open.
// ponytail: raw strings (r#"…"#) and /* */ comments aren't known. COSMIC
// writes neither; a file with them that cuts wrong is refused or kept as
// it was, never rewritten otherwise.
fn split_top(text: &str, at: u8) -> Option<Vec<&str>> {
    let bytes = text.as_bytes();
    let (mut parts, mut start, mut depth, mut i) = (Vec::new(), 0, 0usize, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                // To its closing quote, an escaped one passed over.
                i += 1;
                while *bytes.get(i)? != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.checked_sub(1)?,
            b if b == at && depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    (depth == 0).then(|| {
        parts.push(&text[start..]);
        parts
    })
}

/// A top-level RON map `{ k1: v1, k2: v2, }` as its raw `(key, value)`
/// pairs, comments left out (COSMIC writes none). None: not such a map.
fn split_map_entries(text: &str) -> Option<Vec<(String, String)>> {
    let clean = strip_comments(text);
    let inner = clean.trim().strip_prefix('{')?.strip_suffix('}')?;
    split_top(inner, b',')?
        .into_iter()
        .filter(|piece| !piece.trim().is_empty())
        .map(|piece| match split_top(piece, b':')?.as_slice() {
            [key, value] if !key.trim().is_empty() && !value.trim().is_empty() => Some((key.trim().to_string(), value.trim().to_string())),
            _ => None,
        })
        .collect()
}

/// `s` without its `//` comments, those inside strings kept.
fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    let mut in_string = false;
    let mut escape = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
        } else if c == '/' && chars.peek() == Some(&'/') {
            for next in chars.by_ref() {
                if next == '\n' {
                    out.push('\n');
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The fields of a RON `Binding` key, `description` left out. None: not one.
fn binding_fields(key: &str) -> Option<Vec<(String, String)>> {
    let fields = key.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')).and_then(|inner| split_top(inner, b','))?;
    let mut out = Vec::new();
    for field in fields.iter().map(|field| field.trim()).filter(|field| !field.is_empty()) {
        let (name, value) = field.split_once(':')?;
        let value: String = value.chars().filter(|c| !c.is_whitespace()).collect();
        match name.trim() {
            "description" => {}
            // No key is no key.
            "key" | "keycode" if value == "None" => {}
            name => out.push((name.to_string(), value.trim_end_matches(',').to_string())),
        }
    }
    Some(out)
}

/// True when a RON `Binding` key is Ctrl and Space alone.
fn is_ctrl_space(key: &str) -> bool {
    let Some(mut fields) = binding_fields(key) else { return false };
    fields.sort();
    matches!(fields.as_slice(), [(k, space), (m, mods)]
        if k == "key" && space.eq_ignore_ascii_case("\"space\"") && m == "modifiers" && matches!(mods.as_str(), "[Ctrl]" | "[Ctrl,]"))
}

/// True when a RON `Binding` key is the bare `Super` key (no key, only the `Super` modifier).
fn is_bare_super_key(key: &str) -> bool {
    binding_fields(key).is_some_and(|fields| {
        matches!(fields.as_slice(), [(m, mods)] if m == "modifiers" && matches!(mods.as_str(), "[Super]" | "[Super,]"))
    })
}

/// Ctrl Space's own entry (or Orbit's, from before the name changed): one
/// of its commands and nothing else. A command of the user's that happens
/// to toggle it too is theirs, and stays.
fn is_own_toggle(value: &str) -> bool {
    let Some(inner) = value.trim().strip_prefix("Spawn(").and_then(|rest| rest.strip_suffix(')')) else { return false };
    let [installed, flatpak] = toggle_commands();
    [installed.as_str(), flatpak.as_str(), ORBIT_COMMANDS[0], ORBIT_COMMANDS[1]].iter().any(|cmd| inner.trim() == format!("{cmd:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_later_ctrl_space_waits_in_line_for_the_name() {
        use zbus::fdo::{DBusProxy, RequestNameReply};
        let Some(bus) = crate::bus::PrivateBus::start() else { return };
        let first = bus.connect().await;
        let later = bus.connect().await;
        assert_eq!(first.request_name_with_flags(NAME, name_flags()).await.unwrap(), RequestNameReply::PrimaryOwner);
        // Another Ctrl Space (a second panel, a restart's overlap) doesn't take it...
        assert_eq!(later.request_name_with_flags(NAME, name_flags()).await.unwrap(), RequestNameReply::InQueue);
        let dbus = DBusProxy::new(&later).await.unwrap();
        let owner = || async { dbus.get_name_owner(NAME.try_into().unwrap()).await.map(|o| o.to_string()).ok() };
        assert_eq!(owner().await.as_deref(), first.unique_name().map(|n| n.as_str()));
        // ...and has it once the first is gone: never a name with no one.
        first.close().await.unwrap();
        let later_name = later.unique_name().unwrap().to_string();
        for _ in 0..100 {
            if owner().await.as_deref() == Some(later_name.as_str()) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("the name went to no one: {:?}", owner().await);
    }

    const CMD: &str = "cosmic-ext-applet-ctrl-space --toggle";
    const SAMPLE_CUSTOM: &str = r#"{
    (
        modifiers: [
            Super,
        ],
        key: "v",
        description: Some("Clip Keep"),
    ): Spawn("flatpak run io.github.marcelogomes90.cosmic-ext-applet-clip-keep --toggle"),
    (
        modifiers: [
            Ctrl,
            Alt,
        ],
        key: "q",
    ): Spawn("/home/user/.local/bin/profile next"),
    (
        modifiers: [
            Ctrl,
        ],
        key: "space",
    ): Spawn("fcitx5-remote -t"),
}
"#;

    fn on(existing: Option<&str>, kept: &str) -> (String, Option<String>) {
        apply(existing, true, CMD, kept, is_ctrl_space, CTRL_SPACE).unwrap()
    }

    fn off(existing: &str, kept: &str) -> String {
        apply(Some(existing), false, CMD, kept, is_ctrl_space, CTRL_SPACE).unwrap().0
    }

    #[test]
    fn keys_are_told_apart() {
        assert!(is_ctrl_space(CTRL_SPACE));
        assert!(is_ctrl_space("(\n        modifiers: [\n            Ctrl,\n        ],\n        key: \"space\",\n    )"));
        assert!(is_ctrl_space("(key: \"Space\", modifiers: [Ctrl], description: Some(\"x\"))"));
        assert!(!is_ctrl_space("(modifiers: [Ctrl, Shift], key: \"space\")"));
        assert!(!is_ctrl_space("(modifiers: [Super], key: \"space\")"));
        assert!(!is_ctrl_space("(modifiers: [Ctrl])"));
        assert!(is_bare_super_key("(modifiers: [Super])"));
        assert!(is_bare_super_key("(modifiers: [Super,], key: None)"));
        assert!(!is_bare_super_key("(modifiers: [Super], key: \"v\")"));
    }

    #[test]
    fn takes_ctrl_space_and_preserves_other_shortcuts() {
        assert!(!has_own("", is_ctrl_space));
        assert!(!has_own("{}\n", is_ctrl_space));
        assert!(!has_own(SAMPLE_CUSTOM, is_ctrl_space));

        let (enabled, aside) = on(Some(SAMPLE_CUSTOM), "");
        assert!(has_own(&enabled, is_ctrl_space));
        assert!(enabled.contains(r#"key: "v""#));
        assert!(enabled.contains("clip-keep --toggle"));
        assert!(enabled.contains("/home/user/.local/bin/profile next"));
        assert!(!enabled.contains("fcitx5-remote"));
        // What the keys did is kept aside, and nothing else is.
        let aside = aside.unwrap();
        assert!(aside.contains("fcitx5-remote") && !aside.contains("clip-keep"));

        // Enabling twice changes nothing, what's aside included.
        let (again, aside_again) = on(Some(&enabled), &aside);
        assert_eq!(again.matches(CMD).count(), 1);
        assert_eq!(aside_again, None);

        // Disabling puts back what the keys did, every other shortcut kept.
        let disabled = off(&enabled, &aside);
        assert!(!has_own(&disabled, is_ctrl_space));
        assert_eq!(split_map_entries(&disabled), split_map_entries(SAMPLE_CUSTOM));
    }

    #[test]
    fn the_keys_go_back_to_what_had_them() {
        let custom = "{\n    (modifiers: [Ctrl], key: \"space\"): System(Launcher),\n}\n";
        // Not Ctrl Space's: nothing to turn off.
        assert!(off(custom, "").contains("System(Launcher)"));

        let (enabled, aside) = on(Some(custom), "");
        assert!(has_own(&enabled, is_ctrl_space) && !enabled.contains("Launcher"));
        let aside = aside.unwrap();
        let back = off(&enabled, &aside);
        assert!(back.contains("System(Launcher)") && !back.contains(CMD));

        // Given to something else in COSMIC's settings meanwhile: that stays, the old isn't put over it.
        let since = "{\n    (modifiers: [Ctrl], key: \"space\"): System(AppLibrary),\n}\n";
        let left = off(since, &aside);
        assert!(left.contains("AppLibrary") && !left.contains("Launcher"));

        // Only Ctrl+Space comes back from what's aside, whatever else is in it.
        let odd = "{\n    (modifiers: [Super], key: \"x\"): Spawn(\"anything\"),\n}\n";
        assert_eq!(off(&enabled, odd), "{}\n");
    }

    #[test]
    fn orbits_super_key_is_given_back() {
        let old = "{\n    (modifiers: [Super]): Spawn(\"cosmic-ext-applet-orbit --toggle\"),\n    (modifiers: [Super], key: \"v\"): Spawn(\"clip\"),\n}\n";
        let kept = "{\n    (modifiers: [Super]): System(WorkspaceOverview),\n}\n";
        let (back, _) = apply(Some(old), false, "", kept, is_bare_super_key, "").unwrap();
        assert!(back.contains("WorkspaceOverview") && back.contains("clip") && !back.contains("orbit"));
        // The Flatpak's too.
        let flatpak = "{\n    (modifiers: [Super]): Spawn(\"flatpak run io.github.danielhanzs.CosmicExtAppletOrbit --toggle\"),\n}\n";
        assert_eq!(apply(Some(flatpak), false, "", "", is_bare_super_key, "").unwrap().0, "{}\n");
    }

    #[test]
    fn a_command_of_the_users_is_not_ours() {
        let own = "{\n    (modifiers: [Ctrl], key: \"space\"): Spawn(\"sh -c 'cosmic-ext-applet-ctrl-space --toggle; notify-send hi'\"),\n}\n";
        assert!(!has_own(own, is_ctrl_space));
        assert!(off(own, "").contains("notify-send hi"));
        // Not a map, or one cut short: refused, not rewritten.
        assert!(apply(Some("nonsense"), true, CMD, "", is_ctrl_space, CTRL_SPACE).is_err());
        assert!(apply(Some("{\n    (modifiers: [Ctrl]): Spawn(\"open"), true, CMD, "", is_ctrl_space, CTRL_SPACE).is_err());
    }

    #[test]
    fn works_from_empty_or_missing_file_and_flatpak_cmd() {
        let cmd = format!("flatpak run {} --toggle", crate::APP_ID);
        let (created, aside) = apply(None, true, &cmd, "", is_ctrl_space, CTRL_SPACE).unwrap();
        assert!(has_own(&created, is_ctrl_space));
        assert_eq!(aside.as_deref(), Some("{}\n"));
        let (cleared, _) = apply(Some(&created), false, &cmd, "{}\n", is_ctrl_space, CTRL_SPACE).unwrap();
        assert_eq!(cleared, "{}\n");
    }

    #[test]
    fn handles_commas_colons_and_comments_in_other_entries() {
        let tricky = r#"// user shortcuts
{
    (modifiers: [Super], key: "x"): Spawn("sh -c \"echo a:b,c // d\""), // inline
}
"#;
        let (enabled, _) = on(Some(tricky), "");
        assert!(has_own(&enabled, is_ctrl_space));
        assert!(enabled.contains(r#"Spawn("sh -c \"echo a:b,c // d\"")"#));
    }
}
