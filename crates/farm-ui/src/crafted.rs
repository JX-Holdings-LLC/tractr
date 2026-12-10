//! The crafted look of [`crate::Theme::farm`]: game interface pieces drawn from flat fills, like
//! hand-made pixel art. Boards in a wooden frame with nails, buttons with a raised lip that
//! presses in, sunken slots, notched corners in place of rounded ones and a hard drop shadow in
//! place of a soft one. Every piece takes its colours from the theme's palette, so a skin's
//! colours still apply, and is made of opaque rectangles (no strokes), which the CPU and GPU
//! renderers draw the same way and fast.

use crate::layout::RectExt;
use crate::theme::mix;
use farm_render::{Color, DrawCmd, DrawList, Rect};

/// A crisp rectangle: the pixels whose centres are inside it, with no anti-aliased edge, so
/// pieces stay sharp at any interface scale and the CPU and GPU renderers draw the same pixels.
pub fn crisp(list: &mut DrawList, rect: Rect, color: Color) {
    list.push(DrawCmd::FillRect { rect, color, anti_alias: false });
}

/// One "pixel" of the crafted look, in logical units.
pub const UNIT: f32 = 2.0;

fn darker(color: Color, amount: f32) -> Color {
    mix(color, Color::rgba(0, 0, 0, color.a), amount)
}

fn lighter(color: Color, amount: f32) -> Color {
    mix(color, Color::rgba(255, 255, 255, color.a), amount)
}

/// `rect` filled with its four corners cut off by `notch` (a pixel-art rounded corner).
pub fn notched(list: &mut DrawList, rect: Rect, notch: f32, color: Color) {
    if rect.width <= 0.0 || rect.height <= 0.0 || color.a == 0 {
        return;
    }
    let notch = notch.min(rect.width / 2.0).min(rect.height / 2.0).max(0.0);
    if notch <= 0.0 {
        crisp(list, rect, color);
        return;
    }
    // Three rows, so a translucent colour does not overlap itself.
    crisp(list, Rect::new(rect.x + notch, rect.y, rect.width - 2.0 * notch, notch), color);
    crisp(list, Rect::new(rect.x, rect.y + notch, rect.width, rect.height - 2.0 * notch), color);
    crisp(list, Rect::new(rect.x + notch, rect.bottom() - notch, rect.width - 2.0 * notch, notch), color);
}

/// A notched outline `width` thick around the inside of `rect`.
pub fn outline(list: &mut DrawList, rect: Rect, width: f32, color: Color) {
    if rect.width <= 2.0 * width || rect.height <= 2.0 * width || color.a == 0 {
        return;
    }
    let n = width;
    crisp(list, Rect::new(rect.x + n, rect.y, rect.width - 2.0 * n, width), color);
    crisp(list, Rect::new(rect.x + n, rect.bottom() - width, rect.width - 2.0 * n, width), color);
    crisp(list, Rect::new(rect.x, rect.y + n, width, rect.height - 2.0 * n), color);
    crisp(list, Rect::new(rect.right() - width, rect.y + n, width, rect.height - 2.0 * n), color);
}

/// The hard shadow under a board or button: the shape again, offset down.
pub fn shadow(list: &mut DrawList, rect: Rect, depth: f32, color: Color) {
    notched(list, rect.offset(0.0, depth), UNIT * 2.0, color);
}

/// A board in a wooden frame: a dark outline, a plank band in `border` with a lit top edge and
/// four nails, a dark inner line and the `fill` inside. Small rects get a thinner frame.
pub fn board(list: &mut DrawList, rect: Rect, fill: Color, border: Color, shadow_color: Option<Color>) {
    let u = UNIT;
    let large = rect.width >= 120.0 && rect.height >= 64.0;
    let band = if large { u * 4.5 } else { u * 2.0 };
    if let Some(color) = shadow_color {
        shadow(list, rect, if large { u * 3.0 } else { u * 2.0 }, color);
    }
    let edge = darker(border, 0.5);
    notched(list, rect, u * 2.0, edge);
    let wood = rect.inset(u);
    notched(list, wood, u, border);
    // The plank's lit top edge and shaded bottom edge, and a grain line along it.
    crisp(list, Rect::new(wood.x + u, wood.y, wood.width - 2.0 * u, u), lighter(border, 0.3));
    crisp(list, Rect::new(wood.x + u, wood.bottom() - u, wood.width - 2.0 * u, u), darker(border, 0.25));
    if large {
        outline(list, wood.inset(band / 2.0 - u * 0.25), u * 0.5, darker(border, 0.18));
    }
    let inside = wood.inset(band);
    notched(list, inside.inset(-u), u, darker(border, 0.45));
    notched(list, inside, u, fill);
    // A shadow line under the frame's top, so the fill sits inside it.
    crisp(list, Rect::new(inside.x, inside.y, inside.width, u), darker(fill, 0.1));
    if large {
        let nail = lighter(border, 0.55);
        let head = darker(border, 0.55);
        let half = band / 2.0;
        for (x, y) in [
            (wood.x + half, wood.y + half),
            (wood.right() - half, wood.y + half),
            (wood.x + half, wood.bottom() - half),
            (wood.right() - half, wood.bottom() - half),
        ] {
            crisp(list, Rect::new(x - u * 1.5, y - u * 1.5, u * 3.0, u * 3.0), head);
            crisp(list, Rect::new(x - u * 1.5, y - u * 1.5, u * 1.5, u * 1.5), nail);
        }
    }
}

/// A raised button: a dark outline, the face with a lit top edge, and a lip under it that
/// disappears while it is `pressed` (the face moves down onto it).
pub fn raised(list: &mut DrawList, rect: Rect, fill: Color, border: Color, pressed: bool) {
    let u = UNIT;
    let edge = darker(border, 0.25);
    notched(list, rect, u, edge);
    let inner = rect.inset(u);
    let lip = if pressed { 0.0 } else { u * 1.5 };
    let lip_color = darker(fill, 0.28);
    if lip > 0.0 {
        crisp(list, Rect::new(inner.x, inner.bottom() - lip, inner.width, lip), lip_color);
    }
    let face = Rect::new(inner.x, inner.y, inner.width, inner.height - lip);
    crisp(list, face, fill);
    if pressed {
        crisp(list, Rect::new(face.x, face.y, face.width, u), darker(fill, 0.18));
    } else {
        crisp(list, Rect::new(face.x, face.y, face.width, u), lighter(fill, 0.35));
    }
}

/// A sunken slot or track: an outline, the fill, and a shadow along its top and left inside.
pub fn sunken(list: &mut DrawList, rect: Rect, fill: Color, border: Color) {
    let u = UNIT;
    notched(list, rect, u, border);
    let inner = rect.inset(u);
    crisp(list, inner, fill);
    let shade = darker(fill, 0.14);
    crisp(list, Rect::new(inner.x, inner.y, inner.width, u), shade);
    crisp(list, Rect::new(inner.x, inner.y + u, u, inner.height - u), shade);
}

/// A flat notched shape with an outline (a chip, a plain bordered box).
pub fn plate(list: &mut DrawList, rect: Rect, fill: Color, border: Color) {
    let u = UNIT;
    if border.a == 0 {
        notched(list, rect, u, fill);
        return;
    }
    if border.a == 255 && fill.a == 255 {
        notched(list, rect, u, border);
        notched(list, rect.inset(u), 0.0, fill);
        return;
    }
    notched(list, rect.inset(u), 0.0, fill);
    outline(list, rect, u, border);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects(list: &DrawList) -> Vec<Rect> {
        list.commands
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCmd::FillRect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn notched_shapes_leave_their_corners_empty() {
        let mut list = DrawList::new();
        notched(&mut list, Rect::new(0.0, 0.0, 20.0, 10.0), 2.0, Color::rgb(1, 2, 3));
        let parts = rects(&list);
        assert_eq!(parts.len(), 3);
        let covers = |x: f32, y: f32| parts.iter().any(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom());
        assert!(!covers(0.5, 0.5) && !covers(19.5, 9.5), "the corners are cut");
        assert!(covers(10.0, 0.5) && covers(0.5, 5.0) && covers(10.0, 5.0));
    }

    #[test]
    fn pieces_are_flat_fills() {
        let mut list = DrawList::new();
        let (fill, border) = (Color::rgb(240, 220, 180), Color::rgb(120, 80, 40));
        board(&mut list, Rect::new(0.0, 0.0, 300.0, 200.0), fill, border, Some(Color::rgba(0, 0, 0, 80)));
        raised(&mut list, Rect::new(0.0, 0.0, 80.0, 30.0), fill, border, false);
        sunken(&mut list, Rect::new(0.0, 0.0, 80.0, 30.0), fill, border);
        plate(&mut list, Rect::new(0.0, 0.0, 40.0, 20.0), fill, border);
        assert!(list.commands.iter().all(|cmd| matches!(cmd, DrawCmd::FillRect { .. })));
    }
}
