//! Rebuilds the shared screen at any moment.
//!
//! The recording holds one full picture and then only changed rectangles, so
//! showing time T means replaying everything before T. To make jumping back
//! quick, a copy of the picture is kept every so often and replay starts from
//! the nearest copy.

use crate::{u32_at, Lecture};

const OP_RECT: u8 = 0;
const OP_PALETTE: u8 = 2;
pub const OP_SIZE: u8 = 0x0b;

const MAX_SNAPSHOTS: usize = 24;
const MIN_SNAPSHOT_WORK: usize = 16 << 20;

#[derive(Clone)]
struct State {
    /// Number of screen records already applied.
    next: usize,
    pixels: Vec<u8>,
    palette: [u32; 256],
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Dirty {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

pub struct Screen {
    pub width: usize,
    pub height: usize,
    /// RGBA bytes in memory order.
    pub rgba: Vec<u32>,
    /// Part of `rgba` changed by the last `seek`.
    pub dirty: Dirty,
    state: State,
    snapshots: Vec<State>,
    /// When the first full picture arrives. Before that the screen is empty.
    first: u32,
    snapshot_every: usize,
    work: usize,
}

impl Screen {
    pub fn new(lec: &Lecture) -> Screen {
        let n = lec.width * lec.height;
        let total: usize = lec.screen.iter().map(|r| r.size).sum();
        let state = State { next: 0, pixels: vec![0; n], palette: [0xFF00_0000; 256] };
        Screen {
            width: lec.width,
            height: lec.height,
            rgba: vec![0xFF00_0000; n],
            dirty: Dirty::default(),
            snapshots: vec![state.clone()],
            state,
            first: lec.screen.iter().find(|r| r.packed && r.size >= n).map_or(0, |r| r.time),
            snapshot_every: (total / MAX_SNAPSHOTS).max(MIN_SNAPSHOT_WORK),
            work: 0,
        }
    }

    /// For reading once from start to end: keeps no copies.
    pub fn forward_only(lec: &Lecture) -> Screen {
        Screen { snapshot_every: usize::MAX, ..Screen::new(lec) }
    }

    /// When the picture changes next, after the last `seek`.
    pub fn next_change(&self, lec: &Lecture) -> Option<u32> {
        Some(lec.screen.get(self.state.next)?.time)
    }

    /// Bring the picture to `time` (ms). The first picture is also shown before
    /// its time, instead of a black screen. Returns whether anything changed.
    pub fn seek(&mut self, lec: &Lecture, time: u32) -> bool {
        let target = lec.screen.partition_point(|r| r.time <= time.max(self.first));
        self.dirty = Dirty { x0: self.width, y0: self.height, x1: 0, y1: 0 };
        if target == self.state.next {
            return false;
        }
        let nearest = self.snapshots.partition_point(|s| s.next <= target) - 1;
        if target < self.state.next || self.snapshots[nearest].next > self.state.next {
            self.state.clone_from(&self.snapshots[nearest]);
            self.work = 0;
            self.touch_all();
        }
        while self.state.next < target {
            self.apply(lec, self.state.next);
            self.state.next += 1;
            let last = self.snapshots.last().map_or(0, |s| s.next);
            if self.state.next > last && self.work >= self.snapshot_every {
                self.snapshots.push(self.state.clone());
                self.work = 0;
            }
        }
        self.paint();
        self.dirty.x1 > self.dirty.x0
    }

    fn touch_all(&mut self) {
        self.dirty = Dirty { x0: 0, y0: 0, x1: self.width, y1: self.height };
    }

    fn apply(&mut self, lec: &Lecture, index: usize) {
        let rec = &lec.screen[index];
        let raw = &lec.data[rec.start..rec.end];
        self.work += rec.size;
        if rec.packed {
            // A damaged record is skipped; later updates repair the picture.
            if let Ok(data) =
                miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, 64 << 20)
            {
                self.draw(&data);
            }
        } else {
            self.draw(raw);
        }
    }

    fn draw(&mut self, mut ops: &[u8]) {
        while let Some(&op) = ops.first() {
            let used = match op {
                OP_RECT => self.draw_rect(ops),
                OP_PALETTE => self.set_palette(ops),
                OP_SIZE => Some(33),
                _ => None,
            };
            match used.and_then(|n| ops.get(n..)) {
                Some(rest) => ops = rest,
                None => return,
            }
        }
    }

    fn set_palette(&mut self, op: &[u8]) -> Option<usize> {
        for (entry, c) in self.state.palette.iter_mut().zip(op.get(1..1025)?.chunks(4)) {
            *entry = u32::from_le_bytes([c[2], c[1], c[0], 255]);
        }
        self.touch_all();
        Some(1025)
    }

    fn draw_rect(&mut self, op: &[u8]) -> Option<usize> {
        let (x, y) = (u32_at(op, 1)?, u32_at(op, 5)?);
        let (w, h, n) = (u32_at(op, 9)?, u32_at(op, 13)?, u32_at(op, 17)?);
        let end = n.checked_add(21)?;
        let px = op.get(21..end)?;
        if w == 0 || h == 0 || x >= self.width || y >= self.height {
            return Some(end);
        }
        let stride = n / h;
        let cols = w.min(self.width - x).min(stride);
        let rows = h.min(self.height - y);
        for r in 0..rows {
            let to = (y + r) * self.width + x;
            self.state.pixels[to..to + cols].copy_from_slice(&px[r * stride..r * stride + cols]);
        }
        let d = &mut self.dirty;
        d.x0 = d.x0.min(x);
        d.y0 = d.y0.min(y);
        d.x1 = d.x1.max(x + cols);
        d.y1 = d.y1.max(y + rows);
        Some(end)
    }

    fn paint(&mut self) {
        let d = self.dirty;
        for y in d.y0..d.y1 {
            let row = y * self.width;
            let src = &self.state.pixels[row + d.x0..row + d.x1];
            for (to, &p) in self.rgba[row + d.x0..row + d.x1].iter_mut().zip(src) {
                *to = self.state.palette[p as usize];
            }
        }
    }
}
