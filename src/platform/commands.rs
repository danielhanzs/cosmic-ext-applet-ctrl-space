// SPDX-License-Identifier: GPL-3.0-only

//! Desktop actions mapped to commands through one factory.

use super::{Desktop, env};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Terminal,
    Settings(&'static [&'static str]),
    Files,
    TextEditor,
    AppStore,
    Screenshot,
    Overview,
    LogOut,
    Restart,
    ShutDown,
}

fn first_of(candidates: &[&str], have: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    candidates
        .iter()
        .find(|p| have(p))
        .map(|p| vec![(*p).to_string()])
}

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_string()).collect()
}

pub fn resolve_for(desktop: Desktop, action: Action, have: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    match action {
        Action::Terminal => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-term"])),
            Desktop::Kde => have("konsole").then(|| argv(&["konsole"])),
            _ => first_of(
                &["xdg-terminal-exec", "x-terminal-emulator", "foot", "kitty", "alacritty"],
                have,
            ),
        },
        Action::Settings(page) => match desktop {
            Desktop::Cosmic => {
                let mut cmd = vec!["cosmic-settings".to_string()];
                cmd.extend(page.iter().map(|s| (*s).to_string()));
                Some(cmd)
            }
            Desktop::Kde => have("systemsettings").then(|| argv(&["systemsettings"])),
            _ => None,
        },
        Action::Files => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-files"])),
            Desktop::Kde => have("dolphin").then(|| argv(&["dolphin"])),
            _ => have("xdg-open").then(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
                vec!["xdg-open".into(), home]
            }),
        },
        Action::TextEditor => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-edit"])),
            Desktop::Kde => have("kate").then(|| argv(&["kate"])),
            _ => None,
        },
        Action::AppStore => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-store"])),
            Desktop::Kde => have("plasma-discover").then(|| argv(&["plasma-discover"])),
            _ => None,
        },
        Action::Screenshot => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-screenshot"])),
            Desktop::Kde => have("spectacle").then(|| argv(&["spectacle"])),
            _ => (have("grim") && have("slurp") && have("sh"))
                .then(|| argv(&["sh", "-c", "grim -g \"$(slurp)\""])),
        },
        Action::Overview => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-workspaces"])),
            Desktop::Kde => have("qdbus6").then(|| {
                argv(&[
                    "qdbus6",
                    "org.kde.kglobalaccel",
                    "/component/kwin",
                    "invokeShortcut",
                    "Overview",
                ])
            }),
            _ => None,
        },
        Action::LogOut => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-osd", "log-out"])),
            Desktop::Kde => have("qdbus6").then(|| argv(&["qdbus6", "org.kde.Shutdown", "/Shutdown", "logout"])),
            Desktop::Hyprland => have("hyprctl").then(|| argv(&["hyprctl", "dispatch", "exit"])),
            Desktop::Sway => have("swaymsg").then(|| argv(&["swaymsg", "exit"])),
            Desktop::Niri => have("niri").then(|| argv(&["niri", "msg", "action", "quit"])),
            Desktop::Labwc => have("labwc").then(|| argv(&["labwc", "--exit"])),
            Desktop::River => have("riverctl").then(|| argv(&["riverctl", "exit"])),
            Desktop::Wayfire | Desktop::Gnome | Desktop::Other => None,
        },
        Action::Restart => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-osd", "restart"])),
            Desktop::Kde => have("qdbus6").then(|| {
                argv(&["qdbus6", "org.kde.Shutdown", "/Shutdown", "logoutAndReboot"])
            }),
            _ => have("systemctl").then(|| argv(&["systemctl", "reboot"])),
        },
        Action::ShutDown => match desktop {
            Desktop::Cosmic => Some(argv(&["cosmic-osd", "shutdown"])),
            Desktop::Kde => have("qdbus6").then(|| {
                argv(&["qdbus6", "org.kde.Shutdown", "/Shutdown", "logoutAndShutdown"])
            }),
            _ => have("systemctl").then(|| argv(&["systemctl", "poweroff"])),
        },
    }
}

pub(crate) fn on_path(program: &str) -> bool {
    if program.contains('/') {
        return std::path::Path::new(program).is_file();
    }
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let candidate = dir.join(program);
            candidate.is_file()
        })
    })
}

pub fn resolve(action: Action) -> Option<Vec<String>> {
    resolve_for(env().desktop, action, &on_path)
}

pub fn in_terminal(args: &[&str]) -> Option<Vec<String>> {
    let mut cmd = resolve(Action::Terminal)?;
    cmd.push("-e".into());
    cmd.extend(args.iter().map(|s| (*s).to_string()));
    Some(cmd)
}

pub fn spawn(action: Action) {
    if let Some(cmd) = resolve(action) {
        let Some((prog, args)) = cmd.split_first() else { return };
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        crate::host::spawn(prog, &arg_refs);
    }
}

pub fn spawn_in_terminal(args: &[&str]) {
    if let Some(cmd) = in_terminal(args) {
        let Some((prog, rest)) = cmd.split_first() else { return };
        let arg_refs: Vec<&str> = rest.iter().map(String::as_str).collect();
        crate::host::spawn(prog, &arg_refs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosmic_keeps_its_commands() {
        let all = |_: &str| true;
        assert_eq!(
            resolve_for(Desktop::Cosmic, Action::Settings(&["vpn"]), &all),
            Some(vec!["cosmic-settings".into(), "vpn".into()])
        );
        assert_eq!(
            resolve_for(Desktop::Cosmic, Action::LogOut, &all),
            Some(vec!["cosmic-osd".into(), "log-out".into()])
        );
    }

    #[test]
    fn terminal_falls_back_in_order() {
        let only_foot = |p: &str| p == "foot";
        assert_eq!(
            resolve_for(Desktop::Sway, Action::Terminal, &only_foot),
            Some(vec!["foot".into()])
        );
        assert_eq!(resolve_for(Desktop::Sway, Action::Terminal, &|_| false), None);
    }

    #[test]
    fn missing_program_hides_action() {
        assert_eq!(resolve_for(Desktop::Kde, Action::AppStore, &|_| false), None);
        assert_eq!(resolve_for(Desktop::Wayfire, Action::LogOut, &|_| true), None);
    }
}
