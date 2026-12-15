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

/// The start of a texture key made from the game's art: Art::set_skin draws these unfiltered, as the game's pixel art.
pub const GAME_KEY: &str = "game art ";

/// A sprite of the game's interface art for a skin (ours, not retail's): game sprite `index` of library `lib`, as
/// the client has it loaded in the current window style (GameUi::hud_sprite, the cells `hud.image` draws), flattened
/// into one image (BakedSprite::flatten). `tint` multiplies its red, green and blue (1 leaves a channel): the game
/// draws one piece of art in several colours this way (its HP, MP and TP bars are one sprite).
fn game_sprite(lua: &Lua, lib: &str, index: usize, tint: Option<[f32; 3]>) -> mlua::Result<Image> {
    let s = super::api::gu(lua)?
        .hud_sprite(lib, index)
        .ok_or_else(|| mlua::Error::runtime(format!("no game sprite {index} in {lib:?}")))?;
    let (w, h, mut rgba) = s.baked.flatten();
    if let Some(t) = tint {
        for p in rgba.chunks_mut(4) {
            for c in 0..3 {
                p[c] = (p[c] as f32 * t[c]).round().min(255.0) as u8;
            }
        }
    }
    let lib = lib.trim_end().to_ascii_lowercase();
    Ok(Image { key: format!("{GAME_KEY}{lib}#{index} style {} x {tint:?}", s.style), img: Arc::new((w, h, rgba)) })
}

/// A window frame: a new border (transparent inside, laid out as the pack's) and the interior's top and bottom colours.
#[derive(Clone, Default)]
pub struct Frame {
    pub border: Option<Image>,
    pub top: Option<[u8; 4]>,
    pub bottom: Option<[u8; 4]>,
}

/// Every mod's changes by name, oldest first: (mod, change); the last is the one in use. `ver` moves on each change,
/// for the UI to rebuild once.
#[derive(Clone, Default)]
pub struct Skin {
    pub ver: u64,
    pub sprites: BTreeMap<String, Vec<(String, Image)>>,
    pub colours: BTreeMap<String, Vec<(String, [u8; 4])>>,
    pub frames: BTreeMap<String, Vec<(String, Frame)>>,
    /// A replaced sprite's own nine-slice insets (ui.skin.sprite's `slice`), in the sprite's logical pixels.
    pub slices: BTreeMap<String, Vec<(String, [f32; 4])>>,
}

impl Skin {
    /// Drops a mod's changes (it unloaded).
    pub fn forget(&mut self, m: &str) {
        let mut changed = forget_map(&mut self.sprites, m);
        changed |= forget_map(&mut self.colours, m);
        changed |= forget_map(&mut self.frames, m);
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
                // A table: a PNG or a sprite of the game's own interface art, and its own nine-slice insets.
                Value::Table(t) => {
                    let index = t.get::<Option<i64>>("index")?;
                    let img = match (t.get::<Option<String>>("path")?, t.get::<Option<String>>("game")?) {
                        (Some(_), Some(_)) => {
                            return Err(mlua::Error::runtime("a sprite takes path or game, not both"));
                        }
                        (Some(_), None) if index.is_some() => {
                            return Err(mlua::Error::runtime("index needs game: the sprite library the number is in"));
                        }
                        (Some(p), None) => png(&p)?,
                        (None, Some(lib)) => {
                            let index = index.and_then(|i| usize::try_from(i).ok()).ok_or_else(|| {
                                mlua::Error::runtime("game needs index: the sprite's number, 0 or more")
                            })?;
                            let tint = match t.get::<Option<Vec<f32>>>("tint")? {
                                Some(c) if c.len() == 3 && c.iter().all(|v| (0.0..=4.0).contains(v)) => {
                                    Some([c[0], c[1], c[2]])
                                }
                                Some(_) => return Err(mlua::Error::runtime("tint is {red, green, blue}, each 0 to 4")),
                                None => None,
                            };
                            game_sprite(lua, &lib, index, tint)?
                        }
                        (None, None) => {
                            return Err(mlua::Error::runtime(
                                "a sprite table has path (a PNG) or game and index (a game sprite)",
                            ));
                        }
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
                    let border = match s.get::<Option<String>>("path")? {
                        Some(p) => {
                            let (key, img) = super::hud::load_png(&src, &me, &p)?;
                            Some(Image { key, img })
                        }
                        None => None,
                    };
                    Some(Frame {
                        border,
                        top: super::hud::colour(s.get("top")?)?,
                        bottom: super::hud::colour(s.get("bottom")?)?,
                    })
                }
                Value::Nil | Value::Boolean(false) => None,
                _ => return Err(mlua::Error::runtime("a frame is {path, top, bottom}, or false to give it back")),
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
            Ok(out)
        })?,
    )?;
    ui.set("skin", t)?;
    Ok(())
}
