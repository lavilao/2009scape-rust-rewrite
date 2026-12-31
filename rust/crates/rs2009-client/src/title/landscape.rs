//! Original twilight skyline for installations without a cache.
use crate::render::{pack, Screen};
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> u32 {
    let c = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0., 1.)) as u8;
    pack(c(0), c(1), c(2))
}
fn noise(x: i32, y: i32) -> i32 {
    let n = (x as u32).wrapping_mul(17341) ^ (y as u32).wrapping_mul(35797);
    (n.wrapping_mul(n ^ 0x9153).rotate_left(11) % 1024) as i32
}
fn pine(s: &mut Screen, x: i32, y: i32, h: i32, c: u32) {
    s.fill_rect(x - 1, y - h, 2, h, c);
    for i in 0..h * 9 / 10 {
        // Each successive tier starts narrow and flares toward its base.
        let w = i / 7 + (i * 6 % h) / 12 + noise(x, i) % 2;
        s.fill_rect(x - w, y - h + i, 2 * w + 1, 1, c);
    }
}
fn tower(s: &mut Screen, x: i32, y: i32, h: i32, w: i32, c: u32, spire: bool) {
    s.fill_rect(x - w, y - h, 2 * w, h, c);
    s.fill_rect(x - w - 2, y - h, 2 * w + 4, 4, c);
    if spire {
        for i in 0..w * 3 {
            s.fill_rect(x - i / 3 - 2, y - h - 3 * w + i, 5 + 2 * (i / 3), 1, c);
        }
        s.fill_rect(x, y - h - 3 * w - 9, 1, 10, c);
        for i in 0..8 {
            s.fill_rect(
                x + 1 + i,
                y - h - 3 * w - 9 + i / 4,
                1,
                4 - i / 3,
                pack(165, 64, 46),
            );
        }
    } else {
        for dx in (-w - 2..w + 2).step_by(5) {
            s.fill_rect(x + dx, y - h - 3, 3, 4, c);
        }
    }
    for j in 0..h / 11 {
        for dx in [-w / 2, w / 2] {
            if noise(x + dx, j) % 4 != 0 {
                s.fill_rect(x + dx, y - h + 7 + j * 11, 2, 4, pack(252, 179, 95));
            }
        }
    }
}
pub(super) fn paint(screen: &mut Screen) {
    let h = 280;
    let w = (screen.width * h as usize / screen.height.max(1)).max(1) as i32;
    let mut s = Screen::new(w as usize, h as usize);
    for y in 0..h {
        let col = if y < 130 {
            mix([10, 19, 41], [100, 92, 139], y as f32 / 130.)
        } else if y < 196 {
            mix([100, 92, 139], [255, 166, 104], (y - 130) as f32 / 66.)
        } else {
            mix([110, 92, 133], [13, 31, 49], (y - 196) as f32 / 78.)
        };
        s.fill_rect(0, y, w, 1, col);
    }
    for i in 0..w / 2 {
        let x = noise(i, 16) * w / 1024;
        let y = noise(i, 37) % 135;
        s.px(
            x,
            y,
            mix(
                [104, 110, 155],
                [255, 246, 195],
                (noise(i, 2) % 12) as f32 / 12.,
            ),
        );
    }
    let moon = w * 83 / 100;
    for y in -29..=29 {
        for x in -29..=29 {
            let r = ((x * x + y * y) as f32).sqrt();
            if r < 15. {
                s.px(moon + x, 72 + y, pack(255, 235, 182));
            } else if r < 29. {
                let idx = (72 + y) * w + moon + x;
                if idx >= 0 && (idx as usize) < s.buf.len() {
                    s.blend_px(idx as usize, pack(255, 213, 134), ((29. - r) * 3.) as u32);
                }
            }
        }
    }
    for layer in 0..3 {
        for x in 0..w {
            let t = (x + layer * 53) as f32;
            let top = 135
                + layer * 19
                + (t * 0.037).sin().mul_add(16., (t * 0.12).cos() * 4.) as i32
                + noise(x / 2, layer) % 3;
            let col = [pack(83, 73, 111), pack(53, 56, 87), pack(32, 43, 65)][layer as usize];
            s.fill_rect(x, top, 1, 196 - top, col);
            if layer == 2 && x % 3 == 0 {
                pine(&mut s, x, top + 3, 6 + noise(x, 5) % 12, col);
            }
        }
    }
    let stone = pack(31, 32, 55);
    let keep = w / 6;
    for (dx, high, wide, roof) in [
        (-22, 47, 6, true),
        (0, 68, 9, true),
        (13, 51, 6, false),
        (23, 38, 5, true),
        (-12, 36, 8, false),
        (3, 30, 12, false),
    ] {
        tower(&mut s, keep + dx, 180, high, wide, stone, roof);
    }
    for x in 0..w {
        let top = 154 + ((x - keep).abs() / 3).min(42) + noise(x, 13) % 4;
        s.fill_rect(x, top, 1, 196 - top, stone);
    }
    for i in 0..380 {
        let y = noise(i, 17) % 78;
        let x = if i % 3 == 0 {
            moon + (noise(i, 31) % (y + 16)) - (y + 16) / 2
        } else {
            noise(i, 1) * w / 1024
        };
        s.fill_rect(
            x,
            196 + y,
            1 + noise(i, 8) % 9,
            1,
            if i % 3 == 0 {
                pack(212, 143, 108)
            } else {
                pack(66, 72, 103)
            },
        );
    }
    for side in 0..2 {
        let fg = pack(10, 20, 33);
        for k in 0..w / 2 {
            let x = if side == 0 { k } else { w - 1 - k };
            let y = 208 + 154 * k / w + (k as f32 * 0.05).sin().mul_add(5., 0.) as i32;
            s.fill_rect(x, y, 1, h - y, fg);
            if k % 7 == 0 && k < w / 4 {
                pine(
                    &mut s,
                    x,
                    y + 4,
                    ((w / 4 - k) * (45 + noise(k, side) % 84) / (w / 4)).max(6),
                    fg,
                );
            }
        }
    }
    for (i, p) in screen.buf.iter_mut().enumerate() {
        let x = i % screen.width;
        let y = i / screen.width;
        *p = s.buf[(y * s.height / screen.height) * s.width + x * s.width / screen.width];
    }
}
