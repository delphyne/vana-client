//! Sound for mods (docs/lua-mods.md 4.14): the mod's WAV, Ogg Opus (or SeWave) files and the game's effects
//! through our mixer, at the effects volume. A file's sound has a handle, to stop it, set its volume and ask
//! whether it still plays. And the music, which a mod can hold on a track, silence, or cap. All of it is ours:
//! retail has no mods.

use mlua::{Lua, Table};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A mod's hold on the music: a game track by id, or silence.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::client) enum Music {
    Track(u32),
    Mute,
}

/// A sound a mod asked for, played by the app after the mod phase.
pub(in crate::client) enum Sound {
    /// File bytes (a WAV or SeWave; Opus is decoded when the mod asks), a level 0..127 and the sound's handle.
    File(Arc<[u8]>, i32, u32),
    /// Stop the sound of a handle.
    Stop(u32),
    /// A handle's level 0..127.
    Level(u32, i32),
    /// A game effect by id and level.
    Se(u32, i32),
    /// An interface sound by id.
    Ui(u32),
}

fn level(volume: Option<f32>) -> i32 {
    (volume.unwrap_or(1.0).clamp(0.0, 1.0) * 127.0).round() as i32
}

/// The next handle, over every mod: MOD_HANDLES from its start, round again after 65,535 sounds (a sound that old
/// has long ended).
static NEXT: AtomicU32 = AtomicU32::new(0);

fn next_handle() -> u32 {
    let r = crate::audio::MOD_HANDLES;
    r.start + NEXT.fetch_add(1, Ordering::Relaxed) % (r.end - r.start)
}

/// How many times the app must have listed the playing sounds since a sound was asked for before a handle missing
/// from the list means it has ended: the request reaches the mixer after the mod phase, and the list is taken
/// once a frame.
const GRACE: u64 = 2;

/// The mods' sounds (audio.play handles) the mixer still plays or has yet to take, as the app last listed them, and
/// how many times it has listed them. Kept on the World and not in the mods' host (`World::lua`), which is taken
/// out of the World while a mod runs: a mod reading it there would see an empty one.
#[derive(Default)]
pub struct Alive {
    pub handles: std::collections::HashSet<u32>,
    pub epoch: u64,
    /// Handles a mod stopped, and handles whose voice the mixer gave to another sound, until they leave `handles`:
    /// why `sound_end` says a sound ended.
    pub stopped: std::collections::HashSet<u32>,
    pub taken: std::collections::HashSet<u32>,
}

impl Alive {
    /// The app's list of the mods' sounds still playing, taken once a frame: the sounds that have left it since
    /// the last, each with how it ended ("stopped", "taken" or "finished"), in handle order.
    pub fn listed(&mut self, now: std::collections::HashSet<u32>) -> Vec<(u32, &'static str)> {
        let mut gone: Vec<u32> = self.handles.difference(&now).copied().collect();
        gone.sort_unstable();
        let ended = gone
            .into_iter()
            .map(|h| match (self.stopped.contains(&h), self.taken.contains(&h)) {
                (true, _) => (h, "stopped"),
                (_, true) => (h, "taken"),
                _ => (h, "finished"),
            })
            .collect();
        self.stopped.retain(|h| now.contains(h));
        self.taken.retain(|h| now.contains(h));
        self.handles = now;
        self.epoch += 1;
        ended
    }
}

/// Whether a sound asked for at `asked` (the world's sound epoch then) still plays.
fn playing(w: &crate::client::World, handle: u32, asked: u64) -> bool {
    w.mod_sounds.handles.contains(&handle) || w.mod_sounds.epoch < asked + GRACE
}

pub(super) fn install(lua: &Lua, g: &Table, vm: &super::vm::Vm) -> mlua::Result<()> {
    let t = lua.create_table()?;
    let src = vm.src.clone();
    // This mod's sounds: handle -> the sound epoch it was asked for in. A mod reaches only its own.
    let mine: Rc<RefCell<HashMap<u32, u64>>> = Rc::default();
    let m = mine.clone();
    t.set(
        "play",
        lua.create_function(move |lua, (path, volume): (String, Option<f32>)| {
            if super::vm::outside(&path) {
                return Err(mlua::Error::runtime(format!("{path:?}: outside the mod's folder")));
            }
            let mut bytes: Vec<u8> = match &src {
                super::vm::Source::Dir(d) => super::vm::inside(d, &path)
                    .and_then(std::fs::read)
                    .map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))?,
            };
            if crate::audio::opus::is_ogg(&bytes) {
                bytes = crate::audio::opus::to_wav(&bytes)
                    .map_err(|e| mlua::Error::runtime(format!("{path}: {e:#} (Ogg Opus, mono or stereo)")))?;
            }
            crate::audio::format::Header::parse(&bytes).map_err(|e| {
                mlua::Error::runtime(format!("{path}: {e} (16-bit PCM WAV or Ogg Opus, mono or stereo)"))
            })?;
            let handle = next_handle();
            let epoch = super::api::world(lua)?.mod_sounds.epoch;
            super::api::push_op(lua, super::Op::Sound(Sound::File(bytes.into(), level(volume), handle)))?;
            // Forget the ones that have ended, so the table stays as small as what plays.
            let w = super::api::world(lua)?;
            let mut m = m.borrow_mut();
            m.retain(|&h, &mut asked| playing(w, h, asked));
            m.insert(handle, epoch);
            Ok(handle)
        })?,
    )?;
    let m = mine.clone();
    t.set(
        "playing",
        lua.create_function(move |lua, handle: u32| {
            let w = super::api::world(lua)?;
            Ok(m.borrow().get(&handle).is_some_and(|&asked| playing(w, handle, asked)))
        })?,
    )?;
    let m = mine.clone();
    t.set(
        "stop",
        lua.create_function(move |lua, handle: u32| {
            if m.borrow_mut().remove(&handle).is_some() {
                super::api::push_op(lua, super::Op::Sound(Sound::Stop(handle)))?;
            }
            Ok(())
        })?,
    )?;
    let m = mine;
    t.set(
        "volume",
        lua.create_function(move |lua, (handle, volume): (u32, f32)| {
            if m.borrow().contains_key(&handle) {
                super::api::push_op(lua, super::Op::Sound(Sound::Level(handle, level(Some(volume)))))?;
            }
            Ok(())
        })?,
    )?;
    t.set(
        "play_se",
        lua.create_function(|lua, (id, volume): (u32, Option<f32>)| {
            super::api::push_op(lua, super::Op::Sound(Sound::Se(id, level(volume))))?;
            Ok(())
        })?,
    )?;
    t.set(
        "play_ui",
        lua.create_function(|lua, id: u32| {
            super::api::push_op(lua, super::Op::Sound(Sound::Ui(id)))?;
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "music",
        lua.create_function(move |lua, id: Option<u32>| {
            let m = id.map(Music::Track);
            super::api::push_op(lua, super::Op::Music(me.clone(), m))?;
            Ok(())
        })?,
    )?;
    let me = vm.manifest.id.clone();
    t.set(
        "mute_music",
        lua.create_function(move |lua, on: Option<bool>| {
            let m = on.unwrap_or(true).then_some(Music::Mute);
            super::api::push_op(lua, super::Op::Music(me.clone(), m))?;
            Ok(())
        })?,
    )?;
    // A cap on the music, as a share of full volume, while the mod asks for it; no level (or 1 and above) lifts it.
    let me = vm.manifest.id.clone();
    t.set(
        "duck_music",
        lua.create_function(move |lua, cap: Option<f32>| {
            let cap = cap.filter(|c| *c < 1.0).map(|c| c.max(0.0));
            super::api::push_op(lua, super::Op::Duck(me.clone(), cap))?;
            Ok(())
        })?,
    )?;
    // The zone's music slots as the server set them: 1 day, 2 night, 3 solo battle, 4 party battle, 5 mount, 6 death,
    // 7 and 8 from events (0 unset).
    t.set("music_slots", lua.create_function(|lua, ()| Ok(super::api::world(lua)?.music.slots.to_vec()))?)?;
    g.set("audio", t)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Alive;

    #[test]
    fn a_sound_that_leaves_the_list_ends_with_its_reason() {
        let set = |h: &[u32]| h.iter().copied().collect::<std::collections::HashSet<u32>>();
        let mut a = Alive::default();
        assert_eq!(a.listed(set(&[1, 2, 3, 4])), vec![]);
        a.stopped.insert(2);
        a.taken.insert(3);
        a.stopped.insert(9); // stopped after it had already ended: forgotten, not reported
        assert_eq!(a.listed(set(&[4])), vec![(1, "finished"), (2, "stopped"), (3, "taken")]);
        assert!(a.stopped.is_empty() && a.taken.is_empty());
        assert_eq!(a.listed(set(&[4])), vec![]);
        assert_eq!(a.listed(set(&[])), vec![(4, "finished")]);
        assert_eq!(a.epoch, 4);
    }
}
