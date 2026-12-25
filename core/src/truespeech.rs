//! DSP Group TrueSpeech decoder (8 kHz mono, 32 bytes -> 240 samples).
//!
//! Rust port of FFmpeg's libavcodec/truespeech.c,
//! Copyright (c) 2005 Konstantin Shishkov, LGPL-2.1-or-later.

pub const FRAME_BYTES: usize = 32;
pub const FRAME_SAMPLES: usize = 240;

const CB0: [i16; 32] = [
    -32192, -31900, -31538, -31139, -30715, -30242, -29737, -29196, -28591, -27934,
    -27170, -26353, -25471, -24455, -23220, -21806, -20086, -18166, -16092, -13876,
    -11463, -8749, -5674, -1901, 2415, 6858, 10732, 14367, 17913, 21610,
    25539, 29621,
];
const CB1: [i16; 32] = [
    -24731, -19093, -14973, -11407, -8168, -5196, -2532, -167, 2139, 4358,
    6482, 8522, 10441, 12280, 14054, 15762, 17375, 18875, 20294, 21607,
    22832, 23971, 25068, 26105, 27092, 27994, 28830, 29613, 30315, 30960,
    31578, 32165,
];
const CB2: [i16; 16] = [
    -26888, -23628, -20667, -17837, -15183, -12596, -10129, -7650, -5133, -2496,
    247, 3104, 6273, 9882, 14187, 19808,
];
const CB3: [i16; 16] = [
    -14764, -8462, -4182, -620, 2410, 5183, 7803, 10284, 12662, 14985,
    17311, 19618, 21887, 24144, 26392, 28557,
];
const CB4: [i16; 16] = [
    -21529, -17496, -14308, -11482, -8946, -6700, -4574, -2536, -472, 1615,
    3767, 6072, 8618, 11659, 15266, 19961,
];
const CB5: [i16; 8] = [
    -10981, -3794, 1070, 5063, 8800, 12571, 16606, 21381,
];
const CB6: [i16; 8] = [
    -19120, -14299, -9856, -5737, -1917, 1874, 6161, 11800,
];
const CB7: [i16; 8] = [
    -12560, -6919, -2373, 1606, 5365, 9215, 13679, 19085,
];
const PULSE_VALUES: [i16; 120] = [
    3654, 3276, 2925, 2600, 2300, 2024, 1771, 1540, 1330, 1140,
    969, 816, 680, 560, 455, 364, 286, 220, 165, 120,
    84, 56, 35, 20, 10, 4, 1, 0, 0, 0,
    406, 378, 351, 325, 300, 276, 253, 231, 210, 190,
    171, 153, 136, 120, 105, 91, 78, 66, 55, 45,
    36, 28, 21, 15, 10, 6, 3, 1, 0, 0,
    29, 28, 27, 26, 25, 24, 23, 22, 21, 20,
    19, 18, 17, 16, 15, 14, 13, 12, 11, 10,
    9, 8, 7, 6, 5, 4, 3, 2, 1, 0,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
];
const DECAY_994_1000: [i16; 8] = [
    32571, 32376, 32182, 31989, 31797, 31606, 31416, 31228,
];
const ORDER2: [i16; 50] = [
    -4817, 21049, 21745, -6999, 9760, -4546, 2518, 11328, -4171, 11232,
    16353, 13113, 17455, -6402, 17496, -1569, -3535, 17371, 15792, -2299,
    20347, -261, 9901, 3292, 13250, 1849, 4798, 17314, 7135, 7998,
    529, 1942, 10987, 5695, 1293, 14904, 3358, 3448, 5391, 13126,
    14500, 2941, 11613, 8159, 6583, 10274, 3481, 7954, 6476, 3302,
];
const PULSE_SCALES: [i16; 64] = [
    2, 6, -2, -6, 4, 12, -4, -12, 6, 18,
    -6, -18, 10, 30, -10, -30, 16, 48, -16, -48,
    25, 75, -25, -75, 40, 120, -40, -120, 64, 192,
    -64, -192, 101, 303, -101, -303, 161, 483, -161, -483,
    256, 768, -256, -768, 406, 1218, -406, -1218, 645, 1935,
    -645, -1935, 1024, 3072, -1024, -3072, 1625, 4875, -1625, -4875,
    2580, 7740, -2580, -7740,
];
const DECAY_35_64: [i16; 8] = [
    18022, 9912, 5452, 2998, 1649, 907, 499, 274,
];
const DECAY_3_4: [i16; 8] = [
    24576, 18432, 13824, 10368, 7776, 5832, 4374, 3281,
];

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    /// The stream is little-endian 32-bit words, read from the top bit down.
    fn get(&mut self, n: usize) -> i32 {
        let mut v = 0;
        for _ in 0..n {
            let byte = self.data[(self.pos / 8) ^ 3];
            v = (v << 1) | ((byte >> (7 - self.pos % 8)) & 1) as i32;
            self.pos += 1;
        }
        v
    }
}

fn clip(v: i32) -> i16 {
    v.clamp(-0x7FFE, 0x7FFE) as i16
}

fn dot(a: &[i16; 8], b: &[i16; 8], start: i32) -> i32 {
    a.iter()
        .zip(b)
        .fold(start, |s, (&x, &y)| s.wrapping_add(x as i32 * y as i32))
}

fn push(history: &mut [i16; 8], v: i16) {
    history.copy_within(0..7, 1);
    history[0] = v;
}

pub struct Decoder {
    filtbuf: [i16; 146],
    prevfilt: [i16; 8],
    tmp1: [i16; 8],
    tmp2: [i16; 8],
    tmp3: [i16; 8],
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder {
            filtbuf: [0; 146],
            prevfilt: [0; 8],
            tmp1: [0; 8],
            tmp2: [0; 8],
            tmp3: [0; 8],
        }
    }
}

impl Decoder {
    pub fn decode(&mut self, frame: &[u8], out: &mut [i16; FRAME_SAMPLES]) {
        let mut b = Bits { data: &frame[..FRAME_BYTES], pos: 0 };
        let mut vector = [0i16; 8];
        vector[7] = CB7[b.get(3) as usize];
        vector[6] = CB6[b.get(3) as usize];
        vector[5] = CB5[b.get(3) as usize];
        vector[4] = CB4[b.get(4) as usize];
        vector[3] = CB3[b.get(4) as usize];
        vector[2] = CB2[b.get(4) as usize];
        vector[1] = CB1[b.get(5) as usize];
        vector[0] = CB0[b.get(5) as usize];
        let flag = b.get(1) != 0;
        let (mut offset1, mut offset2) = ([0i32; 2], [0i32; 4]);
        let (mut pulseoff, mut pulsepos, mut pulseval) = ([0i32; 4], [0i32; 4], [0i32; 4]);
        offset1[0] = b.get(4) << 4;
        for q in (0..4).rev() {
            offset2[q] = b.get(7);
        }
        offset1[1] = b.get(4);
        pulseval[1] = b.get(14);
        pulseval[0] = b.get(14);
        offset1[1] |= b.get(4) << 4;
        pulseval[3] = b.get(14);
        pulseval[2] = b.get(14);
        for q in 0..4 {
            offset1[0] |= b.get(1) << q;
            pulsepos[q] = b.get(27);
            pulseoff[q] = b.get(4);
        }

        // Reflection coefficients -> direct-form filter.
        let mut cvector = [0i16; 8];
        for i in 0..8 {
            let tmp = cvector;
            for j in 0..i {
                let d = (tmp[i - j - 1] as i32 * vector[i] as i32 + 0x4000) >> 15;
                cvector[j] = (cvector[j] as i32 + d) as i16;
            }
            cvector[i] = ((8 - vector[i] as i32) >> 3) as i16;
        }
        for i in 0..8 {
            cvector[i] = ((cvector[i] as i32 * DECAY_994_1000[i] as i32) >> 15) as i16;
        }
        let filtval = vector[0] as i32;

        let mut filters = [cvector; 4];
        for i in 0..8 {
            let (c, p) = (cvector[i] as i32, self.prevfilt[i] as i32);
            if flag {
                filters[0][i] = ((c * 21846 + p * 10923 + 16384) >> 15) as i16;
                filters[1][i] = ((c * 10923 + p * 21846 + 16384) >> 15) as i16;
            } else {
                filters[0][i] = p as i16;
                filters[1][i] = p as i16;
            }
        }

        for q in 0..4 {
            let out = &mut out[q * 60..q * 60 + 60];
            let newvec = self.two_point(offset2[q], offset1[q >> 1]);
            place_pulses(out, pulseval[q], pulseoff[q] as usize, pulsepos[q]);
            self.filtbuf.copy_within(60.., 0);
            for i in 0..60 {
                let n = newvec[i] as i32;
                self.filtbuf[86 + i] = (out[i] as i32 + n - (n >> 3)) as i16;
                out[i] = (out[i] as i32 + n) as i16;
            }
            self.synth(out, &filters[q], filtval);
        }
        self.prevfilt = cvector;
    }

    fn two_point(&self, offset2: i32, offset1: i32) -> [i16; 60] {
        let mut newvec = [0i16; 60];
        if offset2 == 127 {
            return newvec;
        }
        let mut tmp = [0i16; 206];
        tmp[..146].copy_from_slice(&self.filtbuf);
        let off = (offset2 / 25 + offset1 + 18).clamp(0, 145) as usize;
        let f = (offset2 % 25) as usize * 2;
        for i in 0..60 {
            let p = 145 - off + i;
            let t = (tmp[p] as i32 * ORDER2[f] as i32
                + tmp[p + 1] as i32 * ORDER2[f + 1] as i32
                + 0x2000)
                >> 14;
            newvec[i] = t as i16;
            tmp[146 + i] = t as i16;
        }
        newvec
    }

    fn synth(&mut self, out: &mut [i16], filter: &[i16; 8], filtval: i32) {
        for o in out.iter_mut() {
            let sum = dot(&self.tmp1, filter, 0).wrapping_add(0x800) >> 12;
            *o = clip(*o as i32 + sum);
            push(&mut self.tmp1, *o);
        }
        let mut t = [0i16; 8];
        for i in 0..8 {
            t[i] = ((DECAY_35_64[i] as i32 * filter[i] as i32) >> 15) as i16;
        }
        for o in out.iter_mut() {
            let sum = dot(&self.tmp2, &t, 0);
            push(&mut self.tmp2, *o);
            *o = (*o as i32 + (sum.wrapping_neg() >> 12)) as i16;
        }
        for i in 0..8 {
            t[i] = ((DECAY_3_4[i] as i32 * filter[i] as i32) >> 15) as i16;
        }
        for o in out.iter_mut() {
            let mut sum = dot(&self.tmp3, &t, *o as i32 * 4096);
            push(&mut self.tmp3, clip(sum.wrapping_add(0x800) >> 12));
            let tilt = (self.tmp3[1] as i32).wrapping_mul(filtval - (filtval >> 2)) >> 4;
            sum = sum.wrapping_add(tilt);
            sum = sum.wrapping_sub(sum >> 3);
            *o = clip(sum.wrapping_add(0x800) >> 12);
        }
    }
}

fn place_pulses(out: &mut [i16], mut val: i32, off: usize, pos: i32) {
    out.fill(0);
    let mut tmp = [0i16; 7];
    for i in 0..7 {
        tmp[6 - i] = PULSE_SCALES[off * 4 + (val & 3) as usize];
        val >>= 2;
    }
    let mut next = 0;
    for (range, mut coef, mut table, count) in
        [(0..30, pos >> 15, 30, 3), (30..60, pos & 0x7FFF, 0, 4)]
    {
        let mut left = count;
        for o in out[range].iter_mut() {
            if left == 0 {
                break;
            }
            let t = PULSE_VALUES[table] as i32;
            table += 1;
            if coef >= t {
                coef -= t;
            } else {
                *o = tmp[next];
                next += 1;
                table += 30;
                left -= 1;
            }
        }
    }
}
