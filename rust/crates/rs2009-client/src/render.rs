//! Software framebuffer + font rasterization (no GPU required).
//!
//! The whole client renders into a plain `Vec<u32>` of `0xAARRGGBB` pixels
//! which `softbuffer` blits to the OS window (softbuffer ignores the alpha
//! byte) — the same code path runs in headless unit tests. In GPU mode the
//! alpha channel is what lets the wgpu backend composite this HUD over the
//! 3D world (see `render_gpu` and ADR 001).

use std::collections::HashMap;

/// Packs RGBA channels into the framebuffer pixel format `0xFFRRGGBB`.
/// Opaque by default; `blend_rect`/glyph blending maintain real coverage.
pub const fn pack(r: u8, g: u8, b: u8) -> u32 {
    0xFF_00_00_00 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// Packs RGB + an explicit alpha (coverage) value into `0xAARRGGBB`.
pub const fn pack_a(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// Extracts the alpha byte of a framebuffer pixel.
pub const fn alpha_of(px: u32) -> u8 {
    ((px >> 24) & 0xFF) as u8
}

pub const BLACK: u32 = 0xFF_00_00_00;
pub const WHITE: u32 = 0xFF_FF_FF_FF;
pub const GOLD: u32 = 0xFF_FF_FF_00;
pub const RED: u32 = 0xFF_FF_00_00;
pub const GREEN: u32 = 0xFF_00_AA_00;
pub const DARK: u32 = 0xFF_18_18_18;
pub const GRAY: u32 = 0xFF_88_88_88;
/// Ground-item blips and labels.
pub const CYAN: u32 = 0xFF_66_FF_FF;

/// An owned RGB framebuffer.
#[derive(Debug, Clone)]
pub struct Screen {
    pub width: usize,
    pub height: usize,
    pub buf: Vec<u32>,
}

impl Screen {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            buf: vec![0; width * height],
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.buf = vec![0; width * height];
    }

    pub fn light_scene(&mut self, gain: f32) {
        if gain == 1.0 {
            return;
        }
        let curve: [u8; 256] = std::array::from_fn(|n| (n as f32 * gain).round() as u8);
        for px in &mut self.buf {
            let [a, r, g, b] = px.to_be_bytes();
            *px = u32::from_be_bytes([a, curve[r as usize], curve[g as usize], curve[b as usize]]);
        }
    }
    pub fn clear(&mut self, color: u32) {
        self.buf.fill(color);
    }

    /// Fills the buffer with fully transparent pixels (GPU mode: the 3D
    /// world shows through wherever the HUD does not paint).
    pub fn clear_transparent(&mut self) {
        self.buf.fill(0);
    }

    /// Source-over compositing of one pixel with an explicit coverage value.
    pub(crate) fn blend_px(&mut self, idx: usize, color: u32, a: u32) {
        if a == 0 {
            return;
        }
        if a == 255 {
            self.buf[idx] = color | 0xFF_00_00_00;
            return;
        }
        let dst = self.buf[idx];
        let dst_a = (dst >> 24) & 0xFF;
        let out_a = a + dst_a * (255 - a) / 255;
        if out_a == 0 {
            self.buf[idx] = 0;
            return;
        }
        let (r, g, b) = ((color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF);
        let (dr, dg, db) = ((dst >> 16) & 0xFF, (dst >> 8) & 0xFF, dst & 0xFF);
        self.buf[idx] = pack_a(
            ((r * a + dr * dst_a * (255 - a) / 255) / out_a) as u8,
            ((g * a + dg * dst_a * (255 - a) / 255) / out_a) as u8,
            ((b * a + db * dst_a * (255 - a) / 255) / out_a) as u8,
            out_a as u8,
        );
    }

    pub fn px(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.buf[y as usize * self.width + x as usize] = color;
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.buf[yy as usize * self.width + xx as usize] = color;
            }
        }
    }

    /// Alpha blend (0 = transparent, 255 = opaque) of `color` over the rect.
    /// Proper source-over: composites onto whatever coverage is already
    /// there (opaque HUD background or transparent GPU-mode pixels).
    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u8) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        if alpha == 0 || x1 <= x0 || y1 <= y0 {
            return;
        }
        for yy in y0..y1 {
            for xx in x0..x1 {
                let idx = yy as usize * self.width + xx as usize;
                self.blend_px(idx, color, alpha as u32);
            }
        }
    }

    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.fill_rect(x, y, w, 1, color);
        self.fill_rect(x, y + h - 1, w, 1, color);
        self.fill_rect(x, y, 1, h, color);
        self.fill_rect(x + w - 1, y, 1, h, color);
    }

    /// Bresenham line (inclusive endpoints).
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            self.px(x, y, color);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// True when at least `min_ratio` of the buffer differs from `color`.
    pub fn differs_from(&self, color: u32, min_ratio: f64) -> bool {
        let total = self.buf.len().max(1);
        let mut diff = 0usize;
        for &p in &self.buf {
            if p != color {
                diff += 1;
            }
        }
        (diff as f64 / total as f64) >= min_ratio
    }
}

/// Grayscale-glyph cache entry: coverage values 0..=255 per pixel row-major.
#[derive(Clone)]
struct Glyph {
    width: usize,
    height: usize,
    coverage: Vec<u8>,
    x_offset: i32,
    top: i32,
    advance: f32,
}

/// Bitmapped-on-demand text rendering via fontdue with the embedded
/// DejaVu Sans faces (free license, redistributed as-is).
pub struct Font {
    regular: fontdue::Font,
    bold: fontdue::Font,
    cache: HashMap<(char, u8, bool), Glyph>,
}

static REGULAR_TTF: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");
static BOLD_TTF: &[u8] = include_bytes!("../assets/DejaVuSans-Bold.ttf");

impl Font {
    pub fn embedded() -> Self {
        Self {
            regular: fontdue::Font::from_bytes(REGULAR_TTF, fontdue::FontSettings::default())
                .expect("embedded regular font"),
            bold: fontdue::Font::from_bytes(BOLD_TTF, fontdue::FontSettings::default())
                .expect("embedded bold font"),
            cache: HashMap::new(),
        }
    }

    fn glyph(&mut self, ch: char, px: u8, bold: bool) -> &Glyph {
        let font = if bold { &self.bold } else { &self.regular };
        self.cache
            .entry((ch, px, bold))
            .or_insert_with(|| match font.rasterize(ch, px as f32) {
                (metrics, bitmap) => Glyph {
                    width: metrics.width,
                    height: metrics.height,
                    coverage: bitmap,
                    x_offset: metrics.xmin,
                    top: metrics.height as i32 + metrics.ymin,
                    advance: metrics.advance_width,
                },
            })
    }

    /// Longest prefix that fits in the given width without splitting a UTF-8 character.
    pub fn fit_prefix<'a>(&mut self, px: u8, bold: bool, text: &'a str, width: i32) -> &'a str {
        let mut advance = 0.0;
        for (i, ch) in text.char_indices() {
            advance += self.glyph(ch, px, bold).advance;
            if advance.ceil() > width as f32 {
                return &text[..i];
            }
        }
        text
    }

    /// Draws one line of text at (x, y) (y = top of the glyphs).
    /// Returns the advance width in pixels.
    pub fn draw(
        &mut self,
        screen: &mut Screen,
        x: i32,
        y: i32,
        px: u8,
        color: u32,
        bold: bool,
        text: &str,
    ) -> i32 {
        let face = if bold { &self.bold } else { &self.regular };
        let ascent = face
            .horizontal_line_metrics(px as f32)
            .map_or(px as i32, |metrics| metrics.ascent.ceil() as i32);
        let baseline = y + ascent;
        let mut cursor = x as f32;
        for ch in text.chars() {
            if ch == ' ' {
                let g = self.glyph(ch, px, bold);
                cursor += g.advance;
                continue;
            }
            let g = self.glyph(ch, px, bold);
            for gy in 0..g.height as i32 {
                for gx in 0..g.width as i32 {
                    let cov = g.coverage[(gy * g.width as i32 + gx) as usize] as u32;
                    if cov == 0 {
                        continue;
                    }
                    let sx = cursor as i32 + g.x_offset + gx;
                    // fontdue coverage is row-major, with row zero at the top.
                    let sy = baseline - g.top + gy;
                    if sx >= 0
                        && sy >= 0
                        && (sx as usize) < screen.width
                        && (sy as usize) < screen.height
                    {
                        let idx = sy as usize * screen.width + sx as usize;
                        screen.blend_px(idx, color, cov);
                    }
                }
            }
            cursor += g.advance;
        }
        (cursor - x as f32) as i32
    }

    /// Measures the pixel width of a text line.
    pub fn width(&mut self, px: u8, text: &str) -> i32 {
        let mut cursor = 0.0f32;
        for ch in text.chars() {
            let g = self.glyph(ch, px, false).clone();
            cursor += g.advance;
        }
        cursor as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_rows_are_drawn_top_to_bottom() {
        let mut font = Font::embedded();
        let (metrics, coverage) = font.regular.rasterize('P', 18.0);
        let ascent = font.regular.horizontal_line_metrics(18.0).unwrap().ascent;
        let (x, y) = (5, 4);
        let top = y + ascent.ceil() as i32 - metrics.ymin - metrics.height as i32;
        let mut screen = Screen::new(40, 40);
        font.draw(&mut screen, x, y, 18, WHITE, false, "P");
        for (row, expected) in coverage.chunks_exact(metrics.width).enumerate() {
            let start = (top as usize + row) * screen.width + (x + metrics.xmin) as usize;
            let actual: Vec<_> = screen.buf[start..start + metrics.width]
                .iter()
                .copied()
                .map(alpha_of)
                .collect();
            assert_eq!(&actual, expected, "glyph row {row}");
        }
    }

    #[test]
    fn screen_primitives() {
        let mut s = Screen::new(16, 16);
        s.clear(BLACK);
        assert!(!s.differs_from(BLACK, 0.001));
        s.fill_rect(4, 4, 4, 4, WHITE);
        assert_eq!(s.buf[4 * 16 + 4], WHITE);
        assert_eq!(s.buf[3 * 16 + 4], BLACK, "outside the rect unchanged");
        s.rect_outline(0, 0, 16, 16, RED);
        assert_eq!(s.buf[0], RED);
        assert_eq!(s.buf[15 * 16 + 15], RED);
        assert_eq!(s.buf[5 * 16 + 5], WHITE, "outline keeps interior");
        s.line(0, 0, 15, 15, GREEN);
        assert_eq!(s.buf[15 * 16 + 15], GREEN);
    }

    #[test]
    fn out_of_bounds_pixels_are_dropped() {
        let mut s = Screen::new(8, 8);
        s.clear(BLACK);
        s.px(-1, -1, WHITE);
        s.px(99, 99, WHITE);
        s.fill_rect(6, 6, 10, 10, WHITE); // clipped to 8x8
        assert!(
            !s.differs_from(BLACK, 0.5),
            "clipped fill leaves most intact"
        );
        assert_eq!(s.buf[6 * 8 + 6], WHITE);
    }

    #[test]
    fn blend_rect_averages() {
        let mut s = Screen::new(4, 4);
        s.clear(WHITE);
        s.blend_rect(0, 0, 4, 4, BLACK, 128);
        let px = s.buf[0];
        // 50% blend between white and black = 0x7F7F7F-ish, opaque
        let r = (px >> 16) & 0xFF;
        assert!((120..136).contains(&r), "r={r}");
        assert_eq!(alpha_of(px), 255, "blend over opaque stays opaque");
    }

    #[test]
    fn alpha_channel_survives_transparent_clear() {
        let mut s = Screen::new(4, 4);
        s.clear_transparent();
        assert_eq!(alpha_of(s.buf[0]), 0);
        // a 50% translucent bar over nothing = 50% coverage, same rgb
        s.blend_rect(0, 0, 4, 4, WHITE, 128);
        assert_eq!(alpha_of(s.buf[0]), 128);
        let r = (s.buf[0] >> 16) & 0xFF;
        assert_eq!(r, 255, "rgb not dimmed by coverage over empty bg");
        // opaque write covers it fully
        s.fill_rect(0, 0, 4, 4, RED);
        assert_eq!(s.buf[0], RED);
    }

    #[test]
    fn font_coverage_composites() {
        let mut s = Screen::new(200, 40);
        s.clear_transparent();
        let mut f = Font::embedded();
        f.draw(&mut s, 2, 2, 20, GOLD, true, "A");
        // some coverage in (0, 255] and the rgb remains gold where painted
        let painted: Vec<u32> = s.buf.iter().copied().filter(|p| *p != 0).collect();
        assert!(!painted.is_empty());
        assert!(painted.iter().all(|p| *p == GOLD || alpha_of(*p) < 255));
    }

    #[test]
    fn font_draws_visible_pixels() {
        let mut s = Screen::new(200, 40);
        s.clear(BLACK);
        let mut f = Font::embedded();
        f.draw(&mut s, 2, 2, 20, GOLD, true, "2009Scape");
        f.draw(&mut s, 2, 24, 12, WHITE, false, "rust client");
        assert!(
            s.differs_from(BLACK, 0.01),
            "text must leave visible pixels"
        );
        assert!(f.width(12, "hello") > 10);
        assert!(f.width(12, "") == 0);
    }
}
