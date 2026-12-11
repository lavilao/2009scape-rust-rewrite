//! Cache index 9 texture graphs (RT4 Texture.java, GlTexture.java and
//! TextureOp*.java). Fixed-point RGB uses 4096 = 1, as in the original.
//! Unsupported recipes deliberately return `None`; callers use the cache's
//! average material color for those faces rather than inventing a texture.

use crate::cache::DiskCache;
use crate::PacketReader;
use std::sync::Arc;

type Pixel = [i32; 3];
type Image = Arc<[Pixel]>;
const ONE: i32 = 4096;

#[derive(Clone, Copy)]
struct Stop(i32, Pixel);

#[derive(Clone)]
struct Op {
    kind: u8,
    a: i32,
    b: i32,
    tint: Pixel,
    mono: bool,
    stops: Vec<Stop>,
    inputs: Vec<usize>,
}

struct Graph {
    ops: Vec<Op>,
    color: usize,
    alpha: usize,
    transpose: bool,
}

fn u8(r: &mut PacketReader<'_>) -> Option<u8> {
    r.read_u8().ok()
}
fn u16(r: &mut PacketReader<'_>) -> Option<u16> {
    r.read_u16().ok()
}
fn rgb(r: &mut PacketReader<'_>) -> Option<Pixel> {
    Some([
        i32::from(u8(r)?) << 4,
        i32::from(u8(r)?) << 4,
        i32::from(u8(r)?) << 4,
    ])
}

impl Graph {
    fn decode(data: &[u8]) -> Option<Self> {
        let mut r = PacketReader::new(data);
        let count = usize::from(u8(&mut r)?);
        let mut ops = Vec::with_capacity(count);
        for _ in 0..count {
            u8(&mut r)?; // node number (RT4 reads and discards it)
            let kind = u8(&mut r)?;
            u8(&mut r)?; // scanline cache height
            let (arity, a, b, mono) = match kind {
                0 => (0, ONE, 0, true),
                1 => (0, 0, 0, false),
                2 | 3 => (0, 0, 0, true),
                5 => (1, 1, 1, false),
                6 | 30 => (1, 0, ONE, false),
                7 => (2, 6, 0, false),
                9 => (1, 1, 1, false),
                10 | 11 => (1, 0, 0, false),
                18 | 36 | 39 => (0, -1, 0, false),
                20 => (1, 4, 4, false),
                21 => (3, 0, 0, false),
                22 => (1, 0, 0, false),
                24 => (1, 0, 0, true),
                26 => (1, 0, ONE, true),
                _ => return None,
            };
            let mut op = Op {
                kind,
                a,
                b,
                tint: if kind == 11 { [ONE; 3] } else { [0; 3] },
                mono,
                stops: Vec::new(),
                inputs: Vec::with_capacity(arity),
            };
            for _ in 0..u8(&mut r)? {
                match (kind, u8(&mut r)?) {
                    (0, 0) => op.a = i32::from(u8(&mut r)?) * ONE / 255,
                    (1, 0) => op.tint = rgb(&mut r)?,
                    (18 | 36 | 39, 0) => op.a = i32::from(u16(&mut r)?),
                    (5 | 9 | 20, 0) => op.a = i32::from(u8(&mut r)?),
                    (5 | 9 | 20, 1) => op.b = i32::from(u8(&mut r)?),
                    (6 | 26 | 30, 0) => op.a = i32::from(u16(&mut r)?),
                    (6 | 26 | 30, 1) => op.b = i32::from(u16(&mut r)?),
                    (5 | 6 | 9 | 30, 2) | (7, 1) | (21 | 22, 0) => op.mono = u8(&mut r)? == 1,
                    (7, 0) => {
                        op.a = i32::from(u8(&mut r)?);
                        if !(1..=12).contains(&op.a) {
                            return None;
                        }
                    }
                    (10, 0) => {
                        // Preset 1 is the identity gradient. Other presets
                        // stay unsupported until their lookup tables are ported.
                        match u8(&mut r)? {
                            0 => {
                                for _ in 0..u8(&mut r)? {
                                    op.stops.push(Stop(i32::from(u16(&mut r)?), rgb(&mut r)?));
                                }
                            }
                            1 => op.stops = vec![Stop(0, [0; 3]), Stop(ONE, [ONE; 3])],
                            _ => return None,
                        }
                    }
                    (11, i @ 0..=2) => op.tint[usize::from(i)] = i32::from(u16(&mut r)?),
                    _ => return None,
                }
            }
            for _ in 0..arity {
                op.inputs.push(usize::from(u8(&mut r)?));
            }
            ops.push(op);
        }
        let color = usize::from(u8(&mut r)?);
        let alpha = usize::from(u8(&mut r)?);
        u8(&mut r)?; // GlTexture blur flag (software provider)
        let transpose = u8(&mut r)? == 1;
        if color >= count || alpha >= count {
            return None;
        }
        Some(Self {
            ops,
            color,
            alpha,
            transpose,
        })
    }
}

/// RGBA texture upload from the original cache and texture operators.
/// Only RT4's 64px or 128px texture sizes are supported.
pub fn render_texture(cache: &DiskCache, id: u16, size: usize) -> Option<Vec<u8>> {
    if !matches!(size, 64 | 128) {
        return None;
    }
    render(cache, id, size, &mut Vec::new())
}

fn render(cache: &DiskCache, id: u16, size: usize, stack: &mut Vec<u16>) -> Option<Vec<u8>> {
    if stack.len() >= 12 || stack.contains(&id) {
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
    let mut evaluator = Evaluator {
        cache,
        graph,
        size,
        stack,
        images: vec![None; graph.ops.len()],
        busy: vec![false; graph.ops.len()],
    };
    let color = evaluator.node(graph.color)?;
    let alpha = evaluator.node(graph.alpha)?;
    let mut out = vec![0; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            // Texture.generateRgbaBytes reads each source row right-to-left.
            let i = y * size + (size - 1 - x);
            let dest = if graph.transpose {
                x * size + y
            } else {
                y * size + x
            };
            let chan = |p: i32| (p >> 4).clamp(0, 255) as u8;
            let [r, g, b] = color[i].map(chan);
            let a = if r == 0 && g == 0 && b == 0 {
                0
            } else {
                chan(alpha[i][0])
            };
            out[4 * dest..4 * dest + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
    Some(out)
}

struct Evaluator<'a> {
    cache: &'a DiskCache,
    graph: &'a Graph,
    size: usize,
    stack: &'a mut Vec<u16>,
    images: Vec<Option<Image>>,
    busy: Vec<bool>,
}

impl Evaluator<'_> {
    fn node(&mut self, index: usize) -> Option<Image> {
        if let Some(image) = self.images.get(index)?.as_ref() {
            return Some(image.clone());
        }
        let busy = self.busy.get_mut(index)?;
        if std::mem::replace(busy, true) {
            return None;
        }
        let op = self.graph.ops.get(index)?.clone();
        let children = op
            .inputs
            .iter()
            .map(|&i| self.node(i))
            .collect::<Option<Vec<_>>>()?;
        let result = self.draw(&op, &children)?;
        self.busy[index] = false;
        self.images[index] = Some(Arc::clone(&result));
        Some(result)
    }

    fn draw(&mut self, op: &Op, children: &[Image]) -> Option<Image> {
        let n = self.size;
        if matches!(op.kind, 18 | 39) {
            let pack = self.cache.sprite_pack(u16::try_from(op.a).ok()?).ok()??;
            let sprite = pack.children.first()?;
            let (w, h) = (usize::from(pack.max_width), usize::from(pack.max_height));
            let (sw, sh) = (usize::from(sprite.width), usize::from(sprite.height));
            let (ox, oy) = (usize::from(sprite.offset_x), usize::from(sprite.offset_y));
            if w == 0 || h == 0 || sw == 0 || sh == 0 {
                return None;
            }
            return Some(
                (0..n * n)
                    .map(|i| {
                        let (x, y) = (i % n, i / n);
                        let (sx, sy) = if op.kind == 18 {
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
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
        if op.kind == 36 {
            let rgba = render(self.cache, u16::try_from(op.a).ok()?, n, self.stack)?;
            return Some(
                rgba.chunks_exact(4)
                    .map(|p| {
                        [
                            i32::from(p[0]) << 4,
                            i32::from(p[1]) << 4,
                            i32::from(p[2]) << 4,
                        ]
                    })
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
        if op.kind == 5 {
            // Two wrapping box passes, the same fixed-point divisor as RT4.
            if op.a > 16 || op.b > 16 {
                return None;
            }
            let width = n as i32;
            let mut pass = children[0].to_vec();
            for (axis, radius) in [op.a, op.b].into_iter().enumerate() {
                let factor = 65536 / (2 * radius + 1);
                let src = pass;
                pass = (0..n * n)
                    .map(|i| {
                        let (x, y) = ((i % n) as i32, (i / n) as i32);
                        let mut sum = [0; 3];
                        for off in -radius..=radius {
                            let (xx, yy) = if axis == 0 {
                                ((x + off).rem_euclid(width), y)
                            } else {
                                (x, (y + off).rem_euclid(width))
                            };
                            let p = src[(yy * width + xx) as usize];
                            for c in 0..3 {
                                sum[c] += p[if op.mono { 0 } else { c }].clamp(-65536, 65536);
                            }
                        }
                        sum.map(|v| ((i64::from(v) * i64::from(factor)) >> 16) as i32)
                    })
                    .collect();
            }
            return Some(pass.into());
        }
        if op.kind == 10 && op.stops.len() < 2 {
            return None;
        }
        if op.kind == 20 && (op.a <= 0 || op.b <= 0) {
            return None;
        }
        let pixels = (0..n * n)
            .map(|i| {
                let (x, y) = (i % n, i / n);
                let px = |src: usize, channel: usize| {
                    children[src][i][if op.mono { 0 } else { channel }]
                };
                match op.kind {
                    0 => [op.a; 3],
                    1 => op.tint,
                    2 => [(x * ONE as usize / n) as i32; 3],
                    3 => [(y * ONE as usize / n) as i32; 3],
                    6 => std::array::from_fn(|c| px(0, c).max(op.a).min(op.b)),
                    7 => std::array::from_fn(|c| blend(op.a, px(0, c), px(1, c))),
                    9 => {
                        let xx = if op.a == 1 { n - 1 - x } else { x };
                        let yy = if op.b == 1 { n - 1 - y } else { y };
                        let p = children[0][yy * n + xx];
                        if op.mono {
                            [p[0]; 3]
                        } else {
                            p
                        }
                    }
                    10 => gradient(&op.stops, children[0][i][0]),
                    11 => {
                        let [r, g, b] = children[0][i];
                        if r == g && g == b {
                            std::array::from_fn(|c| mul(r, op.tint[c]))
                        } else {
                            op.tint
                        }
                    }
                    20 => {
                        let repeat = |p, count| {
                            let span = n / count as usize;
                            if span == 0 {
                                0
                            } else {
                                (p % span) * n / span
                            }
                        };
                        children[0][repeat(y, op.b) * n + repeat(x, op.a)]
                    }
                    21 => std::array::from_fn(|c| {
                        let w = children[2][i][0];
                        mul(w, px(0, c)) + mul(ONE - w, px(1, c))
                    }),
                    22 => std::array::from_fn(|c| ONE - px(0, c)),
                    24 => {
                        let [r, g, b] = children[0][i];
                        [(r + g + b) / 3; 3]
                    }
                    26 => {
                        [if (op.a..=op.b).contains(&px(0, 0)) {
                            ONE
                        } else {
                            0
                        }; 3]
                    }
                    30 => std::array::from_fn(|c| op.a + mul(px(0, c), op.b - op.a)),
                    _ => unreachable!("parser only accepts implemented operations"),
                }
            })
            .collect::<Vec<_>>();
        Some(pixels.into())
    }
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
fn blend(mode: i32, a: i32, b: i32) -> i32 {
    // TextureOpCombine mode table.
    match mode {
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
fn gradient(stops: &[Stop], value: i32) -> Pixel {
    let value = (value >> 4).clamp(0, 256) << 4;
    let start = stops[0];
    for pair in stops.windows(2) {
        let [Stop(l, a), Stop(r, b)] = [pair[0], pair[1]];
        if value < l {
            return start.1;
        }
        if value <= r && l < r {
            let w = div(value - l, r - l);
            return std::array::from_fn(|c| mul(ONE - w, a[c]) + mul(w, b[c]));
        }
    }
    stops.last().unwrap().1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_sprite_recipe_resolves_its_color_and_alpha_nodes() {
        // Cache texture 6 (Lumbridge brick), original node bytes.
        let bytes = [
            2, 0, 39, 1, 1, 0, 1, 197, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1, 0, 0, 0, 34, 0,
        ];
        let graph = Graph::decode(&bytes).unwrap();
        assert_eq!(graph.ops[graph.color].a, 453);
        assert_eq!(graph.ops[graph.alpha].a, ONE);
        assert!(!graph.transpose);
    }
    #[test]
    fn truncated_and_unknown_recipes_are_not_fabricated() {
        assert!(Graph::decode(&[2, 0, 39, 1, 1, 0]).is_none());
        assert!(Graph::decode(&[1, 0, 255, 1, 0, 0, 0, 0, 0]).is_none());
    }
}
