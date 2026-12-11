## Mod sounds: handles and Ogg Opus (ours, 2026-12-01)
Nothing of retail's: the game has no mods and no Opus. For a mod that speaks NPC lines (it must stop a line, know
when one has ended, and ship hours of speech in a small download).
- `audio.play` returns a handle that counts up from 1 over every mod and is never given twice;
  `audio.playing`, `audio.stop` and `audio.volume` take it, and a mod reaches only its own. The mixer knows the
  sound by another handle, from `audio::MOD_HANDLES` (0x4d4f0000..0x4d500000, clear of the game's voice handles):
  those are 65,536 and go round, passing over any still in use, so the mod's handle is kept apart from them (the
  first version gave the mixer's to the mod, and one kept for an hour could come to name another mod's sound). A
  mod sound goes to the mixer as `Cmd::PlaySe` under its mixer handle with the effects limit as its steal limit, so
  at a full table it takes the oldest voice that may give way (as `play_voice` does) rather than being refused, as
  the handle-less call was.
- `audio.playing` reads the host's table of the mods' sounds (`lua::audio::Playing`, one `Rc` for the host and
  every mod's VM). A sound is in it from the `audio.play` call; the app marks it once it has given it to the mixer
  (`lua::audio::frame`, after the mod phase), and from then on it is dropped on the first frame the mixer's alive
  list (voices on their way included) no longer has it. No frame count is kept, so a logout changes nothing for a
  lobby mod's handles, and no world is needed, so `audio.play` works where none is lent (a chat filter). The first
  version kept the list on the World and asked the world for it, which failed in both places.
- A mod's sounds stop when it unloads (`lua::audio::unloaded`: a stop for each the mixer has, and the requests
  still on their way are skipped), and every mod's at logout (`lua::audio::logout`, a lobby mod's too). Without
  it a sound played on with nothing able to reach it: a looping SeWave file for good, and through the lobby.
- A mod sound plays at `audio::MOD_PRIORITY` (10000: above the game's effects at 0, below the kept ambient loops
  at 20000), so on a full table a new game effect takes another effect's voice and never a mod's sound; only
  another mod sound can take it (mixer test `effects_do_not_take_a_mod_sound`).
- The `sound_end(handle, how)` event: each frame the handles that have left the list are raised with how they
  ended: "stopped" (a mod's `audio.stop` was handed over), "taken" (the mixer publishes the handles of stolen
  voices in `Status::stolen` before the alive list loses them, holding that list back a mix when it cannot, and
  the app reads the alive list first and the stolen handles second), else "finished"; "failed" at once when the bytes
  could not be decoded, or when there is no mixer to give them to (no audio device, or sound off: the queue is
  emptied all the same). Raised to every mod.
- An Ogg Opus file is not decoded in the `audio.play` call, which checks its two header packets only
  (`opus::check`). Decoding takes about 39 ms for each second of speech on an Apple M4 Max (51 ms for the test tone), so a
  five-second line held the game's thread for twelve frames and ran past the handler's time budget. The app gives the file's bytes
  to `Audio::play_bytes` as it does a WAV's, and that hands an Ogg file to a thread of its own
  (`audio::mod_decoder`, one file at a time, apart from the loader so the game's effects do not wait behind it),
  which gives the mixer the `Cmd::PlaySe`. `audio.stop` and `audio.volume` on a sound still waiting there are kept
  with it (`Audio::mod_stop`, `mod_level`): a stopped one is never started. A file that cannot be decoded is listed
  (`Audio::failed`) and ends as "failed".
- An Ogg Opus file (`audio/opus/`) is decoded whole, to
  16-bit PCM at 48 kHz in a RIFF WAVE, which the mixer already plays: pre-skip dropped,
  the end trimmed to the last page's granule position, the header's output gain applied (RFC 7845); mono or stereo,
  ten minutes at most. Checked against ffmpeg's libopus on 57 lines of speech at 48 kbit/s: the same lengths, and
  the worst file within -28 dB of its power (the ignored test `speech_matches_ffmpeg`, with `SPOKEN_OPUS=<folder>`).
  Not the reference decoder's samples; `unsafe-libopus` (the reference, transpiled) is the alternative if a line
  ever sounds wrong.
- The crates that read Ogg and decode Opus (`ogg` and `opus-decoder`, both pure Rust) are named in
  `audio/opus/codec.rs` and nowhere else, so either can be replaced there. `audio/opus/mod.rs` takes nothing they
  do on trust, whichever they are: the file is a mod's and may be damaged. A panic in one is caught
  (`catch_unwind`) and is the file's error, and the room a decoder asks for and the frames it says it wrote are
  checked before use. `opus-decoder` 0.1.1 does panic on some damaged packets (an index past a slice's end), which
  took the client down from inside `audio.play`; the tests change bytes of a file, set the Ogg page checksums to
  match so the packets still reach the decoder, and want an error or a sound.
