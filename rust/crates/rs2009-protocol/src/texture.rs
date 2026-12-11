//! Cache index 9 texture graphs: a direct port of RT4 `Texture.java`,
//! `GlTexture.java` and the `TextureOp*.java` operator classes.
//!
//! Operator inputs, outputs and arithmetic use 12-bit fixed point (4096 = 1.0).

mod patterns;
mod shapes;

use self::patterns::{BarkPattern, Brickwork, LineScatter, WaveInterference};
use self::shapes::Shape;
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
    1, 1, 0, 1, 0, 0, 0, 0,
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
            | 37
            | 38
    )
}

#[derive(Clone)]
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
    Texture(Option<u16>),
    /// 39 / 18: a sprite from cache index 8, optionally tiled.
    Sprite { id: Option<u16>, tiled: bool },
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
    /// 4
    Brickwork(Brickwork),
    /// 28
    BarkPattern(BarkPattern),
    /// 29
    Shapes(Vec<Shape>),
    /// 31
    Mandelbrot {
        zoom: i32,
        iterations: i32,
        offset_x: i32,
        offset_y: i32,
    },
    /// 33
    NormalMap { strength: i32, biased: bool },
    /// 35
    Emboss(i32),
    /// 37
    WaveInterference(WaveInterference),
    /// 38
    LineScatter(LineScatter),
}

#[derive(Clone)]
struct Op {
    node: Node,
    mono: bool,
    inputs: Vec<usize>,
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
    fn uint(&mut self) -> Option<i32> {
        self.u16().map(i32::from)
    }
    fn rgb(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes([0, self.u8()?, self.u8()?, self.u8()?]))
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
                let weight = (4096 - cosine[(frac >> 5 & 0xFF) as usize]) >> 1;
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
        c.u8()?; // reserved byte following the mipmap flags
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
        4 => Node::Brickwork(Brickwork::default()),
        5 => Node::BoxBlur { rx: 1, ry: 1 },
        6 => Node::Clamp { lo: 0, hi: ONE },
        7 => Node::Combine { func: 6 },
        8 => Node::Curve(Vec::new()),
        9 => Node::Flip { h: true, v: true },
        10 => Node::ColorGradient { colors: Vec::new() },
        11 => Node::ColorMultiply {
            multipliers: [ONE; 3],
        },
        12 => Node::Waveform {
            shape: 0,
            waveform: 0,
            frequency: 1,
        },
        13 => Node::Noise,
        14 => Node::Diamond(585),
        15 => Node::Voronoi {
            permutation: Arc::new([0; 512]),
            offsets: Vec::new(),
            cell_x: 5,
            cell_y: 5,
            output_type: 2,
            distance_metric: 1,
        },
        16 => Node::SquareGrid {
            rx: 1,
            ry: 1,
            border: 204,
        },
        17 => Node::HslAdjust {
            hue: 0,
            sat: 0,
            light: 0,
        },
        18 => Node::Sprite {
            id: None,
            tiled: true,
        },
        19 => Node::PolarDistort { amplitude: 32768 },
        20 => Node::Tile { h: 4, v: 4 },
        21 => Node::Interpolate,
        22 => Node::Invert,
        23 => Node::Kaleidoscope,
        24 => Node::Monochrome,
        25 => Node::ColorReplace {
            tolerance: 409,
            multipliers: [ONE; 3],
            target: [0; 3],
        },
        26 => Node::Binary { min: 0, max: ONE },
        27 => Node::Stripes {
            starts: Vec::new(),
            ends: Vec::new(),
            direction: 0,
        },
        28 => Node::BarkPattern(BarkPattern::default()),
        29 => Node::Shapes(Vec::new()),
        30 => Node::Range {
            min: 1024,
            span: 2048,
        },
        31 => Node::Mandelbrot {
            zoom: 1365,
            iterations: 20,
            offset_x: 0,
            offset_y: 0,
        },
        32 => Node::BumpMap {
            strength: ONE,
            light: [0; 3],
        },
        33 => Node::NormalMap {
            strength: ONE,
            biased: true,
        },
        34 => Node::Perlin {
            normalize: true,
            octaves: 4,
            freq_x: 4,
            freq_y: 4,
            amplitudes: Vec::new(),
            frequencies: Vec::new(),
            permutation: Arc::new([0; 512]),
        },
        35 => Node::Emboss(ONE),
        36 => Node::Texture(None),
        37 => Node::WaveInterference(WaveInterference::default()),
        38 => Node::LineScatter(LineScatter::default()),
        39 => Node::Sprite {
            id: None,
            tiled: false,
        },
        _ => return None,
    };
    let mut mono = is_mono(kind);
    let mut curve_mode = 0;
    let mut markers = vec![(0, 0), (ONE, ONE)];
    let mut perlin_persistence = 1638;
    let mut perlin_seed = 0;
    let (mut bump_azimuth, mut bump_elevation) = (3216, 3216);
    let (mut voronoi_seed, mut voronoi_jitter) = (0, 2048);
    let (mut stripe_count, mut stripe_width) = (10, 2048);
    let mut range_max = 3072;
    for _ in 0..c.u8()? {
        let opcode = c.u8()?;
        // Unknown opcodes have no payload in the original decoder.
        if matches!(
            (kind, opcode),
            (5 | 6 | 9 | 30, 2) | (7 | 19 | 29, 1) | (21..=23, 0)
        ) {
            mono = c.u8()? == 1;
            continue;
        }
        match (&mut node, opcode) {
            (Node::Fill(value), 0) => *value = i32::from(c.u8()?) * ONE / 255,
            (Node::ColorFill(rgb), 0) => *rgb = unpack_rgb(c.rgb()?),
            (Node::Brickwork(op), _) => op.decode(opcode, c)?,
            (Node::BoxBlur { rx, .. }, 0) => *rx = c.u8()?.into(),
            (Node::BoxBlur { ry, .. }, 1) => *ry = c.u8()?.into(),
            (Node::Clamp { lo, .. }, 0) => *lo = c.uint()?,
            (Node::Clamp { hi, .. }, 1) => *hi = c.uint()?,
            (Node::Combine { func }, 0) => *func = c.u8()?,
            (Node::Curve(_), 0) => {
                curve_mode = c.u8()?;
                markers = (0..c.u8()?)
                    .map(|_| Some((c.uint()?, c.uint()?)))
                    .collect::<Option<_>>()?;
            }
            (Node::Flip { h, .. }, 0) => *h = c.u8()? == 1,
            (Node::Flip { v, .. }, 1) => *v = c.u8()? == 1,
            (Node::ColorGradient { colors }, 0) => {
                let preset = usize::from(c.u8()?);
                *colors = if preset == 0 {
                    let samples = (0..c.u8()?)
                        .map(|_| {
                            let position = c.uint()?;
                            let [r, g, b] = unpack_rgb(c.rgb()?);
                            Some([position, r, g, b])
                        })
                        .collect::<Option<Vec<_>>>()?;
                    gradient_colors(&samples)
                } else {
                    gradient_colors(COLOR_GRADIENT_PRESETS.get(preset)?)
                };
            }
            (Node::ColorMultiply { multipliers }, index @ 0..=2) => {
                multipliers[usize::from(index)] = c.uint()?
            }
            (Node::Waveform { shape, .. }, 0) => *shape = c.u8()?,
            (Node::Waveform { waveform, .. }, 1) => *waveform = c.u8()?,
            (Node::Waveform { frequency, .. }, 3) => *frequency = c.u8()?.into(),
            (Node::Diamond(border), 0) | (Node::SquareGrid { border, .. }, 2) => {
                *border = c.uint()?
            }
            (Node::Voronoi { cell_x, cell_y, .. }, 0) => {
                *cell_x = c.u8()?.into();
                *cell_y = *cell_x;
            }
            (Node::Voronoi { .. }, 1) => voronoi_seed = c.u8()?.into(),
            (Node::Voronoi { .. }, 2) => voronoi_jitter = c.uint()?,
            (Node::Voronoi { output_type, .. }, 3) => *output_type = c.u8()?.into(),
            (
                Node::Voronoi {
                    distance_metric, ..
                },
                4,
            ) => *distance_metric = c.u8()?.into(),
            (Node::Voronoi { cell_x, .. }, 5) => *cell_x = c.u8()?.into(),
            (Node::Voronoi { cell_y, .. }, 6) => *cell_y = c.u8()?.into(),
            (Node::SquareGrid { rx, .. }, 0) => *rx = c.u8()?.into(),
            (Node::SquareGrid { ry, .. }, 1) => *ry = c.u8()?.into(),
            (Node::HslAdjust { hue, .. }, 0) => *hue = c.i16()?.into(),
            (Node::HslAdjust { sat, .. }, 1) => *sat = (i32::from(c.i8()?) << 12) / 100,
            (Node::HslAdjust { light, .. }, 2) => *light = (i32::from(c.i8()?) << 12) / 100,
            (Node::Sprite { id, .. } | Node::Texture(id), 0) => *id = Some(c.u16()?),
            (Node::PolarDistort { amplitude }, 0) => *amplitude = c.uint()? << 4,
            (Node::Tile { h, .. }, 0) => *h = c.u8()?.into(),
            (Node::Tile { v, .. }, 1) => *v = c.u8()?.into(),
            (Node::ColorReplace { tolerance, .. }, 0) => *tolerance = c.uint()?,
            (Node::ColorReplace { multipliers, .. }, index @ 1..=3) => {
                multipliers[usize::from(3 - index)] = c.uint()?
            }
            (Node::ColorReplace { target, .. }, 4) => {
                let packed = c.rgb()?;
                // Preserve the original red shift and the zero mask for blue.
                *target = [(packed & 0xFF0000) << 4, (packed >> 4) & 0xFF0, 0];
            }
            (Node::Binary { min, .. }, 0) => *min = c.uint()?,
            (Node::Binary { max, .. }, 1) => *max = c.uint()?,
            (Node::Stripes { .. }, 0) => stripe_count = c.u8()?.into(),
            (Node::Stripes { .. }, 1) => stripe_width = c.uint()?,
            (Node::Stripes { direction, .. }, 2) => *direction = c.u8()?,
            (Node::BarkPattern(op), _) => op.decode(opcode, c)?,
            (Node::Shapes(shapes), 0) => {
                *shapes = (0..c.u8()?)
                    .map(|_| Shape::decode(c))
                    .collect::<Option<_>>()?
            }
            (Node::Range { min, .. }, 0) => *min = c.uint()?,
            (Node::Range { .. }, 1) => range_max = c.uint()?,
            (Node::Mandelbrot { zoom, .. }, 0) => *zoom = c.uint()?,
            (Node::Mandelbrot { iterations, .. }, 1) => *iterations = c.uint()?,
            (Node::Mandelbrot { offset_x, .. }, 2) => *offset_x = c.uint()?,
            (Node::Mandelbrot { offset_y, .. }, 3) => *offset_y = c.uint()?,
            (Node::BumpMap { strength, .. }, 0) => *strength = c.uint()?,
            (Node::BumpMap { .. }, 1) => bump_azimuth = c.uint()?,
            (Node::BumpMap { .. }, 2) => bump_elevation = c.uint()?,
            (Node::NormalMap { strength, .. }, 0) => *strength = c.uint()?,
            (Node::NormalMap { biased, .. }, 1) => *biased = c.u8()? == 1,
            (Node::Perlin { normalize, .. }, 0) => *normalize = c.u8()? == 1,
            (Node::Perlin { octaves, .. }, 1) => *octaves = c.u8()?.into(),
            (
                Node::Perlin {
                    octaves,
                    amplitudes,
                    ..
                },
                2,
            ) => {
                perlin_persistence = c.i16()?.into();
                if perlin_persistence < 0 {
                    *amplitudes = (0..*octaves).map(|_| c.i16()).collect::<Option<_>>()?;
                }
            }
            (Node::Perlin { freq_x, freq_y, .. }, 3) => {
                *freq_x = c.u8()?.into();
                *freq_y = *freq_x;
            }
            (Node::Perlin { .. }, 4) => perlin_seed = c.u8()?.into(),
            (Node::Perlin { freq_x, .. }, 5) => *freq_x = c.u8()?.into(),
            (Node::Perlin { freq_y, .. }, 6) => *freq_y = c.u8()?.into(),
            (Node::Emboss(strength), 0) => *strength = c.uint()?,
            (Node::WaveInterference(op), _) => op.decode(opcode, c)?,
            (Node::LineScatter(op), _) => op.decode(opcode, c)?,
            _ => {}
        }
    }
    match &mut node {
        Node::Curve(table) => *table = curve_table(curve_mode, &markers)?,
        Node::ColorGradient { colors } if colors.is_empty() => {
            *colors = gradient_colors(COLOR_GRADIENT_PRESETS[1])
        }
        Node::Range { min, span } => *span = range_max - *min,
        Node::Stripes { starts, ends, .. } => {
            (*starts, *ends) = stripes(stripe_count, stripe_width)
        }
        Node::Voronoi {
            permutation,
            offsets,
            ..
        } => {
            *permutation = permutation_table(voronoi_seed);
            *offsets = voronoi_offsets(voronoi_jitter, voronoi_seed);
        }
        Node::BumpMap { strength, .. } => {
            node = Node::bump_map(*strength, bump_azimuth, bump_elevation)
        }
        Node::Perlin {
            normalize,
            octaves,
            amplitudes,
            freq_x,
            freq_y,
            ..
        } => {
            node = Node::perlin(
                *normalize,
                *octaves,
                perlin_persistence,
                std::mem::take(amplitudes),
                *freq_x,
                *freq_y,
                perlin_seed,
            );
        }
        _ => {}
    }
    let inputs = (0..ARITY[usize::from(kind)])
        .map(|_| c.u8().map(usize::from))
        .collect::<Option<_>>()?;
    Some(Op { node, mono, inputs })
}

fn unpack_rgb(packed: i32) -> [i32; 3] {
    [
        (packed >> 12) & 0xFF0,
        (packed >> 4) & 0xFF0,
        (packed & 255) << 4,
    ]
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
    a.wrapping_mul(b) >> 12
}
fn div(a: i32, b: i32) -> i32 {
    if b == 0 {
        ONE
    } else {
        (a << 12).wrapping_div(b)
    }
}

/// `TextureOpCombine`'s function table.
fn blend(func: u8, a: i32, b: i32) -> i32 {
    match func {
        1 => a.wrapping_add(b),
        2 => a.wrapping_sub(b),
        3 => mul(a, b),
        4 => div(a, b),
        5 => ONE.wrapping_sub(mul(ONE.wrapping_sub(a), ONE.wrapping_sub(b))),
        6 => {
            if b < ONE / 2 {
                a.wrapping_mul(b) >> 11
            } else {
                ONE - (ONE.wrapping_sub(a).wrapping_mul(ONE.wrapping_sub(b)) >> 11)
            }
        }
        7 => {
            if a == ONE {
                ONE
            } else {
                div(b, ONE.wrapping_sub(a))
            }
        }
        8 => {
            if a == 0 {
                0
            } else {
                ONE.wrapping_sub(div(ONE.wrapping_sub(b), a))
            }
        }
        9 => a.min(b),
        10 => a.max(b),
        11 => a.max(b).wrapping_sub(a.min(b)),
        12 => a.wrapping_add(b).wrapping_sub(a.wrapping_mul(b) >> 11),
        _ => 0,
    }
}

/// `Texture.widthFractions[row]` / `heightFractions[row]`.
fn fractions(size: usize) -> Vec<i32> {
    (0..size)
        .map(|i| (i as i32) << 12)
        .map(|v| v / size as i32)
        .collect()
}

struct Evaluator<'a> {
    cache: Option<&'a DiskCache>,
    loaded_reference: bool,
    low_detail: bool,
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
        let mut pixels: Vec<[i32; 3]> = match &op.node {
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
                    std::array::from_fn(|c| {
                        min.wrapping_add(mul(Self::px(children, 0, i, c), *span))
                    })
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
                if border == 2048 {
                    return None;
                }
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
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n, i / n);
                        let src_x = if tile_width == 0 {
                            0
                        } else {
                            x % tile_width * n / tile_width
                        };
                        let src_y = if tile_height == 0 {
                            0
                        } else {
                            y % tile_height * n / tile_height
                        };
                        children[0][src_y * n + src_x]
                    })
                    .collect()
            }
            Node::Interpolate => (0..n * n)
                .map(|i| {
                    let mask = Self::px(children, 2, i, 0);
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
                let mut output = [0; 3];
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
                    let mut h = if delta > 0 {
                        let dg = (max - g << 12) / delta;
                        let dr = (max - r << 12) / delta;
                        let db = (max - b << 12) / delta;
                        let hue = if r == max {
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
                        hue / 6
                    } else {
                        0
                    };
                    let mut l = (min + max) / 2;
                    let mut s = if l > 0 && l < ONE {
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
                        output = [l; 3];
                        pixels.push(output);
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
                    output = match sector {
                        0 => [q, ascending, p],
                        1 => [descending, q, p],
                        2 => [p, q, ascending],
                        3 => [p, descending, q],
                        4 => [ascending, p, q],
                        5 => [q, p, descending],
                        _ => output,
                    };
                    pixels.push(output);
                }
                pixels
            }
            Node::Texture(None) | Node::Sprite { id: None, .. } => vec![[0; 3]; n * n],
            Node::Texture(Some(id)) => {
                let cache = self.cache?;
                let metadata = cache.read_data(26, 0).ok();
                let size = if self.low_detail || force_low_detail(metadata.as_deref(), *id) {
                    64
                } else {
                    128
                };
                let pixels = render(
                    cache,
                    *id,
                    size,
                    self.low_detail,
                    PixelMode::Reference,
                    self.stack,
                )?;
                self.loaded_reference = true;
                (0..n * n)
                    .map(|i| {
                        let src = ((i / n) * size / n) * size + (i % n) * size / n;
                        std::array::from_fn(|c| i32::from(pixels[src * 4 + c]) << 4)
                    })
                    .collect()
            }
            Node::Sprite {
                id: Some(id),
                tiled,
            } => {
                let pack = self.cache?.sprite_pack(*id).ok()??;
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
                            // TextureOpTiledSprite uses height, not width, as the stride.
                            let source = (y % h) * h + x % w;
                            (source % w, source / w)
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
                    [hash_noise(y, x) % 4096; 3]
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
            Node::Kaleidoscope => {
                let mut mapped = (0, 0);
                (0..n * n)
                    .map(|i| {
                        let (col, row) = (i % n, i / n);
                        if let Some(next) = polar_sector(col, row, n, &self.width_fractions) {
                            mapped = next;
                        }
                        children[0][mapped.1 * n + mapped.0]
                    })
                    .collect()
            }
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
            Node::Brickwork(op) => op.draw(&self.width_fractions)?,
            Node::BarkPattern(op) => op.draw(n)?,
            Node::Shapes(shapes) => shapes::rasterize(shapes, n, op.mono),
            Node::Mandelbrot {
                zoom,
                iterations,
                offset_x,
                offset_y,
            } => {
                if *zoom == 0 {
                    return None;
                }
                (0..n * n)
                    .map(|i| {
                        let cx = *offset_x + (self.width_fractions[i % n] << 12) / zoom;
                        let cy = *offset_y + (self.height_fractions[i / n] << 12) / zoom;
                        let (mut x, mut y) = (cx, cy);
                        let (mut xx, mut yy) = (mul(x, x), mul(y, y));
                        let mut count = 0;
                        while xx + yy < 16384 && count < *iterations {
                            y = mul(x, y) * 2 + cy;
                            x = xx + cx - yy;
                            xx = mul(x, x);
                            yy = mul(y, y);
                            count += 1;
                        }
                        [if count >= *iterations - 1 {
                            0
                        } else {
                            (count << 12) / iterations
                        }; 3]
                    })
                    .collect()
            }
            Node::NormalMap { strength, biased } => (0..n * n)
                .map(|i| {
                    let (dx, dy, magnitude) = height_normal(&children[0], n, i, *strength);
                    let normal = if magnitude == 0 {
                        [0; 3]
                    } else {
                        [dx / magnitude, dy / magnitude, (ONE << 12) / magnitude]
                    };
                    if *biased {
                        normal.map(|v| (v >> 1) + 2048)
                    } else {
                        normal
                    }
                })
                .collect(),
            Node::Emboss(strength) => (0..n * n)
                .map(|i| {
                    let (_, _, magnitude) = height_normal(&children[0], n, i, *strength);
                    [ONE - if magnitude == 0 {
                        0
                    } else {
                        (ONE << 12) / magnitude
                    }; 3]
                })
                .collect(),
            Node::WaveInterference(op) => op.draw(&self.width_fractions, &self.cosine)?,
            Node::LineScatter(op) => op.draw(n, &self.sine, &self.cosine),
        };
        if op.mono {
            for pixel in &mut pixels {
                *pixel = [pixel[0]; 3];
            }
        }
        Some(Arc::new(pixels))
    }
}

fn height_normal(height: &[[i32; 3]], n: usize, i: usize, strength: i32) -> (i32, i32, i32) {
    let (x, y) = (i % n, i / n);
    let mask = n - 1;
    let dx = (height[y * n + ((x + 1) & mask)][0] - height[y * n + ((x + mask) & mask)][0])
        .wrapping_mul(strength);
    let dy = (height[((y + 1) & mask) * n + x][0] - height[((y + mask) & mask) * n + x][0])
        .wrapping_mul(strength);
    let (nx, ny) = (dx >> 12, dy >> 12);
    let square = mul(nx, nx) + mul(ny, ny) + ONE;
    let magnitude = (f64::from(square as f32 / 4096.0).sqrt() * 4096.0) as i32;
    (dx, dy, magnitude)
}

fn force_low_detail(metadata: Option<&[u8]>, id: u16) -> bool {
    let Some(metadata) = metadata else {
        return false;
    };
    let Some(header) = metadata.first_chunk::<2>() else {
        return false;
    };
    let count = usize::from(u16::from_be_bytes(*header));
    let id = usize::from(id);
    let Some(present) = metadata.get(2..2 + count) else {
        return false;
    };
    if present.get(id) != Some(&1) {
        return false;
    }
    // Js5GlTextureProvider reads forceLowDetail after repeating and opaque.
    let defined = present.iter().filter(|&&flag| flag == 1).count();
    let ordinal = present[..id].iter().filter(|&&flag| flag == 1).count();
    metadata.get(2 + count + 2 * defined + ordinal) == Some(&1)
}

#[derive(Clone, Copy)]
enum PixelMode {
    /// GL upload: brightness 0.7, with alpha and the source row read right to left.
    Rgba,
    /// `TextureProvider.getPixels`: linear brightness, no flip or alpha graph.
    Reference,
}

fn render(
    cache: &DiskCache,
    id: u16,
    size: usize,
    low_detail: bool,
    mode: PixelMode,
    stack: &mut Vec<u16>,
) -> Option<Vec<u8>> {
    if stack.len() >= 32 || stack.contains(&id) {
        return None;
    }
    let graph = Graph::decode(&cache.read_data(9, id).ok()?)?;
    stack.push(id);
    let rgba = render_graph(Some(cache), &graph, size, low_detail, mode, stack);
    stack.pop();
    rgba
}

fn render_graph(
    cache: Option<&DiskCache>,
    graph: &Graph,
    size: usize,
    low_detail: bool,
    mode: PixelMode,
    stack: &mut Vec<u16>,
) -> Option<Vec<u8>> {
    let (sine, cosine) = sine_cosine();
    let fractions = fractions(size);
    let mut evaluator = Evaluator {
        cache,
        loaded_reference: false,
        low_detail,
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
    let alpha = match mode {
        PixelMode::Rgba => Some(evaluator.image(graph.alpha)?),
        PixelMode::Reference => None,
    };
    // TextureOpTexture calls generateArgbPixels, which leaves the Java
    // client's shared brightness table set to 1.0 for the parent graph.
    let map = if alpha.is_some() && !evaluator.loaded_reference {
        brightness_map()
    } else {
        std::array::from_fn(|i| i as u8)
    };
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let i = y * size + if alpha.is_some() { size - 1 - x } else { x };
            let dest = if graph.flags.transpose {
                x * size + y
            } else {
                y * size + x
            };
            let [r, g, b] = color[i].map(|v| map[(v >> 4).clamp(0, 255) as usize]);
            let a = match &alpha {
                Some(alpha) if r != 0 || g != 0 || b != 0 => (alpha[i][0] >> 4).clamp(0, 255) as u8,
                _ => 0,
            };
            out[4 * dest..4 * dest + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
    Some(out)
}

/// RGBA pixels for cache texture `id`, at the original 64 or 128 px size.
pub fn render_texture(cache: &DiskCache, id: u16, size: usize) -> Option<Vec<u8>> {
    render_texture_with_flags(cache, id, size).map(|(rgba, _)| rgba)
}

/// RGBA pixels and the sampler/combine flags from the same texture graph.
pub fn render_texture_with_flags(
    cache: &DiskCache,
    id: u16,
    size: usize,
) -> Option<(Vec<u8>, GlFlags)> {
    if !matches!(size, 64 | 128) {
        return None;
    }
    let graph = Graph::decode(&cache.read_data(9, id).ok()?)?;
    let rgba = render_graph(
        Some(cache),
        &graph,
        size,
        size == 64,
        PixelMode::Rgba,
        &mut vec![id],
    )?;
    Some((rgba, graph.flags))
}

/// The GL texture header flags (wrap mode, mirroring, scroll) for `id`.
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
        correction + (sample + ((sample as u32 >> 31) as i32)) % bound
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
            let y_pos = mul(scaled_y, scale);
            let scaled_freq_x = mul(freq_x, scale);
            let scaled_freq_y = mul(scale, freq_y);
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
                    mul(scale, raw_x),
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
            let scaled_freq_y = mul(scale, freq_y);
            let scaled_freq_x = mul(freq_x, scale);
            let y_pos = mul(scaled_y, scale);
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
                    mul(raw_x, scale),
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
            let y_pos = mul(scale, scaled_y);
            let cell_y = y_pos >> 12;
            let perm_y = i32::from(perm[(cell_y & 0xFF) as usize]);
            let scaled_freq_x = mul(freq_x, scale);
            let mut cell_y_next = cell_y + 1;
            let y_frac = y_pos & 0xFFF;
            let smooth_y = lookup[y_frac as usize];
            let scaled_freq_y = mul(freq_y, scale);
            if cell_y_next >= scaled_freq_y {
                cell_y_next = 0;
            }
            let perm_y_next = i32::from(perm[(cell_y_next & 0xFF) as usize]);
            let last = normalize && octave == count - 1;
            for col in 0..width_fractions.len().min(output.len()) {
                let raw_x = width_fractions[col] * freq_x;
                let noise = sample(
                    mul(scale, raw_x),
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
fn polar_sector(col: usize, row: usize, n: usize, fractions: &[i32]) -> Option<(usize, usize)> {
    const FRAC_PI_4: f64 = std::f64::consts::FRAC_PI_4;
    const FRAC_PI_2: f64 = std::f64::consts::FRAC_PI_2;
    const PI: f64 = std::f64::consts::PI;
    const THREE_FRAC_PI_4: f64 = 3.0 * FRAC_PI_4;
    let angle =
        f64::from(f64::from(fractions[col] - 2048).atan2(f64::from(fractions[row] - 2048)) as f32);
    let (c, r, n) = (col as i32, row as i32, n as i32);
    let (mx, my) = if (-PI..=-THREE_FRAC_PI_4).contains(&angle) {
        (c, r)
    } else if (-THREE_FRAC_PI_4..=-FRAC_PI_2).contains(&angle) {
        (r, c)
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
        return None;
    };
    Some(((mx & (n - 1)) as usize, (my & (n - 1)) as usize))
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
    &[
        [0, 2650, 2602, 2361],
        [2867, 2313, 1799, 1558],
        [3072, 2618, 1734, 1413],
        [3276, 2296, 1220, 947],
        [3481, 2072, 963, 722],
        [3686, 2730, 2152, 1766],
        [3891, 2232, 1060, 915],
        [4096, 1686, 1413, 1140],
    ],
    &[
        [0, 0, 0, 4096],
        [663, 0, 4096, 4096],
        [1363, 0, 4096, 0],
        [2048, 4096, 4096, 0],
        [2727, 4096, 0, 0],
        [3411, 4096, 0, 4096],
        [4096, 0, 0, 4096],
    ],
    &[
        [0, 0, 0, 0],
        [1843, 0, 0, 1493],
        [2457, 0, 0, 2939],
        [2781, 0, 1124, 3565],
        [3481, 546, 3084, 4031],
        [4096, 4096, 4096, 4096],
    ],
    &[
        [0, 80, 192, 321],
        [155, 321, 449, 562],
        [389, 578, 690, 803],
        [671, 947, 995, 1140],
        [897, 1285, 1397, 1509],
        [1175, 1525, 1429, 1413],
        [1368, 1734, 1461, 1333],
        [1507, 1413, 1525, 1702],
        [1736, 1108, 1590, 2056],
        [2088, 1766, 2056, 2666],
        [2355, 2409, 2586, 3276],
        [2691, 3116, 3148, 3228],
        [3031, 3806, 3710, 3196],
        [3522, 3437, 3421, 3019],
        [3727, 3116, 3148, 3228],
        [4096, 2377, 2505, 2746],
    ],
    &[
        [2048, 0, 4096, 0],
        [2867, 4096, 4096, 0],
        [3276, 4096, 4096, 0],
        [4096, 4096, 0, 0],
    ],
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

#[cfg(test)]
mod tests;
