//! Tests on a small made-up recording, so no real lecture is needed here.

use lrec_core::{audio::Mixer, screen::Screen, Lecture};

const KEY: &[u8] = b"tmgbxdjfqavnrhewczksypluio";

fn record(time: u32, head: [u8; 8], body: &[u8]) -> Vec<u8> {
    let mut r = time.to_le_bytes().to_vec();
    r.extend([0, 0, 0, 0, 0x10, 0x04]);
    r.extend(&((body.len() + 8) as u32).to_le_bytes()[..3]);
    r.extend(head);
    r.extend(body);
    r
}

fn rect(x: u32, y: u32, w: u32, h: u32, color: u8) -> Vec<u8> {
    let mut r = vec![0];
    for v in [x, y, w, h, w * h] {
        r.extend(v.to_le_bytes());
    }
    r.extend(vec![color; (w * h) as usize]);
    r
}

fn screen(time: u32, ops: &[u8], packed: bool) -> Vec<u8> {
    if packed {
        let mut b = (ops.len() as u32).to_le_bytes()[..3].to_vec();
        b.extend(miniz_oxide::deflate::compress_to_vec_zlib(ops, 6));
        record(time, [3, 0, 0x8e, 1, 0, 0, 0, 0], &b)
    } else {
        record(time, [3, 0, 0x8c, 1, 0, 0, 0, 0], &[&[0, 0, 0], ops].concat())
    }
}

fn chat(time: u32, name: &str, text: &str) -> Vec<u8> {
    let plain = [
        b"\x03\0\0\0\0\x04\0Mon\0",
        name.as_bytes(),
        b"\0TCP:1\0",
        text.as_bytes(),
        b"\0",
    ]
    .concat();
    let coded: Vec<u8> = plain.iter().zip(KEY.iter().cycle()).map(|(a, b)| a ^ b).collect();
    record(time, [1, 0, 0xf0, 0, 0, 0, coded[0], coded[1]], &coded[2..])
}

fn sound(time: u32) -> Vec<u8> {
    let mut b = vec![0, 0, 0, 1, 0, 6, 0];
    b.extend(b"TCP:1\0");
    b.extend([0; 17]);
    b.extend([0x5a; 256]);
    record(time, [2, 0, 0x80, 4, 0, 0, 0, 0], &b)
}

fn sample() -> Vec<u8> {
    let mut size = vec![0x0b];
    for v in [8u32, 4, 8, 4] {
        size.extend(v.to_le_bytes());
    }
    size.resize(33, 0);
    let mut palette = vec![2];
    palette.extend((0..=255u8).flat_map(|i| [i, 0, 255 - i, 0]));
    [
        record(0, [0; 8], b"Linktivity"),
        screen(0, &size, false),
        screen(0, &palette, false),
        screen(10, &rect(0, 0, 8, 4, 1), true),
        chat(500, "sami_1", "مرحبا دكتور"),
        sound(1000),
        // Two rectangles in one record, the second reaching past the edge.
        screen(2000, &[rect(1, 1, 2, 2, 2), rect(6, 3, 4, 4, 3)].concat(), true),
        screen(3000, &rect(0, 0, 1, 1, 9), false),
    ]
    .concat()
}

#[test]
fn reads_everything() {
    let l = Lecture::parse(sample()).unwrap();
    assert_eq!((l.width, l.height, l.duration, l.damaged), (8, 4, 3000, false));
    assert_eq!((l.chat[0].name.as_str(), l.chat[0].text.as_str()), ("sami_1", "مرحبا دكتور"));
    assert_eq!(l.speaker_name(0), Some("sami_1"));
    let mut m = Mixer::new(&l);
    while m.step(&l, 1) {}
    assert!(m.samples[..8000].iter().all(|&s| s == 0));
    assert!(m.samples[8000..8000 + 1920].iter().any(|&s| s != 0));
}

#[test]
fn jumping_back_shows_the_same_picture() {
    let l = Lecture::parse(sample()).unwrap();
    let at = |t| {
        let mut s = Screen::new(&l);
        s.seek(&l, t);
        s.rgba
    };
    let mut s = Screen::new(&l);
    for t in [3000, 10, 2500, 0, 3000, 1999] {
        s.seek(&l, t);
        assert_eq!(s.rgba, at(t), "at {t}");
    }
    assert_eq!(at(0), at(10), "the first picture is shown from the start");
    let color = |i: u32| 0xFF00_0000 | i << 16 | (255 - i);
    let end = at(3000);
    assert_eq!([end[0], end[9], end[31], end[8]], [color(9), color(2), color(3), color(1)]);
}

#[test]
fn silence_keeps_its_length_late_in_a_lecture() {
    let hour = 3_600_000;
    let l = Lecture::parse([sample(), sound(hour), sound(hour + 60_000)].concat()).unwrap();
    let mut m = Mixer::new(&l);
    while m.step(&l, 100) {}
    let heard = |ms: usize| m.samples[ms * 8..(ms + 240) * 8].iter().any(|&s| s != 0);
    assert!(heard(3_600_000) && heard(3_660_000) && !heard(3_630_000));
}

#[test]
fn survives_damaged_files() {
    let good = sample();
    for cut in 0..good.len() {
        if let Ok(l) = Lecture::parse(good[..cut].to_vec()) {
            Screen::new(&l).seek(&l, u32::MAX);
        }
    }
    for i in 0..good.len() {
        let mut bad = good.clone();
        bad[i] ^= 0xff;
        if let Ok(l) = Lecture::parse(bad) {
            if l.width * l.height < 1 << 20 {
                Screen::new(&l).seek(&l, u32::MAX);
            }
            assert!(l.duration <= 24 * 3600 * 1000);
        }
    }
    assert!(Lecture::parse(b"hello".to_vec()).is_err());
}
