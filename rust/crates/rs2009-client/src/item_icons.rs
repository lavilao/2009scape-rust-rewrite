//! Inventory models from the revision-530 item archive, shared by the pack,
//! bank and shop. Definition opcodes follow RT4 `ObjType.decode`, archive
//! addressing follows `ObjTypeList`, and projection follows
//! `SoftwareModel.setCamera`. The mesh decoder is shared with the world.

use crate::models::rs_hsl_to_rgb;
use crate::render::{pack, Font, Screen, GOLD, WHITE};
use rs2009_protocol::buffer::PacketReader;
use rs2009_protocol::cache::{DiskCache, TextureColors};
use rs2009_protocol::model::{FaceMaterial, ModelData};
use rs2009_protocol::texture::render_texture;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

const WIDTH: usize = 36;
const HEIGHT: usize = 32;

#[derive(Clone, Debug)]
struct ItemDef {
    model: Option<u16>,
    zoom: u16,
    angles: [u16; 3],
    offset: [i16; 2],
    resize: [u16; 3],
    recolors: Vec<(u16, u16)>,
    retextures: Vec<(u16, u16)>,
    palette: Vec<u8>,
    variants: [(u16, u16); 10],
    certificate: Option<u16>,
    certificate_template: Option<u16>,
    lent: Option<u16>,
    lent_template: Option<u16>,
    stackable: bool,
    ambient: i8,
    contrast: i8,
}

impl Default for ItemDef {
    fn default() -> Self {
        Self {
            model: None,
            zoom: 2000,
            angles: [0; 3],
            offset: [0; 2],
            resize: [128; 3],
            recolors: Vec::new(),
            retextures: Vec::new(),
            palette: Vec::new(),
            variants: [(0, 0); 10],
            certificate: None,
            certificate_template: None,
            lent: None,
            lent_template: None,
            stackable: false,
            ambient: 0,
            contrast: 0,
        }
    }
}

impl ItemDef {
    /// Unknown or truncated opcodes invalidate the definition. Continuing at
    /// an unknown payload would turn arbitrary bytes into a model id.
    fn decode(data: &[u8]) -> Option<Self> {
        let mut r = PacketReader::new(data);
        let mut d = Self::default();
        loop {
            match r.read_u8().ok()? {
                0 => return Some(d),
                1 => d.model = Some(r.read_u16().ok()?),
                2 | 30..=39 => {
                    r.read_jagstr().ok()?;
                }
                4 => d.zoom = r.read_u16().ok()?,
                5 => d.angles[0] = r.read_u16().ok()?,
                6 => d.angles[1] = r.read_u16().ok()?,
                7 => d.offset[0] = r.read_i16().ok()?,
                8 => d.offset[1] = r.read_i16().ok()?,
                11 => d.stackable = true,
                12 => {
                    r.read_u32().ok()?;
                }
                16 | 65 => {}
                23..=26 | 78 | 79 | 90..=93 => {
                    r.read_u16().ok()?;
                }
                op @ (40 | 41) => {
                    let count = r.read_u8().ok()?;
                    let pairs = if op == 40 {
                        &mut d.recolors
                    } else {
                        &mut d.retextures
                    };
                    for _ in 0..count {
                        pairs.push((r.read_u16().ok()?, r.read_u16().ok()?));
                    }
                }
                42 => {
                    let count = usize::from(r.read_u8().ok()?);
                    d.palette = r.read_bytes(count).ok()?.to_vec();
                }
                95 => d.angles[2] = r.read_u16().ok()?,
                96 | 115 => {
                    r.read_u8().ok()?;
                }
                97 => d.certificate = Some(r.read_u16().ok()?),
                98 => d.certificate_template = Some(r.read_u16().ok()?),
                op @ 100..=109 => {
                    d.variants[usize::from(op - 100)] = (r.read_u16().ok()?, r.read_u16().ok()?);
                }
                op @ 110..=112 => d.resize[usize::from(op - 110)] = r.read_u16().ok()?,
                113 => d.ambient = r.read_i8().ok()?,
                114 => d.contrast = r.read_i8().ok()?,
                121 => d.lent = Some(r.read_u16().ok()?),
                122 => d.lent_template = Some(r.read_u16().ok()?),
                125..=130 => {
                    r.read_bytes(3).ok()?;
                }
                249 => {
                    let count = r.read_u8().ok()?;
                    for _ in 0..count {
                        let string = r.read_u8().ok()? == 1;
                        r.read_u24().ok()?;
                        if string {
                            r.read_jagstr().ok()?;
                        } else {
                            r.read_u32().ok()?;
                        }
                    }
                }
                _ => return None,
            }
        }
    }

    fn variant(&self, amount: u32) -> Option<u16> {
        (amount > 1)
            .then(|| {
                self.variants.iter().rev().find_map(|&(id, threshold)| {
                    (threshold != 0 && amount >= u32::from(threshold)).then_some(id)
                })
            })
            .flatten()
    }

    fn copy_projection(&mut self, template: &Self) {
        self.model = template.model;
        self.zoom = template.zoom;
        self.angles = template.angles;
        self.offset = template.offset;
    }
}

pub(crate) struct ItemIcons {
    cache: Option<DiskCache>,
    colors: TextureColors,
    definitions: HashMap<u16, Option<ItemDef>>,
    // Amounts resolve to one of the ten count variants before this lookup.
    // Keep quantities out of the key so a changing coin stack reuses art.
    icons: HashMap<(u16, bool), Option<Arc<Screen>>>,
}

impl ItemIcons {
    pub(crate) fn new(dir: Option<&Path>) -> Self {
        let cache = dir.and_then(DiskCache::open_optional);
        let colors = cache.as_ref().map(TextureColors::load).unwrap_or_default();
        Self {
            cache,
            colors,
            definitions: HashMap::new(),
            icons: HashMap::new(),
        }
    }

    fn definition(&mut self, id: u16) -> Option<ItemDef> {
        if let Some(definition) = self.definitions.get(&id) {
            return definition.clone();
        }
        let definition = self
            .cache
            .as_ref()
            .and_then(|cache| cache.group_file(19, id >> 8, id & 255).ok().flatten())
            .and_then(|bytes| ItemDef::decode(&bytes));
        self.definitions.insert(id, definition.clone());
        definition
    }

    fn icon(&mut self, id: u16, amount: u32, chain: &mut Vec<u16>) -> Option<Arc<Screen>> {
        self.icon_for(id, amount, chain, false)
    }

    fn icon_for(
        &mut self,
        id: u16,
        amount: u32,
        chain: &mut Vec<u16>,
        certificate: bool,
    ) -> Option<Arc<Screen>> {
        // A corrupt cache may contain cyclic certificate or stack links.
        if chain.contains(&id) || chain.len() >= 16 {
            return None;
        }
        chain.push(id);
        let result = self.build_icon(id, amount, chain, certificate);
        chain.pop();
        result
    }

    fn build_icon(
        &mut self,
        id: u16,
        amount: u32,
        chain: &mut Vec<u16>,
        certificate: bool,
    ) -> Option<Arc<Screen>> {
        let mut definition = self.definition(id)?;
        if let Some(variant) = definition.variant(amount) {
            return self.icon_for(variant, 1, chain, certificate);
        }
        let key = (id, certificate);
        if let Some(icon) = self.icons.get(&key) {
            return icon.clone();
        }
        let mut overlay = None;
        let mut underlay = None;
        if let Some(template) = definition.certificate_template {
            let template = self.definition(template)?;
            definition.copy_projection(&template);
            definition.recolors = template.recolors;
            definition.retextures = template.retextures;
            definition.palette = template.palette;
            overlay = Some(self.icon_for(definition.certificate?, 10, chain, true)?);
        } else if let Some(template) = definition.lent_template {
            let template = self.definition(template)?;
            let link = self.definition(definition.lent?)?;
            definition.copy_projection(&template);
            definition.recolors = link.recolors;
            definition.retextures = link.retextures;
            definition.palette = link.palette;
            underlay = Some(self.icon(definition.lent?, amount, chain)?);
        }
        // RT4's recolor palette starts at zero and is script-controlled.
        // Use its initial values until scripts can supply palette overrides.
        for (i, pair) in definition.recolors.iter_mut().enumerate() {
            if i < definition.palette.len() {
                pair.1 = 0;
            }
        }
        let raw = self
            .cache
            .as_ref()?
            .model(definition.model?)
            .ok()
            .flatten()?;
        if certificate {
            definition.zoom = definition.zoom.saturating_add(definition.zoom / 2);
        }
        let mut screen = project(&raw, &definition, self.cache.as_ref(), &self.colors);
        if !screen.buf.iter().any(|&px| px != 0) {
            self.icons.insert(key, None);
            return None;
        }
        outline_and_shadow(&mut screen);
        if let Some(underlay) = underlay {
            let mut base = (*underlay).clone();
            blit(&screen, &mut base, [0, 0, WIDTH as i32, HEIGHT as i32]);
            screen = base;
        }
        if let Some(overlay) = overlay {
            blit(&overlay, &mut screen, [0, 0, WIDTH as i32, HEIGHT as i32]);
        }
        let screen = Arc::new(screen);
        if self.icons.len() >= 512 {
            self.icons.clear();
        }
        self.icons.insert(key, Some(Arc::clone(&screen)));
        Some(screen)
    }

    /// Paint art into the existing hit target. A missing cache retains the
    /// readable item name, and an existing cache never substitutes another id.
    pub(crate) fn draw(
        &mut self,
        screen: &mut Screen,
        font: &mut Font,
        id: u16,
        amount: u32,
        name: &str,
        rect: [i32; 4],
        quantity: bool,
    ) {
        let [x, y, w, h] = rect;
        if let Some(icon) = self.icon(id, amount, &mut Vec::new()) {
            blit(&icon, screen, rect);
        } else {
            let label = font.fit_prefix(10, false, name, (w - 4).max(0));
            font.draw(screen, x + 2, y + 2, 10, WHITE, false, label);
        }
        let stackable = self
            .definition(id)
            .is_some_and(|d| d.stackable || d.certificate_template.is_some());
        if quantity && (amount != 1 || stackable) {
            let (label, color) = quantity_label(amount);
            font.draw(
                screen,
                x + 2,
                y + h - 12,
                10,
                crate::render::BLACK,
                true,
                &label,
            );
            font.draw(screen, x + 1, y + h - 13, 10, color, true, &label);
        }
    }
}

fn quantity_label(amount: u32) -> (String, u32) {
    if amount >= 10_000_000 {
        (format!("{}M", amount / 1_000_000), crate::render::GREEN)
    } else if amount >= 100_000 {
        (format!("{}K", amount / 1000), WHITE)
    } else {
        (amount.to_string(), GOLD)
    }
}

fn blit(icon: &Screen, screen: &mut Screen, [x, y, w, h]: [i32; 4]) {
    if w <= 0 || h <= 0 {
        return;
    }
    let scale = (w as f32 / WIDTH as f32)
        .min(h as f32 / HEIGHT as f32)
        .min(1.0);
    let dw = (WIDTH as f32 * scale) as i32;
    let dh = (HEIGHT as f32 * scale) as i32;
    let ox = x + (w - dw) / 2;
    let oy = y + (h - dh) / 2;
    for dy in 0..dh {
        for dx in 0..dw {
            let sx = dx as usize * WIDTH / dw as usize;
            let sy = dy as usize * HEIGHT / dh as usize;
            let color = icon.buf[sy * WIDTH + sx];
            if color != 0 {
                screen.px(ox + dx, oy + dy, color);
            }
        }
    }
}

/// RawModel.calculateNormals and SoftwareModel's inventory light. Project each
/// unit normal onto the fixed (-50,-10,-50) light before summing at shared
/// vertices. Lighting precedes the inventory resize and camera transforms.
fn lighting(model: &ModelData, definition: &ItemDef) -> Vec<[i32; 3]> {
    let ambient = 64 + i32::from(definition.ambient);
    // The integer length of the light vector is 71.
    let scale = (768 + 5 * i32::from(definition.contrast)) * 71 >> 8;
    let mut sums = vec![(0i64, 0i64); model.vx.len()];
    let mut lights = vec![[ambient; 3]; model.tri.len()];
    for (i, &tri) in model.tri.iter().enumerate() {
        let [a, b, c] = tri.map(usize::from);
        if [a, b, c].into_iter().any(|v| v >= sums.len()) {
            continue;
        }
        let edge =
            |v: usize| [&model.vx, &model.vy, &model.vz].map(|axis| axis[v].wrapping_sub(axis[a]));
        let u = edge(b);
        let v = edge(c);
        let mut normal = [0usize, 1, 2].map(|axis| {
            let j = (axis + 1) % 3;
            let k = (axis + 2) % 3;
            u[j].wrapping_mul(v[k])
                .wrapping_sub(u[k].wrapping_mul(v[j]))
        });
        while normal.iter().any(|n| !(-8192..=8192).contains(n)) {
            normal = normal.map(|n| n >> 1);
        }
        let norm = (f64::from(normal.iter().map(|n| n * n).sum::<i32>()).sqrt() as i32).max(1);
        let [nx, ny, nz] = normal.map(|n| n * 256 / norm);
        let dot = -50 * nx - 10 * ny - 50 * nz;
        match model.tri_render_type.get(i).copied().unwrap_or(0) {
            0 => {
                for vertex in [a, b, c] {
                    sums[vertex].0 += i64::from(dot);
                    sums[vertex].1 += 1;
                }
            }
            1 => lights[i] = [ambient + dot / (scale + scale / 2); 3],
            _ => (),
        }
    }
    for (i, &tri) in model.tri.iter().enumerate() {
        if model.tri_render_type.get(i).copied().unwrap_or(0) == 0 {
            lights[i] = tri.map(|v| {
                let (dot, count) = sums.get(usize::from(v)).copied().unwrap_or_default();
                ambient + (dot / (i64::from(scale) * count.max(1))) as i32
            });
        }
    }
    lights
}

fn palette_color(base: u16, light: i32) -> u32 {
    let lightness = (i32::from(base & 127) * light >> 7).clamp(2, 126) as u16;
    let [r, g, b] = rs_hsl_to_rgb((base & 0xff80) | lightness).map(|v| (v * 255.0) as u8);
    pack(r, g, b)
}

fn project(
    mesh: &ModelData,
    definition: &ItemDef,
    cache: Option<&DiskCache>,
    colors: &TextureColors,
) -> Screen {
    let mut screen = Screen::new(WIDTH, HEIGHT);
    let lights = lighting(mesh, definition);
    let mut textures = HashMap::new();
    let angle = |a: u16| (f32::from(a & 2047) * std::f32::consts::TAU / 2048.0).sin_cos();
    let (sp, cp) = angle(definition.angles[0]);
    let (sy, cy) = angle(definition.angles[1]);
    let (sz, cz) = angle(definition.angles[2]);
    let min_y = mesh
        .vy
        .iter()
        .map(|&y| y as f32 * f32::from(definition.resize[1]) / 128.0)
        .fold(0.0, f32::min);
    let height_offset = -min_y * 0.5;
    let zoom = f32::from(definition.zoom);
    let verts: Vec<_> = (0..mesh.vx.len())
        .map(|index| {
            let v = [mesh.vx[index], mesh.vy[index], mesh.vz[index]].map(|x| x as f32);
            let [mut x, mut y, mut z] =
                std::array::from_fn(|i| v[i] * f32::from(definition.resize[i]) / 128.0);
            (x, y) = (y * sz + x * cz, y * cz - x * sz);
            (x, z) = (z * sy + x * cy, z * cy - x * sy);
            x += f32::from(definition.offset[0]);
            y += sp * zoom + height_offset + f32::from(definition.offset[1]);
            z += cp * zoom + f32::from(definition.offset[1]);
            let camera_y = y * cp - z * sp;
            let depth = y * sp + z * cp;
            [
                16.0 + x * 512.0 / depth,
                16.0 + camera_y * 512.0 / depth,
                depth,
            ]
        })
        .collect();
    let mut depth = vec![f32::INFINITY; WIDTH * HEIGHT];
    let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| {
        (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
    };
    for (index, (&tri, &hsl)) in mesh.tri.iter().zip(&mesh.tri_color).enumerate() {
        let material = mesh.tri_material.get(index).copied().unwrap_or_default();
        if material == FaceMaterial::Hidden {
            continue;
        }
        let Some((&a, &b, &c)) = verts
            .get(usize::from(tri[0]))
            .zip(verts.get(usize::from(tri[1])))
            .zip(verts.get(usize::from(tri[2])))
            .map(|((a, b), c)| (a, b, c))
        else {
            continue;
        };
        if [a, b, c]
            .iter()
            .any(|v| v[2] < 50.0 || !v.iter().all(|n| n.is_finite()))
        {
            continue;
        }
        let area = edge(a, b, c[0], c[1]);
        // RT4 SoftwareModel tests (A-B) x (C-B) > 0 in screen space.
        if area > -0.01 {
            continue;
        }
        let replace = |value, pairs: &[(u16, u16)]| {
            pairs
                .iter()
                .fold(value, |id, &(from, to)| if id == from { to } else { id })
        };
        let mut base = replace(hsl, &definition.recolors);
        let texture = if let FaceMaterial::Texture(id) = material {
            let id = replace(id, &definition.retextures);
            base = colors.get(id).unwrap_or(base);
            let pixels = textures
                .entry(id)
                .or_insert_with(|| cache.and_then(|cache| render_texture(cache, id, 64)));
            pixels
                .as_deref()
                .zip(mesh.tri_uv.get(index).copied().flatten())
        } else {
            None
        };
        let light = lights[index].map(|v| v as f32);
        let x0 = a[0].min(b[0]).min(c[0]).floor().clamp(0.0, WIDTH as f32) as usize;
        let y0 = a[1].min(b[1]).min(c[1]).floor().clamp(0.0, HEIGHT as f32) as usize;
        let x1 = a[0].max(b[0]).max(c[0]).ceil().clamp(0.0, WIDTH as f32) as usize;
        let y1 = a[1].max(b[1]).max(c[1]).ceil().clamp(0.0, HEIGHT as f32) as usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let (sx, sy) = (x as f32 + 0.5, y as f32 + 0.5);
                let weights = [
                    edge(b, c, sx, sy) / area,
                    edge(c, a, sx, sy) / area,
                    edge(a, b, sx, sy) / area,
                ];
                if weights.iter().any(|&w| w < 0.0) {
                    continue;
                }
                let z = 1.0 / (weights[0] / a[2] + weights[1] / b[2] + weights[2] / c[2]);
                let i = y * WIDTH + x;
                if z < depth[i] {
                    let intensity =
                        (weights[0] * light[0] + weights[1] * light[1] + weights[2] * light[2])
                            .round() as i32;
                    let shade = if let Some((pixels, uv)) = texture {
                        let [tx, ty] = [0usize, 1].map(|axis| {
                            let value = z
                                * (weights[0] * uv[0][axis] / a[2]
                                    + weights[1] * uv[1][axis] / b[2]
                                    + weights[2] * uv[2][axis] / c[2]);
                            ((value * 64.0).floor() as i32).rem_euclid(64) as usize
                        });
                        let offset = (ty * 64 + tx) * 4;
                        if pixels[offset + 3] == 0 {
                            continue;
                        }
                        let rgb = [0usize, 1, 2].map(|channel| {
                            (i32::from(pixels[offset + channel]) * intensity.clamp(2, 126) / 128)
                                as u8
                        });
                        pack(rgb[0], rgb[1], rgb[2])
                    } else {
                        palette_color(base, intensity)
                    };
                    depth[i] = z;
                    screen.buf[i] = shade;
                }
            }
        }
    }
    screen
}

fn outline_and_shadow(screen: &mut Screen) {
    let original = screen.buf.clone();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let i = y * WIDTH + x;
            if original[i] == 0
                && ((x > 0 && original[i - 1] != 0)
                    || (x + 1 < WIDTH && original[i + 1] != 0)
                    || (y > 0 && original[i - WIDTH] != 0)
                    || (y + 1 < HEIGHT && original[i + WIDTH] != 0))
            {
                screen.buf[i] = pack(0, 0, 1);
            }
        }
    }
    for y in (1..HEIGHT).rev() {
        for x in (1..WIDTH).rev() {
            let i = y * WIDTH + x;
            if screen.buf[i] == 0 && screen.buf[i - WIDTH - 1] != 0 {
                screen.buf[i] = pack(48, 32, 32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_opcodes_preserve_projection_and_skip_unrelated_fields() {
        let data = [
            1, 0, 42, 2, b'A', 0, 4, 3, 232, 5, 1, 0, 6, 2, 0, 7, 255, 246, 8, 0, 12, 11, 23, 0,
            19, 24, 0, 20, 40, 1, 0, 10, 0, 11, 41, 1, 0, 12, 0, 13, 95, 3, 0, 100, 0, 50, 0, 5,
            101, 0, 51, 0, 10, 110, 0, 64, 113, 255, 114, 2, 125, 1, 2, 3, 249, 2, 0, 0, 0, 1, 0,
            0, 0, 42, 1, 0, 0, 2, b'B', 0, 0,
        ];
        let d = ItemDef::decode(&data).unwrap();
        assert_eq!(d.model, Some(42));
        assert_eq!(d.zoom, 1000);
        assert_eq!(d.angles, [256, 512, 768]);
        assert_eq!(d.offset, [-10, 12]);
        assert_eq!(d.recolors, [(10, 11)]);
        assert_eq!(d.retextures, [(12, 13)]);
        assert_eq!(d.resize, [64, 128, 128]);
        assert_eq!((d.ambient, d.contrast), (-1, 2));
        assert_eq!(d.variant(1), None);
        assert_eq!(d.variant(4), None);
        assert_eq!(d.variant(5), Some(50));
        assert_eq!(d.variant(10), Some(51));
        assert_eq!(d.variant(u32::MAX), Some(51));
        assert!(ItemDef::decode(&data[..data.len() - 1]).is_none());
        assert!(ItemDef::decode(&[1, 0]).is_none());
        assert!(ItemDef::decode(&[250, 0]).is_none());
    }

    fn triangle() -> ModelData {
        ModelData {
            vx: vec![-30, 30, 0],
            vy: vec![-30, -30, 30],
            vz: vec![0; 3],
            tri: vec![[0, 2, 1]],
            tri_color: vec![(7 << 7) | 64],
            ..Default::default()
        }
    }

    #[test]
    fn lighting_matches_inventory_model_normals_and_per_item_overrides() {
        let mut mesh = triangle();
        let mut def = ItemDef::default();
        // Normal is (0, 0, -256). Smooth faces use 12800 / 213,
        // whereas flat faces use 12800 / (213 + 106).
        assert_eq!(lighting(&mesh, &def), [[124; 3]]);
        mesh.tri_render_type = vec![1];
        assert_eq!(lighting(&mesh, &def), [[104; 3]]);
        mesh.tri_render_type = vec![0];
        def.ambient = 5;
        def.contrast = 20;
        assert_eq!(lighting(&mesh, &def), [[122; 3]]);
        mesh.tri.push([0, 1, 2]);
        assert_eq!(lighting(&mesh, &def), [[69; 3]; 2]);
        mesh.tri_render_type.push(1);
        assert_eq!(lighting(&mesh, &def)[0], [122; 3]);
        assert_eq!(palette_color(64, -100), palette_color(64, 4));
        assert_eq!(palette_color(64, 300), palette_color(64, 252));
    }

    #[test]
    fn projection_uses_item_zoom_angles_and_offsets() {
        let mesh = triangle();
        let project =
            |mesh: &ModelData, d: &ItemDef| project(mesh, d, None, &TextureColors::default());
        let mut d = ItemDef::default();
        let near = project(&mesh, &d);
        assert!(near.buf.contains(&palette_color(mesh.tri_color[0], 124)));
        assert!(near.buf.contains(&0));
        let mut back = triangle();
        back.tri[0].swap(0, 2);
        assert!(project(&back, &d).buf.iter().all(|&pixel| pixel == 0));
        d.zoom = 4000;
        let far = project(&mesh, &d);
        assert!(
            far.buf.iter().filter(|&&p| p != 0).count()
                < near.buf.iter().filter(|&&p| p != 0).count()
        );
        d.offset[0] = 30;
        assert_ne!(far.buf, project(&mesh, &d).buf);
        d.angles[2] = 512;
        assert_ne!(far.buf, project(&mesh, &d).buf);
    }

    #[test]
    fn outlines_leave_transparent_background_and_blits_clip() {
        let mut icon = Screen::new(WIDTH, HEIGHT);
        icon.buf[16 * WIDTH + 16] = WHITE;
        outline_and_shadow(&mut icon);
        assert_eq!(icon.buf[0], 0);
        assert_eq!(icon.buf[16 * WIDTH + 15], pack(0, 0, 1));
        assert_eq!(icon.buf[18 * WIDTH + 17], pack(48, 32, 32));
        let mut screen = Screen::new(20, 20);
        screen.clear(GOLD);
        blit(&icon, &mut screen, [-12, -12, WIDTH as i32, HEIGHT as i32]);
        assert_eq!(screen.buf[4 * 20 + 4], WHITE);
        assert_eq!(screen.buf[0], GOLD);
    }

    #[test]
    fn missing_cache_keeps_readable_fallback_and_quantities() {
        let mut icons = ItemIcons::new(None);
        let mut screen = Screen::new(100, 50);
        icons.draw(
            &mut screen,
            &mut Font::embedded(),
            995,
            42,
            "Coins",
            [0, 0, 90, 40],
            true,
        );
        assert!(screen.buf.iter().any(|&p| p != 0));
        assert_eq!(quantity_label(99_999), ("99999".into(), GOLD));
        assert_eq!(quantity_label(100_000), ("100K".into(), WHITE));
        assert_eq!(
            quantity_label(10_000_000),
            ("10M".into(), crate::render::GREEN)
        );
    }

    #[test]
    #[ignore = "needs the original 530 cache packaged by the release workflow"]
    fn real_cache_inventory_icons_and_count_variants() {
        let dir = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let mut icons = ItemIcons::new(Some(Path::new(&dir)));
        for id in [995, 1277, 1511, 1512, 385] {
            let icon = icons
                .icon(id, 1, &mut Vec::new())
                .expect("original inventory model");
            assert!(icon.buf.iter().any(|&p| p != 0), "item {id}");
            assert!(icon.buf.iter().any(|&p| p == 0), "transparent item {id}");
        }
        let one = icons.icon(995, 1, &mut Vec::new()).unwrap();
        let many = icons.icon(995, 10_000, &mut Vec::new()).unwrap();
        assert_ne!(one.buf, many.buf, "coin pile follows count variants");
        let same_variant = icons.icon(995, 10_001, &mut Vec::new()).unwrap();
        assert!(Arc::ptr_eq(&many, &same_variant));
        assert!(icons.icon(1512, 1, &mut Vec::new()).is_some(), "noted logs");
    }
}
