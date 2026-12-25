//! Decodes every speaker and mixes them onto one timeline.

use crate::truespeech::{Decoder, FRAME_BYTES, FRAME_SAMPLES};
use crate::Lecture;

pub const RATE: usize = 8000;
/// Packets arrive with some jitter. A gap shorter than this is not a pause.
const JITTER: usize = RATE * 3 / 10;

/// `ms * RATE / 1000` would overflow in the browser, where usize has 32 bits,
/// for everything after 9 minutes.
fn sample_at(ms: u32) -> usize {
    ms as usize * (RATE / 1000)
}

#[derive(Default)]
struct Voice {
    decoder: Decoder,
    /// Sample position just after this speaker's last packet.
    end: usize,
}

pub struct Mixer {
    next: usize,
    voices: Vec<Voice>,
    pub samples: Vec<i16>,
}

impl Mixer {
    pub fn new(lec: &Lecture) -> Mixer {
        let len = sample_at(lec.duration + 1000);
        Mixer {
            next: 0,
            voices: lec.speakers.iter().map(|_| Voice::default()).collect(),
            samples: vec![0; len],
        }
    }

    /// Decode up to `count` more packets. Returns false once all are done.
    pub fn step(&mut self, lec: &Lecture, count: usize) -> bool {
        let to = (self.next + count).min(lec.audio.len());
        for rec in &lec.audio[self.next..to] {
            let voice = &mut self.voices[rec.speaker];
            let due = sample_at(rec.time);
            if due > voice.end + JITTER {
                voice.end = due;
            }
            for frame in lec.data[rec.start..rec.end].chunks_exact(FRAME_BYTES) {
                let mut pcm = [0i16; FRAME_SAMPLES];
                voice.decoder.decode(frame, &mut pcm);
                let end = voice.end + FRAME_SAMPLES;
                if self.samples.len() < end {
                    self.samples.resize(end, 0);
                }
                for (s, v) in self.samples[voice.end..end].iter_mut().zip(pcm) {
                    *s = s.saturating_add(v);
                }
                voice.end = end;
            }
        }
        self.next = to;
        to < lec.audio.len()
    }

    pub fn progress(&self, lec: &Lecture) -> f32 {
        self.next as f32 / lec.audio.len().max(1) as f32
    }
}

pub fn wav_header(samples: usize) -> [u8; 44] {
    let bytes = (samples * 2) as u32;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&1u16.to_le_bytes());
    h[24..28].copy_from_slice(&(RATE as u32).to_le_bytes());
    h[28..32].copy_from_slice(&(RATE as u32 * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&bytes.to_le_bytes());
    h
}
