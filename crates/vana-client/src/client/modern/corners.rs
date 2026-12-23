//! Ours (not retail): keeping the panels out of a screen's rounded corners, for a skin that asks
//! (`ui.skin.style("corners", "avoid")`). The radius is the screen's own (mod.rs `screen_corner`): none on a
//! desktop, so there the style changes nothing.
use egui::{Rect, Vec2, pos2, vec2};

/// The names of `ui.skin.style("corners")`; the first is the client's own.
pub const NAMES: [&str; 2] = ["ignore", "avoid"];

/// How far to move a panel at `r` so that none of its corners is under one of the screen's rounded corners
/// (`screen`: the whole glass, egui's viewport, in the same points; `radius`: the glass's corners'): the shorter of
/// the way down or up and the way in from the side, nothing when it is clear already.
///
/// Only a panel that really stands in a corner is moved. The screen's edges were drawn in for every panel at
/// first, the sides and then the top and bottom alone, and either way a strip along an edge took no panel and
/// showed no map (the user, on a phone, 2026-12-08: "the top still has an unusable area panes can't be docked
/// to and the map doesn't render").
pub fn out_of(r: Rect, screen: Rect, radius: f32) -> Vec2 {
    // A panel as wide as the screen stays on its edge: it is in both corners of it at once, and moving it clear
    // of them left a gap under the chat window the width of the screen (the user, 2026-12-08: "the chat box ...
    // needs to go all the way to the bottom, it's leaving a large gap due to corner radius"). Its frame's corners
    // go under the glass's; what is inside stands in from them by the frame's own margin.
    if radius <= 0.0 || r.width() >= screen.width() - 2.0 {
        return Vec2::ZERO;
    }
    // A window frame's own corner (its ornament, 10 points of it) may go under the glass's: what is inside it
    // may not.
    let r = r.shrink(10.0);
    let mut out = Vec2::ZERO;
    // Each screen corner with the panel's corner nearest it: (the screen's corner, the panel's, the way in).
    for (corner, own, dir) in [
        (screen.left_top(), r.left_top(), vec2(1.0, 1.0)),
        (screen.right_top(), r.right_top(), vec2(-1.0, 1.0)),
        (screen.left_bottom(), r.left_bottom(), vec2(1.0, -1.0)),
        (screen.right_bottom(), r.right_bottom(), vec2(-1.0, -1.0)),
    ] {
        // The panel's corner measured in from the screen's, both ways positive.
        let d = (own + out - corner) * dir;
        let (dx, dy) = (radius - d.x, radius - d.y);
        if dx <= 0.0 || dy <= 0.0 || dx * dx + dy * dy <= radius * radius {
            continue;
        }
        // Onto the curve by going in along one axis: the shorter way.
        let along_y = dy - (radius * radius - dx * dx).max(0.0).sqrt();
        let along_x = dx - (radius * radius - dy * dy).max(0.0).sqrt();
        if along_y <= along_x {
            out.y += along_y.ceil() * dir.y;
        } else {
            out.x += along_x.ceil() * dir.x;
        }
    }
    out
}

/// For the frame of a panel at `r` lying along the glass's bottom edge and reaching one of its sides or both: the rect
/// the frame is drawn on and its lower corners' radii, left and right (None: the frame's own). Where it meets the glass
/// it is two points in from it, so its line runs just inside the glass's edge and round its corners in place of running
/// under them (the user, 2026-12-08: the chat window's outline "doesn't follow the shape of the phone, so the border
/// disappears into the corners"). None for any other panel, and on a screen with square corners.
pub fn on_glass(r: Rect, screen: Rect, radius: f32) -> Option<(Rect, [Option<u8>; 2])> {
    const IN: f32 = 2.0;
    let sides = [r.min.x <= screen.min.x + 1.0, r.max.x >= screen.max.x - 1.0];
    if radius <= IN || sides == [false; 2] || r.max.y < screen.max.y - 2.0 {
        return None;
    }
    let body = Rect::from_min_max(
        pos2(if sides[0] { screen.min.x + IN } else { r.min.x }, r.min.y),
        pos2(if sides[1] { screen.max.x - IN } else { r.max.x }, screen.max.y - IN),
    );
    Some((body, sides.map(|on| on.then_some((radius - IN).min(255.0) as u8))))
}

/// More room under the chat window's contents on a glass with rounded corners, in points: its frame's line bends
/// round those corners (`on_glass`), and with the frame's own margin the chat line's ends stood past the bend
/// (a field 13 points in and 16 up, where a corner of 57 is 22 in). Ten more puts them inside it. None on a
/// screen with square corners.
pub fn margin(radius: f32) -> i8 {
    if radius > 20.0 { 10 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_in_a_corner_is_moved_out_and_no_other() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 900.0));
        let at = |x, y| Rect::from_min_size(pos2(x, y), vec2(200.0, 100.0));
        // Square corners, or the style not asked for: nothing moves.
        assert_eq!(out_of(at(0.0, 0.0), screen, 0.0), Vec2::ZERO);
        // In the top left corner of a round glass: moved, and then clear.
        let d = out_of(at(0.0, 0.0), screen, 59.0);
        assert!(d.x > 0.0 || d.y > 0.0);
        assert_eq!(out_of(at(0.0, 0.0).translate(d), screen, 59.0), Vec2::ZERO);
        // Along an edge between the corners, and a panel as wide as the screen: left alone.
        assert_eq!(out_of(at(200.0, 0.0), screen, 59.0), Vec2::ZERO);
        assert_eq!(out_of(Rect::from_min_size(pos2(0.0, 800.0), vec2(600.0, 100.0)), screen, 59.0), Vec2::ZERO);
    }

    #[test]
    fn only_a_panel_along_the_bottom_edge_is_framed_to_the_glass() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 900.0));
        let chat = Rect::from_min_size(pos2(0.0, 700.0), vec2(600.0, 200.0));
        assert_eq!(on_glass(chat, screen, 0.0), None);
        let (body, low) = on_glass(chat, screen, 59.0).unwrap();
        assert_eq!((body.min.x, body.max.x, body.max.y, low), (2.0, 598.0, 898.0, [Some(57); 2]));
        // Short of the right side: the glass's corner at the left alone.
        let short = Rect::from_min_size(pos2(0.0, 700.0), vec2(400.0, 200.0));
        let (body, low) = on_glass(short, screen, 59.0).unwrap();
        assert_eq!((body.min.x, body.max.x, low), (2.0, 400.0, [Some(57), None]));
        assert_eq!(on_glass(short.translate(vec2(100.0, 0.0)), screen, 59.0), None);
        assert_eq!(on_glass(chat.translate(vec2(0.0, -50.0)), screen, 59.0), None);
        assert_eq!((margin(0.0), margin(59.0)), (0, 10));
    }
}
