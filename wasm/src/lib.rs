//! Thin C-style interface for the browser player. All state lives here; the
//! page reads results straight out of WebAssembly memory.

use lrec_core::{audio, audio::Mixer, screen::Screen, Lecture};
use std::cell::RefCell;

struct App {
    lec: Lecture,
    screen: Screen,
    /// A second picture for making a video, so watching can go on meanwhile.
    film: Option<Screen>,
    mixer: Mixer,
    dirty: [u32; 4],
    wav_head: [u8; 44],
}

#[derive(Default)]
struct Global {
    app: Option<App>,
    text: String,
}

thread_local!(static G: RefCell<Global> = RefCell::default());

fn with<T>(default: T, f: impl FnOnce(&mut App) -> T) -> T {
    G.with_borrow_mut(|g| g.app.as_mut().map(f)).unwrap_or(default)
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// Takes the buffer from `alloc`, filled with a file. On success `text` is
/// JSON describing the lecture, otherwise it is the error message.
///
/// # Safety
/// `ptr` and `len` must come from one `alloc` call and be used only once.
#[no_mangle]
pub unsafe extern "C" fn load_lecture(ptr: *mut u8, len: usize) -> bool {
    let data = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)).into_vec();
    G.with_borrow_mut(|g| {
        g.app = None; // free the previous lecture first
        match Lecture::parse(data) {
            Ok(lec) => {
                g.text = describe(&lec);
                g.app = Some(App {
                    screen: Screen::new(&lec),
                    film: None,
                    mixer: Mixer::new(&lec),
                    lec,
                    dirty: [0; 4],
                    wav_head: [0; 44],
                });
                true
            }
            Err(e) => {
                g.text = e;
                false
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn text_ptr() -> *const u8 {
    G.with_borrow(|g| g.text.as_ptr())
}

#[no_mangle]
pub extern "C" fn text_len() -> usize {
    G.with_borrow(|g| g.text.len())
}

/// Decode some sound. Returns 0..1, and 2 when finished.
#[no_mangle]
pub extern "C" fn audio_step(count: usize) -> f32 {
    with(2.0, |a| {
        if a.mixer.step(&a.lec, count) {
            a.mixer.progress(&a.lec)
        } else {
            a.wav_head = audio::wav_header(a.mixer.samples.len());
            2.0
        }
    })
}

#[no_mangle]
pub extern "C" fn wav_head() -> *const u8 {
    with(std::ptr::null(), |a| a.wav_head.as_ptr())
}

#[no_mangle]
pub extern "C" fn audio_ptr() -> *const i16 {
    with(std::ptr::null(), |a| a.mixer.samples.as_ptr())
}

#[no_mangle]
pub extern "C" fn audio_len() -> usize {
    with(0, |a| a.mixer.samples.len())
}

/// The page keeps its own copy, so the decoded sound can be dropped here.
#[no_mangle]
pub extern "C" fn audio_free() {
    with((), |a| a.mixer.samples = Vec::new())
}

/// Bring the picture to `ms`. Returns whether `dirty` has something to draw.
#[no_mangle]
pub extern "C" fn seek(ms: u32) -> bool {
    with(false, |a| {
        let changed = a.screen.seek(&a.lec, ms);
        let d = a.screen.dirty;
        a.dirty = [d.x0 as u32, d.y0 as u32, d.x1 as u32, d.y1 as u32];
        changed
    })
}

#[no_mangle]
pub extern "C" fn dirty() -> *const u32 {
    with(std::ptr::null(), |a| a.dirty.as_ptr())
}

#[no_mangle]
pub extern "C" fn rgba() -> *const u32 {
    with(std::ptr::null(), |a| a.screen.rgba.as_ptr())
}

/// Bring the video picture to `ms`; `film_rgba` then points at it. Times must
/// not go backwards. Returns when the picture changes next, or -1.
#[no_mangle]
pub extern "C" fn film_seek(ms: u32) -> f64 {
    with(-1.0, |a| {
        let film = a.film.get_or_insert_with(|| Screen::forward_only(&a.lec));
        film.seek(&a.lec, ms);
        film.next_change(&a.lec).map_or(-1.0, f64::from)
    })
}

#[no_mangle]
pub extern "C" fn film_rgba() -> *const u32 {
    with(std::ptr::null(), |a| a.film.as_ref().map_or(std::ptr::null(), |f| f.rgba.as_ptr()))
}

#[no_mangle]
pub extern "C" fn film_free() {
    with((), |a| a.film = None)
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 32 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// [start, end, speaker] in ms for each stretch of unbroken speech.
fn speech(lec: &Lecture) -> Vec<(u32, u32, usize)> {
    let mut out: Vec<(u32, u32, usize)> = Vec::new();
    for a in &lec.audio {
        match out.last_mut() {
            Some(l) if l.2 == a.speaker && a.time < l.1 + 1500 => l.1 = a.time + 240,
            _ => out.push((a.time, a.time + 240, a.speaker)),
        }
    }
    out
}

fn describe(lec: &Lecture) -> String {
    let list = |v: Vec<String>| format!("[{}]", v.join(","));
    let chat = lec
        .chat
        .iter()
        .map(|c| format!("[{},{},{}]", c.time, quote(&c.name), quote(c.text.trim())));
    let names = (0..lec.speakers.len()).map(|i| lec.speaker_name(i).map_or("null".into(), quote));
    let cues = lec.cues();
    let cues = cues.iter().map(|(from, to, text)| format!("[{from},{to},{}]", quote(text)));
    format!(
        "{{\"width\":{},\"height\":{},\"duration\":{},\"damaged\":{},\"chat\":{},\"slides\":{},\"names\":{},\"speech\":{},\"cues\":{}}}",
        lec.width,
        lec.height,
        lec.duration,
        lec.damaged,
        list(chat.collect()),
        list(lec.slides().iter().map(u32::to_string).collect()),
        list(names.collect()),
        list(speech(lec).iter().map(|s| format!("[{},{},{}]", s.0, s.1, s.2)).collect()),
        list(cues.collect()),
    )
}
