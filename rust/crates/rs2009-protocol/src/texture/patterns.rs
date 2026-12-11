//! Procedural texture operators that build or draw a whole image.

use super::{Cur, JavaRandom, ONE};

#[derive(Clone)]
pub(super) struct Brickwork {
    columns: i32,
    rows: i32,
    column_jitter: i32,
    row_jitter: i32,
    column_offset: i32,
    scroll_y: i32,
    mortar: i32,
    variation: i32,
}

impl Default for Brickwork {
    fn default() -> Self {
        Self {
            columns: 4,
            rows: 8,
            column_jitter: 409,
            row_jitter: 204,
            column_offset: 1024,
            scroll_y: 0,
            mortar: 81,
            variation: 1024,
        }
    }
}

impl Brickwork {
    pub(super) fn decode(&mut self, opcode: u8, c: &mut Cur<'_>) -> Option<()> {
        match opcode {
            0 => self.columns = c.u8()?.into(),
            1 => self.rows = c.u8()?.into(),
            2 => self.column_jitter = c.uint()?,
            3 => self.row_jitter = c.uint()?,
            4 => self.column_offset = c.uint()?,
            5 => self.scroll_y = c.uint()?,
            6 => self.mortar = c.uint()?,
            7 => self.variation = c.uint()?,
            _ => {}
        }
        Some(())
    }

    pub(super) fn draw(&self, fractions: &[i32]) -> Option<Vec<[i32; 3]>> {
        if self.rows == 0 || self.columns == 0 {
            return None;
        }
        let mut rng = JavaRandom::new(self.rows);
        let row_height = ONE / self.rows;
        let col_width = ONE / self.columns;
        let mortar = self.mortar / 2;
        let mut row_starts = vec![0];
        let mut columns = Vec::with_capacity(self.rows as usize);
        for r in 0..self.rows {
            if r > 0 {
                let jitter = (rng.next_int_bound(ONE) - 2048) * self.row_jitter >> 12;
                row_starts.push(
                    row_starts[r as usize - 1] + row_height + (jitter * (row_height / 2) >> 12),
                );
            }
            let (mut starts, mut values) = (vec![0], Vec::with_capacity(self.columns as usize));
            for col in 0..self.columns {
                if col > 0 {
                    let jitter = (rng.next_int_bound(ONE) - 2048) * self.column_jitter >> 12;
                    starts.push(
                        starts[col as usize - 1] + col_width + (jitter * (col_width / 2) >> 12),
                    );
                }
                values.push(
                    ONE - if self.variation == 0 {
                        0
                    } else {
                        rng.next_int_bound(self.variation)
                    },
                );
            }
            starts.push(ONE);
            columns.push((starts, values));
        }
        row_starts.push(ONE);
        let wrap = |x: i32| {
            if x > 0 {
                (x - 1) % ONE + 1
            } else {
                x.rem_euclid(ONE)
            }
        };
        // Select the first boundary beyond the coordinate (not a binary search:
        // with sufficiently large jitter, the generated boundaries can cross).
        let cell = |bounds: &[i32], v| {
            bounds[1..bounds.len() - 1]
                .iter()
                .take_while(|&&p| v >= p)
                .count()
        };
        let n = fractions.len();
        let mut pixels = vec![[0; 3]; n * n];
        for (&y, out) in fractions.iter().zip(pixels.chunks_exact_mut(n)) {
            let y = wrap(y + self.scroll_y);
            let row = cell(&row_starts, y);
            if row_starts[row] + mortar < y && y < row_starts[row + 1] - mortar {
                let offset = if row % 2 == 1 {
                    self.column_offset
                } else {
                    -self.column_offset
                };
                let (starts, values) = &columns[row];
                for (&x, dst) in fractions.iter().zip(out) {
                    let x = wrap(x + (col_width * offset >> 12));
                    let col = cell(starts, x);
                    if starts[col] + mortar < x && x < starts[col + 1] - mortar {
                        *dst = [values[col]; 3];
                    }
                }
            }
        }
        Some(pixels)
    }
}

#[derive(Clone)]
pub(super) struct BarkPattern {
    seed: i32,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    roundness: i32,
    min_corner_fade: bool,
    roundness_variation: i32,
    brightness_variation: i32,
}

impl Default for BarkPattern {
    fn default() -> Self {
        Self {
            seed: 0,
            min_width: 1024,
            max_width: 2048,
            min_height: 409,
            max_height: 819,
            roundness: 1024,
            min_corner_fade: false,
            roundness_variation: 1024,
            brightness_variation: 1024,
        }
    }
}

#[derive(Clone, Copy)]
struct Band {
    start: i32,
    end: i32,
    height: i32,
}

impl Band {
    fn contains(self, x: i32) -> bool {
        self.start <= x && x <= self.end
    }
}

impl BarkPattern {
    pub(super) fn decode(&mut self, opcode: u8, c: &mut Cur<'_>) -> Option<()> {
        match opcode {
            0 => self.seed = c.u8()?.into(),
            1 => self.min_width = c.uint()?,
            2 => self.max_width = c.uint()?,
            3 => self.min_height = c.uint()?,
            4 => self.max_height = c.uint()?,
            5 => self.roundness = c.uint()?,
            6 => self.min_corner_fade = c.u8()? != 0,
            7 => self.roundness_variation = c.uint()?,
            8 => self.brightness_variation = c.uint()?,
            _ => {}
        }
        Some(())
    }

    pub(super) fn draw(&self, size: usize) -> Option<Vec<[i32; 3]>> {
        let n = size as i32;
        let mut pixels = vec![[0; 3]; size * size];
        let min_w = n * self.min_width >> 12;
        let max_w = n * self.max_width >> 12;
        let min_h = n * self.min_height >> 12;
        let max_h = n * self.max_height >> 12;
        if max_h <= 1 {
            return Some(pixels);
        }
        if min_w == 0 || max_w <= min_w || max_h <= min_h {
            return None;
        }
        let mut rng = JavaRandom::new(self.seed);
        let corner = (n / 8) * self.roundness >> 12;
        let mut prev = Vec::<Band>::new();
        let mut current = Vec::new();
        let (mut previous_offset, mut offset, mut prev_index) = (0, 0, 0);
        // A row of branches can wind around the left edge of the texture.
        // Keep each row's offset separately so the overlapping bands line up.
        let wrap = |x| {
            if x < 0 {
                x + n
            } else if x > n {
                x - n
            } else {
                x
            }
        };
        // The lowest band usually advances every pass; cap the number of
        // passes so corrupt inputs cannot stall texture generation.
        for _ in 0..=size * 4 {
            let mut x = 0;
            let mut last_row = true;
            let delta = offset - previous_offset;
            while x < n {
                let width = min_w + rng.next_int_bound(max_w - min_w);
                let mut height = min_h + rng.next_int_bound(max_h - min_h);
                let end = (x + width).min(n);
                let mut y = 0;
                if !prev.is_empty() {
                    let wrapped_end = wrap(delta + end);
                    let len = prev.len();
                    let span =
                        (0..len).find(|j| prev[(prev_index + j) % len].contains(wrapped_end))?;
                    y = (0..=span)
                        .map(|j| prev[(prev_index + j) % len].height)
                        .max()?;
                    if span != 0 {
                        let wrapped_start = wrap(delta + x);
                        for j in 0..=span {
                            let band = prev[(prev_index + j) % len];
                            if band.height != y {
                                let (start, end) = if wrapped_end > wrapped_start {
                                    (wrapped_start.max(band.start), wrapped_end.min(band.end))
                                } else if band.start == 0 {
                                    (0, wrapped_end.min(band.end))
                                } else {
                                    (wrapped_start.max(band.start), n)
                                };
                                self.branch(
                                    &mut pixels,
                                    n,
                                    &mut rng,
                                    corner,
                                    band.height,
                                    previous_offset + start,
                                    end - start,
                                    y - band.height,
                                );
                            }
                        }
                    }
                    prev_index = (prev_index + span) % len;
                }
                if y + height <= n {
                    last_row = false;
                } else {
                    height = n - y;
                }
                self.branch(
                    &mut pixels,
                    n,
                    &mut rng,
                    corner,
                    y,
                    offset + x,
                    end - x,
                    height,
                );
                current.push(Band {
                    start: x,
                    end,
                    height: y + height,
                });
                x = end;
            }
            if last_row {
                return Some(pixels);
            }
            previous_offset = offset;
            offset = rng.next_int_bound(n);
            let start = wrap(offset - previous_offset);
            prev_index = current.iter().position(|band| band.contains(start))?;
            std::mem::swap(&mut prev, &mut current);
            current.clear();
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn branch(
        &self,
        pixels: &mut [[i32; 3]],
        n: i32,
        rng: &mut JavaRandom,
        corner_size: i32,
        y: i32,
        x: i32,
        width: i32,
        height: i32,
    ) {
        let brightness = ONE - rng.next_int_bound(self.brightness_variation);
        let corner = corner_size - rng.next_int_bound(self.roundness_variation * corner_size >> 12);
        if width <= 0 || height <= 0 {
            return;
        }
        let (cw, ch) = ((width / 2).min(corner), (height / 2).min(corner));
        for row in 0..height {
            let row_edge = row.min(height - 1 - row);
            let fade = if row_edge < ch {
                row_edge * brightness / ch
            } else {
                brightness
            };
            for col in 0..width {
                let col_edge = col.min(width - 1 - col);
                let value = if col_edge >= cw {
                    fade
                } else {
                    let col_fade = col_edge * brightness / cw;
                    if row_edge >= ch {
                        col_fade
                    } else if self.min_corner_fade {
                        fade.min(col_fade)
                    } else {
                        col_fade * fade >> 12
                    }
                };
                let dst = ((row + y) * n + ((x + col) & (n - 1))) as usize;
                pixels[dst] = [value; 3];
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct WaveInterference {
    offsets: [i32; 4],
    frequency: i32,
    amplitude: i32,
    divisor: i32,
}

impl Default for WaveInterference {
    fn default() -> Self {
        Self {
            offsets: [2048, 0, 0, 2048],
            frequency: 12288,
            amplitude: ONE,
            divisor: 8192,
        }
    }
}

impl WaveInterference {
    pub(super) fn decode(&mut self, opcode: u8, c: &mut Cur<'_>) -> Option<()> {
        match opcode {
            0..=3 => self.offsets[usize::from(opcode)] = c.uint()?,
            4 => self.frequency = c.uint()?,
            5 => self.amplitude = c.uint()?,
            6 => self.divisor = c.uint()?,
            _ => {}
        }
        Some(())
    }

    pub(super) fn draw(&self, fractions: &[i32], cosine: &[i32; 256]) -> Option<Vec<[i32; 3]>> {
        if self.frequency == 0 || self.divisor == 0 {
            return None;
        }
        let wrap = |p| {
            if p < -2048 {
                p + ONE
            } else if p > 2048 {
                p - ONE
            } else {
                p
            }
        };
        let inside = |phase: i32, coord| {
            let phase = phase.wrapping_mul(self.frequency) >> 12;
            let cos = cosine[((phase * 255 >> 12) & 255) as usize];
            let scaled = (cos << 12) / self.frequency;
            let bound = ((scaled << 12) / self.divisor).wrapping_mul(self.amplitude) >> 12;
            -bound < coord && coord < bound
        };
        let n = fractions.len();
        Some(
            (0..n * n)
                .map(|i| {
                    let x = fractions[i % n] - 2048;
                    let y = fractions[i / n] - 2048;
                    let [x1, y1, x2, y2] = [
                        x + self.offsets[0],
                        y + self.offsets[1],
                        x + self.offsets[2],
                        y + self.offsets[3],
                    ]
                    .map(wrap);
                    [if inside(y1 - x1, y1 + x1) || inside(x2 + y2, y2 - x2) {
                        ONE
                    } else {
                        0
                    }; 3]
                })
                .collect(),
        )
    }
}

#[derive(Clone)]
pub(super) struct LineScatter {
    seed: i32,
    count: i32,
    length: i32,
    angle: i32,
    spread: i32,
}

impl Default for LineScatter {
    fn default() -> Self {
        Self {
            seed: 0,
            count: 2000,
            length: 16,
            angle: 0,
            spread: ONE,
        }
    }
}

impl LineScatter {
    pub(super) fn decode(&mut self, opcode: u8, c: &mut Cur<'_>) -> Option<()> {
        match opcode {
            0 => self.seed = c.u8()?.into(),
            1 => self.count = c.uint()?,
            2 => self.length = c.u8()?.into(),
            3 => self.angle = c.uint()?,
            4 => self.spread = c.uint()?,
            _ => {}
        }
        Some(())
    }

    pub(super) fn draw(&self, n: usize, sine: &[i32; 256], cosine: &[i32; 256]) -> Vec<[i32; 3]> {
        let mut output = vec![[0; 3]; n * n];
        let mut rng = JavaRandom::new(self.seed);
        for _ in 0..self.count {
            let angle = self.angle + rng.next_int_bound(self.spread) - (self.spread >> 1);
            let trig = ((angle >> 4) & 255) as usize;
            let mut x0 = rng.next_int_bound(n as i32);
            let mut y0 = rng.next_int_bound(n as i32);
            let mut x1 = x0 + (self.length * cosine[trig] >> 12);
            let mut y1 = y0 + (self.length * sine[trig] >> 12);
            if x0 == x1 && y0 == y1 {
                continue;
            }
            let steep = (y1 - y0).abs() > (x1 - x0).abs();
            if steep {
                std::mem::swap(&mut x0, &mut y0);
                std::mem::swap(&mut x1, &mut y1);
            }
            if x0 > x1 {
                std::mem::swap(&mut x0, &mut x1);
                std::mem::swap(&mut y0, &mut y1);
            }
            let dx = x1 - x0;
            let dy = (y1 - y0).abs();
            let ystep = if y1 <= y0 { -1 } else { 1 };
            let mut error = -dx / 2;
            let base = 2048 - (rng.next_int_bound(ONE) >> 2);
            let intensity_step = 2048 / dx;
            let mut y = y0;
            for x in x0..x1 {
                let mx = x as usize & (n - 1);
                let my = y as usize & (n - 1);
                // The original scatter raster writes x as the row on shallow lines.
                let dst = if steep { my * n + mx } else { mx * n + my };
                output[dst] = [base + intensity_step * (x - x0); 3];
                error += dy;
                if error > 0 {
                    error -= dx;
                    y += ystep;
                }
            }
        }
        output
    }
}
