//! The modern UI's look for mods (`ui.skin`): the pack's sprites, palette colours and window frames replaced while the
//! mod runs, the newest mod's change winning. The classic UI's art is the game's: DAT overlay mods replace it.

use super::api::need;
use mlua::{Lua, Table, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A PNG of a mod's: its texture key (with the file's hash) and pixels.
#[derive(Clone)]
pub struct Image {
    pub key: String,
    pub img: Arc<(u32, u32, Vec<u8>)>,
}

/// A game window style's background for a frame's inside: its texture as one tile, repeated over the inside a texture
/// pixel a logical pixel, under the colours the style draws it with at the top and at the bottom (white leaves the
/// texture as it is).
#[derive(Clone)]
pub struct Ground {
    pub tile: Image,
    pub top: [u8; 4],
    pub bottom: [u8; 4],
}

/// A window frame: a new border (transparent inside), the interior's top and bottom colours, and the border's own
/// geometry in logical pixels where it is not laid out as the pack's: the square's side, its corners' side and how far
/// in the interior starts.
#[derive(Clone, Default)]
pub struct Frame {
    pub border: Option<Image>,
    /// A game window style's own background, drawn in place of the colours where the panels are painted.
    pub ground: Option<Ground>,
    pub top: Option<[u8; 4]>,
    pub bottom: Option<[u8; 4]>,
    pub size: Option<f32>,
    pub corner: Option<f32>,
    pub inset: Option<f32>,
}

/// The game's own menu art for a skin's `game` sources where no game UI is lent to the mod (modern-shot --skin): the
/// in-game menus' file and the eight window styles' files.
pub struct GameArt {
    pub menus: crate::dat::ui::UiFile,
    pub styles: Vec<crate::dat::ui::UiFile>,
}

/// The key of a texture made from the game's art: Art::set_skin draws these unfiltered, as the game draws its
/// pixel art.
pub const GAME_KEY: &str = "game art ";

/// A `w` x `h` cut of a frame piece's first cell from its top left, one texture pixel a pixel: the cell's texture
/// area, repeated where the cell is larger than its texture (the edge pieces are 80 long over a texture of 32), with
/// the cell's colour and alpha over it (0x80 = 1.0), as UiBatch::cell_quad draws it at a neutral tint. A cell has a
/// colour for each of its corners and the quad blends between them, so the colour here is the four's blend at the
/// pixel's centre: most styles' lines fade this way (style 1's corner pieces have alpha at one corner only, and its
/// side edges go from none to a little across their five pixels).
fn piece(file: &crate::dat::ui::UiFile, lib: &str, k: usize, w: usize, h: usize) -> Option<Vec<u8>> {
    let c = file.lib(lib)?.sprites.get(k)?.cells.first()?;
    let img = file.images.get(&c.texture)?;
    let (iw, ih) = (img.width as usize, img.height as usize);
    if iw == 0 || ih == 0 {
        return None;
    }
    // Corners in the cell's order: top left, top right, bottom left, bottom right.
    let k = c.colors.map(|corner| corner.map(|v| v as f32 / 128.0));
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let fy = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let fx = (x as f32 + 0.5) / w as f32;
            let tint: [f32; 4] = std::array::from_fn(|i| {
                let (top, bottom) = (k[0][i] + (k[1][i] - k[0][i]) * fx, k[2][i] + (k[3][i] - k[2][i]) * fx);
                top + (bottom - top) * fy
            });
            let (mut u, mut v) = (x % (c.size[0] as usize).max(1), y % (c.size[1] as usize).max(1));
            if c.flip & 1 != 0 {
                u = c.size[0] as usize - 1 - u;
            }
            if c.flip & 2 != 0 {
                v = c.size[1] as usize - 1 - v;
            }
            let at = (((c.uv[1] as usize + v) % ih) * iw + (c.uv[0] as usize + u) % iw) * 4;
            for i in 0..4 {
                out.push((img.rgba[at + i] as f32 * tint[i]).min(255.0) as u8);
            }
        }
    }
    Some(out)
}

/// A retail window style (file 14 + style) as a frame for the modern UI: its border as one square of 72 pixels,
/// corners of 24 (pieces 1, 3, 6, 8) and edges 5 deep between them (2 and 7 along the top and bottom, 4 and 5 down the
/// sides), clear inside; and the background piece's (0) colours at its top and bottom, for the gradient. The pieces
/// and their sizes are UiBatch::push_frame's (render/ui.rs), which draws the retail windows from the same library.
pub fn compose_frame(file: &crate::dat::ui::UiFile) -> Option<(u32, Vec<u8>, [u8; 4], [u8; 4])> {
    const SIDE: usize = 72;
    let lib = &file.libs.first()?.name;
    let mut out = vec![0u8; SIDE * SIDE * 4];
    let mut put = |k: usize, x: usize, y: usize, w: usize, h: usize| -> Option<()> {
        let px = piece(file, lib, k, w, h)?;
        for row in 0..h {
            let at = ((y + row) * SIDE + x) * 4;
            out[at..at + w * 4].copy_from_slice(&px[row * w * 4..(row + 1) * w * 4]);
        }
        Some(())
    };
    put(2, 24, 0, 24, 5)?;
    put(7, 24, SIDE - 5, 24, 5)?;
    put(4, 0, 24, 5, 24)?;
    put(5, SIDE - 5, 24, 5, 24)?;
    put(1, 0, 0, 24, 24)?;
    put(3, SIDE - 24, 0, 24, 24)?;
    put(6, 0, SIDE - 24, 24, 24)?;
    put(8, SIDE - 24, SIDE - 24, 24, 24)?;
    // The background's colour at its top and at its bottom: four rows' mean each (it is drawn in scan lines).
    const BACK: usize = 128;
    let back = piece(file, lib, 0, 1, BACK)?;
    let mean = |rows: std::ops::Range<usize>| -> [u8; 4] {
        let n = rows.len() as u32;
        let sum = rows.fold([0u32; 4], |acc, y| std::array::from_fn(|i| acc[i] + back[y * 4 + i] as u32));
        sum.map(|v| (v / n) as u8)
    };
    Some((SIDE as u32, out, mean(0..4), mean(BACK - 4..BACK)))
}

/// A retail window style's background (piece 0) for a frame's inside: the cell's texture area as one tile, and the
/// colours of its top and bottom corners (0x80 = 1.0, here out of 255; the left and right corners' mean). The game
/// repeats the texture over the whole window under the one blend of the corner colours (UiBatch::push_cell_rect and
/// cell_quad). The game also draws most styles' backgrounds see-through, by the corner colours' alpha; that is left
/// out here (the tile and its colours are opaque), so the Panel Opacity setting alone says how see-through a window
/// is, as it does for every other frame.
pub fn compose_ground(file: &crate::dat::ui::UiFile) -> Option<(u32, u32, Vec<u8>, [u8; 4], [u8; 4])> {
    let c = file.libs.first()?.sprites.first()?.cells.first()?;
    let img = file.images.get(&c.texture)?;
    let (iw, ih) = (img.width as usize, img.height as usize);
    let (w, h) = (c.size[0] as usize, c.size[1] as usize);
    if iw == 0 || ih == 0 || w == 0 || h == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let u = if c.flip & 1 != 0 { w - 1 - x } else { x };
            let v = if c.flip & 2 != 0 { h - 1 - y } else { y };
            let at = (((c.uv[1] as usize + v) % ih) * iw + (c.uv[0] as usize + u) % iw) * 4;
            out.extend_from_slice(&img.rgba[at..at + 3]);
            out.push(255);
        }
    }
    let colour = |a: usize, b: usize| -> [u8; 4] {
        std::array::from_fn(|i| {
            let mean = (c.colors[a][i] as u32 + c.colors[b][i] as u32) / 2;
            if i == 3 { 255 } else { (mean * 255 / 128).min(255) as u8 }
        })
    };
    Some((w as u32, h as u32, out, colour(0, 1), colour(2, 3)))
}

/// A sprite of the game's menus by library and index, from the art given (`GameArt`) or the game UI lent to the mod.
/// `tint` multiplies its red, green and blue (1 leaves a channel as it is): the game draws one piece of art in
/// several colours this way (its HP, MP and TP bars are one sprite).
fn game_sprite(lua: &Lua, lib: &str, index: usize, tint: Option<[f32; 3]>) -> mlua::Result<Image> {
    let px = match lua.app_data_ref::<std::rc::Rc<GameArt>>() {
        Some(a) => a.menus.sprite_rgba(lib, index),
        None => super::api::gu(lua)?.sprite_rgba(lib, index),
    };
    let (w, h, mut rgba) = px.ok_or_else(|| mlua::Error::runtime(format!("no game sprite {index} in {lib:?}")))?;
    let Some(t) = tint else {
        return Ok(Image { key: format!("{GAME_KEY}{lib}#{index}"), img: Arc::new((w, h, rgba)) });
    };
    for p in rgba.chunks_mut(4) {
        for c in 0..3 {
            p[c] = (p[c] as f32 * t[c]).min(255.0) as u8;
        }
    }
    Ok(Image { key: format!("{GAME_KEY}{lib}#{index} x {t:?}"), img: Arc::new((w, h, rgba)) })
}

/// Window style `style` (1 to 8; None: the one the player has chosen) as a frame: its border, its background's top
/// and bottom colours, and the background itself as a tile.
fn game_frame(lua: &Lua, style: Option<usize>) -> mlua::Result<(Image, [u8; 4], [u8; 4], Ground)> {
    let both = |f: &crate::dat::ui::UiFile| Some((compose_frame(f)?, compose_ground(f)?));
    let made = match lua.app_data_ref::<std::rc::Rc<GameArt>>() {
        Some(a) => a.styles.get(style.unwrap_or(1) - 1).and_then(both),
        None => super::api::gu(lua)?.style_file(style.map(|s| s - 1)).and_then(both),
    };
    let ((side, rgba, top, bottom), (w, h, tile, tint_top, tint_bottom)) =
        made.ok_or_else(|| mlua::Error::runtime("the game's window style is not there"))?;
    let which = style.map_or("chosen".to_string(), |s| s.to_string());
    let ground = Ground {
        tile: Image { key: format!("{GAME_KEY}window ground {which}"), img: Arc::new((w, h, tile)) },
        top: tint_top,
        bottom: tint_bottom,
    };
    Ok((
        Image { key: format!("{GAME_KEY}window style {which}"), img: Arc::new((side, side, rgba)) },
        top,
        bottom,
        ground,
    ))
}

/// A font file of a mod's: its key (with the file's hash) and bytes.
#[derive(Clone)]
pub struct Font {
    pub key: String,
    pub data: Arc<Vec<u8>>,
}

/// The largest font file a skin may give (a CJK face is some 20 MB).
const FONT_MAX: usize = 32 << 20;

/// A font from the mod's folder: a TrueType or OpenType file that parses.
fn load_font(src: &super::vm::Source, mod_id: &str, path: &str) -> mlua::Result<Font> {
    if super::vm::outside(path) {
        return Err(mlua::Error::runtime(format!("{path:?}: outside the mod's folder")));
    }
    let bytes = src.read_bytes(path).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))?;
    if bytes.len() > FONT_MAX {
        return Err(mlua::Error::runtime(format!("{path}: larger than {} MB", FONT_MAX >> 20)));
    }
    if ab_glyph::FontRef::try_from_slice(&bytes).is_err() {
        return Err(mlua::Error::runtime(format!("{path}: not a TrueType or OpenType font")));
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Ok(Font { key: format!("{mod_id}/{path}#{:016x}", h.finish()), data: Arc::new(bytes) })
}

/// Every mod's changes by name, oldest first: (mod, change); the last is the one in use. `ver` moves on each change,
/// for the UI to rebuild once.
#[derive(Clone, Default)]
pub struct Skin {
    pub ver: u64,
    pub sprites: BTreeMap<String, Vec<(String, Image)>>,
    pub colours: BTreeMap<String, Vec<(String, [u8; 4])>>,
    pub frames: BTreeMap<String, Vec<(String, Frame)>>,
    /// Sizes (ui.skin.metric), as the mod gave them: the UI keeps each in its range.
    pub metrics: BTreeMap<String, Vec<(String, f32)>>,
    /// Faces by slot (ui.skin.font).
    pub fonts: BTreeMap<String, Vec<(String, Font)>>,
    /// The window borders' and the list rows' style by name (ui.skin.style): "borders" and "rows".
    pub styles: BTreeMap<String, Vec<(String, String)>>,
    /// The places a skin gives the modern panels in place of the client's own (ui.skin.place), by panel.
    pub places: BTreeMap<String, Vec<(String, crate::config::ModernPlace)>>,
    /// The HUD panels' properties a skin sets (ui.skin.panel), by "panel.property".
    pub panels: BTreeMap<String, Vec<(String, crate::client::modern::PanelProp)>>,
    /// A replaced sprite's own nine-slice insets (ui.skin.sprite's `slice`), in the sprite's logical pixels.
    pub slices: BTreeMap<String, Vec<(String, [f32; 4])>>,
}

impl Skin {
    /// Another mod's changes over these, as if it had loaded after (modern-shot with more than one --skin).
    pub fn absorb(&mut self, o: Skin) {
        fn over<T>(a: &mut BTreeMap<String, Vec<(String, T)>>, b: BTreeMap<String, Vec<(String, T)>>) {
            for (k, v) in b {
                a.entry(k).or_default().extend(v);
            }
        }
        over(&mut self.sprites, o.sprites);
        over(&mut self.colours, o.colours);
        over(&mut self.frames, o.frames);
        over(&mut self.metrics, o.metrics);
        over(&mut self.fonts, o.fonts);
        over(&mut self.styles, o.styles);
        over(&mut self.places, o.places);
        over(&mut self.panels, o.panels);
        over(&mut self.slices, o.slices);
        self.ver += o.ver + 1;
    }

    /// Drops a mod's changes (it unloaded).
    pub fn forget(&mut self, m: &str) {
        let mut changed = forget_map(&mut self.sprites, m);
        changed |= forget_map(&mut self.colours, m);
        changed |= forget_map(&mut self.frames, m);
        changed |= forget_map(&mut self.metrics, m);
        changed |= forget_map(&mut self.fonts, m);
        changed |= forget_map(&mut self.styles, m);
        changed |= forget_map(&mut self.places, m);
        changed |= forget_map(&mut self.panels, m);
        changed |= forget_map(&mut self.slices, m);
        if changed {
            self.ver += 1;
        }
    }
}

/// Drops `m`'s entries from a name's stack, and the names left empty; whether anything went.
fn forget_map<T>(map: &mut BTreeMap<String, Vec<(String, T)>>, m: &str) -> bool {
    let mut changed = false;
    map.retain(|_, stack| {
        let before = stack.len();
        stack.retain(|(mod_, _)| mod_.as_str() != m);
        changed |= stack.len() != before;
        !stack.is_empty()
    });
    changed
}

fn info(lua: &Lua) -> std::rc::Rc<std::cell::RefCell<super::state::FrameInfo>> {
    lua.app_data_ref::<std::rc::Rc<std::cell::RefCell<super::state::FrameInfo>>>()
        .map(|f| f.clone())
        .unwrap_or_default()
}

/// Sets or (None) clears a mod's change for a name; other mods' changes are left alone. The newest change is the
/// one in use, so a clear or an unload lets the change before it show again. Whether the change in use moved.
fn put<T>(map: &mut BTreeMap<String, Vec<(String, T)>>, name: String, me: &str, v: Option<T>) -> bool {
    match v {
        Some(v) => {
            let stack = map.entry(name).or_default();
            stack.retain(|(mod_, _)| mod_.as_str() != me);
            stack.push((me.to_string(), v));
            true
        }
        None => {
            let Some(stack) = map.get_mut(&name) else { return false };
            let before = stack.len();
            stack.retain(|(mod_, _)| mod_.as_str() != me);
            let (removed, empty) = (stack.len() != before, stack.is_empty());
            if empty {
                map.remove(&name);
            }
            removed
        }
    }
}

fn unknown(what: &str, name: &str) -> mlua::Error {
    mlua::Error::runtime(format!("no {what} {name:?} (ui.skin.list() names them)"))
}

pub(super) fn install(lua: &Lua, ui: &Table, vm: &super::vm::Vm) -> mlua::Result<()> {
    use crate::client::modern::pack;
    let t = lua.create_table()?;
    let (src, me) = (vm.src.clone(), vm.manifest.id.clone());
    t.set(
        "sprite",
        lua.create_function(move |lua, (name, path): (String, Value)| {
            need(lua, "ui.native")?;
            if !pack::sprites().contains_key(&name) {
                return Err(unknown("sprite", &name));
            }
            let png = |p: &str| -> mlua::Result<Image> {
                let (key, img) = super::hud::load_png(&src, &me, p)?;
                Ok(Image { key, img })
            };
            let (img, slice) = match path {
                Value::String(p) => (Some(png(&p.to_string_lossy())?), None),
                // A table: the PNG or a sprite of the game's own menus, and its own nine-slice insets.
                Value::Table(t) => {
                    let img = match (t.get::<Option<String>>("path")?, t.get::<Option<String>>("game")?) {
                        (Some(p), None) => png(&p)?,
                        (None, Some(lib)) => {
                            let tint = match t.get::<Option<Vec<f32>>>("tint")? {
                                Some(c) if c.len() == 3 && c.iter().all(|v| (0.0..=4.0).contains(v)) => {
                                    Some([c[0], c[1], c[2]])
                                }
                                Some(_) => return Err(mlua::Error::runtime("tint is {red, green, blue}, each 0 to 4")),
                                None => None,
                            };
                            game_sprite(lua, &lib, t.get::<Option<usize>>("index")?.unwrap_or(0), tint)?
                        }
                        _ => return Err(mlua::Error::runtime("a sprite table has path, or game and index")),
                    };
                    let slice = match t.get::<Option<Vec<f32>>>("slice")? {
                        Some(s) if s.len() == 4 && s.iter().all(|v| v.is_finite() && *v >= 0.0) => {
                            Some([s[0], s[1], s[2], s[3]])
                        }
                        Some(_) => return Err(mlua::Error::runtime("slice is {left, top, right, bottom}, 0 or more")),
                        None => None,
                    };
                    (Some(img), slice)
                }
                Value::Nil | Value::Boolean(false) => (None, None),
                _ => {
                    return Err(mlua::Error::runtime(
                        "a sprite is a PNG path in the mod's folder, a table, or false to give it back",
                    ));
                }
            };
            let f = info(lua);
            let mut f = f.borrow_mut();
            let moved = put(&mut f.skin.slices, name.clone(), &me, slice);
            if put(&mut f.skin.sprites, name, &me, img) || moved {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "colour",
        lua.create_function(move |lua, (name, c): (String, Value)| {
            need(lua, "ui.native")?;
            if !pack::colours().contains(&name) {
                return Err(unknown("colour", &name));
            }
            let c = super::hud::colour(c)?;
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.colours, name, &me, c) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let (src, me) = (vm.src.clone(), vm.manifest.id.clone());
    t.set(
        "frame",
        lua.create_function(move |lua, (name, spec): (String, Value)| {
            need(lua, "ui.native")?;
            if !pack::frames().iter().any(|f| f.0 == name) {
                return Err(unknown("frame", &name));
            }
            let frame = match spec {
                Value::Table(s) => {
                    let mut border = match s.get::<Option<String>>("path")? {
                        Some(p) => {
                            let (key, img) = super::hud::load_png(&src, &me, &p)?;
                            Some(Image { key, img })
                        }
                        None => None,
                    };
                    let (mut size, mut corner, mut inset): (Option<f32>, Option<f32>, Option<f32>) =
                        (s.get("size")?, s.get("corner")?, s.get("inset")?);
                    // One of the game's own window styles: its border with its geometry, and its background's
                    // colours where the mod gives none.
                    let mut ground = (None, None);
                    let mut tiled = None;
                    let want_tile = s.get::<Option<bool>>("ground")?.unwrap_or(false);
                    let style = match s.get::<Value>("game")? {
                        Value::Boolean(true) => Some(None),
                        Value::Integer(n) if (1..=8).contains(&n) => Some(Some(n as usize)),
                        Value::Nil | Value::Boolean(false) => None,
                        _ => {
                            return Err(mlua::Error::runtime(
                                "game is a window style, 1 to 8, or true for the player's",
                            ));
                        }
                    };
                    if let Some(style) = style {
                        if border.is_some() {
                            return Err(mlua::Error::runtime("a frame has path or game, not both"));
                        }
                        let (img, top, bottom, tile) = game_frame(lua, style)?;
                        border = Some(img);
                        tiled = want_tile.then_some(tile);
                        (size, corner, inset) = (size.or(Some(72.0)), corner.or(Some(24.0)), inset.or(Some(0.0)));
                        ground = (Some(top), Some(bottom));
                    }
                    if want_tile && style.is_none() {
                        return Err(mlua::Error::runtime("ground is a game window style's: give game too"));
                    }
                    // The geometry the frame will have: the mod's where it gives any, else the pack's.
                    let pack = pack::frames().iter().find(|f| f.0 == name).map_or((80.0, 24.0), |f| (f.1, f.2));
                    let (side, c) = (size.unwrap_or(pack.0), corner.unwrap_or(pack.1));
                    let fits = side.is_finite() && c.is_finite() && c >= 1.0 && side > 2.0 * c && side <= 1024.0;
                    if !fits || inset.is_some_and(|i| !(0.0..=c).contains(&i)) {
                        return Err(mlua::Error::runtime(
                            "a frame's size is more than twice its corner (1 at least), and its inset 0 to the corner",
                        ));
                    }
                    Some(Frame {
                        border,
                        ground: tiled,
                        top: super::hud::colour(s.get("top")?)?.or(ground.0),
                        bottom: super::hud::colour(s.get("bottom")?)?.or(ground.1),
                        size,
                        corner,
                        inset,
                    })
                }
                Value::Nil | Value::Boolean(false) => None,
                _ => {
                    return Err(mlua::Error::runtime(
                        "a frame is {path, game, ground, top, bottom, size, corner, inset}, or false to give it back",
                    ));
                }
            };
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.frames, name, &me, frame) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "metric",
        lua.create_function(move |lua, (name, v): (String, Value)| {
            need(lua, "ui.native")?;
            let Some(&(_, _, min, max)) = pack::metrics().iter().find(|m| m.0 == name) else {
                return Err(unknown("metric", &name));
            };
            let v = match v {
                Value::Integer(n) => Some(n as f32),
                Value::Number(n) if n.is_finite() => Some(n as f32),
                Value::Nil | Value::Boolean(false) => None,
                _ => return Err(mlua::Error::runtime("a metric is a number, or false to give it back")),
            };
            if let Some(v) = v.filter(|v| !(min..=max).contains(v)) {
                return Err(mlua::Error::runtime(format!("metric {name:?} is {min} to {max}, not {v}")));
            }
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.metrics, name, &me, v) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "style",
        lua.create_function(move |lua, (what, name): (String, Value)| {
            need(lua, "ui.native")?;
            let Some((_, names)) = pack::styles().iter().find(|s| s.0 == what) else {
                return Err(unknown("style", &what));
            };
            let name = match name {
                Value::String(n) => {
                    let n = n.to_string_lossy();
                    if !names.contains(&n.as_str()) {
                        return Err(mlua::Error::runtime(format!("{what} are {}, not {n:?}", names.join(", "))));
                    }
                    Some(n)
                }
                Value::Nil | Value::Boolean(false) => None,
                _ => return Err(mlua::Error::runtime("a style is its name, or false to give it back")),
            };
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.styles, what, &me, name) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let (src, me) = (vm.src.clone(), vm.manifest.id.clone());
    t.set(
        "font",
        lua.create_function(move |lua, (slot, path): (String, Value)| {
            need(lua, "ui.native")?;
            if !pack::fonts().any(|s| s == slot) {
                return Err(unknown("font", &slot));
            }
            let font = match path {
                Value::String(p) => Some(load_font(&src, &me, &p.to_string_lossy())?),
                Value::Nil | Value::Boolean(false) => None,
                _ => {
                    return Err(mlua::Error::runtime(
                        "a font is a .ttf or .otf path in the mod's folder, or false to give it back",
                    ));
                }
            };
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.fonts, slot, &me, font) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "place",
        lua.create_function(move |lua, (panel, place): (String, Value)| {
            need(lua, "ui.native")?;
            if !super::native::places(&panel) {
                return Err(unknown("panel to place", &panel));
            }
            let place = match place {
                Value::Table(t) => {
                    let frac = |key: &str, min: f32| -> mlua::Result<Option<f32>> {
                        match t.get::<Option<f32>>(key)? {
                            Some(v) if !(min..=1.0).contains(&v) => Err(mlua::Error::runtime(format!(
                                "{key} is a share of the screen, {min} to 1, not {v}"
                            ))),
                            v => Ok(v),
                        }
                    };
                    let dock = match t.get::<Option<String>>("on")? {
                        Some(to) if !super::native::docks(&to) => return Err(unknown("panel to stand on", &to)),
                        Some(to) => Some(crate::config::ModernDock {
                            to,
                            gap: t.get::<Option<f32>>("gap")?.unwrap_or(4.0),
                            dx: t.get::<Option<f32>>("dx")?.unwrap_or(0.0),
                            right: false,
                        }),
                        None => None,
                    };
                    Some(crate::config::ModernPlace {
                        x: frac("x", -1.0)?.unwrap_or(0.0),
                        y: frac("y", 0.0)?.unwrap_or(0.0),
                        b: frac("bottom", 0.0)?.unwrap_or(0.0),
                        dock,
                        ..Default::default()
                    })
                }
                Value::Nil | Value::Boolean(false) => None,
                _ => return Err(mlua::Error::runtime("a place is a table, or false to give it back")),
            };
            let f = info(lua);
            let mut f = f.borrow_mut();
            if put(&mut f.skin.places, panel, &me, place) {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "panel",
        lua.create_function(move |lua, (panel, props): (String, Value)| {
            use crate::client::modern::{PanelKind, PanelProp};
            need(lua, "ui.native")?;
            let own: Vec<_> = pack::panel_props().iter().filter(|p| p.0 == panel).collect();
            if own.is_empty() {
                return Err(unknown("panel with properties", &panel));
            }
            let table = match props {
                Value::Table(t) => Some(t),
                Value::Nil | Value::Boolean(false) => None,
                _ => return Err(mlua::Error::runtime("a panel's properties are a table, or false to give them back")),
            };
            // Every property of the panel: the table's value, and one the table leaves out is given back.
            let mut set = Vec::new();
            if let Some(t) = &table {
                for pair in t.pairs::<String, Value>() {
                    let (key, _) = pair?;
                    if !own.iter().any(|p| p.1 == key) {
                        let names: Vec<&str> = own.iter().map(|p| p.1).collect();
                        return Err(mlua::Error::runtime(format!(
                            "{panel} has no property {key:?} ({})",
                            names.join(", ")
                        )));
                    }
                }
            }
            for (_, prop, kind, _) in own {
                let v = match &table {
                    Some(t) => t.get::<Value>(*prop)?,
                    None => Value::Nil,
                };
                let v = match (kind, v) {
                    (_, Value::Nil) => None,
                    (PanelKind::Flag, Value::Boolean(b)) => Some(PanelProp::Flag(b)),
                    (PanelKind::Num(min, max), Value::Integer(n)) if (*min..=*max).contains(&(n as f32)) => {
                        Some(PanelProp::Num(n as f32))
                    }
                    (PanelKind::Num(min, max), Value::Number(n)) if (*min..=*max).contains(&(n as f32)) => {
                        Some(PanelProp::Num(n as f32))
                    }
                    (PanelKind::Form(names), Value::String(n)) if names.contains(&&*n.to_string_lossy()) => {
                        Some(PanelProp::Form(n.to_string_lossy()))
                    }
                    (PanelKind::Flag, _) => {
                        return Err(mlua::Error::runtime(format!("{panel}.{prop} is true or false")));
                    }
                    (PanelKind::Num(min, max), _) => {
                        return Err(mlua::Error::runtime(format!("{panel}.{prop} is a number, {min} to {max}")));
                    }
                    (PanelKind::Form(names), _) => {
                        return Err(mlua::Error::runtime(format!("{panel}.{prop} is one of {}", names.join(", "))));
                    }
                };
                set.push((format!("{panel}.{prop}"), v));
            }
            let f = info(lua);
            let mut f = f.borrow_mut();
            let mut changed = false;
            for (key, v) in set {
                changed |= put(&mut f.skin.panels, key, &me, v);
            }
            if changed {
                f.skin.ver += 1;
            }
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "reset",
        lua.create_function(move |lua, ()| {
            info(lua).borrow_mut().skin.forget(&me);
            Ok(())
        })?,
    )?;
    t.set(
        "list",
        lua.create_function(|lua, ()| {
            let out = lua.create_table()?;
            let sprites = lua.create_table()?;
            for (name, size) in pack::sprites() {
                let s = lua.create_table()?;
                s.set("w", size[0])?;
                s.set("h", size[1])?;
                sprites.set(name.as_str(), s)?;
            }
            let frames = lua.create_table()?;
            for (name, size, corner) in pack::frames() {
                let s = lua.create_table()?;
                s.set("size", *size)?;
                s.set("corner", *corner)?;
                frames.set(name.as_str(), s)?;
            }
            out.set("sprites", sprites)?;
            out.set("colours", pack::colours().clone())?;
            out.set("frames", frames)?;
            let metrics = lua.create_table()?;
            for (name, standard, min, max) in pack::metrics() {
                let s = lua.create_table()?;
                s.set("standard", *standard)?;
                s.set("min", *min)?;
                s.set("max", *max)?;
                metrics.set(*name, s)?;
            }
            out.set("metrics", metrics)?;
            out.set("fonts", pack::fonts().collect::<Vec<_>>())?;
            let styles = lua.create_table()?;
            for (what, names) in pack::styles() {
                styles.set(*what, names.to_vec())?;
            }
            out.set("styles", styles)?;
            // The panels' properties: panel -> property -> what it takes and is.
            let panels = lua.create_table()?;
            for (panel, prop, kind, what) in pack::panel_props() {
                let of: Table = match panels.get::<Option<Table>>(*panel)? {
                    Some(t) => t,
                    None => {
                        let t = lua.create_table()?;
                        panels.set(*panel, t.clone())?;
                        t
                    }
                };
                let p = lua.create_table()?;
                match kind {
                    crate::client::modern::PanelKind::Flag => p.set("type", "boolean")?,
                    crate::client::modern::PanelKind::Num(min, max) => {
                        p.set("type", "number")?;
                        p.set("min", *min)?;
                        p.set("max", *max)?;
                    }
                    crate::client::modern::PanelKind::Form(names) => {
                        p.set("type", "form")?;
                        p.set("forms", names.to_vec())?;
                    }
                }
                p.set("what", *what)?;
                of.set(*prop, p)?;
            }
            out.set("panels", panels)?;
            Ok(out)
        })?,
    )?;
    ui.set("skin", t)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dat::ui::{Cell, Sprite, SpriteLib, UiFile, UiImage};

    /// A window style's pieces make one square border: each piece's cell from its top left, its texture repeated
    /// where the cell is longer, clear inside; the background's colour (the cell's over the texture's) is the gradient.
    #[test]
    fn a_window_style_composes_into_a_frame() {
        let mut file = UiFile::default();
        // A texture of 4 x 4: opaque white with one red column, so a repeat shows.
        let mut rgba = vec![255u8; 4 * 4 * 4];
        for y in 0..4 {
            rgba[(y * 4) * 4..][..4].copy_from_slice(&[255, 0, 0, 255]);
        }
        file.images.insert("t".into(), UiImage { width: 4, height: 4, rgba });
        let cell = |w: u16, h: u16, a: u8| Cell {
            corners: [[0, 0], [w as i16, 0], [0, h as i16], [w as i16, h as i16]],
            size: [w, h],
            uv: [0, 0],
            flip: 0,
            colors: [[128, 128, 64, a]; 4],
            blend: [1, 0, 1, 1],
            texture: "t".into(),
        };
        // The background at half alpha, the top edge at a quarter, the left edge at none, the rest whole.
        let sizes = [
            (128, 128, 64),
            (24, 24, 128),
            (80, 5, 32),
            (24, 24, 128),
            (5, 80, 0),
            (5, 80, 128),
            (24, 24, 128),
            (80, 5, 128),
            (24, 24, 128),
        ];
        let sprites = sizes.iter().map(|&(w, h, a)| Sprite { cells: vec![cell(w, h, a)] }).collect();
        let mut sprites: Vec<Sprite> = sprites;
        // The top right corner as style 1 has it: alpha at its top left corner alone, fading to the others.
        sprites[3].cells[0].colors = [[128, 128, 64, 128], [128, 128, 64, 0], [128, 128, 64, 0], [128, 128, 64, 0]];
        file.libs.push(SpriteLib { name: "menu    win00".into(), textures: vec!["t".into()], sprites });
        let (side, px, top, bottom) = compose_frame(&file).unwrap();
        assert_eq!((side, px.len()), (72, 72 * 72 * 4));
        let at = |x: usize, y: usize| -> [u8; 4] { px[(y * 72 + x) * 4..][..4].try_into().unwrap() };
        // The top edge: the texture every 4 pixels, the cell's colour and alpha over it.
        assert_eq!((at(24, 0), at(25, 0), at(28, 0)), ([255, 0, 0, 63], [255, 255, 127, 63], [255, 0, 0, 63]));
        // A piece the game does not draw (its cell's alpha is 0) is clear; so is the inside.
        assert_eq!((at(2, 36)[3], at(36, 36)[3], at(36, 6)[3]), (0, 0, 0));
        assert_eq!(at(71, 71), [255, 255, 127, 255]);
        // A cell's four corner colours blend across it: the faded corner is there by its top left and gone by the
        // others.
        assert!(at(49, 0)[3] > 200 && at(60, 11)[3] > 20 && at(60, 11)[3] < 120, "{:?} {:?}", at(49, 0), at(60, 11));
        assert!(at(71, 0)[3] < 12 && at(48, 23)[3] < 12 && at(71, 23)[3] < 2);
        // The background's first column is the red one at half alpha.
        assert_eq!((top, bottom), ([255, 0, 0, 127], [255, 0, 0, 127]));
        // The background as a tile: the texture as it is, the cell's colours beside it out of 255.
        let (w, h, tile, tint_top, tint_bottom) = compose_ground(&file).unwrap();
        assert_eq!((w, h, tile.len()), (128, 128, 128 * 128 * 4));
        assert_eq!(
            (&tile[..8], tint_top, tint_bottom),
            (&[255, 0, 0, 255, 255, 255, 255, 255][..], [255, 255, 127, 255], [255, 255, 127, 255])
        );
        file.libs[0].sprites.truncate(5);
        assert!(compose_frame(&file).is_none());
    }
}
