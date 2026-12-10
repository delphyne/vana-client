## Mod sounds: handles and Ogg Opus (ours, 2026-12-01)
Nothing of retail's: the game has no mods and no Opus. For a mod that speaks NPC lines (it must stop a line, know
when one has ended, and ship hours of speech in a small download).
- `audio.play` returns a handle from `audio::MOD_HANDLES` (0x4d4f0000..0x4d500000, clear of the game's voice
  handles); `audio.playing`, `audio.stop` and `audio.volume` take it, and a mod reaches only its own. A mod sound
  goes to the mixer as `Cmd::PlaySe` under that handle with the effects limit as its steal limit, so at a full table
  it takes the oldest voice that may give way (as `play_voice` does) rather than being refused, as the handle-less
  call was.
- `audio.playing` reads `World::mod_sounds` (`lua::audio::Alive`), the mixer's alive list (voices on their way
  included) taken once a frame after the mods' sounds are handed over, and counts a sound as playing until the list
  has been taken twice since it was asked for: the request reaches the mixer after the mod phase. The list is on
  the World and not in the mods' host: `World::lua` is taken out of the World while a mod runs, so a mod reading it
  there saw an empty one and `audio.playing` was always true (found in game, 2026-12-01).
- A mod sound plays at `audio::MOD_PRIORITY` (10000: above the game's effects at 0, below the kept ambient loops
  at 20000), so on a full table a new game effect takes another effect's voice and never a mod's sound; only
  another mod sound can take it (mixer test `effects_do_not_take_a_mod_sound`).
- The `sound_end(handle, how)` event: each frame the handles that have left the list are raised with how they
  ended: "stopped" (a mod's `audio.stop` was handed over), "taken" (the mixer publishes the handles of stolen
  voices in `Status::stolen`, before the alive list loses them), else "finished"; "failed" at once when the bytes
  could not be decoded. Raised to every mod.
- An Ogg Opus file (`audio/opus.rs`: the `ogg` and `opus-decoder` crates, both pure Rust) is decoded whole when
  `audio.play` is called, to 16-bit PCM at 48 kHz in a RIFF WAVE, which the mixer already plays: pre-skip dropped,
  the end trimmed to the last page's granule position, the header's output gain applied (RFC 7845); mono or stereo,
  ten minutes at most. Checked against ffmpeg's libopus on 57 lines of speech at 48 kbit/s: the same lengths, and
  the worst file within -28 dB of its power (the ignored test `speech_matches_ffmpeg`, with `SPOKEN_OPUS=<folder>`).
  Not the reference decoder's samples; `unsafe-libopus` (the reference, transpiled) is the alternative if a line
  ever sounds wrong.
