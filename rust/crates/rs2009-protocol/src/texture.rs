//! Cache index 9 texture graphs: a direct port of RT4 `Texture.java`,
//! `GlTexture.java` and the `TextureOp*.java` operator classes.
//!
//! Screen blend of fixed-point RGB uses 4096 = 1.0, exactly as the original.
//! Operator parameters and the per-operator maths below follow the Java
//! sources one for one; where a Java class is not ported yet the operator
//! decodes to `Node::Unsupported` and the whole graph is reported as
//! unrenderable, so callers keep the cache's average material color instead of
//! drawing a fabricated pattern.

use crate::cache::DiskCache;
use std::sync::Arc;

/// One fixed-point image. Monochrome operators store their single value in all
/// three channels, which is what `TextureOp.getChildColorOutput` does when a
/// colour operator reads a monochrome input.
type Image = Arc<Vec<[i32; 3]>>;
const ONE: i32 = 4096;
/// `Texture.setBrightness` is always called with 0.7 by `GlTexture.bind`.
const BRIGHTNESS: f64 = 0.7;

/// Operator input arity, from each `TextureOp*` constructor's `super(n, mono)`.
const ARITY: [u8; 40] = [
    0, 0, 0, 0, 0, 1, 1, 2, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 3, 1, 3, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0,
    1, 1, 0, 1, 0, 1, 0, 0,
];

/// `super(n, true)` operators: they produce a monochrome output.
fn is_mono(kind: u8) -> bool {
    matches!(
        kind,
        0 | 2
            | 3
            | 4
            | 8
            | 12
            | 13
            | 14
            | 15
            | 16
            | 24
            | 26
            | 27
            | 28
            | 29
            | 31
            | 32
            | 34
            | 35
            | 38
    )
}

#[derive(Clone)]
#[allow(dead_code)]
enum Node {
    /// 0: fill every channel with `(g1 << 12) / 255`.
    Fill(i32),
    /// 1: colour fill.
    ColorFill([i32; 3]),
    /// 2: `widthFractions`.
    HGradient,
    /// 3: `heightFractions`.
    VGradient,
    /// 6
    Clamp { lo: i32, hi: i32 },
    /// 7
    Combine { func: u8 },
    /// 8: 257 entry lookup table built in `postDecode`.
    Curve(Vec<i16>),
    /// 9
    Flip { h: bool, v: bool },
    /// 17
    HslAdjust { hue: i32, sat: i32, light: i32 },
    /// 22
    Invert,
    /// 24
    Monochrome,
    /// 30
    Range { min: i32, span: i32 },
    /// 27
    Stripes {
        starts: Vec<i32>,
        ends: Vec<i32>,
        direction: u8,
    },
    /// 12
    Waveform {
        shape: u8,
        waveform: u8,
        frequency: i32,
    },
    /// 5
    BoxBlur { rx: i32, ry: i32 },
    /// 14
    Diamond(i32),
    /// 16
    SquareGrid { rx: i32, ry: i32, border: i32 },
    /// 20
    Tile { h: i32, v: i32 },
    /// 21
    Interpolate,
    /// 36: another cache texture, rendered recursively.
    Texture(u16),
    /// 39 / 18: a sprite from cache index 8, optionally tiled.
    Sprite { id: u16, tiled: bool },
    /// 10
    ColorGradient { colors: Vec<[i32; 3]> },
    /// 13: hashed noise, no inputs at all.
    Noise,
    /// 26: two level threshold.
    Binary { min: i32, max: i32 },
    /// 11
    ColorMultiply { multipliers: [i32; 3] },
    /// 25
    ColorReplace {
        tolerance: i32,
        multipliers: [i32; 3],
        target: [i32; 3],
    },
    /// 15
    Voronoi {
        permutation: Arc<[u8; 512]>,
        offsets: Vec<i16>,
        cell_x: i32,
        cell_y: i32,
        output_type: i32,
        distance_metric: i32,
    },
    /// 19
    PolarDistort { amplitude: i32 },
    /// 32
    BumpMap { strength: i32, light: [i32; 3] },
    /// 23
    Kaleidoscope,
    /// 34: `TextureOpPerlinNoise`, with its `postDecode` state.
    Perlin {
        normalize: bool,
        octaves: i32,
        freq_x: i32,
        freq_y: i32,
        amplitudes: Vec<i16>,
        frequencies: Vec<i16>,
        permutation: Arc<[u8; 512]>,
    },
    /// Ported decoder, maths still missing.
    Unsupported(u8),
}

#[derive(Clone)]
struct Op {
    node: Node,
    mono: bool,
    inputs: Vec<usize>,
}

/// Which operator parameter lengths depend on earlier bytes of the same
/// operator (or on defaults), so they cannot be a static table.
#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
#[allow(dead_code)]
enum Width {
    Bytes(usize),
    Curve,
    Gradient,
    Perlin,
    Shapes,
    Invalid,
}

/// `(kind, opcode) -> payload width`, from the `decode(...)` bodies.
/// Unlisted pairs consume nothing: Java's `decode` ignores unknown opcodes.
#[allow(dead_code)]
#[allow(dead_code)]
fn width(kind: u8, opcode: u8) -> Width {
    let b = |n| Width::Bytes(n);
    match (kind, opcode) {
        (0, 0) => b(1),
        (1, 0) => b(3),
        (4, 0) => b(1),
        (4, 1) => b(1),
        (4, 2) => b(2),
        (4, 3) => b(2),
        (4, 4) => b(2),
        (4, 5) => b(2),
        (4, 6) => b(2),
        (4, 7) => b(2),
        (5, 0) => b(1),
        (5, 1) => b(1),
        (5, 2) => b(1),
        (6, 0) => b(2),
        (6, 1) => b(2),
        (6, 2) => b(1),
        (7, 0) => b(1),
        (7, 1) => b(1),
        (8, 0) => Width::Curve,
        (9, 0) => b(1),
        (9, 1) => b(1),
        (9, 2) => b(1),
        (10, 0) => Width::Gradient,
        (11, 0) => b(2),
        (11, 1) => b(2),
        (11, 2) => b(2),
        (12, 0) => b(1),
        (12, 1) => b(1),
        (12, 3) => b(1),
        (14, 0) => b(2),
        (15, 0) => b(1),
        (15, 1) => b(1),
        (15, 2) => b(2),
        (15, 3) => b(1),
        (15, 4) => b(1),
        (15, 5) => b(1),
        (15, 6) => b(1),
        (16, 0) => b(1),
        (16, 1) => b(1),
        (16, 2) => b(2),
        (17, 0) => b(2),
        (17, 1) => b(1),
        (17, 2) => b(1),
        (18, 0) => b(2),
        (19, 0) => b(2),
        (19, 1) => b(1),
        (20, 0) => b(1),
        (20, 1) => b(1),
        (21, 0) => b(1),
        (22, 0) => b(1),
        (23, 0) => b(1),
        (24, 0) => b(1),
        (25, 0) => b(2),
        (25, 1) => b(2),
        (25, 2) => b(2),
        (25, 3) => b(2),
        (25, 4) => b(3),
        (26, 0) => b(2),
        (26, 1) => b(2),
        (27, 0) => b(1),
        (27, 1) => b(2),
        (27, 2) => b(1),
        (28, 0) => b(1),
        (28, 1) => b(2),
        (28, 2) => b(2),
        (28, 3) => b(2),
        (28, 4) => b(2),
        (28, 5) => b(2),
        (28, 6) => b(1),
        (28, 7) => b(2),
        (28, 8) => b(2),
        (29, 0) => Width::Shapes,
        (29, 1) => b(1),
        (30, 0) => b(2),
        (30, 1) => b(2),
        (30, 2) => b(1),
        (31, 0) => b(2),
        (31, 1) => b(2),
        (31, 2) => b(2),
        (31, 3) => b(2),
        (32, 0) => b(2),
        (32, 1) => b(2),
        (32, 2) => b(2),
        (33, 0) => b(2),
        (33, 1) => b(1),
        (34, 0) => b(1),
        (34, 1) => b(1),
        (34, 2) => Width::Perlin,
        (34, 3) => b(1),
        (34, 4) => b(1),
        (34, 5) => b(1),
        (34, 6) => b(1),
        (35, 0) => b(2),
        (36, 0) => b(2),
        (37, 0) => b(2),
        (37, 1) => b(2),
        (37, 2) => b(2),
        (37, 3) => b(2),
        (37, 4) => b(2),
        (37, 5) => b(2),
        (37, 6) => b(2),
        (38, 0) => b(1),
        (38, 1) => b(2),
        (38, 2) => b(1),
        (38, 3) => b(2),
        (38, 4) => b(2),
        (39, 0) => b(2),
        _ => Width::Invalid,
    }
}

/// Byte cursor mirroring RT4's `Buffer` accessors.
struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    fn u8(&mut self) -> Option<u8> {
        let v = *self.d.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    fn i8(&mut self) -> Option<i8> {
        Some(self.u8()? as i8)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes([self.u8()?, self.u8()?]))
    }
    fn i16(&mut self) -> Option<i16> {
        Some(i16::from_be_bytes([self.u8()?, self.u8()?]))
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        if self.d.len() < self.p + n {
            return None;
        }
        self.p += n;
        Some(())
    }
    fn done(&self) -> bool {
        self.p >= self.d.len()
    }
}

/// `TextureOp.createTrigonometryTables`.
fn sine_cosine() -> ([i32; 256], [i32; 256]) {
    let mut sine = [0; 256];
    let mut cosine = [0; 256];
    for i in 0..256 {
        let radians = i as f64 / 255.0 * std::f64::consts::TAU;
        sine[i] = (radians.sin() * 4096.0) as i32;
        cosine[i] = (radians.cos() * 4096.0) as i32;
    }
    (sine, cosine)
}

/// `TextureOpCurve.postDecode` / `buildLookupTable`.
fn curve_table(mode: u8, markers: &[(i32, i32)]) -> Option<Vec<i16>> {
    if markers.len() < 2 {
        return None;
    }
    let (_, cosine) = sine_cosine();
    let (first, second) = (markers[0], markers[1]);
    let (second_last, last) = (markers[markers.len() - 2], markers[markers.len() - 1]);
    // `initExtrapolationMarkers` for interpolation mode 2.
    let last_marker = (first.0 + first.0 - second.0, first.1 + first.1 - second.1);
    let first_marker = (
        second_last.0 + second_last.0 - last.0,
        second_last.1 + second_last.1 - last.1,
    );
    let get = |index: i32| -> (i32, i32) {
        if index < 0 {
            last_marker
        } else if index as usize >= markers.len() {
            first_marker
        } else {
            markers[index as usize]
        }
    };
    let mut table = vec![0i16; 257];
    for (i, slot) in table.iter_mut().enumerate() {
        let value = (i as i32) << 4;
        let mut marker = 1usize;
        while marker + 1 < markers.len() && markers[marker].0 <= value {
            marker += 1;
        }
        let (cur, prev) = (markers[marker], markers[marker - 1]);
        let span = cur.0 - prev.0;
        let frac = if span == 0 {
            0
        } else {
            (value - prev.0 << 12) / span
        };
        let interp = match mode {
            2 => {
                let t = get(marker as i32 - 2).1;
                let result = cur.1;
                let weight = prev.1;
                let next = get(marker as i32 + 1).1;
                let a = next + weight - result - t;
                let b = t - weight - a;
                let frac_sq = frac * frac >> 12;
                weight
                    + (frac_sq * b >> 12)
                    + (frac_sq * (frac * a >> 12) >> 12)
                    + ((result - t) * frac >> 12)
            }
            1 => {
                let weight = 4096 - (cosine[(frac >> 5 & 0xFF) as usize] >> 1);
                weight * cur.1 + prev.1 * (4096 - weight) >> 12
            }
            _ => cur.1 * frac + (4096 - frac) * prev.1 >> 12,
        };
        *slot = interp.clamp(-32767, 32767) as i16;
    }
    Some(table)
}

/// `TextureOpStripes.initStripes`.
fn stripes(count: i32, width: i32) -> (Vec<i32>, Vec<i32>) {
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    if count <= 0 {
        return (starts, ends);
    }
    let step = 4096 / count;
    let span = width * step >> 12;
    let mut offset = 0;
    for _ in 0..count {
        starts.push(offset);
        ends.push(offset + span);
        offset += step;
    }
    starts.push(4096);
    ends.push(ends.first().copied().unwrap_or(0) + 4096);
    (starts, ends)
}

/// The GL parameters that follow the operator graph in the same cache file.
#[allow(dead_code)]
#[derive(Clone, Copy, Default)]
pub struct GlFlags {
    /// `GlTexture.mirrored`: passed to `generateRgbaBytes` as `transpose`.
    pub transpose: bool,
    pub wrap_s: bool,
    pub wrap_t: bool,
    pub blurred: bool,
    /// `combineRgbMode`, already mapped through `GlTexture`'s table.
    pub blend_mode: u8,
    pub scroll_u: i32,
    pub scroll_v: i32,
    pub mipmap_mode: u8,
}

struct Graph {
    ops: Vec<Op>,
    color: usize,
    alpha: usize,
    flags: GlFlags,
}

impl Graph {
    fn decode(data: &[u8]) -> Option<Self> {
        let mut c = Cur::new(data);
        let count = usize::from(c.u8()?);
        let mut ops = Vec::with_capacity(count);
        for _ in 0..count {
            ops.push(decode_op(&mut c)?);
        }
        let color = usize::from(c.u8()?);
        let alpha = usize::from(c.u8()?);
        let flags = GlFlags {
            blurred: u8(&mut c)? == 1,
            transpose: u8(&mut c)? == 1,
            wrap_s: u8(&mut c)? == 1,
            wrap_t: u8(&mut c)? == 1,
            blend_mode: match u8(&mut c)? & 0x3 {
                1 => 2,
                2 => 3,
                3 => 4,
                _ => 0,
            },
            scroll_u: i32::from(u8(&mut c)? as i8),
            scroll_v: i32::from(u8(&mut c)? as i8),
            mipmap_mode: 0,
        };
        let mipmap = u8(&mut c)?;
        if color >= count || alpha >= count {
            return None;
        }
        if ops.iter().any(|op| !op.inputs.iter().all(|&i| i < count)) {
            return None;
        }
        Some(Self {
            ops,
            color,
            alpha,
            flags: GlFlags {
                mipmap_mode: mipmap >> 4 & 0xF,
                ..flags
            },
        })
    }
}

fn u8(c: &mut Cur<'_>) -> Option<u8> {
    c.u8()
}

/// `Texture.decodeTextureOp`: the operator header, its parameter list and the
/// input indices that follow it.
fn decode_op(c: &mut Cur<'_>) -> Option<Op> {
    u8(c)?; // node number, read and discarded by the original
    let kind = u8(c)?;
    if usize::from(kind) >= ARITY.len() {
        return None;
    }
    u8(c)?; // scanline cache height
    let mut node = match kind {
        0 => Node::Fill(ONE),
        1 => Node::ColorFill([0; 3]),
        2 => Node::HGradient,
        3 => Node::VGradient,
        5 => Node::BoxBlur { rx: 1, ry: 1 },
        6 => Node::Clamp { lo: 0, hi: ONE },
        7 => Node::Combine { func: 0 },
        8 => Node::Curve(vec![0; 257]),
        9 => Node::Flip { h: false, v: false },
        17 => Node::HslAdjust {
            hue: 0,
            sat: 0,
            light: 0,
        },
        22 => Node::Invert,
        24 => Node::Monochrome,
        30 => Node::Range {
            min: 1024,
            span: 2048,
        },
        27 => Node::Stripes {
            starts: Vec::new(),
            ends: Vec::new(),
            direction: 0,
        },
        12 => Node::Waveform {
            shape: 0,
            waveform: 0,
            frequency: 1,
        },
        14 => Node::Diamond(0),
        16 => Node::SquareGrid {
            rx: 0,
            ry: 0,
            border: 0,
        },
        20 => Node::Tile { h: 1, v: 1 },
        21 => Node::Interpolate,
        36 => Node::Texture(0),
        18 => Node::Sprite { id: 0, tiled: true },
        39 => Node::Sprite {
            id: 0,
            tiled: false,
        },
        other => Node::Unsupported(other),
    };
    let mut curve_mode = 0u8;
    let mut markers: Vec<(i32, i32)> = Vec::new();
    let mut perlin_octaves = 4i32;
    let mut perlin_normalize = true;
    let mut perlin_persistence = 1638i32;
    let mut perlin_amplitudes: Vec<i16> = Vec::new();
    let mut perlin_freq_x = 4i32;
    let mut perlin_freq_y = 4i32;
    let mut perlin_seed = 0i32;
    let mut bump_strength = 4096i32;
    let mut bump_azimuth = 3216i32;
    let mut bump_elevation = 3216i32;
    let mut voronoi_cells = (5i32, 5i32);
    let mut voronoi_seed = 0i32;
    let mut voronoi_jitter = 2048i32;
    let mut voronoi_output = 2i32;
    let mut voronoi_metric = 1i32;
    let mut stripe_count = 0i32;
    let mut stripe_width = 0i32;
    let mut range_min = 1024i32;
    let mut range_max = 3072i32;
    for _ in 0..u8(c)? {
        let opcode = u8(c)?;
        // Every arm consumes exactly the bytes the matching Java `decode` case
        // reads. Opcodes a class does not handle consume nothing, as in the
        // original.
        match (kind, opcode) {
            (0, 0) => {
                if let Node::Fill(v) = &mut node {
                    *v = i32::from(u8(c)?) * ONE / 255;
                }
            }
            (1, 0) => {
                if let Node::ColorFill(rgb) = &mut node {
                    for channel in rgb.iter_mut() {
                        *channel = i32::from(u8(c)?) << 4;
                    }
                }
            }
            (4, 0)
            | (4, 1)
            | (5, 2)
            | (6, 2)
            | (7, 1)
            | (9, 2)
            | (19, 1)
            | (21, 0)
            | (22, 0)
            | (23, 0)
            | (24, 0)
            | (28, 0)
            | (28, 6)
            | (29, 1)
            | (30, 2)
            | (33, 1)
            | (38, 0)
            | (38, 2) => {
                c.skip(1)?;
            }
            (4, 2)
            | (4, 3)
            | (4, 4)
            | (4, 5)
            | (4, 6)
            | (4, 7)
            | (11, 0)
            | (11, 1)
            | (11, 2)
            | (15, 2)
            | (19, 0)
            | (25, 0)
            | (25, 1)
            | (25, 2)
            | (25, 3)
            | (26, 0)
            | (26, 1)
            | (28, 1)
            | (28, 2)
            | (28, 3)
            | (28, 4)
            | (28, 5)
            | (28, 7)
            | (28, 8)
            | (31, 0)
            | (31, 1)
            | (31, 2)
            | (31, 3)
            | (32, 0)
            | (32, 1)
            | (32, 2)
            | (33, 0)
            | (35, 0)
            | (37, 0)
            | (37, 1)
            | (37, 2)
            | (37, 3)
            | (37, 4)
            | (37, 5)
            | (37, 6)
            | (38, 1)
            | (38, 3)
            | (38, 4) => {
                c.skip(2)?;
            }
            (5, 0) => {
                if let Node::BoxBlur { rx, .. } = &mut node {
                    *rx = i32::from(u8(c)?);
                }
            }
            (5, 1) => {
                if let Node::BoxBlur { ry, .. } = &mut node {
                    *ry = i32::from(u8(c)?);
                }
            }
            (6, 0) => {
                if let Node::Clamp { lo, .. } = &mut node {
                    *lo = i32::from(c.u16()?);
                }
            }
            (6, 1) => {
                if let Node::Clamp { hi, .. } = &mut node {
                    *hi = i32::from(c.u16()?);
                }
            }
            (7, 0) => {
                if let Node::Combine { func } = &mut node {
                    *func = u8(c)?;
                }
            }
            (8, 0) => {
                curve_mode = u8(c)?;
                let n = usize::from(u8(c)?);
                for _ in 0..n {
                    markers.push((i32::from(c.u16()?), i32::from(c.u16()?)));
                }
            }
            (9, 0) => {
                if let Node::Flip { h, .. } = &mut node {
                    *h = u8(c)? == 1;
                }
            }
            (9, 1) => {
                if let Node::Flip { v, .. } = &mut node {
                    *v = u8(c)? == 1;
                }
            }
            (10, 0) => {
                // A preset gradient carries its table in the client; only an
                // explicit sample list stores bytes.
                let preset = usize::from(u8(c)?);
                let samples = if preset == 0 {
                    let n = usize::from(u8(c)?);
                    let mut samples = Vec::with_capacity(n);
                    for _ in 0..n {
                        let position = i32::from(c.u16()?);
                        let r = i32::from(u8(c)?) << 4;
                        let g = i32::from(u8(c)?) << 4;
                        let b = i32::from(u8(c)?) << 4;
                        samples.push([position, r, g, b]);
                    }
                    samples
                } else {
                    COLOR_GRADIENT_PRESETS
                        .get(preset)
                        .map(|preset| preset.to_vec())
                        .unwrap_or_default()
                };
                node = Node::ColorGradient {
                    colors: gradient_colors(&samples),
                };
            }
            (12, 0) => {
                if let Node::Waveform { shape, .. } = &mut node {
                    *shape = u8(c)?;
                }
            }
            (12, 1) => {
                if let Node::Waveform { waveform, .. } = &mut node {
                    *waveform = u8(c)?;
                }
            }
            (12, 3) => {
                if let Node::Waveform { frequency, .. } = &mut node {
                    *frequency = i32::from(u8(c)?);
                }
            }
            (14, 0) | (16, 2) => {
                let value = i32::from(c.u16()?);
                match &mut node {
                    Node::Diamond(border) | Node::SquareGrid { border, .. } => *border = value,
                    _ => {}
                }
            }
            (16, 0) => {
                if let Node::SquareGrid { rx, .. } = &mut node {
                    *rx = i32::from(u8(c)?);
                }
            }
            (16, 1) => {
                if let Node::SquareGrid { ry, .. } = &mut node {
                    *ry = i32::from(u8(c)?);
                }
            }
            (17, 0) => {
                if let Node::HslAdjust { hue, .. } = &mut node {
                    *hue = i32::from(c.i16()?);
                }
            }
            (17, 1) => {
                if let Node::HslAdjust { sat, .. } = &mut node {
                    *sat = (i32::from(c.i8()?) << 12) / 100;
                }
            }
            (17, 2) => {
                if let Node::HslAdjust { light, .. } = &mut node {
                    *light = (i32::from(c.i8()?) << 12) / 100;
                }
            }
            (18, 0) | (36, 0) | (39, 0) => {
                let id = c.u16()?;
                match &mut node {
                    Node::Sprite { id: field, .. } | Node::Texture(field) => *field = id,
                    _ => {}
                }
            }
            (20, 0) => {
                if let Node::Tile { h, .. } = &mut node {
                    *h = i32::from(u8(c)?);
                }
            }
            (20, 1) => {
                if let Node::Tile { v, .. } = &mut node {
                    *v = i32::from(u8(c)?);
                }
            }
            (27, 0) => stripe_count = i32::from(u8(c)?),
            (27, 1) => stripe_width = i32::from(c.u16()?),
            (27, 2) => {
                if let Node::Stripes { direction, .. } = &mut node {
                    *direction = u8(c)?;
                }
            }
            (29, 0) => {
                let n = usize::from(u8(c)?);
                for _ in 0..n {
                    match u8(c)? {
                        0 => c.skip(12)?,
                        1 => c.skip(20)?,
                        2 | 3 => c.skip(15)?,
                        _ => {}
                    }
                }
            }
            (30, 0) => range_min = i32::from(c.u16()?),
            (30, 1) => range_max = i32::from(c.u16()?),
            (11, 0) => {
                if let Node::ColorMultiply { multipliers } = &mut node {
                    multipliers[0] = i32::from(c.u16()?);
                }
            }
            (11, 1) => {
                if let Node::ColorMultiply { multipliers } = &mut node {
                    multipliers[1] = i32::from(c.u16()?);
                }
            }
            (11, 2) => {
                if let Node::ColorMultiply { multipliers } = &mut node {
                    multipliers[2] = i32::from(c.u16()?);
                }
            }
            (15, 0) => {
                let cells = i32::from(u8(c)?);
                voronoi_cells = (cells, cells);
            }
            (15, 1) => voronoi_seed = i32::from(u8(c)?),
            (15, 2) => voronoi_jitter = i32::from(c.u16()?),
            (15, 3) => voronoi_output = i32::from(u8(c)?),
            (15, 4) => voronoi_metric = i32::from(u8(c)?),
            (15, 5) => voronoi_cells.0 = i32::from(u8(c)?),
            (15, 6) => voronoi_cells.1 = i32::from(u8(c)?),
            (19, 0) => {
                if let Node::PolarDistort { amplitude } = &mut node {
                    *amplitude = i32::from(c.u16()?) << 4;
                }
            }
            (25, 0) => {
                if let Node::ColorReplace { tolerance, .. } = &mut node {
                    *tolerance = i32::from(c.u16()?);
                }
            }
            (25, 1) => {
                if let Node::ColorReplace { multipliers, .. } = &mut node {
                    multipliers[2] = i32::from(c.u16()?);
                }
            }
            (25, 2) => {
                if let Node::ColorReplace { multipliers, .. } = &mut node {
                    multipliers[1] = i32::from(c.u16()?);
                }
            }
            (25, 3) => {
                if let Node::ColorReplace { multipliers, .. } = &mut node {
                    multipliers[0] = i32::from(c.u16()?);
                }
            }
            (25, 4) => {
                let packed = i32::from(u8(c)?) << 16 | i32::from(u8(c)?) << 8 | i32::from(u8(c)?);
                if let Node::ColorReplace { target, .. } = &mut node {
                    // The original masks the blue channel to zero here.
                    *target = [(packed & 0xFF0000) << 4, packed >> 4 & 0xFF0, 0];
                }
            }
            (26, 0) => {
                if let Node::Binary { min, .. } = &mut node {
                    *min = i32::from(c.u16()?);
                }
            }
            (26, 1) => {
                if let Node::Binary { max, .. } = &mut node {
                    *max = i32::from(c.u16()?);
                }
            }
            (32, 0) => bump_strength = i32::from(c.u16()?),
            (32, 1) => bump_azimuth = i32::from(c.u16()?),
            (32, 2) => bump_elevation = i32::from(c.u16()?),
            (34, 0) => perlin_normalize = u8(c)? == 1,
            (34, 1) => perlin_octaves = i32::from(u8(c)?),
            (34, 2) => {
                perlin_persistence = i32::from(c.i16()?);
                if perlin_persistence < 0 {
                    perlin_amplitudes.clear();
                    for _ in 0..perlin_octaves.max(0) {
                        perlin_amplitudes.push(c.i16()?);
                    }
                }
            }
            (34, 3) => {
                perlin_freq_x = i32::from(u8(c)?);
                perlin_freq_y = perlin_freq_x;
            }
            (34, 4) => perlin_seed = i32::from(u8(c)?),
            (34, 5) => perlin_freq_x = i32::from(u8(c)?),
            (34, 6) => perlin_freq_y = i32::from(u8(c)?),
            _ => {}
        }
    }
    if let Node::Stripes { starts, ends, .. } = &mut node {
        let built = stripes(stripe_count, stripe_width);
        *starts = built.0;
        *ends = built.1;
    }
    if let Node::Range { min, span } = &mut node {
        *min = range_min;
        *span = range_max - range_min;
    }
    if kind == 15 {
        node = Node::Voronoi {
            permutation: permutation_table(voronoi_seed),
            offsets: voronoi_offsets(voronoi_jitter, voronoi_seed),
            cell_x: voronoi_cells.0,
            cell_y: voronoi_cells.1,
            output_type: voronoi_output,
            distance_metric: voronoi_metric,
        };
    }
    if kind == 32 {
        node = Node::bump_map(bump_strength, bump_azimuth, bump_elevation);
    }
    if kind == 34 {
        node = Node::perlin(
            perlin_normalize,
            perlin_octaves,
            perlin_persistence,
            perlin_amplitudes,
            perlin_freq_x,
            perlin_freq_y,
            perlin_seed,
        );
    }
    if let Node::Curve(table) = &mut node {
        if markers.is_empty() {
            markers = vec![(0, 0), (4096, 4096)];
        }
        *table = curve_table(curve_mode, &markers)?;
    }
    let arity = usize::from(ARITY[usize::from(kind)]);
    let mut inputs = Vec::with_capacity(arity);
    for _ in 0..arity {
        inputs.push(usize::from(u8(c)?));
    }
    Some(Op {
        node,
        mono: is_mono(kind),
        inputs,
    })
}

/// `Texture.setBrightness(0.7)`: `brightnessMap[i] = (i / 255) ^ 0.7 * 255`.
fn brightness_map() -> [u8; 256] {
    let mut map = [0u8; 256];
    for (i, slot) in map.iter_mut().enumerate() {
        let mapped = (i as f64 / 255.0).powf(BRIGHTNESS) * 255.0;
        *slot = mapped.min(255.0) as u8;
    }
    map
}

fn mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 12) as i32
}
fn div(a: i32, b: i32) -> i32 {
    if b == 0 {
        ONE
    } else {
        ((i64::from(a) << 12) / i64::from(b)) as i32
    }
}

/// `TextureOpCombine`'s function table.
fn blend(func: u8, a: i32, b: i32) -> i32 {
    match func {
        1 => a + b,
        2 => a - b,
        3 => mul(a, b),
        4 => div(a, b),
        5 => ONE - mul(ONE - a, ONE - b),
        6 => {
            if b < ONE / 2 {
                mul(a * 2, b)
            } else {
                ONE - mul((ONE - a) * 2, ONE - b)
            }
        }
        7 => {
            if a == ONE {
                ONE
            } else {
                div(b, ONE - a)
            }
        }
        8 => {
            if a == 0 {
                0
            } else {
                ONE - div(ONE - b, a)
            }
        }
        9 => a.min(b),
        10 => a.max(b),
        11 => (a - b).abs(),
        12 => a + b - mul(a * 2, b),
        _ => 0,
    }
    .clamp(-65536, 65536)
}

/// `Texture.widthFractions[row]` / `heightFractions[row]`.
fn fractions(size: usize) -> Vec<i32> {
    (0..size)
        .map(|i| (i as i32) << 12)
        .map(|v| v / size as i32)
        .collect()
}

struct Evaluator<'a> {
    cache: &'a DiskCache,
    graph: &'a Graph,
    size: usize,
    width_fractions: Vec<i32>,
    height_fractions: Vec<i32>,
    sine: [i32; 256],
    cosine: [i32; 256],
    images: Vec<Option<Image>>,
    busy: Vec<bool>,
    stack: &'a mut Vec<u16>,
}

impl Evaluator<'_> {
    fn image(&mut self, index: usize) -> Option<Image> {
        if let Some(image) = self.images.get(index).and_then(|i| i.as_ref()) {
            return Some(Arc::clone(image));
        }
        let busy = self.busy.get_mut(index)?;
        if std::mem::replace(busy, true) {
            return None;
        }
        let op = self.graph.ops.get(index)?.clone();
        let children = op
            .inputs
            .iter()
            .map(|&i| self.image(i))
            .collect::<Option<Vec<_>>>()?;
        let result = self.draw(&op, &children)?;
        self.busy[index] = false;
        self.images[index] = Some(Arc::clone(&result));
        Some(result)
    }

    /// Channel `channel` of input `src` at pixel `i`, replicating a monochrome
    /// input across all channels like `getChildColorOutput`.
    fn px(children: &[Image], src: usize, i: usize, channel: usize) -> i32 {
        children[src][i][channel]
    }

    fn draw(&mut self, op: &Op, children: &[Image]) -> Option<Image> {
        let n = self.size;
        let pixels: Vec<[i32; 3]> = match &op.node {
            Node::Fill(value) => vec![[*value; 3]; n * n],
            Node::ColorFill(rgb) => vec![*rgb; n * n],
            Node::HGradient => (0..n * n)
                .map(|i| [self.width_fractions[i % n]; 3])
                .collect(),
            Node::VGradient => (0..n * n)
                .map(|i| [self.height_fractions[i / n]; 3])
                .collect(),
            Node::Clamp { lo, hi } => (0..n * n)
                .map(|i| std::array::from_fn(|c| Self::px(children, 0, i, c).max(*lo).min(*hi)))
                .collect(),
            Node::Combine { func } => (0..n * n)
                .map(|i| {
                    std::array::from_fn(|c| {
                        blend(
                            *func,
                            Self::px(children, 0, i, c),
                            Self::px(children, 1, i, c),
                        )
                    })
                })
                .collect(),
            Node::Curve(table) => (0..n * n)
                .map(|i| {
                    let index = (Self::px(children, 0, i, 0) >> 4).clamp(0, 256) as usize;
                    [i32::from(table[index]); 3]
                })
                .collect(),
            Node::Flip { h, v } => {
                let mask = n - 1;
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n, i / n);
                        let src_x = if *h { mask - x } else { x };
                        let src_y = if *v { mask - y } else { y };
                        children[0][src_y * n + src_x]
                    })
                    .collect()
            }
            Node::Invert => (0..n * n)
                .map(|i| std::array::from_fn(|c| ONE - Self::px(children, 0, i, c)))
                .collect(),
            Node::Monochrome => (0..n * n)
                .map(|i| {
                    let sum = Self::px(children, 0, i, 0)
                        + Self::px(children, 0, i, 1)
                        + Self::px(children, 0, i, 2);
                    [(sum / 3).clamp(-65536, 65536); 3]
                })
                .collect(),
            Node::Range { min, span } => (0..n * n)
                .map(|i| {
                    std::array::from_fn(|c| *min + (Self::px(children, 0, i, c) * *span >> 12))
                })
                .collect(),
            Node::Stripes {
                starts,
                ends,
                direction,
            } => (0..n * n)
                .map(|i| {
                    let (x, y) = (i % n, i / n);
                    let coord = match *direction {
                        0 => self.height_fractions[y],
                        1 => self.width_fractions[x],
                        2 => {
                            (self.width_fractions[x] + self.height_fractions[y] - 4096 >> 1) + 2048
                        }
                        _ => (self.width_fractions[x] - self.height_fractions[y] >> 1) + 2048,
                    };
                    let mut value = 0;
                    for stripe in 0..starts.len().saturating_sub(1) {
                        if starts[stripe] <= coord && coord < starts[stripe + 1] {
                            if coord < ends[stripe] {
                                value = ONE;
                            }
                            break;
                        }
                    }
                    [value; 3]
                })
                .collect(),
            Node::Waveform {
                shape,
                waveform,
                frequency,
            } => (0..n * n)
                .map(|i| {
                    let (x, y) = (i % n, i / n);
                    let row_fraction = self.height_fractions[y];
                    let col_fraction = self.width_fractions[x];
                    let mut value = if *shape == 0 {
                        (col_fraction - row_fraction) * *frequency
                    } else {
                        let half_row = row_fraction - 2048 >> 1;
                        let half_col = col_fraction - 2048 >> 1;
                        let dist = (half_col * half_col + half_row * half_row) >> 12;
                        let scaled = ((dist as f64 / 4096.0).sqrt() * 4096.0) as i32;
                        ((scaled * *frequency) as f64 * std::f64::consts::PI) as i32
                    };
                    value &= 0xFFF;
                    if *waveform == 0 {
                        value = (self.sine[(value >> 4 & 0xFF) as usize] + 4096) >> 1;
                    } else if *waveform == 2 {
                        value -= 2048;
                        if value < 0 {
                            value = -value;
                        }
                        value = (2048 - value) << 1;
                    }
                    [value; 3]
                })
                .collect(),
            Node::Diamond(border) => {
                let border = *border;
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (self.width_fractions[i % n], self.height_fractions[i / n]);
                        let span = 2048 - border;
                        let value = if x > border
                            && 4096 - border > x
                            && 2048 - border < y
                            && y < border + 2048
                        {
                            let dist = (2048 - x).abs();
                            4096 - ((dist << 12) / span)
                        } else if x > 2048 - border && x < border + 2048 {
                            ((y - 2048).abs() - border) * 4096 / span
                        } else if y < border || 4096 - border < y {
                            ((x - 2048).abs() - border) * 4096 / span
                        } else if border <= x && x <= 4096 - border {
                            0
                        } else {
                            let dist = (2048 - y).abs();
                            4096 - ((dist << 12) / span)
                        };
                        [value; 3]
                    })
                    .collect()
            }
            Node::SquareGrid { rx, ry, border } => {
                let (rx, ry, border) = (*rx, *ry, *border);
                (0..n * n)
                    .map(|i| {
                        if rx <= 0 || ry <= 0 {
                            return [ONE; 3];
                        }
                        let col = self.width_fractions[i % n];
                        let row = self.height_fractions[i / n];
                        let mut cell_x = rx * col >> 12;
                        let cell_y = row * ry >> 12;
                        let frac_x = rx * (col % (4096 / rx));
                        let frac_y = row % (4096 / ry) * ry;
                        if border > frac_y {
                            while cell_x - cell_y < 0 {
                                cell_x += 4;
                            }
                            while cell_x - cell_y > 3 {
                                cell_x -= 4;
                            }
                            if cell_x - cell_y != 1 {
                                return [0; 3];
                            }
                            if border > frac_x {
                                return [0; 3];
                            }
                        }
                        if frac_x < border {
                            while cell_x - cell_y < 0 {
                                cell_x += 4;
                            }
                            while cell_x - cell_y > 3 {
                                cell_x -= 4;
                            }
                            if cell_x - cell_y > 0 {
                                return [0; 3];
                            }
                        }
                        [ONE; 3]
                    })
                    .collect()
            }
            Node::Tile { h, v } => {
                if *h <= 0 || *v <= 0 {
                    return None;
                }
                let tile_width = (n as i32 / *h) as usize;
                let tile_height = (n as i32 / *v) as usize;
                if tile_width == 0 || tile_height == 0 {
                    let first = children[0][0];
                    return Some(Arc::new(vec![first; n * n]));
                }
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n, i / n);
                        let src_x = (x % tile_width) * n / tile_width;
                        let src_y = (y % tile_height) * n / tile_height;
                        children[0][src_y * n + src_x]
                    })
                    .collect()
            }
            Node::Interpolate => (0..n * n)
                .map(|i| {
                    let mask = if op.mono {
                        Self::px(children, 2, i, 0)
                    } else {
                        Self::px(children, 2, i, 0)
                    };
                    if mask == ONE {
                        children[0][i]
                    } else if mask == 0 {
                        children[1][i]
                    } else {
                        let inv = ONE - mask;
                        std::array::from_fn(|c| {
                            (inv * Self::px(children, 1, i, c) + mask * Self::px(children, 0, i, c))
                                >> 12
                        })
                    }
                })
                .collect(),
            Node::HslAdjust { hue, sat, light } => {
                let mut pixels = Vec::with_capacity(n * n);
                let mut h = 0;
                let mut s = 0;
                let mut l = 0;
                for i in 0..n * n {
                    let (r, g, b) = (
                        Self::px(children, 0, i, 0),
                        Self::px(children, 0, i, 1),
                        Self::px(children, 0, i, 2),
                    );
                    // `rgbToHsl`
                    let rg_max = r.max(g);
                    let max = b.max(rg_max);
                    let rg_min = r.min(g);
                    let min = b.min(rg_min);
                    let delta = max - min;
                    if delta > 0 {
                        let dg = (max - g << 12) / delta;
                        let dr = (max - r << 12) / delta;
                        let db = (max - b << 12) / delta;
                        h = if r == max {
                            if min == g {
                                db + 20480
                            } else {
                                -dg + 4096
                            }
                        } else if max == g {
                            if min == b {
                                dr + 4096
                            } else {
                                -db + 12288
                            }
                        } else if min == r {
                            dg + 12288
                        } else {
                            -dr + 20480
                        };
                        h /= 6;
                    } else {
                        h = 0;
                    }
                    l = (min + max) / 2;
                    s = if l > 0 && l < ONE {
                        (delta << 12) / if l > 2048 { 8192 - l * 2 } else { l * 2 }
                    } else {
                        0
                    };
                    l = (l + *light).clamp(0, ONE);
                    s = (s + *sat).clamp(0, ONE);
                    h += *hue;
                    while h < 0 {
                        h += ONE;
                    }
                    while h > ONE {
                        h -= ONE;
                    }
                    // `hslToRgb`
                    let q = if l <= 2048 {
                        l * (s + ONE) >> 12
                    } else {
                        l + s - mul(l, s)
                    };
                    if q <= 0 {
                        pixels.push([l; 3]);
                        continue;
                    }
                    let hue6 = h * 6;
                    let p = l + l - q;
                    let sector = hue6 >> 12;
                    let chroma = div(q - p, q);
                    let frac = hue6 - (sector << 12);
                    let chroma_scaled = mul(q, chroma);
                    let ramp = mul(chroma_scaled, frac);
                    let ascending = ramp + p;
                    let descending = q - ramp;
                    pixels.push(match sector {
                        0 => [q, ascending, p],
                        1 => [descending, q, p],
                        2 => [p, q, ascending],
                        3 => [p, descending, q],
                        4 => [ascending, p, q],
                        _ => [q, p, descending],
                    });
                }
                pixels
            }
            Node::Texture(id) => {
                let rgba = render(self.cache, *id, n, self.stack)?;
                rgba.chunks_exact(4)
                    .map(|p| {
                        [
                            i32::from(p[0]) << 4,
                            i32::from(p[1]) << 4,
                            i32::from(p[2]) << 4,
                        ]
                    })
                    .collect()
            }
            Node::Sprite { id, tiled } => {
                let pack = self.cache.sprite_pack(*id).ok()??;
                let sprite = pack.children.first()?;
                let (w, h) = (usize::from(pack.max_width), usize::from(pack.max_height));
                let (sw, sh) = (usize::from(sprite.width), usize::from(sprite.height));
                let (ox, oy) = (usize::from(sprite.offset_x), usize::from(sprite.offset_y));
                if w == 0 || h == 0 || sw == 0 || sh == 0 {
                    return None;
                }
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n, i / n);
                        let (sx, sy) = if *tiled {
                            (x % w, y % h)
                        } else {
                            (x * w / n, y * h / n)
                        };
                        let color = sx
                            .checked_sub(ox)
                            .zip(sy.checked_sub(oy))
                            .filter(|&(x, y)| x < sw && y < sh)
                            .and_then(|(x, y)| sprite.pixels.get(y * sw + x))
                            .and_then(|&pixel| pack.palette.get(usize::from(pixel)))
                            .copied()
                            .unwrap_or(0);
                        [
                            (color >> 12 & 4080) as i32,
                            (color >> 4 & 4080) as i32,
                            ((color & 255) << 4) as i32,
                        ]
                    })
                    .collect()
            }
            Node::BoxBlur { rx, ry } => {
                if *rx > 16 || *ry > 16 {
                    return None;
                }
                let width = n as i32;
                let mut pass = children[0].as_ref().clone();
                for (axis, radius) in [*rx, *ry].into_iter().enumerate() {
                    let factor = 65536 / (2 * radius + 1);
                    let src = pass;
                    pass = (0..n * n)
                        .map(|i| {
                            let (x, y) = ((i % n) as i32, (i / n) as i32);
                            let mut sum = [0; 3];
                            for offset in -radius..=radius {
                                let (xx, yy) = if axis == 0 {
                                    ((x + offset).rem_euclid(width), y)
                                } else {
                                    (x, (y + offset).rem_euclid(width))
                                };
                                let pixel = src[(yy * width + xx) as usize];
                                for c in 0..3 {
                                    sum[c] +=
                                        pixel[if op.mono { 0 } else { c }].clamp(-65536, 65536);
                                }
                            }
                            sum.map(|v| ((i64::from(v) * i64::from(factor)) >> 16) as i32)
                        })
                        .collect();
                }
                pass
            }
            Node::Perlin { .. } => {
                let mut pixels = vec![[0; 3]; n * n];
                for row in 0..n {
                    let mut line = vec![0i32; n];
                    op.node.perlin_row(
                        row,
                        &self.width_fractions,
                        &self.height_fractions,
                        &mut line,
                    );
                    for (col, value) in line.into_iter().enumerate() {
                        pixels[row * n + col] = [value; 3];
                    }
                }
                pixels
            }
            Node::Noise => (0..n * n)
                .map(|i| {
                    let x = self.width_fractions[i % n];
                    let y = self.height_fractions[i / n];
                    [hash_noise(x, y) % 4096; 3]
                })
                .collect(),
            Node::Binary { min, max } => (0..n * n)
                .map(|i| {
                    let value = Self::px(children, 0, i, 0);
                    [if *min <= value && value <= *max {
                        ONE
                    } else {
                        0
                    }; 3]
                })
                .collect(),
            Node::ColorMultiply { multipliers } => (0..n * n)
                .map(|i| {
                    let (r, g, b) = (
                        Self::px(children, 0, i, 0),
                        Self::px(children, 0, i, 1),
                        Self::px(children, 0, i, 2),
                    );
                    // RT4's channel mix-up is preserved: the equal-channel
                    // case swaps green and blue.
                    if r == b && g == b {
                        [
                            multipliers[0] * r >> 12,
                            b * multipliers[1] >> 12,
                            g * multipliers[2] >> 12,
                        ]
                    } else {
                        *multipliers
                    }
                })
                .collect(),
            Node::ColorReplace {
                tolerance,
                multipliers,
                target,
            } => (0..n * n)
                .map(|i| {
                    let (r, g, b) = (
                        Self::px(children, 0, i, 0),
                        Self::px(children, 0, i, 1),
                        Self::px(children, 0, i, 2),
                    );
                    if (r - target[0]).abs() > *tolerance {
                        [r, g, b]
                    } else if (g - target[1]).abs() > *tolerance {
                        [r, g, b]
                    } else if (b - target[2]).abs() <= *tolerance {
                        [
                            multipliers[0] * r >> 12,
                            multipliers[1] * g >> 12,
                            multipliers[2] * b >> 12,
                        ]
                    } else {
                        [r, g, b]
                    }
                })
                .collect(),
            Node::PolarDistort { amplitude } => {
                let mask = n - 1;
                (0..n * n)
                    .map(|i| {
                        let (col, row) = (i % n, i / n);
                        let angle = (Self::px(children, 1, i, 0) * 255 >> 12) & 0xFF;
                        let radius = Self::px(children, 2, i, 0) * *amplitude >> 12;
                        let dx = radius * self.cosine[angle as usize] >> 12;
                        let dy = self.sine[angle as usize] * radius >> 12;
                        let src_x = ((dx >> 12) + col as i32) as usize & mask;
                        let src_y = ((dy >> 12) + row as i32) as usize & mask;
                        children[0][src_y * n + src_x]
                    })
                    .collect()
            }
            Node::BumpMap { strength, light } => {
                let width_scale = if n == 64 { 2048 } else { 4096 };
                let bump_scale = width_scale * *strength >> 12;
                let mask = n - 1;
                let lookup = normal_brightness();
                (0..n * n)
                    .map(|i| {
                        let (col, row) = (i % n, i / n);
                        let cur = row * n;
                        let prev = ((row + mask) & mask) * n;
                        let next = ((row + 1) & mask) * n;
                        let left = (col + mask) & mask;
                        let right = (col + 1) & mask;
                        let dx = (children[0][cur + left][0] - children[0][cur + right][0])
                            * bump_scale
                            >> 12;
                        let dy = bump_scale
                            * (children[0][next + col][0] - children[0][prev + col][0])
                            >> 12;
                        let abs_dx = (dx >> 4).abs().min(255);
                        let abs_dy = (dy >> 4).abs().min(255);
                        let index = ((abs_dy * (abs_dy + 1) >> 1) + abs_dx) as usize;
                        let normal_z = i32::from(lookup[index]);
                        let normal_y = dy * normal_z >> 8;
                        let normal_x = normal_z * dx >> 8;
                        let dot_y = normal_y * light[1] >> 12;
                        let dot_x = light[0] * normal_x >> 12;
                        let scaled_z = normal_z * 4096 >> 8;
                        let dot_z = scaled_z * light[2] >> 12;
                        [dot_z + dot_y + dot_x; 3]
                    })
                    .collect()
            }
            Node::Kaleidoscope => (0..n * n)
                .map(|i| {
                    let (col, row) = (i % n, i / n);
                    let (mx, my) = polar_sector(col, row, n, &self.width_fractions);
                    children[0][my * n + mx]
                })
                .collect(),
            Node::ColorGradient { colors } => (0..n * n)
                .map(|i| {
                    let index = (Self::px(children, 0, i, 0) >> 4).clamp(0, 256) as usize;
                    colors[index]
                })
                .collect(),
            Node::Voronoi {
                permutation,
                offsets,
                cell_x,
                cell_y,
                output_type,
                distance_metric,
            } => voronoi_row(
                permutation,
                offsets,
                *cell_x,
                *cell_y,
                *output_type,
                *distance_metric,
                &self.width_fractions,
                &self.height_fractions,
                n,
            ),
            Node::Unsupported(_) => return None,
        };
        Some(Arc::new(pixels))
    }
}

/// `Texture.generateRgbaBytes(size, size, transpose, provider, 0.7, sprites)`.
fn render(cache: &DiskCache, id: u16, size: usize, stack: &mut Vec<u16>) -> Option<Vec<u8>> {
    if !matches!(size, 64 | 128) || stack.len() >= 12 || stack.contains(&id) {
        return None;
    }
    let bytes = cache.read_data(9, id).ok()?;
    let graph = Graph::decode(&bytes)?;
    stack.push(id);
    let rgba = render_graph(cache, &graph, size, stack);
    stack.pop();
    rgba
}

fn render_graph(
    cache: &DiskCache,
    graph: &Graph,
    size: usize,
    stack: &mut Vec<u16>,
) -> Option<Vec<u8>> {
    let (sine, cosine) = sine_cosine();
    let fractions = fractions(size);
    let mut evaluator = Evaluator {
        cache,
        graph,
        size,
        width_fractions: fractions.clone(),
        height_fractions: fractions,
        sine,
        cosine,
        images: vec![None; graph.ops.len()],
        busy: vec![false; graph.ops.len()],
        stack,
    };
    let color = evaluator.image(graph.color)?;
    let alpha = evaluator.image(graph.alpha)?;
    let map = brightness_map();
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            // `generateRgbaBytes` reads each source row right-to-left and
            // writes the frame transposed when `mirrored` is set.
            let i = y * size + (size - 1 - x);
            let dest = if graph.flags.transpose {
                x * size + y
            } else {
                y * size + x
            };
            let chan = |v: i32| map[(v >> 4).clamp(0, 255) as usize];
            let r = chan(color[i][0]);
            let g = chan(color[i][1]);
            let b = chan(color[i][2]);
            let a = if r == 0 && g == 0 && b == 0 {
                0
            } else {
                (alpha[i][0] >> 4).clamp(0, 255) as u8
            };
            out[4 * dest..4 * dest + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
    Some(out)
}

/// RGBA pixels for cache texture `id`, at the original 64 or 128 px size.
pub fn render_texture(cache: &DiskCache, id: u16, size: usize) -> Option<Vec<u8>> {
    render(cache, id, size, &mut Vec::new())
}

/// The GG texture header flags (wrap mode, mirroring, scroll) for `id`.
pub fn texture_flags(cache: &DiskCache, id: u16) -> Option<GlFlags> {
    let bytes = cache.read_data(9, id).ok()?;
    Some(Graph::decode(&bytes)?.flags)
}

/// `smoothstepLookup`, the 4096 entry table `MonochromeImageCache` builds.
fn smoothstep_lookup() -> &'static [i32] {
    static LOOKUP: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    LOOKUP.get_or_init(|| {
        (0..4096)
            .map(|x| {
                let cubed = x * (x * x >> 12) >> 12;
                let linear = x * 6 - 61440;
                let factor = (x * linear >> 12) + 40960;
                cubed * factor >> 12
            })
            .collect()
    })
}

/// `java.util.Random`, which `TextureOpVoronoi.getPermutationTable` seeds.
struct JavaRandom {
    seed: i64,
}

const RANDOM_MASK: i64 = (1 << 48) - 1;

impl JavaRandom {
    fn new(seed: i32) -> Self {
        Self {
            seed: (i64::from(seed) ^ 0x5DE_ECE6_6D) & RANDOM_MASK,
        }
    }

    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(0x5DE_ECE6_6D).wrapping_add(0xB)) & RANDOM_MASK;
        (self.seed >> (48 - bits)) as i32
    }

    fn next_int(&mut self) -> i32 {
        self.next_bits(32)
    }

    /// `RandomUtils.nextInt`.
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        if bound & (bound - 1) == 0 {
            let sample = self.next_int() as u32 as u64;
            return (sample * bound as u64 >> 32) as i32;
        }
        let threshold = i32::MIN.wrapping_sub((0x1_0000_0000u64 % bound as u64) as i32);
        let mut sample = self.next_int();
        while threshold <= sample {
            sample = self.next_int();
        }
        // `RandomUtils.shuffle`
        let correction = (bound - 1) & (sample >> 31);
        correction + (sample + (sample >> 31)) % bound
    }
}

/// `TextureOpVoronoi.getPermutationTable`.
fn permutation_table(seed: i32) -> Arc<[u8; 512]> {
    let mut rng = JavaRandom::new(seed);
    let mut table = [0u8; 512];
    for i in 0..255usize {
        table[i] = i as u8;
    }
    for i in 0..255usize {
        let remaining = 255 - i;
        let swap = rng.next_int_bound(remaining as i32) as usize;
        let tmp = table[swap];
        table[swap] = table[remaining];
        table[remaining] = tmp;
        table[511 - i] = tmp;
    }
    Arc::new(table)
}

impl Node {
    /// `TextureOpPerlinNoise.postDecode`.
    #[allow(clippy::too_many_arguments)]
    fn perlin(
        normalize: bool,
        mut octaves: i32,
        persistence: i32,
        stored: Vec<i16>,
        freq_x: i32,
        freq_y: i32,
        seed: i32,
    ) -> Node {
        let count = octaves.max(0) as usize;
        let mut amplitudes = Vec::new();
        let mut frequencies = vec![0i16; count];
        if persistence > 0 {
            amplitudes = vec![0i16; count];
            for i in 0..count {
                let ratio = persistence as f64 / 4096.0;
                amplitudes[i] = (ratio.powi(i as i32) * 4096.0) as i16;
                frequencies[i] = (2.0f64.powi(i as i32)) as i16;
            }
        } else if stored.len() == count {
            amplitudes = stored;
            for (i, slot) in frequencies.iter_mut().enumerate() {
                *slot = (2.0f64.powi(i as i32)) as i16;
            }
        }
        // Trailing octaves whose amplitude is inaudible are dropped.
        for i in (1..amplitudes.len()).rev() {
            let amplitude = amplitudes[i];
            if amplitude > 8 || amplitude < -8 {
                break;
            }
            octaves -= 1;
        }
        Node::Perlin {
            normalize,
            octaves,
            freq_x,
            freq_y,
            amplitudes,
            frequencies,
            permutation: permutation_table(seed),
        }
    }

    /// `TextureOpPerlinNoise.getNoiseRow`.
    fn perlin_row(
        &self,
        row: usize,
        width_fractions: &[i32],
        height_fractions: &[i32],
        output: &mut [i32],
    ) {
        let (normalize, octaves, freq_x, freq_y) = match self {
            Node::Perlin {
                normalize,
                octaves,
                freq_x,
                freq_y,
                ..
            } => (*normalize, *octaves, *freq_x, *freq_y),
            _ => return,
        };
        let (amplitudes, frequencies, perm) = match self {
            Node::Perlin {
                amplitudes,
                frequencies,
                permutation,
                ..
            } => (amplitudes, frequencies, permutation),
            _ => return,
        };
        let lookup = smoothstep_lookup();
        let scaled_y = freq_y * height_fractions[row];
        let count = octaves.max(0) as usize;
        if count == 0 || amplitudes.len() < count {
            output.fill(2048);
            return;
        }
        let sample = |x_pos: i32,
                      perm_y_next: i32,
                      perm_y: i32,
                      scaled_freq_x: i32,
                      y_frac: i32,
                      smooth_y: i32|
         -> i32 {
            let y_frac_neg = y_frac - 4096;
            let cell_x = x_pos >> 12;
            let mut cell_x_next = cell_x + 1;
            let cell_x_masked = cell_x & 0xFF;
            if cell_x_next >= scaled_freq_x {
                cell_x_next = 0;
            }
            let x_frac = x_pos & 0xFFF;
            let index = |a: i32, b: i32| perm[((a + b) & 0x1FF) as usize] & 0x3;
            let grad_at = |a: i32, b: i32| -> i32 {
                // `permutationTable[a + b]` with both already masked to a byte.
                perm.as_ref()[(((a & 0xFF) + (b & 0xFF)) & 0x1FF) as usize] as i32 & 0x3
            };
            let _ = index;
            let smooth_x = lookup[x_frac as usize];
            let mut grad = grad_at(cell_x_masked, perm_y);
            let mut dot0 = if grad > 1 {
                if grad == 2 {
                    x_frac - y_frac
                } else {
                    -x_frac - y_frac
                }
            } else if grad == 0 {
                y_frac + x_frac
            } else {
                -x_frac + y_frac
            };
            let cell_x_next = cell_x_next & 0xFF;
            let x_frac_neg = x_frac - 4096;
            grad = grad_at(cell_x_next, perm_y);
            let dot1 = if grad <= 1 {
                if grad == 0 {
                    y_frac + x_frac_neg
                } else {
                    -x_frac_neg + y_frac
                }
            } else if grad == 2 {
                x_frac_neg - y_frac
            } else {
                -x_frac_neg - y_frac
            };
            grad = grad_at(cell_x_masked, perm_y_next);
            let interp_top = dot0 + ((dot1 - dot0) * smooth_x >> 12);
            dot0 = if grad > 1 {
                if grad == 2 {
                    x_frac - y_frac_neg
                } else {
                    -x_frac - y_frac_neg
                }
            } else if grad == 0 {
                x_frac + y_frac_neg
            } else {
                y_frac_neg - x_frac
            };
            grad = grad_at(perm_y_next, cell_x_next);
            let dot1 = if grad > 1 {
                if grad == 2 {
                    x_frac_neg - y_frac_neg
                } else {
                    -y_frac_neg - x_frac_neg
                }
            } else if grad == 0 {
                x_frac_neg + y_frac_neg
            } else {
                y_frac_neg - x_frac_neg
            };
            let interp_bottom = dot0 + ((dot1 - dot0) * smooth_x >> 12);
            interp_top + (smooth_y * (interp_bottom - interp_top) >> 12)
        };
        if count == 1 {
            let amplitude = i32::from(amplitudes[0]);
            let scale = i32::from(frequencies[0]) << 12;
            let y_pos = scaled_y * scale >> 12;
            let scaled_freq_x = freq_x * scale >> 12;
            let scaled_freq_y = scale * freq_y >> 12;
            let cell_y = y_pos >> 12;
            let perm_y = i32::from(perm[(cell_y & 0xFF) as usize]);
            let y_frac = y_pos & 0xFFF;
            let smooth_y = lookup[y_frac as usize];
            let mut cell_y_next = cell_y + 1;
            if scaled_freq_y <= cell_y_next {
                cell_y_next = 0;
            }
            let perm_y_next = i32::from(perm[(cell_y_next & 0xFF) as usize]);
            for (col, slot) in output.iter_mut().take(width_fractions.len()).enumerate() {
                let raw_x = freq_x * width_fractions[col];
                let noise = sample(
                    scale * raw_x >> 12,
                    perm_y_next,
                    perm_y,
                    scaled_freq_x,
                    y_frac,
                    smooth_y,
                );
                let noise = amplitude * noise >> 12;
                *slot = if normalize {
                    (noise >> 1) + 2048
                } else {
                    noise
                };
            }
            return;
        }
        let amplitude = i32::from(amplitudes[0]);
        if amplitude > 8 || amplitude < -8 {
            let scale = i32::from(frequencies[0]) << 12;
            let scaled_freq_y = scale * freq_y >> 12;
            let scaled_freq_x = freq_x * scale >> 12;
            let y_pos = scaled_y * scale >> 12;
            let cell_y = y_pos >> 12;
            let mut cell_y_next = cell_y + 1;
            let perm_y = i32::from(perm[(cell_y & 0xFF) as usize]);
            let y_frac = y_pos & 0xFFF;
            let smooth_y = lookup[y_frac as usize];
            if cell_y_next >= scaled_freq_y {
                cell_y_next = 0;
            }
            let perm_y_next = i32::from(perm[(cell_y_next & 0xFF) as usize]);
            for (col, slot) in output.iter_mut().take(width_fractions.len()).enumerate() {
                let raw_x = width_fractions[col] * freq_x;
                let noise = sample(
                    raw_x * scale >> 12,
                    perm_y_next,
                    perm_y,
                    scaled_freq_x,
                    y_frac,
                    smooth_y,
                );
                *slot = noise * amplitude >> 12;
            }
        }
        for octave in 1..count {
            let amplitude = i32::from(amplitudes[octave]);
            if amplitude <= 8 && amplitude >= -8 {
                continue;
            }
            let scale = i32::from(frequencies[octave]) << 12;
            let y_pos = scale * scaled_y >> 12;
            let cell_y = y_pos >> 12;
            let perm_y = i32::from(perm[(cell_y & 0xFF) as usize]);
            let scaled_freq_x = freq_x * scale >> 12;
            let mut cell_y_next = cell_y + 1;
            let y_frac = y_pos & 0xFFF;
            let smooth_y = lookup[y_frac as usize];
            let scaled_freq_y = freq_y * scale >> 12;
            if cell_y_next >= scaled_freq_y {
                cell_y_next = 0;
            }
            let perm_y_next = i32::from(perm[(cell_y_next & 0xFF) as usize]);
            let last = normalize && octave == count - 1;
            for col in 0..width_fractions.len().min(output.len()) {
                let raw_x = width_fractions[col] * freq_x;
                let noise = sample(
                    scale * raw_x >> 12,
                    perm_y_next,
                    perm_y,
                    scaled_freq_x,
                    y_frac,
                    smooth_y,
                );
                if last {
                    let noise = (amplitude * noise >> 12) + output[col];
                    output[col] = (noise >> 1) + 2048;
                } else {
                    output[col] += noise * amplitude >> 12;
                }
            }
        }
    }
}

/// `MonochromeImageCache.normalBrightnessLookup`.
fn normal_brightness() -> &'static [u8] {
    static LOOKUP: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    LOOKUP.get_or_init(|| {
        let mut table = Vec::with_capacity(32896);
        for i in 0..256i32 {
            for j in 0..=i {
                let denom = f64::from(j * j + i * i + 65535) / 65535.0;
                table.push((255.0 / denom.sqrt()) as u8);
            }
        }
        table
    })
}

/// `TextureOpNoise.hashNoise`.
fn hash_noise(x: i32, y: i32) -> i32 {
    let hash = y.wrapping_add(x.wrapping_mul(57));
    let shifted = hash ^ (hash << 1);
    let inner = shifted
        .wrapping_mul(shifted)
        .wrapping_mul(15731)
        .wrapping_add(789221);
    let value = shifted.wrapping_mul(inner).wrapping_add(1376312589) & i32::MAX;
    4096 - value / 262144
}

/// `TextureOpKaleidoscope.mapPolarSector`.
fn polar_sector(col: usize, row: usize, n: usize, fractions: &[i32]) -> (usize, usize) {
    const FRAC_PI_4: f64 = std::f64::consts::FRAC_PI_4;
    const FRAC_PI_2: f64 = std::f64::consts::FRAC_PI_2;
    const PI: f64 = std::f64::consts::PI;
    const THREE_FRAC_PI_4: f64 = 3.0 * FRAC_PI_4;
    let angle = f64::from(fractions[col] - 2048).atan2(f64::from(fractions[row] - 2048));
    let (c, r, n) = (col as i32, row as i32, n as i32);
    let (mx, my) = if (-PI..=-THREE_FRAC_PI_4).contains(&angle) {
        (r, c)
    } else if (-THREE_FRAC_PI_4..=-FRAC_PI_2).contains(&angle) {
        (c, r)
    } else if (-FRAC_PI_2..=-FRAC_PI_4).contains(&angle) {
        (n - r, c)
    } else if (-FRAC_PI_4..=0.0).contains(&angle) {
        (c, n - r)
    } else if (0.0..=FRAC_PI_4).contains(&angle) {
        (n - c, n - r)
    } else if (FRAC_PI_4..=FRAC_PI_2).contains(&angle) {
        (n - r, n - c)
    } else if (FRAC_PI_2..=THREE_FRAC_PI_4).contains(&angle) {
        (r, n - c)
    } else if (THREE_FRAC_PI_4..=PI).contains(&angle) {
        (n - c, r)
    } else {
        (c, r)
    };
    ((mx & (n - 1)) as usize, (my & (n - 1)) as usize)
}

impl Node {
    /// `TextureOpBumpMap.computeDirectionVector`.
    fn bump_map(strength: i32, azimuth: i32, elevation: i32) -> Node {
        let cos_elevation = f64::from(elevation as f32 / 4096.0).cos();
        let mut light = [
            (cos_elevation * 4096.0 * f64::from(azimuth as f32 / 4096.0).sin()) as i32,
            (f64::from(azimuth as f32 / 4096.0).cos() * cos_elevation * 4096.0) as i32,
            (f64::from(elevation as f32 / 4096.0).sin() * 4096.0) as i32,
        ];
        let z_sq = light[2] * light[2] >> 12;
        let y_sq = light[1] * light[1] >> 12;
        let x_sq = light[0] * light[0] >> 12;
        let magnitude = (f64::from(x_sq + y_sq + z_sq >> 12).sqrt() * 4096.0) as i32;
        if magnitude != 0 {
            for slot in light.iter_mut() {
                *slot = (*slot << 12) / magnitude;
            }
        }
        Node::BumpMap { strength, light }
    }
}
/// The presets `TextureOpColorGradient.setPreset` installs: `[position, red, green, blue]`.
const COLOR_GRADIENT_PRESETS: [&[[i32; 4]]; 7] = [
    &[],
    &[[0, 0, 0, 0], [4096, 4096, 4096, 4096]],
    &[[0, 2650, 2602, 2361], [2867, 2313, 1799, 1558], [3072, 2618, 1734, 1413], [3276, 2296, 1220, 947], [3481, 2072, 963, 722], [3686, 2730, 2152, 1766], [3891, 2232, 1060, 915], [4096, 1686, 1413, 1140]],
    &[[0, 0, 0, 4096], [663, 0, 4096, 4096], [1363, 0, 4096, 0], [2048, 4096, 4096, 0], [2727, 4096, 0, 0], [3411, 4096, 0, 4096], [4096, 0, 0, 4096]],
    &[[0, 0, 0, 0], [1843, 0, 0, 1493], [2457, 0, 0, 2939], [2781, 0, 1124, 3565], [3481, 546, 3084, 4031], [4096, 4096, 4096, 4096]],
    &[[0, 80, 192, 321], [155, 321, 449, 562], [389, 578, 690, 803], [671, 947, 995, 1140], [897, 1285, 1397, 1509], [1175, 1525, 1429, 1413], [1368, 1734, 1461, 1333], [1507, 1413, 1525, 1702], [1736, 1108, 1590, 2056], [2088, 1766, 2056, 2666], [2355, 2409, 2586, 3276], [2691, 3116, 3148, 3228], [3031, 3806, 3710, 3196], [3522, 3437, 3421, 3019], [3727, 3116, 3148, 3228], [4096, 2377, 2505, 2746]],
    &[[2048, 0, 4096, 0], [2867, 4096, 4096, 0], [3276, 4096, 4096, 0], [4096, 4096, 0, 0]],
];

/// `TextureOpColorGradient.interpolate`, pre-scaled to 0..4096.
fn gradient_colors(samples: &[[i32; 4]]) -> Vec<[i32; 3]> {
    let mut colors = vec![[0; 3]; 257];
    let count = samples.len();
    if count == 0 {
        return colors;
    }
    for (i, color) in colors.iter_mut().enumerate() {
        let value = (i as i32) << 4;
        let mut sample_idx = 0;
        while sample_idx < count && value >= samples[sample_idx][0] {
            sample_idx += 1;
        }
        let (r, g, b) = if count > sample_idx {
            let sample = samples[sample_idx];
            if sample_idx > 0 {
                let prev = samples[sample_idx - 1];
                let span = sample[0] - prev[0];
                let t = if span == 0 {
                    0
                } else {
                    (value - prev[0] << 12) / span
                };
                let inv_t = 4096 - t;
                (
                    inv_t * prev[1] + t * sample[1] >> 12,
                    inv_t * prev[2] + t * sample[2] >> 12,
                    prev[3] * inv_t + sample[3] * t >> 12,
                )
            } else {
                (sample[1], sample[2], sample[3])
            }
        } else {
            let last = samples[count - 1];
            (last[1], last[2], last[3])
        };
        *color = [
            (r >> 4).clamp(0, 255) * 16,
            (g >> 4).clamp(0, 255) * 16,
            (b >> 4).clamp(0, 255) * 16,
        ];
    }
    colors
}

/// `TextureOpVoronoi.initRandomOffsets`.
fn voronoi_offsets(jitter: i32, seed: i32) -> Vec<i16> {
    let mut rng = JavaRandom::new(seed);
    let mut offsets = vec![0i16; 512];
    if jitter > 0 {
        for slot in offsets.iter_mut() {
            *slot = rng.next_int_bound(jitter) as i16;
        }
    }
    offsets
}

/// `TextureOpVoronoi.getMonochromeOutput`.
fn voronoi_row(
    permutation: &[u8; 512],
    offsets: &[i16],
    cell_x: i32,
    cell_y: i32,
    output_type: i32,
    distance_metric: i32,
    width_fractions: &[i32],
    height_fractions: &[i32],
    n: usize,
) -> Vec<[i32; 3]> {
    let mut out = Vec::with_capacity(n * n);
    for row in 0..n {
        let scaled_y = cell_y * height_fractions[row] + 2048;
        for col in 0..n {
            let scaled_x = cell_x * width_fractions[col] + 2048;
            let (mut nearest, mut second, mut third, mut fourth) =
                (i32::MAX, i32::MAX, i32::MAX, i32::MAX);
            for cy in (scaled_y >> 12) - 1..=(scaled_y >> 12) + 1 {
                let wrapped = if cell_y <= cy { cy - cell_y } else { cy };
                let perm_y = i32::from(permutation[(wrapped & 0xFF) as usize]);
                for cx in (scaled_x >> 12) - 1..=(scaled_x >> 12) + 1 {
                    let wrapped = if cell_x <= cx { cx - cell_x } else { cx };
                    let perm_idx = i32::from(permutation[((wrapped + perm_y) & 0xFF) as usize]) * 2;
                    let mut dx = -(cx << 12) + scaled_x - i32::from(offsets[perm_idx as usize]);
                    let mut dy =
                        scaled_y - i32::from(offsets[(perm_idx + 1) as usize]) - (cy << 12);
                    let dist = match distance_metric {
                        1 => dy * dy + dx * dx >> 12,
                        3 => {
                            dx = dx.abs();
                            dy = dy.abs();
                            dy.max(dx)
                        }
                        4 => {
                            let dx_root =
                                (f64::from(dx.abs() as f32 / 4096.0).sqrt() * 4096.0) as i32;
                            let dy_root =
                                (f64::from(dy.abs() as f32 / 4096.0).sqrt() * 4096.0) as i32;
                            let sum = dy_root + dx_root;
                            sum * sum >> 12
                        }
                        5 => {
                            dx *= dx;
                            dy *= dy;
                            (f64::from((dy + dx) as f32 / 1.677_721_6e7).sqrt().sqrt() * 4096.0)
                                as i32
                        }
                        2 => dx.abs() + dy.abs(),
                        _ => {
                            (f64::from((dy * dy + dx * dx) as f32 / 1.677_721_6e7).sqrt() * 4096.0)
                                as i32
                        }
                    };
                    if dist < nearest {
                        fourth = third;
                        third = second;
                        second = nearest;
                        nearest = dist;
                    } else if dist < second {
                        fourth = third;
                        third = second;
                        second = dist;
                    } else if third > dist {
                        fourth = third;
                        third = dist;
                    } else if dist < fourth {
                        fourth = dist;
                    }
                }
            }
            let value = match output_type {
                0 => nearest,
                1 => second,
                2 => second - nearest,
                3 => third,
                4 => fourth,
                _ => 0,
            };
            out.push([value; 3]);
        }
    }
    out
}
