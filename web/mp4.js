"use strict";
/**
 * Small MP4 writer. A track is
 *   { kind: "vide" | "soun" | "text", entry, scale, samples, end, width, height }
 * where `entry` is its sample description box, and `samples` is a list of
 * { data, time, key } in decoding order. `time` and `end` are in 1/scale s.
 */
const MP4 = (() => {
  const u8 = list => Uint8Array.from(list);
  const words = (list, size) => {
    const v = new DataView(new ArrayBuffer(list.length * size));
    list.forEach((x, i) => size === 2 ? v.setUint16(i * 2, x) : v.setUint32(i * 4, x));
    return new Uint8Array(v.buffer);
  };
  const u16 = list => words(list, 2), u32 = list => words(list, 4);
  const text = s => new TextEncoder().encode(s);
  const join = parts => {
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of parts) { out.set(p, at); at += p.length; }
    return out;
  };
  const box = (type, ...parts) => {
    const body = join(parts);
    return join([u32([body.length + 8]), text(type), body]);
  };
  const full = (type, version, flags, ...parts) => box(type, u32([version << 24 | flags]), ...parts);
  const MATRIX = u32([0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000]);
  /** [1,1,1,5] -> [3,1, 1,5] : count and value of each run. */
  const runs = list => {
    const out = [];
    for (const x of list) {
      if (out.length && out.at(-1) === x) out[out.length - 2]++; else out.push(1, x);
    }
    return out;
  };

  function colour(cs) {
    const code = {
      p:{ bt709:1, bt470bg:5, smpte170m:6 },
      t:{ bt709:1, smpte170m:6, "iec61966-2-1":13 },
      m:{ rgb:0, bt709:1, bt470bg:5, smpte170m:6 },
    };
    if (!cs?.matrix) return u8([]);
    return box("colr", text("nclx"),
      u16([code.p[cs.primaries] ?? 2, code.t[cs.transfer] ?? 2, code.m[cs.matrix] ?? 2]), u8([cs.fullRange ? 128 : 0]));
  }

  /**
   * H.264 setup data. Firefox 151 gives a malformed one, but it also repeats
   * the parameter sets in the first picture, so prefer building it from there.
   */
  function avcSetup(config, picture) {
    const sets = { 7:null, 8:null };
    for (let at = 0; at + 5 <= picture.length;) {
      const size = new DataView(picture.buffer, picture.byteOffset + at).getUint32(0);
      const kind = picture[at + 4] & 31;
      if (kind in sets) sets[kind] ??= picture.subarray(at + 4, at + 4 + size);
      at += 4 + size;
    }
    const sps = sets[7], pps = sets[8];
    if (!sps || !pps) return new Uint8Array(config.description);
    return join([u8([1, sps[1], sps[2], sps[3], 0xff, 0xe1]), u16([sps.length]), sps, u8([1]), u16([pps.length]), pps,
      u8(sps[1] >= 100 ? [0xfd, 0xf8, 0xf8, 0] : [])]);
  }

  function videoEntry(config, width, height, picture) {
    const h264 = config.codec.startsWith("avc");
    const setup = h264 ? box("avcC", avcSetup(config, picture))
      // VP9: profile 0, level 4.0, 8 bit 4:2:0.
      : full("vpcC", 1, 0, u8([0, 40, 8 << 4 | 1 << 1, 2, 2, 2, 0, 0]));
    return box(h264 ? "avc1" : "vp09", u8([0, 0, 0, 0, 0, 0]), u16([1]), new Uint8Array(16), u16([width, height]),
      u32([0x480000, 0x480000, 0]), u16([1]), new Uint8Array(32), u16([24, 0xffff]), setup, colour(config.colorSpace));
  }

  function audioEntry(config) {
    const aac = config.codec.startsWith("mp4a");
    let setup;
    if (aac) {
      const part = (tag, ...p) => { const b = join(p); return join([u8([tag, b.length]), b]); };
      setup = full("esds", 0, 0, part(3, u16([2]), u8([0]),
        part(4, u8([0x40, 0x15, 0, 0, 0]), u32([0, 0]), part(5, new Uint8Array(config.description))), part(6, u8([2]))));
    } else {
      setup = box("dOps", u8([0, 1]), u16([312]), u32([48000]), u16([0]), u8([0]));
    }
    return box(aac ? "mp4a" : "Opus", u8([0, 0, 0, 0, 0, 0]), u16([1]), u32([0, 0]), u16([1, 16, 0, 0]),
      u32([48000 << 16]), setup);
  }

  /** Subtitles; white text at the bottom centre. */
  function textEntry() {
    return box("tx3g", u8([0, 0, 0, 0, 0, 0]), u16([1]), u32([0]), u8([1, 0xff]), u32([0]), u32([0, 0]),
      u16([0, 0, 1]), u8([0, 18]), u32([0xffffffff]), box("ftab", u16([1, 1]), u8([5]), text("Arial")));
  }

  function track(t, id, offsets, chunkRuns, seconds) {
    const n = t.samples.length;
    // Encoders may reorder pictures: decoding times are the sorted times.
    const dts = t.samples.map(s => s.time).sort((a, b) => a - b);
    const shift = t.samples.map((s, i) => s.time - dts[i]);
    const lengths = dts.map((d, i) => (i + 1 < n ? dts[i + 1] : Math.max(t.end, d + 1)) - d);
    const stts = runs(lengths), ctts = runs(shift);
    const keys = t.samples.flatMap((s, i) => s.key ? [i + 1] : []);
    const media = { vide:["vmhd", 1, 8], soun:["smhd", 0, 4], text:["nmhd", 0, 0] }[t.kind];
    const table = box("stbl", full("stsd", 0, 0, u32([1]), t.entry),
      full("stts", 0, 0, u32([stts.length / 2]), u32(stts)),
      shift.some(Boolean) ? full("ctts", 1, 0, u32([ctts.length / 2]), u32(ctts)) : u8([]),
      t.kind === "vide" ? full("stss", 0, 0, u32([keys.length]), u32(keys)) : u8([]),
      full("stsc", 0, 0, u32([chunkRuns.length / 3]), u32(chunkRuns)),
      full("stsz", 0, 0, u32([0, n]), u32(t.samples.map(s => s.data.length))),
      full("stco", 0, 0, u32([offsets.length]), u32(offsets)));
    return box("trak",
      full("tkhd", 0, 3, u32([0, 0, id, 0, Math.round(seconds * 1000), 0, 0]),
        u16([0, t.kind === "text" ? 3 : t.kind === "soun" ? 1 : 0, t.kind === "soun" ? 256 : 0, 0]), MATRIX,
        u32([(t.width || 0) << 16, (t.height || 0) << 16])),
      box("mdia",
        full("mdhd", 0, 0, u32([0, 0, t.scale, Math.round(seconds * t.scale)]), u16([0x55c4, 0])),
        full("hdlr", 0, 0, u32([0]), text(t.kind === "text" ? "sbtl" : t.kind), u32([0, 0, 0]), text(t.name + "\0")),
        box("minf", full(media[0], 0, media[1], new Uint8Array(media[2])),
          box("dinf", full("dref", 0, 0, u32([1]), full("url ", 0, 1))), table)));
  }

  /** Returns the parts of the file, ready for `new Blob()`. */
  function write(tracks, seconds) {
    // Pieces of about one second, so players can read all tracks together.
    const pieces = [];
    for (const t of tracks) {
      let last = null;
      t.samples.forEach((s, i) => {
        const second = Math.floor(s.time / t.scale);
        if (!last || second > last.second) pieces.push(last = { t, second, from:i, to:i });
        last.to = i + 1;
      });
    }
    pieces.sort((a, b) => a.second - b.second);
    const data = [];
    let at = 0;
    for (const p of pieces) {
      p.at = at;
      for (let i = p.from; i < p.to; i++) { data.push(p.t.samples[i].data); at += p.t.samples[i].data.length; }
    }
    const head = box("ftyp", text("isom"), u32([512]), text("isomiso2mp41"));
    const moov = start => box("moov",
      full("mvhd", 0, 0, u32([0, 0, 1000, Math.round(seconds * 1000), 0x10000]), u16([256, 0]), u32([0, 0]), MATRIX,
        new Uint8Array(24), u32([tracks.length + 1])),
      ...tracks.map((t, i) => {
        const own = pieces.filter(p => p.t === t), stsc = [];
        own.forEach((p, k) => {
          if (stsc.at(-2) !== p.to - p.from) stsc.push(k + 1, p.to - p.from, 1);
        });
        return track(t, i + 1, own.map(p => start + p.at), stsc, seconds);
      }));
    const start = head.length + moov(0).length + 8;
    return [head, moov(start), u32([at + 8]), text("mdat"), ...data];
  }

  return { write, videoEntry, audioEntry, textEntry };
})();

/** 8 kHz -> 48 kHz, in pieces. Keeps the last samples for the next call. */
class Upsampler {
  static TAPS = 16;
  constructor() {
    const n = Upsampler.TAPS, len = n * 6;
    this.filters = Array.from({ length:6 }, () => new Float32Array(n));
    for (let i = 0; i < len; i++) {
      const x = (i - (len - 1) / 2) / 6;
      const sinc = Math.sin(Math.PI * x) / (Math.PI * x);
      this.filters[i % 6][Math.floor(i / 6)] = sinc * (0.5 - 0.5 * Math.cos(2 * Math.PI * (i + 0.5) / len));
    }
    this.tail = new Float32Array(n - 1);
  }
  push(pcm) {
    const n = Upsampler.TAPS, input = new Float32Array(n - 1 + pcm.length), out = new Float32Array(pcm.length * 6);
    input.set(this.tail);
    for (let i = 0; i < pcm.length; i++) input[n - 1 + i] = pcm[i] / 32768;
    for (let i = 0, o = 0; i < pcm.length; i++) {
      for (const f of this.filters) {
        let sum = 0;
        for (let k = 0; k < n; k++) sum += f[k] * input[i + n - 1 - k];
        out[o++] = sum;
      }
    }
    this.tail = input.slice(-(n - 1));
    return out;
  }
}
