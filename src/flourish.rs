// SPDX-License-Identifier: GPL-3.0-only

//! Small moments that answer back: the battery plugged in, a value copied,
//! the volume turned all the way up, the About page's moon. How long each
//! lasts and how it moves; the windows draw them.

use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// The panel's battery, plugged in: its bolt flashes.
pub const ZAP: Duration = Duration::from_millis(800);
/// A copy button shows its check mark this long.
pub const COPIED: Duration = Duration::from_millis(1200);
/// The speaker's bump at full volume.
pub const BUMP: Duration = Duration::from_millis(400);
/// The moon's trip around the planet.
pub const ORBIT: Duration = Duration::from_secs(4);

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
const MOON: &str = r##"<g id="moon"><circle cx="114.86" cy="57.16" r="6" fill="#8ff27a" opacity=".5" filter="url(#glow)"/><circle cx="114.86" cy="57.16" r="4.5" fill="#9cf58a"/></g>"##;
/// The far side of the orbit, behind the keys, and the near side, before them.
const RING_BACK: &str = r#"stroke-width="2.5" opacity=".5"/>"#;
const RING_FRONT: &str = r#"stroke="url(#path)" stroke-width="3"/>"#;

/// Ctrl Space's icon with its moon gone round the orbit, twice, slow to
/// start and to stop: behind the keys on the far side, in front on the
/// near, and back where it sits. None once it's home.
pub fn orbit(elapsed: Duration) -> Option<String> {
    let p = progress(elapsed, ORBIT)?;
    // Where the icon draws it: on the orbit, an ellipse 52 by 20 around (66, 64).
    let home = (-6.84_f32 / 20.0).atan2(48.86 / 52.0);
    let angle = home + 2.0 * TAU * p * p * (3.0 - 2.0 * p);
    let (sin, cos) = angle.sin_cos();
    let (x, y) = (66.0 + 52.0 * cos, 64.0 + 20.0 * sin);
    // Nearer, bigger.
    let r = 4.5 + 1.2 * sin;
    let moon = format!(
        r##"<circle cx="{x:.2}" cy="{y:.2}" r="{:.2}" fill="#8ff27a" opacity=".5" filter="url(#glow)"/><circle cx="{x:.2}" cy="{y:.2}" r="{r:.2}" fill="#9cf58a"/>"##,
        r + 1.5
    );
    let at = if sin < 0.0 { RING_BACK } else { RING_FRONT };
    Some(ICON.replacen(MOON, "", 1).replacen(at, &format!("{at}{moon}"), 1))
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
    fn moon_moves_and_comes_home() {
        assert!(ICON.contains(MOON) && ICON.contains(RING_BACK) && ICON.contains(RING_FRONT));
        let moons = |svg: &str| svg.matches(r##"fill="#9cf58a""##).count();
        assert!(orbit(Duration::ZERO).is_some_and(|svg| moons(&svg) == 1 && !svg.contains(MOON)));
        // On its way round it goes in front of the keys, and behind them.
        let sides: Vec<bool> = (0..40).filter_map(|i| orbit(ORBIT * i / 40)).map(|svg| svg.contains(&format!("{RING_FRONT}<circle"))).collect();
        assert!(sides.contains(&true) && sides.contains(&false));
        assert!(orbit(ORBIT).is_none());
        assert!((bump(Duration::ZERO) - 1.0).abs() < 1e-6 && bump(BUMP) == 1.0);
    }
}
