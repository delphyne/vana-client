//! The crates that read Ogg and decode Opus: `ogg` and `opus-decoder`. This is the only file that names them, so
//! either is replaced here and nowhere else. The caller (`super`) trusts nothing here: it catches a panic from any
//! call, and checks what each call gives back.

use anyhow::{Result, anyhow};

/// One packet of an Ogg stream.
pub struct Packet {
    pub data: Vec<u8>,
    /// The granule position of the page the packet ends on.
    pub granule: u64,
}

/// An Ogg file's packets, in order.
pub struct Packets<'a>(ogg::PacketReader<std::io::Cursor<&'a [u8]>>);

impl<'a> Packets<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(ogg::PacketReader::new(std::io::Cursor::new(bytes)))
    }

    /// The next packet, None at the file's end.
    pub fn next(&mut self) -> Result<Option<Packet>> {
        let p = self.0.read_packet().map_err(|e| anyhow!("Ogg: {e}"))?;
        Ok(p.map(|p| Packet { granule: p.absgp_page(), data: p.data }))
    }
}

/// An Opus decoder for one stream of one or two channels.
pub struct Decoder(opus_decoder::OpusDecoder);

impl Decoder {
    pub fn new(rate: u32, channels: usize) -> Result<Self> {
        opus_decoder::OpusDecoder::new(rate, channels).map(Self).map_err(|e| anyhow!("Opus: {e}"))
    }

    /// The most frames (samples per channel) one packet decodes to.
    pub fn max_frames(&self) -> usize {
        self.0.max_frame_size_per_channel()
    }

    /// Decodes a packet into `out` (16-bit, the channels interleaved): the frames written.
    pub fn decode(&mut self, packet: &[u8], out: &mut [i16]) -> Result<usize> {
        self.0.decode(packet, out, false).map_err(|e| anyhow!("Opus: {e}"))
    }
}
