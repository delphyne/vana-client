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
    /// Sizes (ui.skin.metric), as the mod gave them: the UI keeps each in its range.
    pub metrics: BTreeMap<String, Vec<(String, f32)>>,
    /// The styles a skin picks by name (ui.skin.style): "corners".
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
        changed |= forget_map(&mut self.slices, m);
        changed |= forget_map(&mut self.metrics, m);
        changed |= forget_map(&mut self.styles, m);
        changed |= forget_map(&mut self.places, m);
        changed |= forget_map(&mut self.panels, m);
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

/// A place's `anchor` (ui.skin.place) as the layout editor saves one: `to` the panel it is held to, `from` the point
/// on this panel and `at` the point on that one (each {x, y} as shares of the panel's size, 0 to 1), `off` the
/// points between them ({x, y}).
fn anchor(a: &Table) -> mlua::Result<crate::config::ModernAnchor> {
    let to: String = a.get::<Option<String>>("to")?.ok_or_else(|| mlua::Error::runtime("an anchor needs to"))?;
    // The network box, which always stands on the top row, holds others though no skin places it.
    let to = if to == "network" { "netstat".to_string() } else { to };
    if to != "netstat" && !super::native::places(&to) {
        return Err(unknown("panel to hold to", &to));
    }
    let pair = |key: &str, share: bool| -> mlua::Result<[f32; 2]> {
        let v = match a.get::<Option<Vec<f32>>>(key)? {
            None => return Ok([0.0; 2]),
            Some(v) => v,
        };
        let ok = v.len() == 2 && v.iter().all(|x| x.is_finite() && (!share || (0.0..=1.0).contains(x)));
        if !ok {
            let what = if share { "two shares of the panel, 0 to 1" } else { "two numbers of points" };
            return Err(mlua::Error::runtime(format!("anchor {key} is {{x, y}}, {what}")));
        }
        Ok([v[0], v[1]])
    };
    Ok(crate::config::ModernAnchor { to, from: pair("from", true)?, at: pair("at", true)?, off: pair("off", false)? })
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
                    let anchor = match (t.get::<Option<Table>>("anchor")?, t.get::<Option<String>>("on")?) {
                        (Some(_), Some(_)) => return Err(mlua::Error::runtime("a place takes anchor or on, not both")),
                        (Some(a), None) => Some(anchor(&a)?),
                        // On another panel: upstream's stacking anchor, its bottom left `gap` over the other's top
                        // left, `dx` to the right.
                        (None, Some(to)) => {
                            if !super::native::places(&to) {
                                return Err(unknown("panel to stand on", &to));
                            }
                            let (gap, dx) = (
                                t.get::<Option<f32>>("gap")?.unwrap_or(4.0),
                                t.get::<Option<f32>>("dx")?.unwrap_or(0.0),
                            );
                            Some(crate::config::ModernAnchor::on(&to, gap, dx))
                        }
                        (None, None) => None,
                    };
                    Some(crate::config::ModernPlace {
                        x: frac("x", -1.0)?.unwrap_or(0.0),
                        y: frac("y", 0.0)?.unwrap_or(0.0),
                        b: frac("bottom", 0.0)?.unwrap_or(0.0),
                        anchor,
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
