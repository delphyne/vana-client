//! Ogg Opus for the Lua mods' sounds (`audio.play`). Ours, not the game's: retail has no Opus. A file is decoded
//! whole to 16-bit PCM in a RIFF WAVE, which the mixer already plays (format::Header::parse_wav).
//!
//! The crates that do the reading and decoding are behind `codec`, and may be replaced. Whichever they are, they
//! are given a mod's file, which may be damaged or made to break them, so nothing they do is taken on trust: a
//! panic in one is caught here and is the file's error, and the counts they return are checked before use.

mod codec;

use anyhow::{Context, Result, bail};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Opus always decodes at 48 kHz, whatever rate the encoder was given (RFC 7845 5.1).
const RATE: u32 = 48_000;
/// The longest sound decoded: ten minutes. A whole file is held as PCM, and this is for lines and jingles.
const MAX_FRAMES: usize = RATE as usize * 600;
/// The longest an Opus packet can be is 120 ms (RFC 6716 3.2.5): no decoder needs more room for one than this.
const MAX_PACKET_FRAMES: usize = RATE as usize * 120 / 1000;

/// Whether the bytes are an Ogg stream (of any codec).
pub fn is_ogg(b: &[u8]) -> bool {
    b.starts_with(b"OggS")
}

/// A mono or stereo Ogg Opus file as a 16-bit PCM WAVE at 48 kHz: the pre-skip samples dropped, the end trimmed to
/// the last page's granule position, and the header's output gain applied (RFC 7845 4 and 5.1). A file the crates
/// cannot read is an error, and so is one they panic on.
pub fn to_wav(bytes: &[u8]) -> Result<Vec<u8>> {
    guarded(|| decode(bytes))
}

/// Whether an Ogg file is one `to_wav` takes, by its two header packets alone: Opus, mono or stereo. Quick, where
/// decoding is not, so a wrong file can be refused where it is asked for.
pub fn check(bytes: &[u8]) -> Result<()> {
    guarded(|| head(&mut codec::Packets::new(bytes)).map(drop))
}

/// Runs a call into the crates; a panic in it is an error. `f` must own what it changes, so a call cut short by
/// a panic leaves no state behind.
fn guarded<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => bail!("a damaged Opus file (the decoder failed on it)"),
    }
}

/// The identification header's fields (RFC 7845 5.1).
struct Head {
    channels: usize,
    pre_skip: usize,
    gain_q8: i16,
}

/// Reads the two header packets: the stream is Opus, mono or stereo, with its tags.
fn head(rd: &mut codec::Packets) -> Result<Head> {
    let head = rd.next()?.context("an empty Ogg file")?;
    let h = &head.data;
    if h.len() < 19 || &h[..8] != b"OpusHead" {
        bail!("an Ogg file, but not Opus");
    }
    let ch = h[9] as usize;
    // Channel mapping family 0 is mono or stereo in one stream; the others (surround) are not for us.
    if !(1..=2).contains(&ch) || h[18] != 0 {
        bail!("unsupported Opus layout: {ch} channels, mapping family {}", h[18]);
    }
    let tags = rd.next()?.context("Opus without its tags packet")?;
    if !tags.data.starts_with(b"OpusTags") {
        bail!("Opus without its tags packet");
    }
    Ok(Head {
        channels: ch,
        pre_skip: u16::from_le_bytes([h[10], h[11]]) as usize,
        gain_q8: i16::from_le_bytes([h[16], h[17]]),
    })
}

fn decode(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut rd = codec::Packets::new(bytes);
    let Head { channels: ch, pre_skip, gain_q8 } = head(&mut rd)?;
    let mut dec = codec::Decoder::new(RATE, ch)?;
    let room = dec.max_frames();
    if !(1..=MAX_PACKET_FRAMES).contains(&room) {
        bail!("the Opus decoder asks for room for {room} frames a packet");
    }
    let mut frame = vec![0i16; room * ch];
    let mut pcm: Vec<i16> = Vec::new();
    let mut granule = 0u64;
    while let Some(p) = rd.next()? {
        if p.data.is_empty() {
            continue;
        }
        let n = dec.decode(&p.data, &mut frame)?;
        if n > room {
            bail!("the Opus decoder gave {n} frames for a packet, more than its room of {room}");
        }
        pcm.extend_from_slice(&frame[..n * ch]);
        granule = p.granule;
        if pcm.len() / ch > MAX_FRAMES + pre_skip {
            bail!("longer than ten minutes");
        }
    }
    // The last page's granule position counts every sample up to the end of the sound, the pre-skip included: the
    // decoder gives whole frames, so what is past it is padding.
    let decoded = pcm.len() / ch;
    let end = if granule == 0 { decoded } else { (granule.min(decoded as u64)) as usize };
    let start = pre_skip.min(end);
    let mut pcm = pcm[start * ch..end * ch].to_vec();
    if gain_q8 != 0 {
        let k = 10f32.powf(gain_q8 as f32 / (20.0 * 256.0));
        for s in &mut pcm {
            *s = (*s as f32 * k).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        }
    }
    Ok(wav(&pcm, ch as u16))
}

fn wav(pcm: &[i16], ch: u16) -> Vec<u8> {
    let data = pcm.len() * 2;
    let mut out = Vec::with_capacity(44 + data);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2 * ch as u32).to_le_bytes());
    out.extend_from_slice(&(2 * ch).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data as u32).to_le_bytes());
    for s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::Header;

    /// One second of a 440 Hz tone, mono, 48 kHz in, 24 kbit/s (ffmpeg's libopus): 48000 frames after the pre-skip
    /// of 312 is dropped and the last frame's padding trimmed.
    const TONE: &[u8] = include_bytes!("../../../assets/test/tone-1s.opus");

    #[test]
    fn a_file_decodes_to_its_length() {
        let w = to_wav(TONE).unwrap();
        let h = Header::parse(&w).unwrap();
        assert_eq!((h.channels, h.rate, h.length), (1, 48_000, 48_000));
    }

    /// The tone is there, at its level (a sine of peak 1024, so 724 RMS): not silence, not noise at full scale.
    #[test]
    fn the_sound_is_the_tone() {
        let w = to_wav(TONE).unwrap();
        let s: Vec<i16> = w[44..].as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b)).collect();
        let mid = &s[12_000..36_000];
        let rms = (mid.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / mid.len() as f64).sqrt();
        assert!((650.0..800.0).contains(&rms), "rms {rms}");
        // 440 Hz crosses zero 880 times a second: 440 in this half second, give or take the codec.
        let crossings = mid.windows(2).filter(|p| (p[0] < 0) != (p[1] < 0)).count();
        assert!((420..=460).contains(&crossings), "{crossings} zero crossings");
    }

    /// With SPOKEN_OPUS naming a folder of Ogg Opus files (speech: SILK and hybrid frames, which the tone does not
    /// have) and an ffmpeg with libopus on the path: each decodes to the length the reference decoder gives and to
    /// close to its samples. Not the same samples: over 57 lines of speech at 48 kbit/s the worst file differed by
    /// -28 dB of its power (2026-12-01, opus-decoder 0.1.1), which is the level this holds the crate to.
    #[test]
    #[ignore]
    fn speech_matches_ffmpeg() {
        let dir = std::env::var("SPOKEN_OPUS").expect("SPOKEN_OPUS=<folder of .opus files>");
        let (mut n, mut worst) = (0, 0f64);
        for e in walk(std::path::Path::new(&dir)) {
            let ours = to_wav(&std::fs::read(&e).unwrap()).unwrap();
            let ours: Vec<i16> = ours[44..].as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b)).collect();
            let out = std::process::Command::new("ffmpeg")
                .args(["-loglevel", "error", "-c:a", "libopus", "-i"])
                .arg(&e)
                .args(["-f", "s16le", "-ar", "48000", "-ac", "1", "-"])
                .output()
                .unwrap();
            let theirs: Vec<i16> = out.stdout.as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b)).collect();
            assert_eq!(ours.len(), theirs.len(), "{}", e.display());
            let diff = ours.iter().zip(&theirs).map(|(&a, &b)| (a as f64 - b as f64).powi(2)).sum::<f64>();
            let power = theirs.iter().map(|&b| (b as f64).powi(2)).sum::<f64>().max(1.0);
            worst = worst.max(diff / power);
            n += 1;
        }
        assert!(n > 0, "no .opus files under {dir}");
        println!("{n} files; the worst differs from libopus by {:.1} dB of its power", 10.0 * worst.log10());
        assert!(worst < 10f64.powf(-2.5));
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if p.extension().is_some_and(|x| x == "opus") {
                out.push(p);
            }
        }
        out
    }

    /// Ogg's page checksum (RFC 3533 6: CRC-32 of polynomial 0x04c11db7, not reflected, from 0).
    fn crc(page: &[u8]) -> u32 {
        page.iter().fold(0u32, |mut c, &b| {
            c ^= (b as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04c1_1db7 } else { c << 1 };
            }
            c
        })
    }

    /// Sets each page's checksum to match its bytes, so a changed page is still read and its packets reach the
    /// decoder.
    fn reseal(file: &mut [u8]) {
        let mut at = 0;
        while at + 27 <= file.len() && &file[at..at + 4] == b"OggS" {
            let segments = file[at + 26] as usize;
            let Some(table) = file.get(at + 27..at + 27 + segments) else { break };
            let end = at + 27 + segments + table.iter().map(|&n| n as usize).sum::<usize>();
            if end > file.len() {
                break;
            }
            file[at + 22..at + 26].fill(0);
            let sum = crc(&file[at..end]);
            file[at + 22..at + 26].copy_from_slice(&sum.to_le_bytes());
            at = end;
        }
    }

    /// The tone with one to four bytes changed, by a xorshift64 from `seed` (so a failure reproduces).
    fn damaged(seed: u64) -> Vec<u8> {
        let mut x = seed.max(1);
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut file = TONE.to_vec();
        for _ in 0..1 + next() % 4 {
            let at = (next() % file.len() as u64) as usize;
            file[at] = (next() >> 8) as u8;
        }
        reseal(&mut file);
        file
    }

    /// The checksum is the real one: the tone as it came reseals to itself.
    #[test]
    fn a_resealed_file_is_the_file() {
        let mut file = TONE.to_vec();
        reseal(&mut file);
        assert!(file == TONE);
    }

    /// Seeds of `damaged` whose files make opus-decoder 0.1.1 panic (an index past a slice's end), found by
    /// `damaged_files_at_length` on 2026-12-11: 2 of its 5,000.
    const PANICKED: [u64; 2] = [225, 4943];

    /// Damaged files end in a sound or an error, never a panic: a mod's file must not take the client down. The
    /// two known to break the decoder and forty more; `damaged_files_at_length` runs many.
    #[test]
    fn a_damaged_file_is_an_error_or_a_sound() {
        for seed in PANICKED.into_iter().chain(1..=40) {
            let _ = to_wav(&damaged(seed));
        }
    }

    /// Whatever the crates are, a panic in one is the file's error.
    #[test]
    fn a_panic_in_the_crates_is_an_error() {
        let e = guarded::<()>(|| panic!("as a crate might")).unwrap_err();
        assert!(e.to_string().contains("damaged"), "{e}");
        assert!(guarded(|| Ok(1)).is_ok_and(|n| n == 1));
    }

    /// As the first over 5,000 files (four minutes), saying which of them the crates panic on with no guard.
    #[test]
    #[ignore]
    fn damaged_files_at_length() {
        let mut panics = Vec::new();
        for seed in 1..=5_000 {
            let file = damaged(seed);
            if catch_unwind(AssertUnwindSafe(|| decode(&file))).is_err() {
                panics.push(seed);
                assert!(to_wav(&file).is_err());
            }
        }
        println!("the crates panicked on {} files; seeds {panics:?}", panics.len());
    }

    #[test]
    fn what_is_not_opus_is_refused() {
        assert!(!is_ogg(b"RIFF....WAVE"));
        assert!(to_wav(b"OggS not really").is_err() && check(b"OggS not really").is_err());
        assert!(check(TONE).is_ok());
        let mut cut = TONE[..200].to_vec();
        cut.truncate(120);
        assert!(to_wav(&cut).is_err());
    }
}
