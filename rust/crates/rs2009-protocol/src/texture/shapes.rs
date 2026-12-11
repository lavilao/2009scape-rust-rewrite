//! The fixed-point canvas used by RT4's TextureOpShapeRasterizer (opcode 29).

use super::{unpack_rgb, Cur};

type Point = [i32; 2];

#[derive(Clone)]
pub(super) enum Shape {
    Line([Point; 2], i32),
    Bezier([Point; 4], i32),
    Rectangle([Point; 2], Paint),
    Ellipse([Point; 2], Paint),
}

#[derive(Clone, Copy)]
pub(super) struct Paint {
    fill: i32,
    outline: i32,
    width: i32,
}

impl Shape {
    pub(super) fn decode(c: &mut Cur<'_>) -> Option<Self> {
        fn points<const N: usize>(c: &mut Cur<'_>) -> Option<[Point; N]> {
            let mut points = [[0; 2]; N];
            for p in &mut points {
                *p = [c.i16()?.into(), c.i16()?.into()];
            }
            Some(points)
        }
        let kind = c.u8()?;
        Some(match kind {
            0 => {
                let (points, color) = (points(c)?, c.rgb()?);
                c.u8()?; // the line primitives ignore the recorded stroke width
                Self::Line(points, color)
            }
            1 => {
                let (points, color) = (points(c)?, c.rgb()?);
                c.u8()?;
                Self::Bezier(points, color)
            }
            2 | 3 => {
                let points = points(c)?;
                let paint = Paint {
                    fill: c.rgb()?,
                    outline: c.rgb()?,
                    width: c.u8()?.into(),
                };
                if kind == 2 {
                    Self::Rectangle(points, paint)
                } else {
                    Self::Ellipse(points, paint)
                }
            }
            _ => return None,
        })
    }
}

pub(super) fn rasterize(shapes: &[Shape], size: usize, mono: bool) -> Vec<[i32; 3]> {
    let n = size as i32;
    let mut canvas = Canvas {
        n,
        pixels: vec![0; size * size],
        circle_scratch: Vec::new(),
    };
    let scale = |p: Point| p.map(|v| v * n >> 12);
    for shape in shapes {
        match *shape {
            Shape::Line(points, color) => {
                let [a, b] = points.map(scale);
                canvas.line(a, b, color);
            }
            Shape::Bezier(points, color) => canvas.bezier(points.map(scale), color),
            Shape::Rectangle(points, paint) => canvas.rectangle(points.map(scale), paint),
            Shape::Ellipse(points, paint) => {
                let [center, [rx, ry]] = points.map(scale);
                if rx >= 0 && ry >= 0 {
                    if rx == ry {
                        canvas.circle(center, rx, paint);
                    } else {
                        canvas.ellipse(center, rx, ry, paint);
                    }
                }
            }
        }
    }
    canvas
        .pixels
        .into_iter()
        .map(|p| if mono { [p; 3] } else { unpack_rgb(p) })
        .collect()
}

struct Canvas {
    n: i32,
    pixels: Vec<i32>,
    circle_scratch: Vec<i32>,
}

impl Canvas {
    fn contains(&self, [x, y]: Point) -> bool {
        (0..self.n).contains(&x) && (0..self.n).contains(&y)
    }

    fn put(&mut self, [x, y]: Point, color: i32) {
        if self.contains([x, y]) {
            self.pixels[(y * self.n + x) as usize] = color;
        }
    }

    /// ArrayUtils.fillRange used by the original canvas has an exclusive right edge.
    fn span(&mut self, y: i32, x0: i32, x1: i32, color: i32) {
        if (0..self.n).contains(&y) {
            let x0 = x0.clamp(0, self.n - 1);
            let x1 = x1.clamp(0, self.n - 1);
            if x0 < x1 {
                self.pixels[(y * self.n + x0) as usize..(y * self.n + x1) as usize].fill(color);
            }
        }
    }

    fn line(&mut self, a: Point, b: Point, color: i32) {
        if self.contains(a) && self.contains(b) {
            self.plot_line(a, b, color);
            return;
        }
        let [x0, y0] = a;
        let [x1, y1] = b;
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dx == 0 {
            self.plot_line(
                [x0, y0.clamp(0, self.n - 1)],
                [x1, y1.clamp(0, self.n - 1)],
                color,
            );
        } else if dy == 0 {
            self.span(y0, x0.min(x1), x0.max(x1), color);
        } else {
            let slope = (dy << 12) / dx;
            let intercept = y0 - (slope * x0 >> 12);
            let clip = |[mut x, mut y]: Point| {
                let cx = x.clamp(0, self.n - 1);
                if cx != x {
                    x = cx;
                    y = (slope * x >> 12) + intercept;
                }
                let cy = y.clamp(0, self.n - 1);
                if cy != y && slope != 0 {
                    y = cy;
                    x = ((y - intercept) << 12) / slope;
                }
                [x, y]
            };
            let a = clip(a);
            let b = clip(b);
            self.plot_line(a, b, color);
        }
    }

    fn plot_line(&mut self, [mut x0, mut y0]: Point, [mut x1, mut y1]: Point, color: i32) {
        if x0 == x1 {
            for y in y0.min(y1).max(0)..y0.max(y1).min(self.n) {
                self.put([x0, y], color);
            }
            return;
        }
        if y0 == y1 {
            self.span(y0, x0.min(x1), x0.max(x1), color);
            return;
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
        let step = if y1 <= y0 { -1 } else { 1 };
        let mut error = -(dx >> 1);
        let mut y = y0;
        for x in x0..=x1 {
            self.put(if steep { [y, x] } else { [x, y] }, color);
            error += dy;
            if error > 0 {
                y += step;
                error -= dx;
            }
        }
    }

    fn bezier(&mut self, [start, ctrl1, ctrl2, end]: [Point; 4], color: i32) {
        if start == ctrl1 && ctrl2 == end {
            self.line(start, end, color);
            return;
        }
        let axis = |i: usize| {
            let [s, c1, c2, e] = [start[i], ctrl1[i], ctrl2[i], end[i]];
            (e + 3 * c1 - 3 * c2 - s, 3 * (s + c2 - 2 * c1), 3 * (c1 - s))
        };
        let [ax, ay] = [axis(0), axis(1)];
        let mut prev = start;
        for t in (128..=4096).step_by(128) {
            let sq = t * t >> 12;
            let cube = t * sq >> 12;
            let eval = |(a, b, c)| (a * cube + b * sq + c * t) >> 12;
            let next = [start[0] + eval(ax), start[1] + eval(ay)];
            self.line(prev, next, color);
            prev = next;
        }
    }

    fn rectangle(&mut self, [[left, top], [right, bottom]]: [Point; 2], paint: Paint) {
        let max = self.n - 1;
        let clamp = |p: i32| p.clamp(0, max);
        let (top_end, bottom_start) = (clamp(top + paint.width), clamp(bottom - paint.width));
        for y in clamp(top)..top_end {
            self.span(y, left, right, paint.outline);
        }
        for y in bottom_start + 1..=clamp(bottom) {
            self.span(y, left, right, paint.outline);
        }
        for y in top_end..=bottom_start {
            self.span(y, left, left + paint.width, paint.outline);
            self.span(y, left + paint.width, right - paint.width, paint.fill);
            self.span(y, right - paint.width, right, paint.outline);
        }
    }

    fn bordered_span(&mut self, cx: i32, y: i32, outer: i32, inner: Option<i32>, paint: Paint) {
        if let Some(inner) = inner {
            self.span(y, cx - outer, cx - inner, paint.outline);
            self.span(y, cx - inner, cx + inner, paint.fill);
            self.span(y, cx + inner, cx + outer, paint.outline);
        } else {
            self.span(y, cx - outer, cx + outer, paint.outline);
        }
    }

    fn ellipse(&mut self, [cx, cy]: Point, rx: i32, ry: i32, paint: Paint) {
        let (inner_rx, inner_ry) = (rx - paint.width, ry - paint.width);
        let mut outer = EllipseEdge::new(rx, ry);
        let mut inner = EllipseEdge::new(inner_rx, inner_ry);
        self.bordered_span(cx, cy, rx, Some(inner_rx), paint);
        for y in (1..=ry).rev() {
            let outer_x = outer.step();
            let inner_x = (y <= inner_ry).then(|| inner.step());
            self.bordered_span(cx, cy - y + 1, outer_x, inner_x, paint);
            self.bordered_span(cx, cy + y - 1, outer_x, inner_x, paint);
        }
    }

    fn circle(&mut self, [cx, cy]: Point, radius: i32, paint: Paint) {
        let clipped = !self.contains([cx - radius, cy - radius])
            || !self.contains([cx + radius, cy + radius]);
        if self.circle_scratch.len() < radius as usize {
            self.circle_scratch = vec![0; radius as usize];
        }
        let inner_radius = (radius - paint.width).max(0);
        let (mut outer_y, mut inner_y) = (radius, inner_radius);
        let (mut outer_err, mut inner_err) = (-radius, -inner_radius);
        let (mut step, mut x) = (-1, 0);
        self.bordered_span(cx, cy, radius, Some(inner_radius), paint);
        while x < outer_y {
            step += 2;
            inner_err += step;
            if inner_err >= 0 && inner_y >= 1 {
                // The clipped and fast routines index the scratch row at
                // opposite sides of the decrement in the original client.
                let index = if clipped { inner_y - 1 } else { inner_y } as usize;
                if let Some(slot) = self.circle_scratch.get_mut(index) {
                    *slot = x;
                }
                inner_y -= 1;
                inner_err -= inner_y << 1;
            }
            x += 1;
            outer_err += step;
            if outer_err >= 0 {
                outer_y -= 1;
                outer_err -= outer_y << 1;
                let inner = (outer_y < inner_radius).then(|| self.circle_scratch[outer_y as usize]);
                self.bordered_span(cx, cy - outer_y, x, inner, paint);
                self.bordered_span(cx, cy + outer_y, x, inner, paint);
            }
            let inner = (x < inner_radius).then(|| {
                if x <= inner_y {
                    inner_y
                } else {
                    self.circle_scratch[x as usize]
                }
            });
            self.bordered_span(cx, cy - x, outer_y, inner, paint);
            self.bordered_span(cx, cy + x, outer_y, inner, paint);
        }
    }
}

// Midpoint ellipse stepping, shared by the outer edge and the inset stroke.
struct EllipseEdge {
    x: i32,
    err: [i64; 2],
    inc: [i64; 2],
    dec: [i64; 2],
    rx4: i64,
    ry4: i64,
}

impl EllipseEdge {
    fn new(rx: i32, ry: i32) -> Self {
        let (rx, ry) = (i64::from(rx), i64::from(ry));
        let (rx2, ry2) = (rx * rx, ry * ry);
        Self {
            x: 0,
            err: [2 * ry2 + rx2 * (1 - 2 * ry), ry2 - (2 * ry - 1) * 2 * rx2],
            inc: [6 * ry2, 4 * ry2],
            dec: [(ry - 1) * 4 * rx2, (2 * ry - 3) * 2 * rx2],
            rx4: 4 * rx2,
            ry4: 4 * ry2,
        }
    }

    fn step(&mut self) -> i32 {
        while self.err[0] < 0 {
            self.advance_x();
        }
        if self.err[1] < 0 {
            self.advance_x();
        }
        for i in 0..2 {
            self.err[i] -= self.dec[i];
            self.dec[i] -= self.rx4;
        }
        self.x
    }

    fn advance_x(&mut self) {
        self.x += 1;
        for i in 0..2 {
            self.err[i] += self.inc[i];
            self.inc[i] += self.ry4;
        }
    }
}
