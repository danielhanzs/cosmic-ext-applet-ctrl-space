// SPDX-License-Identifier: GPL-3.0-only

//! Pure popup placement calculation for standalone layer-shell mode.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputRect {
    pub position: (i32, i32),
    pub size: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub output: usize,
    pub top: bool,
    pub left: bool,
    /// `(horizontal, vertical)` margin from the anchored edges.
    pub margin: (i32, i32),
}

/// Computes which output, edges, and margins to anchor the standalone popup to.
pub fn place(
    click: Option<(i32, i32)>,
    outputs: &[OutputRect],
    corner: Corner,
    popup: (u32, u32),
    gap: i32,
) -> Option<Placement> {
    if outputs.is_empty() {
        return None;
    }
    if let Some((cx, cy)) = click.filter(|&p| p != (0, 0))
        && let Some((idx, out)) = outputs.iter().enumerate().find(|(_, o)| {
            let (ox, oy) = o.position;
            let (ow, oh) = (o.size.0 as i32, o.size.1 as i32);
            cx >= ox && cx < ox + ow && cy >= oy && cy < oy + oh
        })
    {
        let (ox, oy) = out.position;
        let (ow, oh) = (out.size.0 as i32, out.size.1 as i32);
        let top = cy < oy + oh / 2;
        let max_left = (ow - popup.0 as i32 - gap).max(gap);
        let left_margin = (cx - ox).clamp(gap, max_left);
        return Some(Placement {
            output: idx,
            top,
            left: true,
            margin: (left_margin, gap),
        });
    }
    let (top, left) = match corner {
        Corner::TopLeft => (true, true),
        Corner::TopRight => (true, false),
        Corner::BottomLeft => (false, true),
        Corner::BottomRight => (false, false),
    };
    Some(Placement {
        output: 0,
        top,
        left,
        margin: (gap, gap),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: OutputRect = OutputRect {
        position: (0, 0),
        size: (1920, 1080),
    };
    const B: OutputRect = OutputRect {
        position: (1920, 0),
        size: (2560, 1440),
    };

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
}
