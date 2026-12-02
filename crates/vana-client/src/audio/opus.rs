//! Ogg Opus for the Lua mods' sounds (`audio.play`). Ours, not the game's: retail has no Opus. A file is decoded
//! whole to 16-bit PCM in a RIFF WAVE, which the mixer already plays (format::Header::parse_wav).

use anyhow::{Context, Result, anyhow, bail};

/// Opus always decodes at 48 kHz, whatever rate the encoder was given (RFC 7845 5.1).
const RATE: u32 = 48_000;
/// The longest sound decoded: ten minutes. A whole file is held as PCM, and this is for lines and jingles.
const MAX_FRAMES: usize = RATE as usize * 600;

/// Whether the bytes are an Ogg stream (of any codec).
pub fn is_ogg(b: &[u8]) -> bool {
    b.starts_with(b"OggS")
}

/// A mono or stereo Ogg Opus file as a 16-bit PCM WAVE at 48 kHz: the pre-skip samples dropped, the end trimmed to
/// the last page's granule position, and the header's output gain applied (RFC 7845 4 and 5.1).
pub fn to_wav(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut rd = ogg::PacketReader::new(std::io::Cursor::new(bytes));
    let head = rd.read_packet().map_err(|e| anyhow!("Ogg: {e}"))?.context("an empty Ogg file")?;
    let h = &head.data;
    if h.len() < 19 || &h[..8] != b"OpusHead" {
        bail!("an Ogg file, but not Opus");
    }
    let ch = h[9] as usize;
    // Channel mapping family 0 is mono or stereo in one stream; the others (surround) are not for us.
    if !(1..=2).contains(&ch) || h[18] != 0 {
        bail!("unsupported Opus layout: {ch} channels, mapping family {}", h[18]);
    }
    let pre_skip = u16::from_le_bytes([h[10], h[11]]) as usize;
    let gain_q8 = i16::from_le_bytes([h[16], h[17]]);
    let tags = rd.read_packet().map_err(|e| anyhow!("Ogg: {e}"))?.context("Opus without its tags packet")?;
    if !tags.data.starts_with(b"OpusTags") {
        bail!("Opus without its tags packet");
    }

    let mut dec = opus_decoder::OpusDecoder::new(RATE, ch).map_err(|e| anyhow!("Opus: {e}"))?;
    let mut frame = vec![0i16; dec.max_frame_size_per_channel() * ch];
    let mut pcm: Vec<i16> = Vec::new();
    let mut granule = 0u64;
    while let Some(p) = rd.read_packet().map_err(|e| anyhow!("Ogg: {e}"))? {
        if p.data.is_empty() {
            continue;
        }
        let n = dec.decode(&p.data, &mut frame, false).map_err(|e| anyhow!("Opus: {e}"))?;
        pcm.extend_from_slice(&frame[..n * ch]);
        granule = p.absgp_page();
        if pcm.len() / ch > MAX_FRAMES + pre_skip {
            bail!("longer than ten minutes");
        }
    }
    // The last page's granule position counts every sample up to the end of the sound, the pre-skip included: the
    // decoder gives whole frames, so what is past it is padding.
    let decoded = pcm.len() / ch;
    let end = if granule == 0 { decoded } else { (granule as usize).min(decoded) };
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
    const TONE: &[u8] = include_bytes!("../../assets/test/tone-1s.opus");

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

    #[test]
    fn what_is_not_opus_is_refused() {
        assert!(!is_ogg(b"RIFF....WAVE"));
        assert!(to_wav(b"OggS not really").is_err());
        let mut cut = TONE[..200].to_vec();
        cut.truncate(120);
        assert!(to_wav(&cut).is_err());
    }
}
