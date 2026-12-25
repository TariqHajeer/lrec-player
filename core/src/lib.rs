//! Reader for Linktivity / Inter-Tel `.lrec` web-conference recordings.
//! The file format is described in FORMAT.md.

pub mod audio;
pub mod screen;
pub mod truespeech;

pub const RECORD_HEADER: usize = 21;
/// No lecture lasts a day; a later time means the record is damaged.
const MAX_TIME: u32 = 24 * 3600 * 1000;
const CHAT_KEY: &[u8; 26] = b"tmgbxdjfqavnrhewczksypluio";

pub struct ScreenRecord {
    pub time: u32,
    /// Payload range in the file: a zlib stream if `packed`, else raw.
    pub start: usize,
    pub end: usize,
    pub packed: bool,
    pub size: usize,
}

pub struct AudioRecord {
    pub time: u32,
    pub speaker: usize,
    pub start: usize,
    pub end: usize,
}

pub struct Chat {
    pub time: u32,
    pub name: String,
    pub sent: String,
    pub text: String,
}

#[derive(Default)]
pub struct Speaker {
    /// Connection id. It contains an IP address, so it is never shown.
    id: String,
    /// Known only when this person also wrote in the chat.
    pub name: Option<String>,
}

#[derive(Default)]
pub struct Lecture {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
    /// Length in milliseconds.
    pub duration: u32,
    pub screen: Vec<ScreenRecord>,
    pub audio: Vec<AudioRecord>,
    pub chat: Vec<Chat>,
    pub speakers: Vec<Speaker>,
    /// The file ended in the middle of a record or had an unreadable one.
    pub damaged: bool,
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    let s = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

fn u24(b: &[u8]) -> usize {
    b[0] as usize | (b[1] as usize) << 8 | (b[2] as usize) << 16
}

impl Lecture {
    pub fn parse(data: Vec<u8>) -> Result<Lecture, String> {
        if data.get(8..10) != Some(&[0x10, 0x04])
            || !data[..data.len().min(256)].windows(10).any(|w| w == b"Linktivity")
        {
            return Err("This is not an .lrec lecture file.".into());
        }
        let mut lec = Lecture::default();
        let mut peers: Vec<(String, String)> = Vec::new();
        let mut pos = 0;
        let mut first = true;
        while pos < data.len() {
            let Some(head) = data.get(pos..pos + RECORD_HEADER) else {
                lec.damaged = true;
                break;
            };
            let end = pos + 13 + u24(&head[10..13]);
            if head[8..10] != [0x10, 0x04] || end < pos + RECORD_HEADER || end > data.len() {
                lec.damaged = true;
                break;
            }
            let time = u32_at(head, 0).unwrap_or(0) as u32;
            if time > MAX_TIME {
                lec.damaged = true;
                break;
            }
            let start = pos + RECORD_HEADER;
            if !first {
                lec.duration = lec.duration.max(time);
                match head[13] {
                    1 => lec.read_chat(time, &data[pos + 19..end], &mut peers),
                    2 => lec.read_audio(time, &data[start..end], start),
                    3 => lec.read_screen(time, head[15], &data[start..end], start),
                    _ => {}
                }
            }
            first = false;
            pos = end;
        }
        for s in &mut lec.speakers {
            s.name = peers.iter().find(|p| p.0 == s.id).map(|p| p.1.clone());
        }
        if lec.screen.is_empty() && lec.audio.is_empty() {
            return Err("This lecture file is empty or damaged.".into());
        }
        lec.data = data;
        Ok(lec)
    }

    fn read_chat(&mut self, time: u32, body: &[u8], peers: &mut Vec<(String, String)>) {
        let plain: Vec<u8> = body
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ CHAT_KEY[i % CHAT_KEY.len()])
            .collect();
        let Some(plain) = plain.get(7..) else { return };
        let mut fields = plain
            .splitn(4, |&b| b == 0)
            .map(|f| String::from_utf8_lossy(f).trim_end_matches('\0').to_string());
        if let (Some(sent), Some(name), Some(peer), Some(text)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        {
            peers.push((peer, name.clone()));
            self.chat.push(Chat { time, name, sent, text });
        }
    }

    fn read_audio(&mut self, time: u32, body: &[u8], start: usize) {
        // 00 00 00 01 00 | id length | 00 | id | inner record header | 4-byte marker | sound
        let Some(&len) = body.get(5) else { return };
        let sound = 7 + len as usize + 13 + 4;
        if body.len() < sound + truespeech::FRAME_BYTES {
            return;
        }
        let id = String::from_utf8_lossy(&body[7..7 + len as usize]);
        let id = id.trim_end_matches('\0');
        let speaker = match self.speakers.iter().position(|s| s.id == id) {
            Some(i) => i,
            None => {
                self.speakers.push(Speaker { id: id.into(), name: None });
                self.speakers.len() - 1
            }
        };
        self.audio.push(AudioRecord {
            time,
            speaker,
            start: start + sound,
            end: start + body.len(),
        });
    }

    fn read_screen(&mut self, time: u32, flags: u8, body: &[u8], start: usize) {
        if body.len() < 4 {
            return;
        }
        // Bit 1 marks a compressed payload.
        let packed = flags & 2 != 0;
        if !packed && body[3] == screen::OP_SIZE {
            if let (Some(w), Some(h)) = (u32_at(body, 4), u32_at(body, 8)) {
                if w <= 8192 && h <= 8192 {
                    self.width = self.width.max(w);
                    self.height = self.height.max(h);
                }
            }
        }
        self.screen.push(ScreenRecord {
            time,
            start: start + 3,
            end: start + body.len(),
            packed,
            size: if packed { u24(body) } else { body.len() - 3 },
        });
    }

    /// Times at which most of the picture was replaced, i.e. slide changes.
    pub fn slides(&self) -> Vec<u32> {
        let need = self.width * self.height * 35 / 100;
        let mut out: Vec<u32> = Vec::new();
        let mut i = 0;
        while i < self.screen.len() {
            let t = self.screen[i].time;
            let mut j = i;
            let mut sum = 0;
            while j < self.screen.len() && self.screen[j].time < t + 1500 {
                sum += self.screen[j].size;
                j += 1;
            }
            if sum >= need && out.last().is_none_or(|&l| t > l + 4000) {
                out.push(t);
                i = j;
            } else {
                i += 1;
            }
        }
        out
    }

    /// The chat as subtitles: (start, end, lines). Each message stays for 7 s;
    /// messages close together are shown together, at most three at once.
    pub fn cues(&self) -> Vec<(u32, u32, String)> {
        const STAY: u32 = 7000;
        let mut cuts: Vec<u32> = self.chat.iter().flat_map(|c| [c.time, c.time + STAY]).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = Vec::new();
        for w in cuts.windows(2) {
            let lines: Vec<String> = self
                .chat
                .iter()
                .filter(|c| c.time <= w[0] && w[0] < c.time + STAY)
                .map(|c| format!("{}: {}", c.name, c.text.trim().replace(['\r', '\n'], " ")))
                .collect();
            if !lines.is_empty() {
                out.push((w[0], w[1], lines[lines.len().saturating_sub(3)..].join("\n")));
            }
        }
        out
    }

    pub fn speaker_name(&self, i: usize) -> Option<&str> {
        self.speakers.get(i)?.name.as_deref()
    }
}
