//! `dev`: the fork's debugging API (delphyne/vana-client only; ours, not retail's, and not for upstream). It reads the
//! client's own drawing and event state, the parts no `game` call shows, so a bug report from a mod (mod-dev-utils'
//! `/claude`) can say which motions an actor was posing and where the event's script stood. The shapes follow our
//! structures and change with them: nothing here is a stable API.
//!
//! - `dev.actor(key)`: an actor's model and motions (key: a server id or an index, as `game.entity`).
//! - `dev.event()`: the running event's script threads, its actors' VM bodies and what it holds on them.
//! - the `dev_motion` event (id, from, to): an actor's queued motion changed, raised after each frame's posing.

use super::World;
use super::api::world;
use mlua::{Lua, Table};

/// The `dev` table.
pub(super) fn install(lua: &Lua) -> mlua::Result<()> {
    let dev = lua.create_table()?;
    dev.set("actor", lua.create_function(|lua, key: u32| actor(lua, world(lua)?, key))?)?;
    dev.set("event", lua.create_function(|lua, ()| event(lua, world(lua)?))?)?;
    lua.globals().set("dev", dev)
}

fn xyz(lua: &Lua, v: [f32; 3]) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("x", v[0])?;
    t.set("y", v[1])?;
    t.set("z", v[2])?;
    Ok(t)
}

/// The actor's id for a key: ours, a server id, or an index.
fn actor_id(w: &World, key: u32) -> Option<u32> {
    if key == w.my_id || key == u32::from(w.my_index) {
        return Some(w.my_id);
    }
    if w.actors.contains_key(&key) {
        return Some(key);
    }
    u16::try_from(key).ok().and_then(|i| w.entity_at(i)).map(|(id, _)| id)
}

fn actor(lua: &Lua, w: &World, key: u32) -> mlua::Result<Option<Table>> {
    let Some(id) = actor_id(w, key) else { return Ok(None) };
    let Some(a) = w.actors.get(&id) else { return Ok(None) };
    let t = lua.create_table()?;
    t.set("id", id)?;
    // The model's source as text (a look's race, face and equipment models, or an NPC model), as the client keys it.
    t.set("source", a.key.as_str())?;
    t.set("loaded", a.character.is_some())?;
    t.set("failed", a.failed)?;
    t.set("appear", a.appear)?;
    t.set("alpha", a.alpha)?;
    t.set("rgb", a.rgb.to_vec())?;
    t.set("scale", a.scale)?;
    t.set("event_scale", a.event_scale)?;
    t.set("top", a.top)?;
    t.set("motion", a.motion.as_str())?;
    t.set("status_motion", a.status_motion.as_str())?;
    t.set("queued_status", a.q_status.as_str())?;
    t.set("queued_rate", a.q_rate)?;
    t.set("motion_lock", a.motion_lock)?;
    t.set("motion_link", a.motion_link)?;
    t.set("emote", a.emote.as_deref())?;
    t.set("mouth", a.mouth_name)?;
    t.set("weapon_drawn", a.drawn)?;
    t.set("cloth", a.cloth.is_some())?;
    t.set("anim_slot", a.anim_slot)?;
    t.set("pending_scheduler", a.pending.is_some())?;
    if let Some(p) = &a.play {
        let s = lua.create_table()?;
        s.set("name", p.name.as_str())?;
        s.set("ticks", p.ticks)?;
        s.set("length", p.length)?;
        t.set("scheduler", s)?;
    }
    t.set("extra_files", a.extra.iter().map(|(_, f)| f.id).collect::<Vec<_>>())?;
    if let Some(ch) = a.character.as_deref() {
        t.set("files", ch.files.clone())?;
        t.set("part_files", ch.part_files.clone())?;
        t.set("skeleton", ch.skeleton.name.as_str())?;
        t.set("bones", ch.skeleton.bones.len())?;
        t.set("parts", ch.parts.len())?;
        t.set("animations", ch.animations.len())?;
        // Every queued entry of the seven regions: the chunk's name, where it stands and how much it counts.
        let regions = lua.create_table()?;
        for (r, q) in a.q.regions.iter().enumerate() {
            for e in q {
                let x = lua.create_table()?;
                x.set("region", r)?;
                x.set("name", e.anim.anim(ch).map(|m| m.name.as_str()))?;
                x.set("frame", e.frame)?;
                x.set("frames", e.frames)?;
                x.set("speed", e.speed)?;
                x.set("rate", e.rate)?;
                x.set("weight", e.weight)?;
                x.set("blend", e.blend)?;
                x.set("count", e.count)?;
                x.set("state", e.state)?;
                regions.push(x)?;
            }
        }
        t.set("regions", regions)?;
    }
    Ok(Some(t))
}

fn event(lua: &Lua, w: &World) -> mlua::Result<Option<Table>> {
    let Some(live) = w.event.as_deref() else { return Ok(None) };
    let me = |id: u32| if id == crate::event_vm::PLAYER { w.my_id } else { id };
    let s = &live.st.start;
    let t = lua.create_table()?;
    t.set("id", s.event)?;
    t.set("zone", s.zone)?;
    t.set("actor", s.target)?;
    t.set("mode", s.mode)?;
    t.set("params", s.params.to_vec())?;
    // Each VM's live threads: the actor it runs for, the slot, priority, program counter and the opcode there.
    let threads = lua.create_table()?;
    for (actor, list) in live.rt.threads() {
        for (slot, prio, pc, op) in list {
            let x = lua.create_table()?;
            x.set("actor", me(actor))?;
            x.set("slot", slot)?;
            x.set("prio", prio)?;
            x.set("pc", pc)?;
            x.set("op", op)?;
            threads.push(x)?;
        }
    }
    t.set("threads", threads)?;
    // The VM bodies (where the script holds each actor) and the drawn poses.
    let bodies = lua.create_table()?;
    for (actor, b) in live.rt.actors() {
        let x = lua.create_table()?;
        x.set("actor", me(actor))?;
        x.set("pos", xyz(lua, b.pos)?)?;
        x.set("dir", b.dir)?;
        x.set("tilt", b.tilt.to_vec())?;
        x.set("speed", b.speed)?;
        x.set("anim_speed", b.anim_speed)?;
        x.set("no_ground", b.no_ground)?;
        bodies.push(x)?;
    }
    t.set("bodies", bodies)?;
    let ids = |set: &std::collections::HashSet<u32>| {
        let mut v: Vec<u32> = set.iter().copied().collect();
        v.sort_unstable();
        v
    };
    t.set("bound", ids(&live.st.bound))?;
    t.set("hidden", ids(&live.st.hidden))?;
    let idle = lua.create_table()?;
    for (id, name) in &live.st.idle {
        idle.set(me(*id), name.as_str())?;
    }
    t.set("idle", idle)?;
    let poses = lua.create_table()?;
    for (id, p) in &live.st.poses {
        let x = lua.create_table()?;
        x.set("actor", *id)?;
        x.set("pos", xyz(lua, p.pos.to_array())?)?;
        x.set("yaw", p.yaw)?;
        x.set("ratio", p.ratio)?;
        x.set("turning", p.turning)?;
        poses.push(x)?;
    }
    t.set("poses", poses)?;
    Ok(Some(t))
}

/// After the frame's posing: `dev_motion` for each actor whose queued motion changed since the frame before. The last
/// motion seen per actor is kept in the host; an actor seen for the first time (a new one, or every actor when the
/// mods start) raises nothing, and actors gone are forgotten.
pub fn motions(w: &mut World) {
    let host = &mut w.lua;
    if !host.started {
        return;
    }
    host.dev_motion.retain(|id, _| w.actors.contains_key(id));
    for (id, a) in &w.actors {
        match host.dev_motion.get_mut(id) {
            None => {
                host.dev_motion.insert(*id, a.motion.clone());
            }
            Some(seen) if *seen != a.motion => {
                let from = std::mem::replace(seen, a.motion.clone());
                host.raise("dev_motion", vec![(*id).into(), from.into(), a.motion.clone().into()]);
            }
            Some(_) => {}
        }
    }
}
