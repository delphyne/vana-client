//! The Retro themes' chrome (ours): one of the game's eight window styles (the theme's `window`, never the classic
//! UI's Config choice; the style library FUN_1022a290 draws) and the menu hand (anc_s) drawn in the modern layer, for
//! frames, buttons and menu rows.

use super::Modern;
use crate::dat::ui::{Cell, SpriteLib, UiImage};
use egui::{Color32, Mesh, Pos2, Rect, Shape, TextureHandle, pos2, vec2};
use std::collections::HashMap;

/// The game's art the retro chrome draws from, uploaded once per window style.
pub struct Art {
    style: usize,
    /// Each image a piece uses, wrapping (the background and edges tile as the game's sampler does), and its size.
    textures: HashMap<String, (TextureHandle, [f32; 2])>,
    /// The style library's first cell of sprites 0..9: the background, the edges and corners, the other background.
    pieces: Vec<Option<Cell>>,
    /// The hand's animation frames, each its cells.
    hand: Vec<Vec<Cell>>,
}

/// The art one window style draws from: its library and images, and the hand's.
pub struct Source<'a> {
    pub lib: &'a SpriteLib,
    pub images: &'a HashMap<String, UiImage>,
    pub anc: Option<&'a SpriteLib>,
    pub anc_images: &'a HashMap<String, UiImage>,
}

/// Uploads the art of window style `style` when it is not what `art` holds.
pub fn follow(ctx: &egui::Context, art: &mut Option<Art>, style: usize, src: Source) {
    let Source { lib, images, anc, anc_images } = src;
    if art.as_ref().is_some_and(|a| a.style == style) {
        return;
    }
    let pieces: Vec<Option<Cell>> =
        (0..10).map(|k| lib.sprites.get(k).and_then(|s| s.cells.first()).cloned()).collect();
    let hand: Vec<Vec<Cell>> = anc.map(|l| l.sprites.iter().map(|s| s.cells.clone()).collect()).unwrap_or_default();
    let mut textures = HashMap::new();
    let cells = pieces.iter().flatten().map(|c| (c, images)).chain(hand.iter().flatten().map(|c| (c, anc_images)));
    for (c, images) in cells {
        if textures.contains_key(&c.texture) {
            continue;
        }
        let Some(img) = images.get(&c.texture) else { continue };
        let size = [img.width as usize, img.height as usize];
        let opts = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
        let t = ctx.load_texture(
            format!("retro {style} {}", c.texture),
            egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba),
            opts,
        );
        textures.insert(c.texture.clone(), (t, [img.width as f32, img.height as f32]));
    }
    // The window backgrounds' images again with their texels solid (ours, not retail's: `GROUND`).
    for c in [0, 9].iter().filter_map(|&k| pieces.get(k)).flatten() {
        let key = format!("{}{GROUND}", c.texture);
        let Some(img) = images.get(&c.texture).filter(|_| !textures.contains_key(&key)) else { continue };
        let mut rgba = img.rgba.clone();
        rgba.chunks_mut(4).for_each(|p| p[3] = 255);
        let opts = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
        let t = ctx.load_texture(
            format!("retro {style} {key}"),
            egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &rgba),
            opts,
        );
        textures.insert(key, (t, [img.width as f32, img.height as f32]));
    }
    *art = Some(Art { style, textures, pieces, hand });
}

/// How a piece is tinted: colour multipliers (1 the file's), and the whole piece's alpha.
#[derive(Clone, Copy)]
struct Tint {
    rgb: [f32; 3],
    a: f32,
}

const PLAIN: Tint = Tint { rgb: [1.0; 3], a: 1.0 };

/// Ours, not retail's: a window's background is drawn solid, so the panels' opacity (Settings' Panel Opacity) alone
/// says how see-through it is. The game's styles make most backgrounds partly clear (style 1's cell is 49 of 128 at
/// its top) and the game draws them so; under that, Panel Opacity at 100% still showed the world through a window.
/// The key suffix of a background image's copy with solid texels (`follow`); `quad`'s `ground` draws a cell from it
/// with its cell alpha left out.
const GROUND: &str = " (solid)";

/// One cell drawn over `r` from texel `uv0`, `span` texels across (tiling past its image), as the game blends it:
/// alpha blended, added (PS2 blend (Cs - 0) As + Cd) or opaque.
fn quad(v: &mut Vec<Shape>, art: &Art, c: &Cell, r: Rect, span: [f32; 2], t: Tint) {
    quad_as(v, art, c, r, span, t, false);
}

/// Corner `k`'s vertex colour of cell `c` tinted `t`: its colour (0x80 is 1.0, FUN_1011c9c0, clamped as the shader
/// clamps) and its alpha, none for blending off or a window's background drawn solid (`ground`, ours: `GROUND`), and
/// no coverage for an added cell (PS2 blend (Cs - 0) As + Cd).
fn vertex(c: &Cell, k: usize, t: Tint, ground: bool) -> Color32 {
    let add = c.blend[0] != 0 && c.blend[3] == 1 && c.blend[2] == 2;
    let opaque = c.blend[0] == 0 || ground;
    let p = c.colors[k];
    let ch = |i: usize| (p[i] as f32 / 128.0 * t.rgb[i]).min(1.0);
    let a = if opaque { t.a } else { (p[3] as f32 / 128.0).min(1.0) * t.a };
    let (r, g, b) = (ch(0) * a, ch(1) * a, ch(2) * a);
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_premultiplied(q(r), q(g), q(b), if add { 0 } else { q(a) })
}

/// `quad`; `ground`: a window's background, from its solid copy and with no alpha but `t`'s (`GROUND`).
fn quad_as(v: &mut Vec<Shape>, art: &Art, c: &Cell, r: Rect, span: [f32; 2], t: Tint, ground: bool) {
    let solid = ground.then(|| art.textures.get(&format!("{}{GROUND}", c.texture))).flatten();
    let Some((tex, size)) = solid.or_else(|| art.textures.get(&c.texture)) else { return };
    let (mut u0, mut u1) = (c.uv[0] as f32, c.uv[0] as f32 + span[0]);
    let (mut v0, mut v1) = (c.uv[1] as f32, c.uv[1] as f32 + span[1]);
    if c.flip & 1 != 0 {
        std::mem::swap(&mut u0, &mut u1);
    }
    if c.flip & 2 != 0 {
        std::mem::swap(&mut v0, &mut v1);
    }
    let colour = |k: usize| vertex(c, k, t, ground);
    let mut m = Mesh::with_texture(tex.id());
    let corners: [(Pos2, [f32; 2]); 4] = [
        (r.left_top(), [u0, v0]),
        (r.right_top(), [u1, v0]),
        (r.left_bottom(), [u0, v1]),
        (r.right_bottom(), [u1, v1]),
    ];
    for (k, (p, uv)) in corners.into_iter().enumerate() {
        m.vertices.push(egui::epaint::Vertex { pos: p, uv: pos2(uv[0] / size[0], uv[1] / size[1]), color: colour(k) });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 3, 2);
    v.push(Shape::mesh(m));
}

/// The style frame over `r` at `k` points per game pixel (FUN_1022a290's pieces): the background (the other one when
/// `alt`) tinted `back`, the edges and corners at `edge` strength. `solid`: the background drawn solid (`GROUND`), for
/// a window; a control keeps the game's.
fn frame(art: &Art, r: Rect, k: f32, alt: bool, back: Tint, edge: f32, solid: bool) -> Vec<Shape> {
    let mut v = Vec::new();
    let px = |x: f32| x * k;
    let (w, h) = (r.width() / k, r.height() / k);
    let piece = |v: &mut Vec<Shape>, i: usize, ox: f32, oy: f32, pw: f32, ph: f32, t: Tint, ground: bool| {
        if let Some(Some(c)) = art.pieces.get(i) {
            let at = Rect::from_min_size(r.min + vec2(px(ox), px(oy)), vec2(px(pw), px(ph)));
            quad_as(v, art, c, at, [pw, ph], t, ground);
        }
    };
    piece(&mut v, if alt { 9 } else { 0 }, 0.0, 0.0, w, h, back, solid);
    let e = Tint { rgb: [edge; 3], a: back.a.min(1.0) };
    let (cw, ch) = (24.0f32.min(w / 2.0), 24.0f32.min(h / 2.0));
    piece(&mut v, 2, cw, 0.0, w - 2.0 * cw, 5.0, e, false);
    piece(&mut v, 7, cw, h - 5.0, w - 2.0 * cw, 5.0, e, false);
    if h > 2.0 * ch {
        piece(&mut v, 4, 0.0, ch, 5.0, h - 2.0 * ch, e, false);
        piece(&mut v, 5, w - 5.0, ch, 5.0, h - 2.0 * ch, e, false);
    }
    piece(&mut v, 1, 0.0, 0.0, cw, ch, e, false);
    piece(&mut v, 3, w - cw, 0.0, cw, ch, e, false);
    piece(&mut v, 6, 0.0, h - ch, cw, ch, e, false);
    piece(&mut v, 8, w - cw, h - ch, cw, ch, e, false);
    v
}

/// A window's frame over `r` by the pack's frame name ("window_normal", "window_alert" ...); None until the art is in.
pub fn window(m: &Modern, frame_name: &str, r: Rect) -> Option<Shape> {
    let art = m.retro.borrow();
    let art = art.as_ref()?;
    let op = m.opacity.get();
    let back = match frame_name {
        "window_alert" => Tint { rgb: [1.6, 0.55, 0.55], a: op },
        "window_inactive" => Tint { rgb: [0.8; 3], a: op * 0.75 },
        _ => Tint { a: op, ..PLAIN },
    };
    let edge = match frame_name {
        "window_focused" => 1.25,
        "window_inactive" => 0.6,
        _ => 1.0,
    };
    Some(Shape::Vec(frame(art, r, 1.0, false, back, edge, true)))
}

/// A control by the pack's name ("controls/button_normal" ...) as a small style frame: lit ones on the other
/// background, the hovered and focused with brighter edges. False for one it leaves to the pack.
pub fn control(p: &egui::Painter, m: &Modern, name: &str, r: Rect) -> bool {
    let Some(kind) = name.strip_prefix("controls/") else { return false };
    let art = m.retro.borrow();
    let Some(art) = art.as_ref() else { return false };
    let k = (r.height() / 60.0).clamp(0.35, 0.5);
    let dark = Tint { rgb: [0.55; 3], a: 1.0 };
    let tinted = |c: Color32| Tint { rgb: [c.r(), c.g(), c.b()].map(|x| x as f32 / 160.0), a: 1.0 };
    let (alt, back, edge) = match kind {
        "button_normal" => (false, PLAIN, 0.9),
        "button_hover" => (false, Tint { rgb: [1.25; 3], a: 1.0 }, 1.5),
        "button_selected" | "tab_active" => (true, PLAIN, 1.4),
        "button_disabled" => (false, Tint { rgb: [0.6; 3], a: 0.55 }, 0.4),
        "input_normal" => (false, dark, 0.8),
        "input_focused" => (false, dark, 1.5),
        "item_slot_normal" => (false, dark, 0.7),
        "item_slot_hover" => (false, dark, 1.3),
        "item_slot_selected" => (true, PLAIN, 1.5),
        "item_slot_locked" => (false, Tint { rgb: [0.4; 3], a: 0.7 }, 0.3),
        "item_slot_invalid" | "item_slot_drop_invalid" | "drag_outline_drop_invalid" => {
            (false, tinted(m.theme.color("invalid")), 1.2)
        }
        "item_slot_drop_valid" | "drag_outline_drop_valid" => (false, tinted(m.theme.color("valid")), 1.2),
        _ => return false,
    };
    p.add(Shape::Vec(frame(art, r, k, alt, back, edge, false)));
    true
}

/// The game's menu hand pointing at `at` (its fingertip), `h` points tall; false until the art is in.
pub fn hand(p: &egui::Painter, m: &Modern, at: Pos2, h: f32, frame_no: usize) -> bool {
    let art = m.retro.borrow();
    let Some(art) = art.as_ref() else { return false };
    let Some(cells) = art.hand.get(frame_no % art.hand.len().max(1)) else { return false };
    // The cells' bounds in sprite space; the fingertip is the right middle.
    let (mut lo, mut hi) = (pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN));
    for c in cells {
        for q in c.corners {
            lo = lo.min(pos2(q[0] as f32, q[1] as f32));
            hi = hi.max(pos2(q[0] as f32, q[1] as f32));
        }
    }
    if hi.x <= lo.x || hi.y <= lo.y {
        return false;
    }
    let k = h / (hi.y - lo.y);
    let origin = at - vec2((hi.x - lo.x) * k, (hi.y - lo.y) * k / 2.0);
    let mut v = Vec::new();
    for c in cells {
        let (a, b) = (c.corners[0], c.corners[3]);
        let r = Rect::from_min_max(
            origin + vec2((a[0] as f32 - lo.x) * k, (a[1] as f32 - lo.y) * k),
            origin + vec2((b[0] as f32 - lo.x) * k, (b[1] as f32 - lo.y) * k),
        );
        quad(&mut v, art, c, r, [c.size[0] as f32, c.size[1] as f32], PLAIN);
    }
    p.add(Shape::Vec(v));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window's background is as see-through as Panel Opacity says and no more: window style 1's background cell
    /// (49 of 128 at its top) drawn solid at 100%, and at the setting's opacity below it. Other cells keep their own.
    #[test]
    fn a_window_background_follows_panel_opacity_alone() {
        let c = Cell {
            corners: [[0, 0], [8, 0], [0, 8], [8, 8]],
            size: [8, 8],
            uv: [0, 0],
            flip: 0,
            colors: [[0x80, 0x80, 0x80, 49]; 4],
            blend: [1, 0, 1, 0],
            texture: "t".into(),
        };
        let full = Tint { a: 1.0, ..PLAIN };
        assert_eq!(vertex(&c, 0, full, true).a(), 255);
        assert_eq!(vertex(&c, 0, Tint { a: 0.85, ..PLAIN }, true).a(), 217);
        // The game's own alpha where the piece is not a window's background (an edge, a control).
        assert_eq!(vertex(&c, 0, full, false).a(), 98);
    }
}
