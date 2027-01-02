//! Real 530 cache model data and animation definitions.
//!
//! Formats ported from the 435-family refactored client (which the 530
//! client descends from):
//! * **Models** — index 7 group `id`, single file (upstream
//!   `Model(byte[])`): header at `len-18`, then delta-chained vertices and
//!   triangles split into interleaved sections.
//! * **Loc (object) definitions** — config index 2, group 6 (upstream
//!   `GameObjectDefinitionLoader`): opcode stream picking model ids per
//!   loc shape, recolours and placement offsets.
//! * **NPC definitions** — config index 2, group 9 (upstream
//!   `ActorDefinitionLoader`): composite model ids, recolours, animations.
//! * **Animation sequences** — config index 2, group 12 (upstream
//!   `AnimationSequence.decodeAnimationSequence`).
//! * **Frames + framemaps** — index 0 groups hold the frames of one
//!   skeleton (each frame file prefixed with its u16 framemap id), index 1
//!   group `id` file 0 holds the framemap (bone list per label).
//! * **Frame application** — upstream `Model.method825`/`method811`: pivot,
//!   translate, rotate (2048-unit angles) and scale per label.

mod bas;
mod projection;
pub use bas::{decode_bas_def, BasDef};

use self::projection::{Projection, Projector};
use crate::cache::{CacheError, DiskCache};

/// Where definitions live in the 530 cache (from the upstream 2009scape
/// server reading this exact cache): packed as `archive = id / stride`,
/// `file = id % stride`.
pub const LOC_DEF_INDEX: u8 = 16; // scenery, stride 256
pub const NPC_DEF_INDEX: u8 = 18; // actors, stride 128
pub const SEQ_DEF_INDEX: u8 = 20; // animation sequences, stride 128
pub const ITEM_DEF_INDEX: u8 = 19; // items, stride 256
/// Misc config groups (structs, render anims...) live in index 2 by group.
pub const CONFIG_INDEX: u8 = 2;
/// The model index (one group per model, single sub-file).
pub const MODEL_INDEX: u8 = 7;
/// Frame archives (one group per skeleton) and the framemap index.
pub const FRAME_INDEX: u8 = 0;
pub const FRAMEMAP_INDEX: u8 = 1;

// ---- cursor ----------------------------------------------------------------

/// Big-endian cursor with the classic RS unsigned "smart" (1 byte below
/// 0x80, else two bytes with the high bit folded away).
struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    fn u8(&mut self) -> Result<u32, CacheError> {
        let v = *self
            .data
            .get(self.pos)
            .ok_or_else(|| CacheError::CorruptModel("unexpected end".into()))?;
        self.pos += 1;
        Ok(v as u32)
    }

    fn u32(&mut self) -> Result<u32, CacheError> {
        if self.pos + 4 > self.data.len() {
            return Err(CacheError::CorruptModel("unexpected end in u32".into()));
        }
        let v = u32::from_be_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }

    fn u16(&mut self) -> Result<u32, CacheError> {
        if self.pos + 2 > self.data.len() {
            return Err(CacheError::CorruptModel("unexpected end in u16".into()));
        }
        let v = u16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]) as u32;
        self.pos += 2;
        Ok(v)
    }

    /// The model/animation "signed smart" (upstream `readSignedSmart` /
    /// runejs `getUnsignedSmart`): 1 byte below 0x80 means `b - 64`, two
    /// bytes mean `u16 - 49152`.
    fn smart(&mut self) -> Result<i32, CacheError> {
        let peek = *self
            .data
            .get(self.pos)
            .ok_or_else(|| CacheError::CorruptModel("unexpected end in smart".into()))?;
        if peek < 128 {
            self.pos += 1;
            Ok(peek as i32 - 64)
        } else {
            Ok(self.u16()? as i32 - 49_152)
        }
    }

    fn string(&mut self) -> Result<String, CacheError> {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != 0 {
            self.pos += 1;
        }
        if self.pos >= self.data.len() {
            return Err(CacheError::CorruptModel("unterminated string".into()));
        }
        let s = String::from_utf8_lossy(&self.data[start..self.pos]).into_owned();
        self.pos += 1; // NUL
        Ok(s)
    }
}

// ---- models ----------------------------------------------------------------

/// What a model face draws. A texture id can be rendered as its average
/// color when the renderer does not have texture mapping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FaceMaterial {
    #[default]
    Color,
    Texture(u16),
    Hidden,
}

/// A decoded, animatable model: vertices in cache model units (128 per
/// tile, +Y down) and indexed triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelData {
    pub vx: Vec<i32>,
    pub vy: Vec<i32>,
    pub vz: Vec<i32>,
    /// Per-vertex animation label (upstream `vertexSkins`), when present.
    pub skins: Option<Vec<u8>>,
    /// Triangle vertex indices.
    pub tri: Vec<[u16; 3]>,
    /// Packed 16-bit HSL color per triangle (6 hue, 3 saturation, 7 luminance).
    pub tri_color: Vec<u16>,
    /// Draw properties per triangle; empty for models without metadata.
    pub tri_material: Vec<FaceMaterial>,
    /// RawModel.triangleInfo, 0 for smooth normals and 1 for flat shading.
    pub tri_render_type: Vec<u8>,
    /// Per-triangle alpha (0 = opaque), when present.
    pub tri_alpha: Option<Vec<u8>>,
    /// Per-face texture coordinates in original model space (RT4
    /// or implicit mappings). Empty for an untextured model.
    pub tri_uv: Vec<Option<[[f32; 2]; 3]>>,
}

impl ModelData {
    /// Rotates the model a quarter turn about the up axis (upstream
    /// `method813`/`method819`/`method824`, orientation 0-3).
    pub fn rotate_y_quarter(&mut self, quarter: u8) {
        match quarter & 3 {
            1 => {
                for i in 0..self.vx.len() {
                    let x = self.vx[i];
                    self.vx[i] = self.vz[i];
                    self.vz[i] = -x;
                }
            }
            2 => {
                for i in 0..self.vx.len() {
                    self.vx[i] = -self.vx[i];
                    self.vz[i] = -self.vz[i];
                }
            }
            3 => {
                for i in 0..self.vx.len() {
                    let z = self.vz[i];
                    self.vz[i] = self.vx[i];
                    self.vx[i] = -z;
                }
            }
            _ => {}
        }
    }

    /// Mirrors the model north-south (upstream `method818`), flipping the
    /// triangle winding with it.
    pub fn mirror_z(&mut self) {
        for z in &mut self.vz {
            *z = -*z;
        }
        for t in &mut self.tri {
            t.swap(0, 2);
        }
    }

    /// Per-label vertex groups (upstream `createBones`): label id -> vertex
    /// indices. `None` when the model carries no vertex skins (static).
    pub fn vertex_groups(&self) -> Option<Vec<Vec<u32>>> {
        let skins = self.skins.as_ref()?;
        let mut max_label = 0usize;
        for &s in skins {
            max_label = max_label.max(s as usize);
        }
        let mut groups: Vec<Vec<u32>> = vec![Vec::new(); max_label + 1];
        for (v, &s) in skins.iter().enumerate() {
            groups[s as usize].push(v as u32);
        }
        Some(groups)
    }

    /// Applies one animation frame (upstream `Model.method825` +
    /// `method811`). `groups` comes from [`ModelData::vertex_groups`].
    /// Types: 0 pivot, 1 translate, 2 rotate, 3 scale. Type 5 (triangle
    /// alpha) is applied to `tri_alpha` when present.
    pub fn apply_frame(&mut self, groups: &[Vec<u32>], frame: &FrameDef, map: &Framemap) {
        let (mut pivot_x, mut pivot_y, mut pivot_z) = (0i32, 0i32, 0i32);
        let label = |i: usize| -> (u8, &[u8]) {
            let t = map.types.get(i).copied().unwrap_or(0);
            (t, map.maps.get(i).map(|m| m.as_slice()).unwrap_or(&[]))
        };
        for step in 0..frame.index_frame_ids.len() {
            let idx = frame.index_frame_ids[step];
            let (ty, bones) = label(idx);
            let (dx, dy, dz) = (
                frame.tx[step] as i32,
                frame.ty[step] as i32,
                frame.tz[step] as i32,
            );
            match ty {
                0 => {
                    let (mut sx, mut sy, mut sz, mut n) = (0i64, 0i64, 0i64, 0u32);
                    for &b in bones {
                        if let Some(verts) = groups.get(b as usize) {
                            for &v in verts {
                                sx += self.vx[v as usize] as i64;
                                sy += self.vy[v as usize] as i64;
                                sz += self.vz[v as usize] as i64;
                                n += 1;
                            }
                        }
                    }
                    if n > 0 {
                        pivot_x = (sx / n as i64 + dx as i64) as i32;
                        pivot_y = (sy / n as i64 + dy as i64) as i32;
                        pivot_z = (sz / n as i64 + dz as i64) as i32;
                    } else {
                        pivot_x = dx;
                        pivot_y = dy;
                        pivot_z = dz;
                    }
                }
                1 => {
                    for &b in bones {
                        if let Some(verts) = groups.get(b as usize) {
                            for &v in verts {
                                self.vx[v as usize] += dx;
                                self.vy[v as usize] += dy;
                                self.vz[v as usize] += dz;
                            }
                        }
                    }
                }
                2 => {
                    // 2048-unit angles (see the sine tables); (v - pivot),
                    // rotate about Z, X then Y, restore the pivot.
                    // AnimFrame packs the low eight angle bits separately
                    // from the three fine bits; SoftwareModel applies Z, X,
                    // then Y using the matching transform component.
                    let (az, ax, ay) = (bone_angle(dz), bone_angle(dx), bone_angle(dy));
                    let (sz, cz) = trig(az);
                    let (sx, cx) = trig(ax);
                    let (sy, cy) = trig(ay);
                    for &b in bones {
                        if let Some(verts) = groups.get(b as usize) {
                            for &v in verts {
                                let v = v as usize;
                                let (mut x, mut y, mut z) = (
                                    self.vx[v] - pivot_x,
                                    self.vy[v] - pivot_y,
                                    self.vz[v] - pivot_z,
                                );
                                if az != 0 {
                                    let nx = (y * sz + x * cz + 32767) >> 16;
                                    y = (y * cz - x * sz + 32767) >> 16;
                                    x = nx;
                                }
                                if ax != 0 {
                                    let ny = (y * cx - z * sx + 32767) >> 16;
                                    z = (y * sx + z * cx + 32767) >> 16;
                                    y = ny;
                                }
                                if ay != 0 {
                                    let nx = (z * sy + x * cy + 32767) >> 16;
                                    z = (z * cy - x * sy + 32767) >> 16;
                                    x = nx;
                                }
                                self.vx[v] = x + pivot_x;
                                self.vy[v] = y + pivot_y;
                                self.vz[v] = z + pivot_z;
                            }
                        }
                    }
                }
                3 => {
                    for &b in bones {
                        if let Some(verts) = groups.get(b as usize) {
                            for &v in verts {
                                let v = v as usize;
                                self.vx[v] = (self.vx[v] - pivot_x) * dx / 128 + pivot_x;
                                self.vy[v] = (self.vy[v] - pivot_y) * dy / 128 + pivot_y;
                                self.vz[v] = (self.vz[v] - pivot_z) * dz / 128 + pivot_z;
                            }
                        }
                    }
                }
                5 => {
                    // triangle alpha animation: not rendered (no transparent
                    // pass on the world pipeline yet); skipped deliberately
                }
                _ => {}
            }
        }
    }
}

/// Project a triangle to the authored planar texture basis (GlModel's
/// texture type 0). The implicit mapping is the RT4 OpenGL default.
fn face_uv(model: &ModelData, face: [u16; 3], mapping: Option<[u16; 3]>) -> Option<[[f32; 2]; 3]> {
    let Some([p, m, n]) = mapping else {
        return Some([[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
    };
    let vertex = |i| {
        let i = usize::from(i);
        Some([
            *model.vx.get(i)? as f32,
            *model.vy.get(i)? as f32,
            *model.vz.get(i)? as f32,
        ])
    };
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let origin = vertex(p)?;
    let u = sub(vertex(m)?, origin);
    let v = sub(vertex(n)?, origin);
    let (uu, uv, vv) = (dot(u, u), dot(u, v), dot(v, v));
    let det = uu * vv - uv * uv;
    if det <= f32::EPSILON {
        return None;
    }
    let mut result = [[0.0; 2]; 3];
    for (dst, id) in result.iter_mut().zip(face) {
        let delta = sub(vertex(id)?, origin);
        let (du, dv) = (dot(delta, u), dot(delta, v));
        *dst = [(du * vv - dv * uv) / det, (dv * uu - du * uv) / det];
    }
    Some(result)
}

fn apply_texture_mappings(
    model: &mut ModelData,
    pointers: &[Option<usize>],
    mappings: &[Option<[u16; 3]>],
    projections: &[Option<Projection>],
) {
    if !model
        .tri_material
        .iter()
        .any(|mat| matches!(mat, FaceMaterial::Texture(_)))
    {
        return;
    }
    let projectors: Vec<_> = projections
        .iter()
        .zip(projection::centers(model, pointers, projections.len()))
        .map(|(&projection, center)| projection.map(|p| Projector::new(p, center)))
        .collect();
    model.tri_uv = model
        .tri
        .iter()
        .zip(&model.tri_material)
        .zip(pointers)
        .map(|((&face, mat), pointer)| {
            if !matches!(mat, FaceMaterial::Texture(_)) {
                return None;
            }
            match pointer {
                None => face_uv(model, face, None),
                Some(index) => {
                    if let Some(Some(projector)) = projectors.get(*index) {
                        projector.uv(face.map(|v| projection::point(model, v)))
                    } else {
                        face_uv(model, face, Some((*mappings.get(*index)?)?))
                    }
                }
            }
        })
        .collect();
}

/// Fixed-point sine/cosine in 16.16 units for a 2048-unit angle, matching
/// the client's `SINE`/`COSINE` tables.
/// The 11-bit angle unpacking from rt4-client's AnimFrame.java.
fn bone_angle(packed: i32) -> i32 {
    ((packed & 0xFF) << 3) + ((packed >> 8) & 0x7)
}

fn trig(angle: i32) -> (i32, i32) {
    const TAU: f64 = std::f64::consts::TAU;
    let radians = (angle & 0x7FF) as f64 * TAU / 2048.0;
    let s = (radians.sin() * 65536.0) as i32;
    let c = (radians.cos() * 65536.0) as i32;
    (s, c)
}

/// Decodes a raw model file (index 7 payload). The cache carries two model
/// generations (verified against the real 530 cache): the old format with
/// its 18-byte header at the end, and the newer "type 1" format flagged by
/// an `FF FF` trailer with a 21-byte header at `len - 23` (upstream
/// runejs/RuneLite `ModelLoader`). Sections are self-checking: every
/// sub-section cursor must land exactly on the next section offset.
pub fn decode_model(data: &[u8]) -> Result<ModelData, CacheError> {
    let n = data.len();
    if n >= 2 && data[n - 2] == 0xFF && data[n - 1] == 0xFF {
        return decode_model_type1(data);
    }
    decode_model_old(data)
}

/// The old model format (18-byte header at `len - 18`).
fn decode_model_old(data: &[u8]) -> Result<ModelData, CacheError> {
    if data.len() < 19 {
        return Err(CacheError::CorruptModel("model shorter than header".into()));
    }
    let mut header = Cursor::new(data, data.len() - 18);
    let vertex_count = header.u16()? as usize;
    let triangle_count = header.u16()? as usize;
    let textured_triangle_count = header.u8()? as usize;
    let has_face_types = header.u8()? != 0;
    let model_priority = header.u8()?;
    let has_face_alphas = header.u8()? != 0;
    let has_face_skins = header.u8()? != 0;
    let has_vertex_skins = header.u8()? != 0;
    let vx_sub = header.u16()? as usize;
    let vy_sub = header.u16()? as usize;
    let vz_sub = header.u16()? as usize;
    let indices_sub = header.u16()? as usize;

    let mut offset = 0usize;
    let vertex_flags_at = offset;
    offset += vertex_count;
    let triangle_types_at = offset;
    offset += triangle_count;
    let triangle_priority_at = if model_priority == 255 {
        let at = offset;
        offset += triangle_count;
        at
    } else {
        usize::MAX
    };
    let triangle_skin_at = if has_face_skins {
        let at = offset;
        offset += triangle_count;
        at
    } else {
        usize::MAX
    };
    let texture_pointer_at = if has_face_types {
        let at = offset;
        offset += triangle_count;
        at
    } else {
        usize::MAX
    };
    let vertex_skins_at = if has_vertex_skins {
        let at = offset;
        offset += vertex_count;
        at
    } else {
        usize::MAX
    };
    let triangle_alpha_at = if has_face_alphas {
        let at = offset;
        offset += triangle_count;
        at
    } else {
        usize::MAX
    };
    let face_indices_at = offset;
    offset += indices_sub;
    let face_colors_at = offset;
    offset += triangle_count * 2;
    let face_mappings_at = offset;
    offset += textured_triangle_count * 6;
    let vertices_x_at = offset;
    offset += vx_sub;
    let vertices_y_at = offset;
    offset += vy_sub;
    let vertices_z_at = offset;
    offset += vz_sub;
    if offset > data.len() {
        return Err(CacheError::CorruptModel("sections overrun the file".into()));
    }

    let mut model = ModelData {
        vx: Vec::with_capacity(vertex_count),
        vy: Vec::with_capacity(vertex_count),
        vz: Vec::with_capacity(vertex_count),
        skins: has_vertex_skins.then(|| Vec::with_capacity(vertex_count)),
        tri: vec![[0u16; 3]; triangle_count],
        tri_color: Vec::with_capacity(triangle_count),
        tri_material: Vec::with_capacity(triangle_count),
        tri_render_type: Vec::with_capacity(triangle_count),
        tri_alpha: has_face_alphas.then(|| Vec::with_capacity(triangle_count)),
        tri_uv: Vec::new(),
    };

    // vertices: flags in one section, per-axis deltas in their own
    let mut flags = Cursor::new(data, vertex_flags_at);
    let mut xs = Cursor::new(data, vertices_x_at);
    let mut ys = Cursor::new(data, vertices_y_at);
    let mut zs = Cursor::new(data, vertices_z_at);
    let mut skins = Cursor::new(data, vertex_skins_at);
    let (mut bx, mut by, mut bz) = (0i32, 0i32, 0i32);
    for _ in 0..vertex_count {
        let flag = flags.u8()?;
        let dx = if flag & 1 != 0 { xs.smart()? } else { 0 };
        let dy = if flag & 2 != 0 { ys.smart()? } else { 0 };
        let dz = if flag & 4 != 0 { zs.smart()? } else { 0 };
        bx += dx;
        by += dy;
        bz += dz;
        model.vx.push(bx);
        model.vy.push(by);
        model.vz.push(bz);
        if let Some(s) = model.skins.as_mut() {
            s.push(skins.u8()? as u8);
        }
    }
    let check = |c: &Cursor, end: usize, name: &str| -> Result<(), CacheError> {
        if c.pos != end {
            return Err(CacheError::CorruptModel(format!(
                "{name} section consumed {} bytes, expected {end}",
                c.pos
            )));
        }
        Ok(())
    };
    check(&xs, vertices_x_at + vx_sub, "vertex X")?;
    check(&ys, vertices_y_at + vy_sub, "vertex Y")?;
    check(&zs, vertices_z_at + vz_sub, "vertex Z")?;

    // triangle metadata: colors in one section, type/priority/alpha/skin
    // each in their own
    let mut colors = Cursor::new(data, face_colors_at);
    let mut draw_types =
        (texture_pointer_at != usize::MAX).then(|| Cursor::new(data, texture_pointer_at));
    let mut priorities =
        (triangle_priority_at != usize::MAX).then(|| Cursor::new(data, triangle_priority_at));
    let mut alphas =
        (triangle_alpha_at != usize::MAX).then(|| Cursor::new(data, triangle_alpha_at));
    let mut tri_skins =
        (triangle_skin_at != usize::MAX).then(|| Cursor::new(data, triangle_skin_at));
    let mut texture_pointers = Vec::new();
    for _ in 0..triangle_count {
        let color = colors.u16()? as u16;
        let flags = draw_types.as_mut().map_or(Ok(0), Cursor::u8)?;
        model.tri_render_type.push((flags & 1) as u8);
        let alpha = alphas.as_mut().map_or(Ok(0), Cursor::u8)? as u8;
        // In the old format, bit 1 means the color word holds a texture id.
        let textured = flags & 2 != 0 && color != u16::MAX;
        texture_pointers.push(textured.then_some((flags >> 2) as usize));
        model.tri_color.push(if textured { 127 } else { color });
        model.tri_material.push(if alpha == 255 {
            FaceMaterial::Hidden
        } else if textured {
            FaceMaterial::Texture(color)
        } else {
            FaceMaterial::Color
        });
        if let Some(p) = priorities.as_mut() {
            let _ = p.u8()?;
        }
        if let Some(values) = model.tri_alpha.as_mut() {
            values.push(alpha);
        }
        if let Some(s) = tri_skins.as_mut() {
            let _ = s.u8()?;
        }
    }

    // triangle indices: per-triangle type byte + delta-chained smart values
    let mut types = Cursor::new(data, triangle_types_at);
    let mut indices = Cursor::new(data, face_indices_at);
    let (mut px, mut py, mut pz, mut pos) = (0u32, 0u32, 0u32, 0u32);
    for tri in model.tri.iter_mut() {
        let t = types.u8()?;
        match t {
            1 => {
                px = (indices.smart()? + pos as i32) as u32;
                pos = px;
                py = (indices.smart()? + pos as i32) as u32;
                pos = py;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            2 => {
                px = pz;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            3 => {
                py = pz;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            4 => {
                std::mem::swap(&mut px, &mut py);
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            _ => return Err(CacheError::CorruptModel(format!("triangle type {t}"))),
        }
    }
    if indices.pos != face_indices_at + indices_sub {
        return Err(CacheError::CorruptModel(format!(
            "index section consumed {} of {} bytes",
            indices.pos - face_indices_at,
            indices_sub
        )));
    }

    // sanity: every index in range (textured triangle mappings are unused)
    let vc = vertex_count;
    for (t, tri) in model.tri.iter().enumerate() {
        for &i in tri {
            if i as usize >= vc {
                return Err(CacheError::CorruptModel(format!(
                    "triangle {t} references vertex {i} of {vc}"
                )));
            }
        }
    }
    if textured_triangle_count > 0 {
        let mut r = Cursor::new(data, face_mappings_at);
        let mut mappings = Vec::with_capacity(textured_triangle_count);
        for _ in 0..textured_triangle_count {
            mappings.push(Some([r.u16()? as u16, r.u16()? as u16, r.u16()? as u16]));
        }
        apply_texture_mappings(&mut model, &texture_pointers, &mappings, &[]);
    }
    Ok(model)
}

/// The newer model format (trailer `FF FF`, 21-byte header at `len - 23`,
/// upstream RuneLite `ModelLoader.decodeType1`). Keep material ids, but
/// skip texture coordinates/geometry until the renderer can sample textures.
fn decode_model_type1(data: &[u8]) -> Result<ModelData, CacheError> {
    let n = data.len();
    if n < 25 {
        return Err(CacheError::CorruptModel(
            "type1 model shorter than header".into(),
        ));
    }
    let mut h = Cursor::new(data, n - 23);
    let vertex_count = h.u16()? as usize;
    let face_count = h.u16()? as usize;
    let tex_faces = h.u8()? as usize;
    let has_render_types = h.u8()? != 0;
    let priority = h.u8()?;
    let has_transparency = h.u8()? != 0;
    let has_transp_groups = h.u8()? != 0;
    let has_textures = h.u8()? != 0;
    let has_vertex_groups = h.u8()? != 0;
    let vx_sub = h.u16()? as usize;
    let vy_sub = h.u16()? as usize;
    let vz_sub = h.u16()? as usize;
    let indices_sub = h.u16()? as usize;
    let tex_coords_sub = h.u16()? as usize;

    // texture render types at offset 0, then the classic sections
    let mut tex_types = Cursor::new(data, 0);
    let mut mapping_types = Vec::with_capacity(tex_faces);
    let mut t_flat = 0usize; // type 0 (flat textured faces)
    let mut t_geo = 0usize; // types 1..=3 (geometric textured faces)
    let mut t_geo2 = 0usize; // type 2 (carry an extra UV pair)
    for _ in 0..tex_faces {
        let t = tex_types.u8()? as u8;
        mapping_types.push(t);
        if t == 0 {
            t_flat += 1;
        }
        if (1..=3).contains(&t) {
            t_geo += 1;
        }
        if t == 2 {
            t_geo2 += 1;
        }
    }

    let mut off = tex_faces;
    let vertex_flags_at = off;
    off += vertex_count;
    let render_types_at = if has_render_types {
        let at = off;
        off += face_count;
        at
    } else {
        usize::MAX
    };
    let face_types_at = off;
    off += face_count;
    let priorities_at = if priority == 255 {
        let at = off;
        off += face_count;
        at
    } else {
        usize::MAX
    };
    let transp_groups_at = if has_transp_groups {
        let at = off;
        off += face_count;
        at
    } else {
        usize::MAX
    };
    let vertex_groups_at = if has_vertex_groups {
        let at = off;
        off += vertex_count;
        at
    } else {
        usize::MAX
    };
    let transparencies_at = if has_transparency {
        let at = off;
        off += face_count;
        at
    } else {
        usize::MAX
    };
    let face_indices_at = off;
    off += indices_sub;
    let face_textures_at = if has_textures {
        let at = off;
        off += face_count * 2;
        at
    } else {
        usize::MAX
    };
    let tex_coords_at = off;
    off += tex_coords_sub;
    let face_colors_at = off;
    off += face_count * 2;
    let vertices_x_at = off;
    off += vx_sub;
    let vertices_y_at = off;
    off += vy_sub;
    let vertices_z_at = off;
    off += vz_sub;
    let face_mappings_at = off;
    // Type 0 stores three vertex indices; projected types store an axis,
    // scale, rotation, direction and speed. Type 2 adds two translation bytes.
    off += t_flat * 6 + t_geo * 15 + t_geo2 * 2;
    if off != n - 23 {
        return Err(CacheError::CorruptModel(format!(
            "type1 sections end at {off}, header starts at {}",
            n - 23
        )));
    }

    let mut model = ModelData {
        vx: Vec::with_capacity(vertex_count),
        vy: Vec::with_capacity(vertex_count),
        vz: Vec::with_capacity(vertex_count),
        skins: has_vertex_groups.then(|| Vec::with_capacity(vertex_count)),
        tri: vec![[0u16; 3]; face_count],
        tri_color: Vec::with_capacity(face_count),
        tri_material: Vec::with_capacity(face_count),
        tri_render_type: Vec::with_capacity(face_count),
        tri_alpha: has_transparency.then(|| Vec::with_capacity(face_count)),
        tri_uv: Vec::new(),
    };

    // vertices: flags, then per-axis signed-smart deltas, then groups
    let mut flags = Cursor::new(data, vertex_flags_at);
    let mut xs = Cursor::new(data, vertices_x_at);
    let mut ys = Cursor::new(data, vertices_y_at);
    let mut zs = Cursor::new(data, vertices_z_at);
    let mut groups = Cursor::new(data, vertex_groups_at);
    let (mut bx, mut by, mut bz) = (0i32, 0i32, 0i32);
    for _ in 0..vertex_count {
        let flag = flags.u8()?;
        let dx = if flag & 1 != 0 { xs.smart()? } else { 0 };
        let dy = if flag & 2 != 0 { ys.smart()? } else { 0 };
        let dz = if flag & 4 != 0 { zs.smart()? } else { 0 };
        bx += dx;
        by += dy;
        bz += dz;
        model.vx.push(bx);
        model.vy.push(by);
        model.vz.push(bz);
        if let Some(s) = model.skins.as_mut() {
            s.push(groups.u8()? as u8);
        }
    }
    let check = |c: &Cursor, end: usize, name: &str| -> Result<(), CacheError> {
        if c.pos != end {
            return Err(CacheError::CorruptModel(format!(
                "{name} section consumed {} bytes, expected {end}",
                c.pos
            )));
        }
        Ok(())
    };
    check(&xs, vertices_x_at + vx_sub, "vertex X")?;
    check(&ys, vertices_y_at + vy_sub, "vertex Y")?;
    check(&zs, vertices_z_at + vz_sub, "vertex Z")?;

    // faces: colors, then optional render types / priorities / transparency
    let mut colors = Cursor::new(data, face_colors_at);
    let mut render_types =
        (render_types_at != usize::MAX).then(|| Cursor::new(data, render_types_at));
    let mut priorities = (priorities_at != usize::MAX).then(|| Cursor::new(data, priorities_at));
    let mut transp_groups =
        (transp_groups_at != usize::MAX).then(|| Cursor::new(data, transp_groups_at));
    let mut alphas =
        (transparencies_at != usize::MAX).then(|| Cursor::new(data, transparencies_at));
    let mut textures =
        (face_textures_at != usize::MAX).then(|| Cursor::new(data, face_textures_at));
    let mut tex_coords = Cursor::new(data, tex_coords_at);
    let mut texture_pointers = Vec::new();
    for _ in 0..face_count {
        model.tri_color.push(colors.u16()? as u16);
        let render_type = render_types.as_mut().map_or(Ok(0), Cursor::u8)?;
        model.tri_render_type.push(render_type as u8);
        if let Some(p) = priorities.as_mut() {
            let _ = p.u8()?;
        }
        let alpha = alphas.as_mut().map_or(Ok(0), Cursor::u8)? as u8;
        if let Some(values) = model.tri_alpha.as_mut() {
            values.push(alpha);
        }
        if let Some(g) = transp_groups.as_mut() {
            let _ = g.u8()?;
        }
        let texture_id = textures.as_mut().map_or(Ok(0), Cursor::u16)? as u16;
        let texture = if texture_id != 0 && texture_id != u16::MAX {
            let coord = if tex_faces == 0 { 0 } else { tex_coords.u8()? };
            texture_pointers.push(coord.checked_sub(1).map(|coord| coord as usize));
            Some(texture_id - 1)
        } else {
            texture_pointers.push(None);
            None
        };
        model
            .tri_material
            .push(if render_type == 2 || alpha == 255 {
                // These faces are internal/hidden, even when their color is zero.
                FaceMaterial::Hidden
            } else {
                texture.map_or(FaceMaterial::Color, FaceMaterial::Texture)
            });
    }

    // indices: face types + chained signed-smart deltas
    let mut types = Cursor::new(data, face_types_at);
    let mut indices = Cursor::new(data, face_indices_at);
    let (mut px, mut py, mut pz, mut pos) = (0u32, 0u32, 0u32, 0u32);
    for tri in model.tri.iter_mut() {
        let t = types.u8()?;
        match t {
            1 => {
                px = (indices.smart()? + pos as i32) as u32;
                pos = px;
                py = (indices.smart()? + pos as i32) as u32;
                pos = py;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            2 => {
                px = pz;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            3 => {
                py = pz;
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            4 => {
                std::mem::swap(&mut px, &mut py);
                pz = (indices.smart()? + pos as i32) as u32;
                pos = pz;
                *tri = [px as u16, py as u16, pz as u16];
            }
            _ => return Err(CacheError::CorruptModel(format!("triangle type {t}"))),
        }
    }
    check(&indices, face_indices_at + indices_sub, "face indices")?;

    let vc = vertex_count;
    for (t, tri) in model.tri.iter().enumerate() {
        for &i in tri {
            if i as usize >= vc {
                return Err(CacheError::CorruptModel(format!(
                    "triangle {t} references vertex {i} of {vc}"
                )));
            }
        }
    }
    // The complex mappings are stored in separate streams, not packed
    // records. Their P/M/N values are axes, rather than vertex indices.
    let axis_at = face_mappings_at + t_flat * 6;
    let scale_at = axis_at + t_geo * 6;
    let rotation_at = scale_at + t_geo * 6;
    let direction_at = rotation_at + t_geo;
    let speed_at = direction_at + t_geo;
    let mut simple = Cursor::new(data, face_mappings_at);
    let mut axes = Cursor::new(data, axis_at);
    let mut scales = Cursor::new(data, scale_at);
    let mut rotations = Cursor::new(data, rotation_at);
    let mut directions = Cursor::new(data, direction_at);
    let mut speeds = Cursor::new(data, speed_at);
    let mut mappings = vec![None; tex_faces];
    let mut projections = vec![None; tex_faces];
    for (i, kind) in mapping_types.into_iter().enumerate() {
        match kind {
            0 => {
                mappings[i] = Some([
                    simple.u16()? as u16,
                    simple.u16()? as u16,
                    simple.u16()? as u16,
                ])
            }
            1..=3 => {
                projections[i] = Some(Projection {
                    kind,
                    axis: [axes.u16()? as i16, axes.u16()? as i16, axes.u16()? as i16],
                    scale: [
                        scales.u16()? as i16,
                        scales.u16()? as i16,
                        scales.u16()? as i16,
                    ],
                    rotation: rotations.u8()? as u8,
                    direction: directions.u8()? as i8,
                    speed: speeds.u8()? as i8,
                    translation: if kind == 2 {
                        [speeds.u8()? as i8, speeds.u8()? as i8]
                    } else {
                        [0; 2]
                    },
                });
            }
            _ => {}
        }
    }
    apply_texture_mappings(&mut model, &texture_pointers, &mappings, &projections);
    Ok(model)
}

// ---- definitions -----------------------------------------------------------

/// Original LocType opcodes 77/92, retaining absent children and the fallback.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocTransforms {
    pub varbit: Option<u16>,
    pub varp: Option<u16>,
    pub children: Vec<Option<u16>>,
    pub fallback: Option<u16>,
}

impl LocTransforms {
    /// Resolve an already sampled varbit or varp value using LocType.getMultiLoc.
    pub fn child_for_state(&self, state: i32) -> Option<u16> {
        usize::try_from(state)
            .ok()
            .and_then(|index| self.children.get(index).copied().flatten())
            .or(self.fallback)
    }
}

/// An object (loc) definition: which model to draw per loc shape, plus
/// recolours and placement.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LocDef {
    pub transforms: Option<LocTransforms>,
    /// Scenery menu options, kept in their original packet slot order.
    pub actions: [Option<String>; 5],
    /// Model ids paired with [`Self::types`] (opcode 1) or combined (opcode 5).
    pub models: Vec<u16>,
    /// Loc types the models map to, when typed.
    pub types: Option<Vec<u8>>,
    pub name: String,
    pub size_x: u8,
    pub size_y: u8,
    pub solid: bool,
    /// RT4 blockwalk == 1 also clips ground decorations (shape 22).
    pub blocks_floor: bool,
    pub walkable: bool,
    /// (find, replace) packed HSL recolour pairs.
    pub recolors: Vec<(u16, u16)>,
    pub retextures: Vec<(u16, u16)>,
    pub animation_id: Option<u16>,
    pub rotated: bool,
    pub adjust_to_terrain: bool,
    /// Distance, in model units, that a wall pushes its decorations inward.
    pub wall_offset: u8,
    pub offset_x: i16,
    pub offset_height: i16,
    pub offset_y: i16,
    pub model_size_x: u16,
    pub model_size_height: u16,
    pub model_size_y: u16,
}

impl LocDef {
    /// The models used for this shape. Typed definitions select one;
    /// untyped scenery combines every model in the list.
    pub fn models_for_type(&self, loc_type: u8) -> &[u16] {
        if let Some(types) = &self.types {
            types
                .iter()
                .position(|&shape| shape == loc_type)
                .and_then(|index| self.models.get(index))
                .map_or(&[], std::slice::from_ref)
        } else if loc_type == 10 {
            &self.models
        } else {
            &[]
        }
    }

    pub fn model_for_type(&self, loc_type: u8) -> Option<u16> {
        self.models_for_type(loc_type).first().copied()
    }
}

/// Decodes a loc definition (config group 6).
pub fn decode_loc_def(data: &[u8]) -> Result<LocDef, CacheError> {
    let mut d = Cursor::new(data, 0);
    let mut break_route = false;
    let mut def = LocDef {
        size_x: 1,
        size_y: 1,
        solid: true,
        walkable: true,
        wall_offset: 16,
        model_size_x: 128,
        model_size_height: 128,
        model_size_y: 128,
        ..Default::default()
    };
    loop {
        let op = d.u8()? as u8;
        if op == 0 {
            break;
        }
        match op {
            1 => {
                let len = d.u8()? as usize;
                if len > 0 {
                    let mut types = Vec::with_capacity(len);
                    let mut models = Vec::with_capacity(len);
                    for _ in 0..len {
                        let m = d.u16()? as u16;
                        let t = d.u8()? as u8;
                        models.push(m);
                        types.push(t);
                    }
                    def.types = Some(types);
                    def.models = models;
                }
            }
            2 => def.name = d.string()?,
            5 => {
                let len = d.u8()? as usize;
                if len > 0 {
                    def.types = None;
                    def.models = Vec::with_capacity(len);
                    for _ in 0..len {
                        def.models.push(d.u16()? as u16);
                    }
                }
            }
            14 => def.size_x = d.u8()? as u8,
            15 => def.size_y = d.u8()? as u8,
            17 => {
                def.solid = false;
                def.blocks_floor = false;
            }
            27 => {
                def.solid = true;
                def.blocks_floor = true;
            }
            74 => break_route = true,
            18 => def.walkable = false,
            19 => {
                let _ = d.u8()?; // has actions
            }
            21 => def.adjust_to_terrain = true,
            22 | 23 | 64 | 73 | 82 | 88..=91 | 94..=98 => {}
            24 => {
                let id = d.u16()? as u16;
                def.animation_id = (id != 0xFFFF).then_some(id);
            }
            28 => def.wall_offset = d.u8()? as u8,
            29 | 39 | 69 | 75 | 81 | 101 => {
                let _ = d.u8()?;
            }
            30..=34 => {
                let verb = d.string()?;
                if !verb.is_empty() && !verb.eq_ignore_ascii_case("hidden") {
                    def.actions[usize::from(op - 30)] = Some(verb);
                }
            }
            40 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let find = d.u16()? as u16;
                    let replace = d.u16()? as u16;
                    def.recolors.push((find, replace));
                }
            }
            60 | 68 => {
                let _ = d.u16()?; // icon / map scene
            }
            41 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let find = d.u16()? as u16;
                    let replace = d.u16()? as u16;
                    def.retextures.push((find, replace));
                }
            }
            42 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u8()?; // transparency
                }
            }
            62 => def.rotated = true,
            65 => def.model_size_x = d.u16()? as u16,
            66 => def.model_size_height = d.u16()? as u16,
            67 => def.model_size_y = d.u16()? as u16,
            70 => def.offset_x = d.u16()? as i16,
            71 => def.offset_height = d.u16()? as i16,
            72 => def.offset_y = d.u16()? as i16,
            78 => {
                let _ = d.u16()?; // ambient sound
                let _ = d.u8()?; // sound range
            }
            79 => {
                let _ = d.u16()?;
                let _ = d.u16()?;
                let _ = d.u8()?;
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u16()?;
                }
            }
            77 | 92 => {
                let optional_id = |id: u32| (id != 0xFFFF).then_some(id as u16);
                let varbit = optional_id(d.u16()?);
                let varp = optional_id(d.u16()?);
                let fallback = if op == 92 {
                    optional_id(d.u16()?)
                } else {
                    None
                };
                let len = d.u8()? as usize;
                let mut children = Vec::with_capacity(len + 1);
                for _ in 0..=len {
                    children.push(optional_id(d.u16()?));
                }
                def.transforms = Some(LocTransforms {
                    varbit,
                    varp,
                    children,
                    fallback,
                });
            }
            93 => {
                let _ = d.u16()?;
            }
            99 | 100 => {
                let _ = d.u8()?;
                let _ = d.u16()?;
            }
            102 => {
                let _ = d.u16()?;
            }
            249 => {
                // CS2 script parameters
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let string = d.u8()? != 0;
                    d.u8()?;
                    d.u16()?;
                    if !string {
                        let _ = d.u32()?;
                    } else {
                        let _ = d.string()?;
                    }
                }
            }
            _ => {
                return Err(CacheError::CorruptPayload(format!(
                    "unknown loc def opcode {op}"
                )))
            }
        }
    }
    if break_route {
        def.solid = false;
        def.blocks_floor = false;
    }
    Ok(def)
}

/// An NPC (actor) definition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NpcDef {
    pub name: String,
    /// Original NPC menu slots from opcodes 30 through 34.
    pub options: [Option<String>; 5],
    /// Composite model ids (drawn together, upstream `models`).
    pub models: Vec<u16>,
    pub recolors: Vec<(u16, u16)>,
    pub retextures: Vec<(u16, u16)>,
    pub size: u8,
    pub stance_animation: Option<u16>,
    pub walk_animation: Option<u16>,
    pub combat_level: i16,
    /// Render animation set in config index 2, group 32.
    pub base_animation_set: Option<u16>,
}

/// Decodes a revision-530 NPC definition from index 18 (packed /128).
/// Field widths follow NpcType.decode at upstream 88f3482. Legacy sequence
/// opcodes remain accepted for existing input compatibility.
pub fn decode_npc_def(data: &[u8]) -> Result<NpcDef, CacheError> {
    let mut d = Cursor::new(data, 0);
    let mut def = NpcDef {
        size: 1,
        combat_level: -1,
        ..Default::default()
    };
    loop {
        let op = d.u8()? as u8;
        if op == 0 {
            break;
        }
        match op {
            1 => {
                let len = d.u8()? as usize;
                def.models = Vec::with_capacity(len);
                for _ in 0..len {
                    def.models.push(d.u16()? as u16);
                }
            }
            2 => def.name = d.string()?,
            12 => def.size = d.u8()? as u8,
            13 => def.stance_animation = Some(d.u16()? as u16),
            14 => def.walk_animation = Some(d.u16()? as u16),
            15 | 16 => {
                let _ = d.u16()?; // rotate anims
            }
            17 => {
                def.walk_animation = Some(d.u16()? as u16);
                let _ = d.u16()?; // rotate 180
                let _ = d.u16()?; // rotate 90 right
                let _ = d.u16()?; // rotate 90 left
            }
            30..=34 => {
                let option = d.string()?;
                def.options[usize::from(op - 30)] =
                    (!option.eq_ignore_ascii_case("hidden")).then_some(option);
            }
            40 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    // NpcType reads recol_s followed by recol_d and calls
                    // model.recolor(recol_s, recol_d).
                    let find = d.u16()? as u16;
                    let replace = d.u16()? as u16;
                    def.recolors.push((find, replace));
                }
            }
            60 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u16()?; // head models
                }
            }
            93 | 99 | 107 | 109 | 111 => {} // minimap, priority, interaction, rotation, shadow
            95 => def.combat_level = d.u16()? as i16,
            97 | 98 => {
                let _ = d.u16()?; // resize
            }
            100 | 101 => {
                let _ = d.u8()?; // signed ambient / contrast
            }
            102 | 103 => {
                let _ = d.u16()?; // head icon / rotation speed
            }
            106 | 118 => {
                // Child selection remains outside this mesh definition.
                let _ = d.u16()?; // varbit id
                let _ = d.u16()?; // var player id
                if op == 118 {
                    let _ = d.u16()?; // fallback child
                }
                let len = d.u8()? as usize;
                for _ in 0..=len {
                    let _ = d.u16()?;
                }
            }
            41 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let find = d.u16()? as u16;
                    let replace = d.u16()? as u16;
                    def.retextures.push((find, replace));
                }
            }
            42 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u8()?; // transparency
                }
            }
            113 => {
                let _ = d.u16()?;
                let _ = d.u16()?;
            }
            114 | 115 => {
                let _ = d.u8()?;
                let _ = d.u8()?;
            }
            119 | 125 => {
                let _ = d.u8()?;
            }
            121 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    for _ in 0..4 {
                        let _ = d.u8()?;
                    }
                }
            }
            127 => {
                let id = d.u16()? as u16;
                def.base_animation_set = (id != u16::MAX).then_some(id);
            }
            122 | 123 | 126 => {
                let _ = d.u16()?;
            }
            128 => {
                let _ = d.u8()?;
            }
            134 => {
                for _ in 0..4 {
                    let _ = d.u16()?;
                }
                let _ = d.u8()?;
            }
            135 | 136 => {
                let _ = d.u8()?;
                let _ = d.u16()?;
            }
            137 => {
                let _ = d.u16()?;
            }
            249 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let is_string = d.u8()? == 1;
                    let _ = d.u8()?; // three-byte parameter key
                    let _ = d.u16()?;
                    if is_string {
                        let _ = d.string()?;
                    } else {
                        let _ = d.u32()?;
                    }
                }
            }
            // NpcType.decode leaves unknown opcodes unconsumed beyond their
            // opcode byte. Original NPC 1688 contains such trailing bytes.
            // Keep this source behavior, while every known payload remains
            // bounds checked and the outer loop still requires a terminator.
            _ => {}
        }
    }
    Ok(def)
}

/// A frame carries one packed effect and optional alternative effect IDs.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSound {
    pub frame: u16,
    pub effects: Vec<u16>,
    pub loops: u8,
    pub radius: u8,
}

/// An animation sequence (config group 12).
#[derive(Debug, Clone, PartialEq)]
pub struct SeqDef {
    /// `(skeleton_id << 16) | frame_index` per keyframe.
    pub frame_ids: Vec<u32>,
    /// Client cycles per keyframe.
    pub frame_lengths: Vec<u32>,
    pub sounds: Vec<FrameSound>,
    pub max_loops: u8,
    /// Number of frames to rewind after the final frame. Absent sequences end.
    pub replay_offset: Option<u16>,
    /// A new action can replace the current action when its priority is at least equal.
    pub priority: u8,
    /// Repeated action requests restart (1), reset the loop count (2), or do nothing.
    pub replay_mode: u8,
    /// Opcode 9. Precedence while steps queued before the action remain.
    pub queued_movement_mode: u8,
    /// Opcode 10. New movement cancels the action when this is 1.
    pub new_movement_mode: u8,
}

impl Default for SeqDef {
    fn default() -> Self {
        Self {
            frame_ids: Vec::new(),
            frame_lengths: Vec::new(),
            sounds: Vec::new(),
            max_loops: 99,
            replay_offset: None,
            priority: 5,
            replay_mode: 2,
            queued_movement_mode: 0,
            new_movement_mode: 0,
        }
    }
}

/// Decodes an animation sequence (config group 12).
pub fn decode_seq_def(data: &[u8]) -> Result<SeqDef, CacheError> {
    let mut d = Cursor::new(data, 0);
    let mut def = SeqDef::default();
    let mut has_frame_group = false;
    let mut queued_movement_mode = None;
    let mut new_movement_mode = None;
    loop {
        let op = d.u8()? as u8;
        if op == 0 {
            break;
        }
        match op {
            1 => {
                // frame count is a u16 (the upstream `buffer.getShort`)
                let len = d.u16()? as usize;
                def.frame_lengths = Vec::with_capacity(len);
                for _ in 0..len {
                    def.frame_lengths.push(d.u16()?);
                }
                def.frame_ids = Vec::with_capacity(len);
                for _ in 0..len {
                    let base = d.u16()?;
                    def.frame_ids.push(base);
                }
                for id in &mut def.frame_ids {
                    let skel = d.u16()?;
                    *id |= skel << 16;
                }
            }
            2 => def.replay_offset = Some(d.u16()? as u16),
            6 | 7 => {
                let _ = d.u16()?; // off-hand / main-hand
            }
            3 => {
                has_frame_group = true;
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u8()?;
                }
            }
            4 => {} // stretches
            5 => def.priority = d.u8()? as u8,
            9 => queued_movement_mode = Some(d.u8()? as u8),
            10 => new_movement_mode = Some(d.u8()? as u8),
            11 => def.replay_mode = d.u8()? as u8,
            8 => def.max_loops = d.u8()? as u8,
            12 => {
                let len = d.u8()? as usize;
                for _ in 0..len {
                    let _ = d.u16()?;
                }
                for _ in 0..len {
                    let _ = d.u16()?;
                }
            }
            13 => {
                let count = d.u16()? as u16;
                for frame in 0..count {
                    let n = d.u8()?;
                    if n > 0 {
                        // RT4 SoundPlayer.playSeqSound uses a 16-bit ID,
                        // three loop bits, then five distance bits.
                        let mut effects = vec![d.u16()? as u16];
                        let flags = d.u8()? as u8;
                        for _ in 1..n {
                            effects.push(d.u16()? as u16);
                        }
                        def.sounds.push(FrameSound {
                            frame,
                            effects,
                            loops: flags >> 5,
                            radius: flags & 31,
                        });
                    }
                }
            }
            14..=16 => {} // transform flags and tweening
            _ => {
                return Err(CacheError::CorruptPayload(format!(
                    "unknown seq def opcode {op}"
                )))
            }
        }
    }
    // SeqType.postDecode uses framegroup presence, including an empty group.
    let default_movement_mode = if has_frame_group { 2 } else { 0 };
    def.queued_movement_mode = queued_movement_mode.unwrap_or(default_movement_mode);
    def.new_movement_mode = new_movement_mode.unwrap_or(default_movement_mode);
    Ok(def)
}

// ---- animation data --------------------------------------------------------

/// A framemap (index 1): animation labels (types) and the vertex-skin
/// bones each label moves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Framemap {
    /// Label type: 0 pivot, 1 translate, 2 rotate, 3 scale, 5 alpha.
    pub types: Vec<u8>,
    /// Bone (vertex-skin) ids per label.
    pub maps: Vec<Vec<u8>>,
}

/// Decodes the RT4 AnimBase payload (index 1).
pub fn decode_framemap(data: &[u8]) -> Result<Framemap, CacheError> {
    let mut d = Cursor::new(data, 0);
    let len = d.u8()? as usize;
    let mut map = Framemap {
        types: Vec::with_capacity(len),
        maps: Vec::with_capacity(len),
    };
    for _ in 0..len {
        map.types.push(d.u8()? as u8);
    }
    // RT4 stores a shadow flag (u8) and a parts mask (u16) per label,
    // before the lengths of the bone lists. Skipping these is essential;
    // interpreting the flags as lengths gives almost all empty groups.
    for _ in 0..len {
        d.u8()?;
    }
    for _ in 0..len {
        d.u16()?;
    }
    let mut counts = Vec::with_capacity(len);
    for _ in 0..len {
        counts.push(d.u8()? as usize);
    }
    for &c in &counts {
        let mut bones = Vec::with_capacity(c);
        for _ in 0..c {
            bones.push(d.u8()? as u8);
        }
        map.maps.push(bones);
    }
    Ok(map)
}

/// One animation frame (a file inside an index 0 skeleton group, after the
/// u16 framemap id prefix): the labels it moves and their transforms.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameDef {
    /// Label index into the framemap per transform step.
    pub index_frame_ids: Vec<usize>,
    /// Transform values per step (translation, angle or scale depending on
    /// the label type).
    pub tx: Vec<i32>,
    pub ty: Vec<i32>,
    pub tz: Vec<i32>,
}

/// Decodes a frame from its full file — `[u16 framemap id][label count
/// u8][label flags...][transforms...]` — for `map` (upstream
/// `FrameDefinitionLoader`).
pub fn decode_frame(data: &[u8], map: &Framemap) -> Result<FrameDef, CacheError> {
    let Some(&length) = data.get(2) else {
        return Err(CacheError::CorruptModel("frame too short".into()));
    };
    let length = usize::from(length);
    if length > map.types.len() || length > data.len() - 3 {
        return Err(CacheError::CorruptModel(
            "invalid animation label count".into(),
        ));
    }
    let mut flags = Cursor::new(data, 3);
    let mut d = Cursor::new(data, 3 + length);
    let mut frame = FrameDef::default();
    let mut origin = None;
    let mut used_origin = None;
    for i in 0..length {
        let kind = map.types[i];
        if kind == 0 {
            origin = Some(i);
        }
        let flag = flags.u8()? as u32;
        if flag == 0 {
            continue;
        }
        if kind == 0 {
            used_origin = origin;
        }
        if matches!(kind, 1..=3) && origin > used_origin {
            frame.index_frame_ids.push(origin.unwrap());
            frame.tx.push(0);
            frame.ty.push(0);
            frame.tz.push(0);
            used_origin = origin;
        }
        let default = if kind == 3 { 128 } else { 0 };
        let tx = if flag & 1 != 0 { d.smart()? } else { default };
        let ty = if flag & 2 != 0 { d.smart()? } else { default };
        let tz = if flag & 4 != 0 { d.smart()? } else { default };
        frame.index_frame_ids.push(i);
        frame.tx.push(tx);
        frame.ty.push(ty);
        frame.tz.push(tz);
    }
    if d.pos != data.len() {
        return Err(CacheError::CorruptModel(format!(
            "frame consumed {} of {} bytes",
            d.pos,
            data.len()
        )));
    }
    Ok(frame)
}

/// A decoded skeleton: one animation's frames over one framemap.
#[derive(Debug, Clone, Default)]
pub struct Skeleton {
    /// A group can refer to more than one AnimBase: index by frame id.
    frames: Vec<Option<(FrameDef, std::sync::Arc<Framemap>)>>,
}

impl Skeleton {
    pub fn frame(&self, index: u16) -> Option<(&FrameDef, &Framemap)> {
        let (frame, base) = self.frames.get(usize::from(index))?.as_ref()?;
        Some((frame, base))
    }
}

impl DiskCache {
    /// Loads and decodes model `id` from index 7. `Ok(None)` when absent.
    pub fn model(&self, id: u16) -> Result<Option<ModelData>, CacheError> {
        match self.group_file(MODEL_INDEX, id, 0)? {
            Some(data) => decode_model(&data).map(Some),
            None => Ok(None),
        }
    }

    /// The loc (object) definition for `id` (index 16, packed /256).
    pub fn loc_def(&self, id: u16) -> Result<Option<LocDef>, CacheError> {
        match self.group_file(LOC_DEF_INDEX, id >> 8, id & 0xFF)? {
            Some(data) => decode_loc_def(&data).map(Some),
            None => Ok(None),
        }
    }

    /// The NPC definition for `id` (index 18, packed /128).
    pub fn npc_def(&self, id: u16) -> Result<Option<NpcDef>, CacheError> {
        match self.group_file(NPC_DEF_INDEX, id >> 7, id & 0x7F)? {
            Some(data) => decode_npc_def(&data).map(Some),
            None => Ok(None),
        }
    }

    /// Render animation set from config index 2, group 32.
    pub fn bas_def(&self, id: u16) -> Result<Option<BasDef>, CacheError> {
        match self.group_file(CONFIG_INDEX, 32, id)? {
            Some(data) => decode_bas_def(&data).map(Some),
            None => Ok(None),
        }
    }

    /// The animation sequence for `id` (index 20, packed /128).
    pub fn seq_def(&self, id: u16) -> Result<Option<SeqDef>, CacheError> {
        match self.group_file(SEQ_DEF_INDEX, id >> 7, id & 0x7F)? {
            Some(data) => decode_seq_def(&data).map(Some),
            None => Ok(None),
        }
    }

    /// Loads animation frames from index 0 and their bases from index 1.
    /// Each frame's two-byte prefix identifies its own base (RT4 AnimFrameset).
    pub fn skeleton(&self, id: u16) -> Result<Option<Skeleton>, CacheError> {
        let files = self.group_files(FRAME_INDEX, id)?;
        if files.is_empty() {
            return Ok(None);
        }
        let mut max_sub = 0usize;
        for (sub, _) in &files {
            max_sub = max_sub.max(*sub as usize);
        }
        let mut skel = Skeleton {
            frames: vec![None; max_sub + 1],
        };
        let mut bases: std::collections::HashMap<u16, std::sync::Arc<Framemap>> =
            std::collections::HashMap::new();
        for (sub, data) in files {
            let Some(prefix) = data.get(..2) else {
                continue;
            };
            let base_id = u16::from_be_bytes([prefix[0], prefix[1]]);
            let base = match bases.entry(base_id) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let Some(bytes) = self.group_file(FRAMEMAP_INDEX, base_id, 0)? else {
                        continue;
                    };
                    entry.insert(std::sync::Arc::new(decode_framemap(&bytes)?))
                }
            };
            if let Ok(frame) = decode_frame(&data, base) {
                skel.frames[usize::from(sub)] = Some((frame, base.clone()));
            }
        }
        Ok(Some(skel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_sounds_use_three_byte_headers_and_keep_later_opcodes_aligned() {
        let data = [13, 0, 2, 0, 2, 1, 2, 0x34, 4, 5, 8, 6, 0];
        let seq = decode_seq_def(&data).unwrap();
        assert_eq!(
            seq.sounds,
            [FrameSound {
                frame: 1,
                effects: vec![258, 1029],
                loops: 1,
                radius: 20,
            }]
        );
        assert_eq!(seq.max_loops, 6);
        assert!(decode_seq_def(&data[..9]).is_err());
    }

    #[test]
    fn sound_header_does_not_leak_distance_bits_into_the_repeat_count() {
        for (flags, loops, radius) in [(0x20, 1, 0), (0x1f, 0, 31), (0xe0, 7, 0), (0xff, 7, 31)] {
            let seq = decode_seq_def(&[13, 0, 1, 1, 0, 62, flags, 0]).unwrap();
            assert_eq!((seq.sounds[0].loops, seq.sounds[0].radius), (loops, radius));
        }
    }

    fn cache() -> Option<DiskCache> {
        let dir = std::env::var("RS2009_CACHE_DIR")
            .unwrap_or_else(|_| "/home/z/my-project/realcache".to_string());
        DiskCache::open_optional(std::path::Path::new(&dir))
    }

    #[test]
    fn both_model_formats_keep_the_authored_lighting_mode() {
        for modern in [false, true] {
            for mode in [0u8, 1] {
                let mut bytes = vec![0, 0, 0]; // three vertices without deltas
                                               // Old models pack face flags after index types, type 1 before.
                bytes.extend(if modern { [mode, 1] } else { [1, mode] });
                bytes.extend([64, 65, 65, 0, 42]); // indices 0,1,2 and color
                bytes.extend([0, 3, 0, 1, 0, 1, 0, 0, 0, 0]);
                if modern {
                    bytes.push(0);
                }
                bytes.extend([0, 0, 0, 0, 0, 0, 0, 3]);
                if modern {
                    bytes.extend([0, 0, 255, 255]);
                }
                let model = decode_model(&bytes).unwrap();
                assert_eq!(model.tri_render_type, [mode]);
                assert_eq!(model.tri_color, [42]);
            }
        }
    }

    #[test]
    fn model_smart_is_signed() {
        // 1-byte: b - 64; 2-byte: 0x8085 = 32897 - 49152 = -16255
        let data = [5u8, 127, 0x80, 0x85];
        let mut c = Cursor::new(&data, 0);
        assert_eq!(c.smart().unwrap(), 5 - 64);
        assert_eq!(c.smart().unwrap(), 127 - 64);
        assert_eq!(c.smart().unwrap(), 32_901 - 49_152);
    }

    #[test]
    fn rotation_quarters_round_trip() {
        let mut m = ModelData {
            vx: vec![10, -3],
            vy: vec![5, 8],
            vz: vec![2, 4],
            skins: None,
            tri: vec![[0, 1, 1]],
            tri_color: vec![0],
            tri_material: vec![],
            tri_render_type: vec![],
            tri_alpha: None,
            tri_uv: Vec::new(),
        };
        let (x0, z0) = (m.vx[0], m.vz[0]);
        for _ in 0..4 {
            m.rotate_y_quarter(1);
        }
        assert_eq!((m.vx[0], m.vz[0]), (x0, z0), "four quarters = identity");
    }

    #[test]
    fn mirror_z_flips_winding() {
        let mut m = ModelData {
            vx: vec![0, 1, 0],
            vy: vec![0, 0, 0],
            vz: vec![0, 0, 1],
            skins: None,
            tri: vec![[0, 1, 2]],
            tri_color: vec![0],
            tri_material: vec![],
            tri_render_type: vec![],
            tri_alpha: None,
            tri_uv: Vec::new(),
        };
        m.mirror_z();
        assert_eq!(m.vz, vec![0, 0, -1]);
        assert_eq!(m.tri[0], [2, 1, 0]);
    }

    #[test]
    fn vertex_groups_group_by_label() {
        let m = ModelData {
            vx: vec![0; 4],
            vy: vec![0; 4],
            vz: vec![0; 4],
            skins: Some(vec![0, 1, 1, 0]),
            tri: vec![],
            tri_color: vec![],
            tri_material: vec![],
            tri_render_type: vec![],
            tri_alpha: None,
            tri_uv: Vec::new(),
        };
        let g = m.vertex_groups().unwrap();
        assert_eq!(g[0], vec![0, 3]);
        assert_eq!(g[1], vec![1, 2]);
    }

    #[test]
    fn translate_frame_moves_its_bones() {
        let mut m = ModelData {
            vx: vec![0, 100],
            vy: vec![0, 0],
            vz: vec![0, 0],
            skins: Some(vec![0, 1]),
            tri: vec![],
            tri_color: vec![],
            tri_material: vec![],
            tri_render_type: vec![],
            tri_alpha: None,
            tri_uv: Vec::new(),
        };
        let map = Framemap {
            types: vec![1],
            maps: vec![vec![1]],
        };
        let frame = FrameDef {
            index_frame_ids: vec![0],
            tx: vec![50],
            ty: vec![0],
            tz: vec![0],
        };
        let groups = m.vertex_groups().unwrap();
        m.apply_frame(&groups, &frame, &map);
        assert_eq!(m.vx, vec![0, 150], "only bone 1 moved");
    }

    #[test]
    fn rotation_frame_pivots_around_label_mean() {
        let mut m = ModelData {
            vx: vec![0, 128],
            vy: vec![0, 0],
            vz: vec![0, 0],
            skins: Some(vec![0, 0]),
            tri: vec![],
            tri_color: vec![],
            tri_material: vec![],
            tri_render_type: vec![],
            tri_alpha: None,
            tri_uv: Vec::new(),
        };
        // pivot label 0 covers both vertices (implicit, translation 0);
        // rotate label 1 (same bones) 90 degrees about the Y axis
        let map = Framemap {
            types: vec![0, 2],
            maps: vec![vec![0], vec![0]],
        };
        let frame = FrameDef {
            index_frame_ids: vec![0, 1],
            tx: vec![0, 0],
            ty: vec![0, 64],
            tz: vec![0, 0],
        };
        let groups = m.vertex_groups().unwrap();
        m.apply_frame(&groups, &frame, &map);
        assert_eq!(m.vx, vec![64, 64]);
        assert_eq!(m.vy, vec![0, 0]);
        assert_eq!(m.vz, vec![64, -64]);
    }

    #[test]
    fn planar_texture_uses_the_authored_triangle_basis() {
        let model = ModelData {
            vx: vec![0, 256, 0, 128],
            vy: vec![0, 0, 256, 128],
            vz: vec![0; 4],
            ..Default::default()
        };
        assert_eq!(
            face_uv(&model, [1, 2, 3], Some([0, 1, 2])),
            Some([[1.0, 0.0], [0.0, 1.0], [0.5, 0.5]])
        );
        assert_eq!(
            face_uv(&model, [1, 2, 3], None),
            Some([[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]])
        );
    }

    #[test]
    fn rt4_rotation_components_use_matching_axes() {
        let cases = [
            ([0, 128, 0], [64, 0, 0], [0, 0, 128]),
            ([128, 0, 0], [0, 64, 0], [0, 0, -128]),
            ([128, 0, 0], [0, 0, 64], [0, -128, 0]),
        ];
        let base = Framemap {
            types: vec![2],
            maps: vec![vec![0]],
        };
        for ([x, y, z], [rx, ry, rz], expected) in cases {
            let mut model = ModelData {
                vx: vec![x],
                vy: vec![y],
                vz: vec![z],
                skins: None,
                tri: vec![],
                tri_color: vec![],
                tri_material: vec![],
                tri_render_type: vec![],
                tri_alpha: None,
                tri_uv: Vec::new(),
            };
            let frame = FrameDef {
                index_frame_ids: vec![0],
                tx: vec![rx],
                ty: vec![ry],
                tz: vec![rz],
            };
            model.apply_frame(&[vec![0]], &frame, &base);
            assert_eq!([model.vx[0], model.vy[0], model.vz[0]], expected);
        }
        assert_eq!(bone_angle(0x100), 1, "fine angle is not discarded");
        assert_eq!(bone_angle(0x740), 519);
    }

    #[test]
    fn decode_loc_def_opcode_77_preserves_children_and_absent_ids() {
        let def =
            decode_loc_def(&[77, 7, 254, 255, 255, 2, 54, 181, 255, 255, 54, 183, 0]).unwrap();
        let transforms = def.transforms.unwrap();
        assert_eq!(transforms.varbit, Some(2046));
        assert_eq!(transforms.varp, None);
        assert_eq!(transforms.children, vec![Some(14005), None, Some(14007)]);
        assert_eq!(transforms.fallback, None);
        for (state, expected) in [
            (-1, None),
            (0, Some(14005)),
            (1, None),
            (2, Some(14007)),
            (3, None),
            (i32::MAX, None),
        ] {
            assert_eq!(transforms.child_for_state(state), expected);
        }
    }

    #[test]
    fn decode_loc_def_opcode_92_uses_fallback_for_absent_or_out_of_range_children() {
        let def = decode_loc_def(&[92, 255, 255, 0, 42, 54, 185, 1, 54, 182, 255, 255, 14, 2, 0])
            .unwrap();
        assert_eq!(def.size_x, 2, "opcode parsing continues after children");
        let transforms = def.transforms.unwrap();
        assert_eq!(transforms.varbit, None);
        assert_eq!(transforms.varp, Some(42));
        assert_eq!(transforms.children, vec![Some(14006), None]);
        assert_eq!(transforms.fallback, Some(14009));
        for state in [-1, 1, 2, i32::MAX] {
            assert_eq!(transforms.child_for_state(state), Some(14009));
        }
        assert_eq!(transforms.child_for_state(0), Some(14006));
    }

    #[test]
    fn decode_loc_def_transform_truncation_is_rejected() {
        for data in [
            &[77, 0, 1, 255, 255, 0, 0][..],
            &[92, 255, 255, 0, 1, 255][..],
            &[92, 255, 255, 0, 1, 255, 255, 1, 0, 1][..],
        ] {
            assert!(decode_loc_def(data).is_err());
        }
        let def = decode_loc_def(&[92, 255, 255, 255, 255, 255, 255, 0, 255, 255, 0]).unwrap();
        let transforms = def.transforms.unwrap();
        assert_eq!(transforms.child_for_state(0), None);
        assert_eq!(transforms.child_for_state(-1), None);
        assert_eq!(decode_loc_def(&[0]).unwrap().transforms, None);
    }

    #[test]
    fn decode_loc_def_typed_models() {
        // opcode 1 with two typed models, opcode 2 name, terminator
        let data = [
            1u8, 2, 0x01, 0x2A, 10, 0x02, 0xBC, 0, 2, b'T', b'r', b'e', b'e', 0, 0,
        ];
        let def = decode_loc_def(&data).unwrap();
        assert_eq!(def.models, vec![298u16, 700]);
        assert_eq!(def.types.as_deref(), Some(&[10u8, 0][..]));
        assert_eq!(def.name, "Tree");
        assert_eq!(def.model_for_type(10), Some(298));
        assert_eq!(def.model_for_type(0), Some(700));
        assert_eq!(def.model_for_type(9), None);
    }

    #[test]
    fn decode_loc_def_untyped_models_only_type_10() {
        let data = [5, 1, 0x0A, 0x00, 2, b'X', 0, 0];
        let def = decode_loc_def(&data).unwrap();
        assert_eq!(def.models, vec![0x0A00]);
        assert_eq!(def.model_for_type(10), Some(0x0A00));
        assert_eq!(def.model_for_type(0), None);
    }

    #[test]
    fn npc_definition_original_field_widths_and_params_preserve_following_fields() {
        let fixtures = include_str!("../tests/fixtures/npc-definition530-reference.hex");
        assert_eq!(fixtures.lines().count(), 12);
        for row in fixtures.lines() {
            let (name, hex) = row.split_once(' ').unwrap();
            let data = hex
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            let def = decode_npc_def(&data).unwrap_or_else(|e| panic!("{name} {e:?}"));
            assert_eq!(def.name, "Aligned", "{name}");
            assert_eq!(def.combat_level, 321, "{name}");
            assert_eq!(def.models, [0x1234], "{name}");
            if name == "options" {
                assert_eq!(
                    def.options.map(|s| s.as_deref().map(str::to_owned)),
                    [
                        Some("Talk-to".into()),
                        Some("Attack".into()),
                        Some("Pickpocket".into()),
                        None,
                        Some("Trade".into())
                    ]
                );
            }
            if name == "recolors" {
                assert_eq!(def.recolors, [(0x1234, 0x5678), (0xfffe, 0x22)]);
            }
            for end in 0..data.len() {
                assert!(decode_npc_def(&data[..end]).is_err(), "{name} prefix {end}");
            }
        }
    }

    #[test]
    fn npc_menu_slots_keep_gaps_and_case_insensitive_hidden_values() {
        let def = decode_npc_def(b"\x1eHidden\0\x1fHIDDEN\0\x20hIdDeN\0\x22Attack\0\0").unwrap();
        assert_eq!(def.options, [None, None, None, None, Some("Attack".into())]);
        let def = decode_npc_def(b"\x20Talk-to\0\x22Pickpocket\0\0").unwrap();
        assert_eq!(
            def.options,
            [
                None,
                None,
                Some("Talk-to".into()),
                None,
                Some("Pickpocket".into())
            ]
        );
    }

    #[test]
    fn npc_bas_reference_uses_original_id_and_missing_sentinel() {
        for (id, expected) in [(1u16, Some(1)), (513, Some(513)), (u16::MAX, None)] {
            let [hi, lo] = id.to_be_bytes();
            let def = decode_npc_def(&[127, hi, lo, 95, 0, 42, 0]).unwrap();
            assert_eq!(def.base_animation_set, expected);
            assert_eq!(def.combat_level, 42);
        }
    }

    #[test]
    fn decode_npc_def_walk_and_models() {
        let mut data = vec![1u8, 2, 0x10, 0x00, 0x20, 0x00]; // models [4096, 8192]
        data.push(2);
        data.extend_from_slice(b"Man\0");
        data.extend_from_slice(&[14u8, 0x03, 0x23]); // walk anim 803
        data.push(0);
        let def = decode_npc_def(&data).unwrap();
        assert_eq!(def.models, vec![4096u16, 8192]);
        assert_eq!(def.name, "Man");
        assert_eq!(def.walk_animation, Some(803));
    }

    #[test]
    fn decode_seq_def_frames_reference_skeletons() {
        let data = vec![1u8, 0, 2, 0, 4, 0, 8, 0, 1, 0, 2, 0, 1, 0, 2, 0];
        // frame lengths [4, 8], low halves [1, 2], skeleton ids [1, 2]
        let def = decode_seq_def(&data).unwrap();
        assert_eq!(def.frame_lengths, vec![4, 8]);
        assert_eq!(def.frame_ids, vec![(1 << 16) | 1, (2 << 16) | 2]);
    }

    #[test]
    fn sequence_priority_and_replay_fields_keep_original_defaults_and_opcodes() {
        let defaults = decode_seq_def(&[0]).unwrap();
        assert_eq!(
            (defaults.priority, defaults.replay_mode, defaults.max_loops),
            (5, 2, 99)
        );
        assert_eq!(defaults.replay_offset, None);
        let configured = decode_seq_def(&[2, 1, 2, 5, 7, 8, 3, 11, 1, 15, 16, 0]).unwrap();
        assert_eq!(configured.replay_offset, Some(258));
        assert_eq!(
            (
                configured.priority,
                configured.replay_mode,
                configured.max_loops
            ),
            (7, 1, 3)
        );
        for data in [vec![2, 1], vec![5], vec![8], vec![11]] {
            assert!(decode_seq_def(&data).is_err());
        }
    }

    #[test]
    fn sequence_movement_defaults_follow_frame_group_presence() {
        for (data, expected) in [
            (vec![0], (0, 0)),
            (vec![3, 0, 0], (2, 2)),
            (vec![3, 2, 1, 99, 0], (2, 2)),
            (vec![9, 1, 10, 0, 3, 0, 0], (1, 0)),
            (vec![3, 0, 10, 1, 0], (2, 1)),
            (vec![9, 2, 0], (2, 0)),
        ] {
            let seq = decode_seq_def(&data).unwrap();
            assert_eq!((seq.queued_movement_mode, seq.new_movement_mode), expected);
        }
        for data in [vec![9], vec![10], vec![3, 1]] {
            assert!(decode_seq_def(&data).is_err());
        }
    }

    #[test]
    fn decode_framemap_round_trip() {
        // 2 labels: type 0 with bones [1,2], type 2 with bones [2]
        let data = [2u8, 0, 2, 1, 0, 0xFF, 0xFF, 0x01, 0x00, 2, 1, 1, 2, 2];
        let map = decode_framemap(&data).unwrap();
        assert_eq!(map.types, vec![0, 2]);
        assert_eq!(map.maps, vec![vec![1, 2], vec![2]]);
    }

    #[test]
    fn decode_frame_with_implicit_pivot() {
        // framemap: 3 labels: 0 (pivot, bones 0), 1 (translate, bones 0),
        // 2 (rotate, bones 0). Frame: flags [0, 3, 0] -> label 1 moves (x|y)
        let map = Framemap {
            types: vec![0, 1, 2],
            maps: vec![vec![0], vec![0], vec![0]],
        };
        let mut data = vec![0u8, 5, 3]; // framemap id, label count
        data.extend_from_slice(&[0u8, 3, 0]); // flags
        data.extend_from_slice(&[65u8, 66]); // signed smart 1, 2
        let frame = decode_frame(&data, &map).unwrap();
        // label 1 has a type != 0, so the implicit pivot (label 0) is pushed
        assert_eq!(frame.index_frame_ids, vec![0, 1]);
        assert_eq!(frame.tx, vec![0, 1]);
        assert_eq!(frame.ty, vec![0, 2]);
        assert_eq!(frame.tz, vec![0, 0]);
    }

    /// The model decoder is self-checking (section offsets must line up);
    /// this runs it against a spread of real 530 models when the cache is
    /// present. Run with:
    /// `RS2009_CACHE_DIR=... cargo test -p rs2009-protocol -- --ignored`
    #[test]
    #[ignore]
    fn real_cache_models_decode_cleanly() {
        let Some(cache) = cache() else {
            eprintln!("cache not present; skipping");
            return;
        };
        let table = cache.ref_table(MODEL_INDEX).unwrap();
        assert!(table.entry_count > 40_000, "idx7 must be the model index");
        let mut decoded = 0usize;
        let mut failures = 0usize;
        for id in (0..table.entry_count).step_by(37) {
            match cache.model(table.ids[id] as u16) {
                Ok(Some(m)) => {
                    assert!(!m.vx.is_empty());
                    assert_eq!(m.vx.len(), m.vy.len());
                    assert_eq!(m.tri.len(), m.tri_color.len());
                    decoded += 1;
                }
                Ok(None) => {}
                Err(err) => {
                    failures += 1;
                    eprintln!("model {}: {err}", table.ids[id]);
                }
            }
        }
        eprintln!("decoded {decoded} models, {failures} failures");
        assert!(decoded > 1000);
        assert_eq!(failures, 0, "every sampled model must decode");
    }

    /// NPC definitions from the real cache: known ids must give known
    /// composites (Hans = 0 is the classic one-tile human).
    #[test]
    #[ignore]
    fn real_cache_npc_defs_and_models() {
        let Some(cache) = cache() else {
            eprintln!("cache not present; skipping");
            return;
        };
        // real ids from this cache: 0 Hans, 1 Man, 5 Woman, 42 Sheep
        for (id, name) in [(0u16, "Hans"), (1, "Man"), (5, "Woman"), (42, "Sheep")] {
            let def = cache.npc_def(id).unwrap().expect("npc def present");
            assert_eq!(def.name, name, "npc {id}");
            assert!(!def.models.is_empty(), "npc {id} has models");
            for &m in &def.models {
                let model = cache.model(m).unwrap().expect("model present");
                assert!(!model.tri.is_empty());
            }
        }
    }

    /// Walk animation 819 (the standard humanoid walk) must decode from the
    /// real cache with frames referencing skeletons in idx0.
    #[test]
    #[ignore]
    fn real_cache_walk_sequence_decodes() {
        let Some(cache) = cache() else {
            eprintln!("cache not present; skipping");
            return;
        };
        let seq = cache.seq_def(819).unwrap().expect("seq 819");
        assert!(!seq.frame_ids.is_empty());
        assert_eq!(seq.frame_ids.len(), seq.frame_lengths.len());
        let skel_id = (seq.frame_ids[0] >> 16) as u16;
        let skel = cache.skeleton(skel_id).unwrap().expect("skeleton");
        let frame_idx = (seq.frame_ids[0] & 0xFFFF) as usize;
        assert!(
            skel.frames[frame_idx].is_some(),
            "frame {frame_idx} decodes"
        );
    }

    /// A spread of real object definitions must map loc types to models.
    #[test]
    #[ignore]
    fn real_cache_loc_defs_map_types_to_models() {
        let Some(cache) = cache() else {
            eprintln!("cache not present; skipping");
            return;
        };
        // the classic tree (1276): interactive scenery (type 10)
        let tree = cache.loc_def(1276).unwrap().expect("tree def");
        assert_eq!(tree.name, "Tree");
        assert!(tree.model_for_type(10).is_some());
        // a sample of ids around the tree range
        let mut with_models = 0;
        for id in (1200..1400).step_by(7) {
            if let Ok(Some(def)) = cache.loc_def(id) {
                if def.model_for_type(10).is_some() {
                    with_models += 1;
                }
            }
        }
        assert!(
            with_models > 5,
            "expected scenery with models, got {with_models}"
        );
    }
}
