//! Original cache glyph masks and metrics for the HUD's p11_full text.

use crate::render::{Screen, BLACK};
use rs2009_protocol::cache::{DiskCache, SpritePack};

pub(crate) struct BitmapFont {
    glyphs: SpritePack,
    advances: [u8; 256],
    kerning: Option<Vec<i8>>,
    line_height: i32,
    top_padding: i32,
    bottom_padding: i32,
}

impl BitmapFont {
    pub(crate) fn load(cache: &DiskCache) -> Option<Self> {
        let group = cache.find_archive(8, "p11_full").ok()??;
        let glyphs = cache.sprite_pack(group).ok()??;
        let metrics = cache.group_file(13, group, 0).ok()??;
        Self::decode(glyphs, &metrics)
    }

    fn decode(glyphs: SpritePack, metrics: &[u8]) -> Option<Self> {
        if glyphs.children.len() != 256
            || glyphs.children.iter().any(|glyph| {
                glyph.pixels.len() != usize::from(glyph.width) * usize::from(glyph.height)
            })
        {
            return None;
        }
        let advances: [u8; 256] = metrics.get(..256)?.try_into().ok()?;
        let (line_height, kerning) = if metrics.len() == 257 {
            (i32::from(metrics[256]), None)
        } else {
            let lengths = metrics.get(256..512)?;
            let starts = metrics.get(512..768)?;
            let mut position = 768;
            let mut profiles = Vec::new();
            for _ in 0..2 {
                let mut side = Vec::new();
                for &length in lengths {
                    let mut sum = 0i8;
                    let mut profile = Vec::new();
                    for &delta in metrics.get(position..position + usize::from(length))? {
                        sum = sum.wrapping_add(delta as i8);
                        profile.push(sum);
                    }
                    position += usize::from(length);
                    side.push(profile);
                }
                profiles.push(side);
            }
            if position != metrics.len() {
                return None;
            }
            let mut pairs = vec![0; 65536];
            for left in 0..256 {
                for right in 0..256 {
                    if [32, 160].contains(&left) || [32, 160].contains(&right) {
                        continue;
                    }
                    let begin = usize::from(starts[left].max(starts[right]));
                    let end = (usize::from(starts[left]) + usize::from(lengths[left]))
                        .min(usize::from(starts[right]) + usize::from(lengths[right]));
                    let mut gap = i32::from(advances[left].min(advances[right]));
                    for row in begin..end {
                        gap = gap.min(
                            i32::from(profiles[1][left][row - usize::from(starts[left])])
                                + i32::from(profiles[0][right][row - usize::from(starts[right])]),
                        );
                    }
                    pairs[left * 256 + right] = (-gap) as i8;
                }
            }
            (i32::from(starts[32]) + i32::from(lengths[32]), Some(pairs))
        };
        let top = glyphs
            .children
            .iter()
            .filter(|c| c.height != 0)
            .map(|c| i32::from(c.offset_y))
            .min()?;
        let bottom = glyphs
            .children
            .iter()
            .map(|c| i32::from(c.offset_y) + i32::from(c.height))
            .max()?;
        Some(Self {
            glyphs,
            advances,
            kerning,
            line_height,
            top_padding: line_height - top,
            bottom_padding: bottom - line_height,
        })
    }

    fn pair(&self, previous: Option<u8>, current: u8) -> i32 {
        previous
            .and_then(|left| {
                self.kerning
                    .as_ref()
                    .map(|k| i32::from(k[usize::from(left) * 256 + usize::from(current)]))
            })
            .unwrap_or(0)
    }

    fn width(&self, text: &str) -> i32 {
        let mut previous = None;
        let mut width = 0;
        for current in text.bytes() {
            width += self.pair(previous, current) + i32::from(self.advances[usize::from(current)]);
            previous = Some(current);
        }
        width
    }

    /// Original single-line centered interface text, including its black shadow.
    pub(crate) fn draw_number(&self, screen: &mut Screen, rect: [i32; 4], value: u8, color: u32) {
        self.draw_text(screen, rect, &value.to_string(), color, true);
    }

    /// Mode rows use top alignment, as authored in interface 751.
    pub(crate) fn draw_text(
        &self,
        screen: &mut Screen,
        rect: [i32; 4],
        text: &str,
        color: u32,
        centered_vertically: bool,
    ) {
        debug_assert!(text.is_ascii());
        let [x, y, width, height] = rect;
        let mut cursor = x + (width - self.width(text)) / 2;
        let baseline = y
            + self.top_padding
            + if centered_vertically {
                (height - self.top_padding - self.bottom_padding) / 2
            } else {
                0
            };
        let mut previous = None;
        for current in text.bytes() {
            cursor += self.pair(previous, current);
            let glyph = &self.glyphs.children[usize::from(current)];
            let gx = cursor + i32::from(glyph.offset_x);
            let gy = baseline - self.line_height + i32::from(glyph.offset_y);
            // SoftwareFont treats every nonzero palette index as covered.
            for (dx, dy, ink) in [(1, 1, BLACK), (0, 0, color)] {
                for row in 0..usize::from(glyph.height) {
                    for col in 0..usize::from(glyph.width) {
                        if glyph.pixels[row * usize::from(glyph.width) + col] != 0 {
                            screen.px(gx + col as i32 + dx, gy + row as i32 + dy, ink);
                        }
                    }
                }
            }
            cursor += i32::from(self.advances[usize::from(current)]);
            previous = Some(current);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::cache::SpriteChild;

    fn glyphs() -> SpritePack {
        let empty = SpriteChild {
            offset_x: 0,
            offset_y: 0,
            width: 0,
            height: 0,
            pixels: vec![],
            alpha: None,
        };
        let mut children = vec![empty; 256];
        for digit in b'0'..=b'9' {
            children[usize::from(digit)] = SpriteChild {
                offset_x: 1,
                offset_y: 2,
                width: 2,
                height: 2,
                pixels: vec![1, 0, 2, 1],
                // SoftwareFont uses only the mask, irrespective of alpha.
                alpha: Some(vec![0; 4]),
            };
        }
        SpritePack {
            max_width: 4,
            max_height: 6,
            palette: vec![0, 0xabcdef, 0x123456],
            children,
        }
    }

    fn simple_metrics() -> Vec<u8> {
        let mut metrics = vec![4; 257];
        metrics[256] = 6;
        metrics
    }

    #[test]
    fn centered_numbers_preserve_mask_offsets_shadow_and_screen_clipping() {
        let font = BitmapFont::decode(glyphs(), &simple_metrics()).unwrap();
        assert_eq!(font.line_height, 6);
        assert_eq!((font.top_padding, font.bottom_padding), (4, -2));
        assert_eq!(font.width("255"), 12);
        let background = 0xff112233;
        let foreground = 0xff00ff00;
        for (rect, first_x, first_y) in [([3, 4, 12, 8], 6, 7), ([-4, -3, 12, 8], -1, 0)] {
            let mut screen = Screen::new(20, 20);
            screen.buf.fill(background);
            font.draw_number(&mut screen, rect, 12, foreground);
            let mut expected = vec![background; 400];
            // The two covered rows are [ink, transparent] and [ink, ink].
            // Each glyph's black shadow is drawn before its foreground.
            for origin_x in [first_x, first_x + 4] {
                for (dx, dy, color) in [
                    (1, 1, BLACK),
                    (1, 2, BLACK),
                    (2, 2, BLACK),
                    (0, 0, foreground),
                    (0, 1, foreground),
                    (1, 1, foreground),
                ] {
                    let (x, y) = (origin_x + dx, first_y + dy);
                    if (0..20).contains(&x) && (0..20).contains(&y) {
                        expected[y as usize * 20 + x as usize] = color;
                    }
                }
            }
            assert_eq!(screen.buf, expected);
        }
    }

    #[test]
    fn ascii_labels_use_variable_advances_and_original_row_alignment() {
        let mut glyphs = glyphs();
        for letter in b"AllOnFriends" {
            glyphs.children[usize::from(*letter)] = glyphs.children[usize::from(b'1')].clone();
        }
        let mut metrics = simple_metrics();
        metrics[usize::from(b'l')] = 2;
        let font = BitmapFont::decode(glyphs, &metrics).unwrap();
        assert_eq!(font.width("All"), 8);
        for (height, centered, first_y) in [(22, true, 10), (11, true, 4), (11, false, 0)] {
            let mut screen = Screen::new(56, 30);
            font.draw_text(&mut screen, [0, 0, 56, height], "All", 0xffffffff, centered);
            // Baseline and glyph offsets follow the reference paragraph rules.
            // Glyph advances are A=4, l=2, l=2 and each mask starts one pixel in.
            for x in [25, 29, 31] {
                assert_eq!(screen.buf[first_y * 56 + x], 0xffffffff);
                assert_eq!(screen.buf[(first_y + 1) * 56 + x], 0xffffffff);
                assert_eq!(screen.buf[(first_y + 1) * 56 + x + 1], 0xffffffff);
                assert_eq!(screen.buf[(first_y + 2) * 56 + x + 2], BLACK);
            }
            assert!(screen.buf[..first_y * 56].iter().all(|&pixel| pixel == 0));
        }
    }

    #[test]
    fn profile_metrics_apply_directional_kerning_and_skip_spaces() {
        let mut metrics = vec![6; 256];
        let mut lengths = [0; 256];
        for c in [b'1', b'2', b' ', 160] {
            lengths[usize::from(c)] = 2;
        }
        metrics.extend(lengths);
        metrics.extend([2; 256]);
        for side in 0..2 {
            for (c, &length) in lengths.iter().enumerate() {
                let profile = match (side, c as u8) {
                    (0, b'1') => [3, 1], // cumulative [3, 4]
                    (0, b'2') => [1, 1], // cumulative [1, 2]
                    (1, b'1') => [2, 1], // cumulative [2, 3]
                    (1, b'2') => [4, 1], // cumulative [4, 5]
                    _ => [0, 0],
                };
                metrics.extend_from_slice(&profile[..usize::from(length)]);
            }
        }
        let font = BitmapFont::decode(glyphs(), &metrics).unwrap();
        assert_eq!(font.line_height, 4);
        assert_eq!(font.pair(Some(b'1'), b'2'), -3);
        assert_eq!(font.pair(Some(b'2'), b'1'), -6);
        assert_eq!(font.width("12"), 9);
        assert_eq!(font.width("21"), 6);
        for space in [b' ', 160] {
            assert_eq!(font.pair(Some(space), b'1'), 0);
            assert_eq!(font.pair(Some(b'1'), space), 0);
        }
        // The original cumulative contour values wrap as signed bytes.
        let first_profile = 768 + 2; // space precedes the numeral profiles
        metrics[first_profile] = 127;
        metrics[first_profile + 1] = 2;
        let wrapped = BitmapFont::decode(glyphs(), &metrics).unwrap();
        assert_eq!(wrapped.pair(Some(b'2'), b'1'), 122);
    }

    #[test]
    fn malformed_metrics_and_glyph_masks_are_rejected() {
        for length in [0, 255, 256, 258, 511, 767, 769] {
            assert!(BitmapFont::decode(glyphs(), &vec![0; length]).is_none());
        }
        let mut truncated = vec![1; 768];
        truncated.extend([0; 511]);
        assert!(BitmapFont::decode(glyphs(), &truncated).is_none());
        let mut missing_child = glyphs();
        missing_child.children.pop();
        assert!(BitmapFont::decode(missing_child, &simple_metrics()).is_none());
        let mut short_mask = glyphs();
        short_mask.children[usize::from(b'1')].pixels.pop();
        assert!(BitmapFont::decode(short_mask, &simple_metrics()).is_none());
        let mut empty = glyphs();
        for child in &mut empty.children {
            child.height = 0;
            child.pixels.clear();
        }
        assert!(BitmapFont::decode(empty, &simple_metrics()).is_none());
    }

    #[test]
    #[ignore = "requires the user's revision-530 cache in RS2009_CACHE"]
    fn real_p11_full_matches_reference_numeral_framebuffers() {
        let dir = std::env::var("RS2009_CACHE").expect("RS2009_CACHE");
        let cache = DiskCache::open_optional(std::path::Path::new(&dir)).expect("real cache");
        assert_eq!(cache.find_archive(8, "p11_full").unwrap(), Some(494));
        let font = BitmapFont::load(&cache).expect("p11_full glyphs and index-13 metrics");
        assert_eq!(
            (font.line_height, font.top_padding, font.bottom_padding),
            (10, 10, 2)
        );
        assert!(font.kerning.is_none());
        assert_eq!(&font.advances[48..58], &[7, 4, 7, 6, 5, 6, 7, 6, 7, 7]);
        // Golden FNV-1a from an independent decoder of the reference cache,
        // using Font.renderParagraphAlpha and SoftwareFont mask semantics.
        // Include every u8 value and clipping at the upper-left and lower-right.
        let mut checksum = 0xcbf29ce484222325u64;
        for rect in [[19, 15, 24, 14], [-3, -4, 24, 14], [45, 37, 24, 14]] {
            for value in 0..=255 {
                let mut screen = Screen::new(64, 48);
                screen.buf.fill(0xff111f2f);
                font.draw_number(&mut screen, rect, value, 0xff12ab34);
                for pixel in screen.buf {
                    for byte in pixel.to_be_bytes() {
                        checksum = (checksum ^ u64::from(byte)).wrapping_mul(0x100000001b3);
                    }
                }
            }
        }
        assert_eq!(checksum, 0x4a35b015b60baafc);
    }
}
