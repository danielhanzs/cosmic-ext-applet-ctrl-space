// SPDX-License-Identifier: GPL-3.0-only

//! Small moments that answer back: the battery plugged in, a value copied,
//! the volume turned all the way up, the About page's icon at play. How long each
//! lasts and how it moves; the windows draw them.

use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// The panel's battery, plugged in: its bolt flashes.
pub const ZAP: Duration = Duration::from_millis(800);
/// A copy button shows its check mark this long.
pub const COPIED: Duration = Duration::from_millis(1200);
/// The speaker's bump at full volume.
pub const BUMP: Duration = Duration::from_millis(400);
/// The About page's icon at play.
pub const PLAY: Duration = Duration::from_secs(6);

fn progress(elapsed: Duration, length: Duration) -> Option<f32> {
    (elapsed < length).then(|| elapsed.as_secs_f32() / length.as_secs_f32())
}

/// The battery just plugged in: how far its fill has swept up (0 to 1) and
/// how bright the bolt over it is. None: it's over.
pub fn zap(elapsed: Duration) -> Option<(f32, f32)> {
    progress(elapsed, ZAP).map(|p| {
        let sweep = (p / 0.7).min(1.0);
        // Two flashes, the second fainter.
        (1.0 - (1.0 - sweep).powi(2), (p * TAU).sin().abs() * (1.0 - p).sqrt())
    })
}

/// The copy button's icon: a check mark for a moment after `text` was copied.
pub fn copy_icon(copied: Option<&(String, Instant)>, text: &str) -> &'static str {
    match copied {
        Some((what, at)) if what == text && at.elapsed() < COPIED => "object-select-symbolic",
        _ => "edit-copy-symbolic",
    }
}

/// The volume just came to 100% (as the percent beside it reads), not
/// already there.
pub fn reached_full(old: f32, new: f32) -> bool {
    (old * 100.0).round() < 100.0 && (new * 100.0).round() >= 100.0
}

/// The speaker's size at full volume: up to some 1.15, a little under, back
/// to 1, like a spring.
pub fn bump(elapsed: Duration) -> f32 {
    progress(elapsed, BUMP).map_or(1.0, |p| 1.0 + 0.23 * (1.0 - p).powi(2) * (p * 2.5 * PI).sin())
}

/// Clicks counted: five within three seconds and it answers.
#[derive(Debug, Default)]
pub struct Taps(Vec<Instant>);

impl Taps {
    pub fn tap(&mut self, now: Instant) -> bool {
        self.0.retain(|at| now.duration_since(*at) < Duration::from_secs(3));
        self.0.push(now);
        let done = self.0.len() >= 5;
        if done {
            self.0.clear();
        }
        done
    }
}

const ICON: &str = include_str!("../data/icons/scalable/apps/io.github.danielhanzs.CosmicExtAppletCtrlSpace.svg");
const FILL: &str = r#"<rect x="24" y="28" width="54""#;
const KNOB: &str = r#"<circle cx="66""#;
const LEFT: &str = r#"<rect x="24" y="62""#;
const RIGHT: &str = r#"<rect x="68" y="62""#;
const PROMPT: &str = r##"<g id="prompt" fill="#0b0c0c">"##;
/// The space bar, held down: filled white.
const PRESSED: &str = r##"<path d="M24 90V96A6 6 0 0 0 30 102H98A6 6 0 0 0 104 96V90Z" fill="#e8f4e4" stroke="#e8f4e4" stroke-width="6" stroke-linejoin="round"/></svg>"##;

/// Ctrl Space's icon at play: the switch's knob sliding slowly back and
/// forth, the two tiles taking turns being on (the prompt white on the dark
/// one), the space bar pressed now and then. None once it's over.
pub fn play(elapsed: Duration) -> Option<String> {
    let p = progress(elapsed, PLAY)?;
    // Twice to and fro, starting and ending where it sits.
    let knob = 66.0 + 26.0 * (2.0 * TAU * p).sin();
    let mut svg = ICON
        .replacen(FILL, &format!(r#"<rect x="24" y="28" width="{:.2}""#, knob + 12.0 - 24.0), 1)
        .replacen(KNOB, &format!(r#"<circle cx="{knob:.2}""#), 1);
    if (p * 8.0) as u32 % 2 == 1 {
        svg = svg.replacen(LEFT, "\0", 1).replacen(RIGHT, LEFT, 1).replacen('\0', RIGHT, 1);
        svg = svg.replacen(PROMPT, r##"<g id="prompt" fill="#eef6ea">"##, 1);
    }
    if (p * 6.0).fract() > 0.55 {
        svg = svg.replacen("</svg>", PRESSED, 1);
    }
    Some(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_only_when_crossing() {
        assert!(reached_full(0.95, 1.0));
        assert!(reached_full(0.99, 1.0));
        assert!(!reached_full(1.0, 1.0));
        assert!(!reached_full(0.5, 0.9));
        assert!(!reached_full(1.0, 0.95));
    }

    #[test]
    fn five_taps_in_three_seconds() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut taps = Taps::default();
        // Too slow: the first has gone stale by the fifth.
        assert!(!(0..5).map(|i| taps.tap(at(i * 800))).any(|done| done));
        let mut taps = Taps::default();
        assert!(!(0..4).any(|i| taps.tap(at(i * 500))));
        assert!(taps.tap(at(2500)));
        // Counted from scratch after.
        assert!(!taps.tap(at(2600)));
    }

    #[test]
    fn icon_plays_and_comes_home() {
        for part in [FILL, KNOB, LEFT, RIGHT, PROMPT, "</svg>"] {
            assert_eq!(ICON.matches(part).count(), 1, "{part}");
        }
        let frames: Vec<String> = (0..60).filter_map(|i| play(PLAY * i / 60)).collect();
        assert_eq!(frames.len(), 60);
        // The knob slides both ways, the tiles swap, the bar goes down.
        assert!(frames.iter().any(|f| f.contains(r#"<circle cx="9"#)) && frames.iter().any(|f| f.contains(r#"<circle cx="4"#)));
        assert!(frames.iter().any(|f| f.contains("#eef6ea") && f.find(LEFT) > f.find(RIGHT)));
        assert!(frames.iter().any(|f| f.contains("104 96V90Z")) && frames.iter().any(|f| !f.contains("104 96V90Z")));
        // Starts where the icon sits.
        assert!(frames[0].contains(r#"<circle cx="66.00""#) && frames[0].find(LEFT) < frames[0].find(RIGHT));
        assert!(play(PLAY).is_none());
        assert!((bump(Duration::ZERO) - 1.0).abs() < 1e-6 && bump(BUMP) == 1.0);
    }
}
