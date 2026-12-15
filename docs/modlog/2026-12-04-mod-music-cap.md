## Mods can cap the music's volume (ours, 2026-12-04)

A Lua API of ours; retail has nothing like it.

- `audio.duck_music(level?)` caps the music at a share of full volume (0 to 1) while the mod asks; no level, or 1
  and above, lifts that mod's cap. Each mod has its own and the lowest stands; a mod's cap ends when it unloads.
- It is not a hold on the music: `audio.music` and `audio.mute_music` are untouched, and the game goes on choosing
  the track.
- The cap is applied where every music level is made (`Audio::level`): the level from the config factor, the
  track's volume or an event's fade is lowered to the cap when it is above it and left alone when it is below.
  The playing track moves to a new cap over 30 ticks.
- Checked by unit test (`audio::tests::music_cap`). Not checked live.
