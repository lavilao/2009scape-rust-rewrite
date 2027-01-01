//! Real 530 cache models on the GPU pipeline (ADR 001): model decoding
//! lives in `rs2009-protocol::model`; this module caches meshes by id,
//! composites NPC/player models, places them in the world (128 model units
//! per tile, +Y up) and plays real cache animation sequences (frame
//! transforms applied on the CPU each frame, like the period clients).

use crate::mesh::MeshBuilder;
use rs2009_protocol::buffer::PacketReader;
use rs2009_protocol::cache::{hsl_to_rgb, DiskCache, TextureColors};
use rs2009_protocol::model::{BasDef, FaceMaterial, LocDef, ModelData, NpcDef, SeqDef, Skeleton};
use rs2009_protocol::packets::CharacterDesign;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Decode all 16 bits of the RS palette, sampling hue and saturation in
/// the middle of their bins like the 530 client's palette table.
pub fn rs_hsl_to_rgb(color: u16) -> [f32; 3] {
    let hue = (f32::from(color >> 10) + 0.5) * (360.0 / 64.0);
    let sat = (f32::from((color >> 7) & 7) + 0.5) * (100.0 / 8.0);
    let lum = u32::from(color & 127) * 100 / 128;
    let (r, g, b) = hsl_to_rgb(hue as u32, sat as u32, lum);
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// One decoded model in cache model space (128 units per tile, +Y down):
/// vertex positions, flat colored triangles and the per-vertex
/// animation labels. GPU expansion happens per frame in [`push_model`]
/// (three vertices per face so each face carries its own colour — the
/// flat-coloured RS look — and animated vertices can be swapped in).
#[derive(Debug, Default, Clone)]
pub struct ModelMesh {
    pub verts: Vec<[f32; 3]>,
    pub tri: Vec<[u16; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub textures: Vec<Option<(u16, [[f32; 2]; 3])>>,
    /// Per-vertex animation label (None = static model).
    pub skins: Option<Vec<u8>>,
}

impl ModelMesh {
    /// Builds the mesh from raw model data. Skip hidden faces, apply
    /// overrides, and keep the original face tint for sampled textures.
    pub fn from_model(
        model: &ModelData,
        recolors: &[(u16, u16)],
        retextures: &[(u16, u16)],
        texture_colors: &TextureColors,
    ) -> Self {
        let replace = |value, pairs: &[(u16, u16)]| {
            pairs
                .iter()
                .find_map(|&(from, to)| (from == value).then_some(to))
                .unwrap_or(value)
        };
        let faces: Vec<_> = model
            .tri
            .iter()
            .copied()
            .zip(&model.tri_color)
            .enumerate()
            .filter_map(|(i, (triangle, &hsl))| {
                let base = replace(hsl, recolors);
                let material = model.tri_material.get(i).copied().unwrap_or_default();
                let mut mapped = None;
                let color = match material {
                    FaceMaterial::Hidden => return None,
                    FaceMaterial::Color => rs_hsl_to_rgb(base),
                    FaceMaterial::Texture(id) => {
                        let id = replace(id, retextures);
                        mapped = model.tri_uv.get(i).copied().flatten().map(|uv| (id, uv));
                        if mapped.is_some() {
                            // GL_MODULATE uses the face's HSL tint. The texture
                            // alone is often grayscale (e.g. plaster and rugs).
                            let (brightness, gain) = texture_colors.shading(id);
                            let white = f32::from(brightness) / 256.0;
                            let gain = 1.0 + f32::from(gain) / 256.0;
                            rs_hsl_to_rgb(base)
                                .map(|c| ((c * (1.0 - white) + white) * gain).min(1.0))
                        } else {
                            rs_hsl_to_rgb(texture_colors.get(id).unwrap_or(base))
                        }
                    }
                };
                Some((triangle, color, mapped))
            })
            .collect();
        let mut tri = Vec::with_capacity(faces.len());
        let mut colors = Vec::with_capacity(faces.len());
        let mut textures = Vec::with_capacity(faces.len());
        for (face, color, mapping) in faces {
            tri.push(face);
            colors.push(color);
            textures.push(mapping);
        }
        let verts: Vec<[f32; 3]> = (0..model.vx.len())
            .map(|i| [model.vx[i] as f32, model.vy[i] as f32, model.vz[i] as f32])
            .collect();
        Self {
            verts,
            tri,
            colors,
            textures,
            skins: model.skins.clone(),
        }
    }

    /// Label -> vertex indices (upstream `createBones`).
    fn vertex_groups(&self) -> Option<Vec<Vec<u32>>> {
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
}

/// A composite (multi-part) animated mesh — one NPC or the player.
#[derive(Debug, Default)]
pub struct CompositeMesh {
    pub mesh: ModelMesh,
    /// Animation label -> vertex indices into `mesh`.
    pub groups: Vec<Vec<u32>>,
    /// Framemap id shared by the parts (when any part is skinned).
    pub framemap_id: Option<u16>,
}

impl CompositeMesh {
    /// Merges parts into one mesh. RS composite parts are authored in the
    /// same model frame (the shared animation labels move them), so plain
    /// concatenation with re-based triangle indices is correct.
    fn from_parts(parts: &[ModelMesh], framemap_id: Option<u16>) -> Self {
        let mut mesh = ModelMesh::default();
        let mut labels: Vec<u8> = Vec::new();
        let mut skinned = false;
        for part in parts {
            let base = mesh.verts.len() as u16;
            mesh.verts.extend(part.verts.iter());
            mesh.colors.extend(part.colors.iter());
            mesh.textures
                .extend((0..part.tri.len()).map(|i| part.textures.get(i).copied().flatten()));
            mesh.tri.extend(
                part.tri
                    .iter()
                    .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
            );
            if let Some(skins) = &part.skins {
                skinned = true;
                labels.extend_from_slice(skins);
            } else {
                // Preserve indices when static and skinned parts are combined.
                labels.resize(labels.len() + part.verts.len(), u8::MAX);
            }
        }
        if skinned {
            mesh.skins = Some(labels);
        }
        let groups = mesh.vertex_groups().unwrap_or_default();
        Self {
            mesh,
            groups,
            framemap_id,
        }
    }
}

/// Lazy cache: ids resolve to definitions/models/skeletons on first use
/// and are kept for the session (objects repeat heavily across regions).
/// The 530 identity kits (config index 2, group 3) describe each designable
/// body part, including the real male and female model ids.
#[derive(Default)]
struct IdentityKit {
    feature: usize,
    models: Vec<u16>,
    find_replace: Vec<(u16, u16)>,
    textures: Vec<(u16, u16)>,
}

fn decode_kit(data: &[u8]) -> Option<IdentityKit> {
    let mut r = PacketReader::new(data);
    let mut kit = IdentityKit {
        feature: usize::MAX,
        ..Default::default()
    };
    let mut selectable = true;
    loop {
        match r.read_u8().ok()? {
            0 => return (selectable && kit.feature < 14 && !kit.models.is_empty()).then_some(kit),
            1 => kit.feature = r.read_u8().ok()? as usize,
            2 => {
                let n = r.read_u8().ok()?;
                for _ in 0..n {
                    kit.models.push(r.read_u16().ok()?);
                }
            }
            3 => selectable = false,
            op @ (40 | 41) => {
                let n = r.read_u8().ok()?;
                let pairs = if op == 40 {
                    &mut kit.find_replace
                } else {
                    &mut kit.textures
                };
                for _ in 0..n {
                    pairs.push((r.read_u16().ok()?, r.read_u16().ok()?));
                }
            }
            60..=69 => {
                let _ = r.read_u16().ok()?;
            }
            _ => return None,
        }
    }
}

pub struct ModelCache {
    cache: Option<DiskCache>,
    texture_colors: TextureColors,
    kits: HashMap<u16, IdentityKit>,
    player_designs: HashMap<CharacterDesign, Arc<CompositeMesh>>,
    models: HashMap<u16, Option<Arc<ModelMesh>>>,
    loc_defs: HashMap<u16, Option<Arc<LocDef>>>,
    loc_models: HashMap<(u16, u8, u8), Option<Arc<ModelMesh>>>,
    npc_defs: HashMap<u16, Option<NpcDef>>,
    bas_defs: HashMap<u16, Option<BasDef>>,
    npcs: HashMap<u16, Arc<CompositeMesh>>,
    seqs: HashMap<u16, Option<Arc<SeqDef>>>,
    skeletons: HashMap<u16, Option<Arc<Skeleton>>>,
}

impl Default for ModelCache {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ModelCache {
    pub fn new(cache_dir: Option<&Path>) -> Self {
        let cache = cache_dir.and_then(DiskCache::open_optional);
        let texture_colors = cache.as_ref().map(TextureColors::load).unwrap_or_default();
        let mut kits = HashMap::new();
        if let Some(files) = cache.as_ref().and_then(|c| c.group_files(2, 3).ok()) {
            for (id, data) in files {
                if let Some(kit) = decode_kit(&data) {
                    kits.insert(id, kit);
                }
            }
        }
        Self {
            cache,
            texture_colors,
            kits,
            player_designs: HashMap::new(),
            models: HashMap::new(),
            loc_defs: HashMap::new(),
            loc_models: HashMap::new(),
            npc_defs: HashMap::new(),
            bas_defs: HashMap::new(),
            npcs: HashMap::new(),
            seqs: HashMap::new(),
            skeletons: HashMap::new(),
        }
    }

    pub fn player_mesh(&mut self, design: Option<CharacterDesign>) -> Option<Arc<CompositeMesh>> {
        let mut design = design.filter(|d| d.valid()).unwrap_or_default();
        design.one_button = false; // the mouse preference does not affect geometry
        if let Some(mesh) = self.player_designs.get(&design) {
            return Some(Arc::clone(mesh));
        }
        let mut parts = Vec::new();
        if let Some(cache) = self.disk() {
            for part in 0..7 {
                let Some(kit) = self.kits.get(&design.kit(part)) else {
                    continue;
                };
                let mut recolors = kit.find_replace.clone();
                recolors.extend(design.recolors());
                for &id in &kit.models {
                    if let Ok(Some(model)) = cache.model(id) {
                        parts.push(ModelMesh::from_model(
                            &model,
                            &recolors,
                            &kit.textures,
                            &self.texture_colors,
                        ));
                    }
                }
            }
        }
        if parts.is_empty() {
            return self.npc_mesh(if design.gender == 1 { 4 } else { 1 });
        }
        let mesh = Arc::new(CompositeMesh::from_parts(&parts, None));
        if self.player_designs.len() >= 64 {
            self.player_designs
                .retain(|_, mesh| Arc::strong_count(mesh) > 1);
        }
        self.player_designs.insert(design, Arc::clone(&mesh));
        Some(mesh)
    }

    pub fn has_cache(&self) -> bool {
        self.cache.is_some()
    }

    fn disk(&self) -> Option<&DiskCache> {
        self.cache.as_ref()
    }

    /// A model by raw id (no definition lookup, no negative cache).
    #[allow(dead_code)]
    fn model(&mut self, id: u16) -> Option<Arc<ModelMesh>> {
        if let Some(m) = self.models.get(&id) {
            return m.clone();
        }
        let mesh = self
            .disk()
            .and_then(|c| c.model(id).ok().flatten())
            .map(|m| Arc::new(ModelMesh::from_model(&m, &[], &[], &self.texture_colors)));
        self.models.insert(id, mesh.clone());
        mesh
    }

    pub(crate) fn loc_def(&mut self, id: u16) -> Option<Arc<LocDef>> {
        if let Some(def) = self.loc_defs.get(&id) {
            return def.clone();
        }
        let def = self.disk()?.loc_def(id).ok().flatten().map(Arc::new);
        self.loc_defs.insert(id, def.clone());
        def
    }

    /// Builds the map object's mesh for the given model shape and orientation.
    /// RT4 mirrors, rotates, resizes and translates it before scene placement.
    pub(crate) fn loc_model(&mut self, id: u16, shape: u8, angle: u8) -> Option<Arc<ModelMesh>> {
        let key = (id, shape, angle);
        if let Some(mesh) = self.loc_models.get(&key) {
            return mesh.clone();
        }
        let resolved = self.loc_def(id).and_then(|def| {
            let cache = self.disk()?;
            let mut parts = def
                .models_for_type(shape)
                .iter()
                .map(|&model| {
                    let raw = cache.model(model).ok().flatten()?;
                    Some(ModelMesh::from_model(
                        &raw,
                        &def.recolors,
                        &def.retextures,
                        &self.texture_colors,
                    ))
                })
                .collect::<Option<Vec<_>>>()?;
            let mut mesh = match parts.len() {
                0 => return None,
                1 => parts.pop()?,
                _ => CompositeMesh::from_parts(&parts, None).mesh,
            };
            transform_loc(&mut mesh, &def, shape, angle);
            Some(Arc::new(mesh))
        });
        self.loc_models.insert(key, resolved.clone());
        resolved
    }

    fn npc_def(&mut self, id: u16) -> Option<NpcDef> {
        if let Some(d) = self.npc_defs.get(&id) {
            return d.clone();
        }
        let def = self.disk().and_then(|c| c.npc_def(id).ok().flatten());
        self.npc_defs.insert(id, def.clone());
        def
    }

    /// Source movement poses, preserving explicit empty sets and legacy fallbacks.
    pub(crate) fn npc_movement(&mut self, id: u16) -> Option<(Option<u16>, Option<u16>)> {
        let def = self.npc_def(id)?;
        if let Some(bas_id) = def.base_animation_set {
            if !self.bas_defs.contains_key(&bas_id) {
                let bas = self
                    .disk()
                    .and_then(|cache| cache.bas_def(bas_id).ok().flatten());
                self.bas_defs.insert(bas_id, bas);
            }
            if let Some(Some(bas)) = self.bas_defs.get(&bas_id) {
                return Some((bas.idle, bas.walk));
            }
        }
        (def.stance_animation.is_some() || def.walk_animation.is_some())
            .then_some((def.stance_animation, def.walk_animation))
    }

    /// The composite mesh of NPC `id` (all parts + recolours).
    pub fn npc_mesh(&mut self, id: u16) -> Option<Arc<CompositeMesh>> {
        if let Some(m) = self.npcs.get(&id) {
            return Some(m.clone());
        }
        let built = self.disk().and_then(|c| {
            let def = c.npc_def(id).ok().flatten()?;
            let mut parts = Vec::new();
            let mut framemap = None;
            for &model_id in &def.models {
                let raw = c.model(model_id).ok().flatten()?;
                if raw.skins.is_some() {
                    framemap = Some(0); // resolved on first frame use
                }
                let mesh = ModelMesh::from_model(
                    &raw,
                    &def.recolors,
                    &def.retextures,
                    &self.texture_colors,
                );
                parts.push(mesh);
            }
            if parts.is_empty() {
                return None;
            }
            Some(Arc::new(CompositeMesh::from_parts(&parts, framemap)))
        });
        if let Some(m) = &built {
            self.npcs.insert(id, m.clone());
        }
        built
    }

    /// Animation sequence `id` (frame ids + lengths).
    pub fn seq(&mut self, id: u16) -> Option<Arc<SeqDef>> {
        if let Some(s) = self.seqs.get(&id) {
            return s.clone();
        }
        let seq = self
            .disk()
            .and_then(|c| c.seq_def(id).ok().flatten())
            .map(Arc::new);
        self.seqs.insert(id, seq.clone());
        seq
    }

    /// Skeleton `id` (frames + framemap), cached for the session.
    pub fn skeleton(&mut self, id: u16) -> Option<Arc<Skeleton>> {
        if let Some(s) = self.skeletons.get(&id) {
            return s.clone();
        }
        let skel = self
            .disk()
            .and_then(|c| c.skeleton(id).ok().flatten())
            .map(Arc::new);
        self.skeletons.insert(id, skel.clone());
        skel
    }
}

// ---- placement -------------------------------------------------------------

/// Geometry order from LocType.getGlModel. UVs stay attached to their
/// original vertices when an instance is rotated or mirrored.
fn transform_loc(mesh: &mut ModelMesh, def: &LocDef, shape: u8, angle: u8) {
    let mirror = def.rotated ^ (shape == 2 && angle >= 4);
    let rotate45 = |x: i32, z: i32| ((x + z) * 46340 >> 16, (z - x) * 46340 >> 16);
    for point in &mut mesh.verts {
        let [mut x, y, mut z] = point.map(|v| v as i32);
        if mirror {
            z = -z;
        }
        if shape == 4 && angle >= 4 {
            (x, z) = rotate45(x, z);
            x += 45;
            z -= 45;
        }
        (x, z) = match angle & 3 {
            0 => (x, z),
            1 => (z, -x),
            2 => (-x, -z),
            _ => (-z, x),
        };
        x = (x * i32::from(def.model_size_x) >> 7) + i32::from(def.offset_x);
        let y = (y * i32::from(def.model_size_height) >> 7) + i32::from(def.offset_height);
        z = (z * i32::from(def.model_size_y) >> 7) + i32::from(def.offset_y);
        if shape == 10 && angle >= 4 {
            // Map shape 11 draws the regular scenery model with a 45° turn.
            (x, z) = rotate45(x, z);
        }
        *point = [x as f32, y as f32, z as f32];
    }
    if mirror {
        for (triangle, texture) in mesh.tri.iter_mut().zip(&mut mesh.textures) {
            triangle.swap(0, 2);
            if let Some((_, uv)) = texture {
                uv.swap(0, 2);
            }
        }
    }
}

/// Adds a model to `builder` at tile `(x, y)` with ground height `ground`:
/// model units scale to tiles (/128), the mesh rotates a quarter turn
/// `rotation` times about the up axis (upstream method813/819/824), and
/// `tint`/`tint_amount` blend the colour (depleted look). `verts` may be
/// an animated copy of `mesh.verts` (model units).
#[allow(clippy::too_many_arguments)]
pub fn push_model(
    builder: &mut MeshBuilder,
    verts: &[[f32; 3]],
    mesh: &ModelMesh,
    x: f32,
    y: f32,
    ground: f32,
    rotation: u8,
    scale: f32,
    tint: [f32; 3],
    tint_amount: f32,
) {
    push_model_yaw(
        builder,
        verts,
        mesh,
        x,
        y,
        ground,
        u16::from(rotation & 3) * 512,
        scale,
        tint,
        tint_amount,
    );
}

/// Places a pose at the actual RT4 angle (2048 units per revolution), not
/// the quarter turns used by static map locations.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_model_yaw(
    builder: &mut MeshBuilder,
    verts: &[[f32; 3]],
    mesh: &ModelMesh,
    x: f32,
    y: f32,
    ground: f32,
    yaw: u16,
    scale: f32,
    tint: [f32; 3],
    tint_amount: f32,
) {
    let s = scale / 128.0;
    let (sin, cos) = match yaw & 2047 {
        0 => (0.0f32, 1.0f32),
        512 => (1.0, 0.0),
        1024 => (0.0, -1.0),
        1536 => (-1.0, 0.0),
        yaw => (f32::from(yaw) * (std::f32::consts::TAU / 2048.0)).sin_cos(),
    };
    let color_of = |c: [f32; 3]| {
        [
            c[0] + (tint[0] - c[0]) * tint_amount,
            c[1] + (tint[1] - c[1]) * tint_amount,
            c[2] + (tint[2] - c[2]) * tint_amount,
        ]
    };
    for (face, (tri, color)) in mesh.tri.iter().zip(mesh.colors.iter()).enumerate() {
        let texture = mesh.textures.get(face).copied().flatten();
        let base = builder.verts.len() as u32;
        for (corner, &v) in tri.iter().enumerate() {
            let mv = verts[v as usize];
            let mx = mv[0] * s;
            // cache models are authored with +Y down (height above the
            // origin is negative); our world is +Y up
            let my = -mv[1] * s;
            let mz = mv[2] * s;
            let rx = mx * cos + mz * sin;
            let rz = -mx * sin + mz * cos;
            builder.verts.push(crate::render_gpu::GpuVertex {
                pos: [x + rx, ground + my, y + rz],
                color: color_of(*color),
                uv: texture.map_or([0.0; 2], |(_, uv)| uv[corner]),
                material: texture.map_or(0, |(id, _)| u32::from(id) + 1),
            });
        }
        builder.idx.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

// ---- animation -------------------------------------------------------------

/// One playing animation: a sequence stepped on client cycles (20 ms,
/// like the period client's pulse cycles).
#[derive(Debug)]
pub struct Animation {
    pub seq_id: u16,
    pub frame: usize,
    cycle: u32,
    /// total cycles the current frame has been shown
    frame_cycles: u32,
    /// true once the last frame finished (one-shot animations)
    pub finished: bool,
    /// frame ids -> (skeleton, frame def) resolved per sequence
    cache: Vec<Option<(u16, Arc<Skeleton>)>>,
    lengths: Vec<u32>,
}

impl Animation {
    pub fn new(seq_id: u16, lengths: Vec<u32>) -> Self {
        Self {
            seq_id,
            frame: 0,
            cycle: 0,
            frame_cycles: 0,
            finished: false,
            cache: Vec::new(),
            lengths,
        }
    }

    /// Advances `delta_ms` of client time; returns the current keyframe.
    pub fn advance(&mut self, delta_ms: f32, lengths: &[u32]) {
        if self.finished {
            return;
        }
        self.cycle = self.cycle.wrapping_add((delta_ms / 20.0) as u32);
        // cycles spent on the current frame
        let len = lengths.get(self.frame).copied().unwrap_or(1).max(1);
        self.frame_cycles = (self.frame_cycles as f32 + delta_ms / 20.0) as u32;
        if self.frame_cycles >= len {
            self.frame_cycles = 0;
            if self.frame + 1 >= lengths.len() {
                self.finished = true;
                // stay on the last frame for one-shot animations
            } else {
                self.frame += 1;
            }
        }
    }

    /// The (skeleton id, frame index) of the current keyframe.
    pub fn current(&self, frame_ids: &[u32]) -> Option<(u16, u16)> {
        let id = *frame_ids.get(self.frame)?;
        Some(((id >> 16) as u16, (id & 0xFFFF) as u16))
    }
}

/// Applies frame `frame_idx` of `skeleton` to a working copy of `mesh`,
/// returning the transformed vertex positions (world-untransformed, model
/// units). Unanimated when the skeleton or frame is missing.
pub fn animate_mesh(mesh: &CompositeMesh, skeleton: &Skeleton, frame_idx: u16) -> Vec<[f32; 3]> {
    let mut data = ModelData {
        vx: mesh.mesh.verts.iter().map(|v| v[0] as i32).collect(),
        vy: mesh.mesh.verts.iter().map(|v| v[1] as i32).collect(),
        vz: mesh.mesh.verts.iter().map(|v| v[2] as i32).collect(),
        skins: None,
        tri: vec![],
        tri_color: vec![],
        tri_material: vec![],
        tri_render_type: vec![],
        tri_alpha: None,
        tri_uv: Vec::new(),
    };
    if let Some((frame, base)) = skeleton.frame(frame_idx) {
        if !mesh.groups.is_empty() {
            data.apply_frame(&mesh.groups, frame, base);
        }
    }
    data.vx
        .iter()
        .zip(data.vy.iter().zip(data.vz.iter()))
        .map(|(&x, (&y, &z))| [x as f32, y as f32, z as f32])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_movement_prefers_source_bas_and_preserves_empty_and_legacy_poses() {
        let mut cache = ModelCache::default();
        cache.npc_defs.insert(
            42,
            Some(NpcDef {
                base_animation_set: Some(7),
                stance_animation: Some(2),
                walk_animation: Some(3),
                ..NpcDef::default()
            }),
        );
        cache.bas_defs.insert(
            7,
            Some(BasDef {
                idle: Some(808),
                walk: Some(819),
            }),
        );
        assert_eq!(cache.npc_movement(42), Some((Some(808), Some(819))));
        cache.bas_defs.insert(7, Some(BasDef::default()));
        assert_eq!(cache.npc_movement(42), Some((None, None)));
        cache.bas_defs.insert(
            7,
            Some(BasDef {
                idle: Some(0),
                walk: None,
            }),
        );
        assert_eq!(cache.npc_movement(42), Some((Some(0), None)));
        cache.bas_defs.insert(7, None);
        assert_eq!(cache.npc_movement(42), Some((Some(2), Some(3))));
        cache.npc_defs.insert(43, Some(NpcDef::default()));
        assert_eq!(cache.npc_movement(43), None);
        assert_eq!(cache.npc_movement(65535), None);
    }

    #[test]
    #[ignore = "requires selected original NPC and BAS metadata caches"]
    fn npc_movement_reads_original_metadata_and_reuses_bas_cache() {
        let npcs = DiskCache::open(std::env::var("RS2009_NPC_DEFINITION_CACHE").unwrap()).unwrap();
        let bas = DiskCache::open(std::env::var("RS2009_NPC_BAS_CACHE").unwrap()).unwrap();
        let mut models = ModelCache::default();
        models.cache = Some(bas);
        for id in [1, 9, 41, 81, 83, 613, 618] {
            models.npc_defs.insert(id, npcs.npc_def(id).unwrap());
        }
        for (id, idle, walk) in [
            (1, 808, 819),
            (9, 808, 819),
            (41, 5386, 5385),
            (81, 5852, 5848),
            (83, 66, 63),
            (613, 808, 819),
            (618, 808, 819),
        ] {
            assert_eq!(models.npc_movement(id), Some((Some(idle), Some(walk))));
        }
        assert_eq!(models.bas_defs.len(), 4);
        assert!(models.models.is_empty());
        assert!(models.seqs.is_empty());
        assert!(models.skeletons.is_empty());
    }

    #[test]
    fn identity_kit_uses_playable_models_not_head_only_models() {
        let kit = decode_kit(&[1, 9, 2, 1, 0, 42, 60, 0, 67, 0]).unwrap();
        assert_eq!(kit.feature, 9);
        assert_eq!(kit.models, [42]);
        assert!(decode_kit(&[1, 9, 2, 1, 0, 42, 3, 0]).is_none());
    }

    #[test]
    fn model_mesh_colors_and_recolors() {
        let red_hsl = (7 << 7) | 64;
        let green_hsl = (21 << 10) | (6 << 7) | 64;
        let model = ModelData {
            vx: vec![0, 128, 0],
            vy: vec![0, 0, 64],
            vz: vec![0, 0, 0],
            tri: vec![[0, 1, 2], [2, 1, 0]],
            tri_color: vec![red_hsl, 0],
            tri_material: vec![FaceMaterial::Color, FaceMaterial::Hidden],
            ..Default::default()
        };
        let mesh = ModelMesh::from_model(
            &model,
            &[(red_hsl, green_hsl)],
            &[],
            &TextureColors::default(),
        );
        assert_eq!(mesh.verts.len(), 3);
        assert_eq!(mesh.tri, [[0, 1, 2]], "hidden face must not be drawn");
        assert_eq!(mesh.colors.len(), 1);
        let [r, g, b] = mesh.colors[0];
        assert!(g > r && g > b, "recolored to green");
        let [r, g, b] = rs_hsl_to_rgb(red_hsl);
        assert!(r > g && r > b, "hue 0 is red");
        let [r, g, b] = rs_hsl_to_rgb((42 << 10) | (7 << 7) | 64);
        assert!(b > r && b > g, "hue 42 uses the sixth bit and is blue");
    }

    #[test]
    fn composite_groups_union_parts() {
        let mut part = ModelMesh::default();
        part.verts = vec![[0.0; 3]; 4];
        part.colors = vec![[1.0; 3]; 2];
        part.tri = vec![[0, 1, 2], [0, 2, 3]];
        part.skins = Some(vec![0, 0, 1, 1]);
        let comp = CompositeMesh::from_parts(&[part.clone(), part], None);
        assert_eq!(comp.mesh.verts.len(), 8);
        // second part's triangles re-based above 4
        assert_eq!(
            comp.mesh.tri,
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]]
        );
        assert_eq!(comp.groups.len(), 2);
        assert_eq!(comp.groups[0].len(), 4);
        assert!(comp.mesh.skins.is_some());
    }

    #[test]
    fn push_model_rotates_scales_and_flips_y() {
        let mut mesh = ModelMesh::default();
        mesh.verts = vec![[128.0, 0.0, 0.0], [0.0, -64.0, 0.0], [0.0, 0.0, 128.0]];
        mesh.tri = vec![[0, 1, 2]];
        mesh.colors = vec![[1.0; 3]];
        let mut b = MeshBuilder::new();
        push_model(
            &mut b,
            &mesh.verts,
            &mesh,
            10.0,
            20.0,
            2.0,
            1,
            1.0,
            [0.0; 3],
            0.0,
        );
        assert_eq!(b.verts.len(), 3, "one vertex per triangle corner");
        assert_eq!(b.idx.len(), 3);
        // rotation 1 (upstream method813): x' = z, z' = -x, so +X east
        // becomes one tile south
        assert!((b.verts[0].pos[0] - 10.0).abs() < 1e-4);
        assert!(
            (b.verts[0].pos[2] - 19.0).abs() < 1e-4,
            "x+128 lands one tile south"
        );
        // model y=-64 (above the origin) renders half a tile above ground
        assert!(
            (b.verts[1].pos[1] - 2.5).abs() < 1e-4,
            "height /128 + ground"
        );
        assert!(
            (b.verts[2].pos[0] - 11.0).abs() < 1e-4,
            "model +Z rotates to world +X"
        );
    }

    #[test]
    fn actor_forward_axis_points_along_the_step_for_cardinal_and_diagonal_yaws() {
        let mesh = ModelMesh {
            verts: vec![[0.0, 0.0, -128.0], [0.0; 3], [0.0, -64.0, 0.0]],
            tri: vec![[0, 1, 2]],
            colors: vec![[1.0; 3]],
            ..ModelMesh::default()
        };
        let d = std::f32::consts::FRAC_1_SQRT_2;
        for (yaw, east, north) in [
            (0, 0.0, -1.0),
            (256, -d, -d),
            (512, -1.0, 0.0),
            (768, -d, d),
            (1024, 0.0, 1.0),
            (1280, d, d),
            (1536, 1.0, 0.0),
            (1792, d, -d),
        ] {
            let mut b = MeshBuilder::new();
            push_model_yaw(
                &mut b,
                &mesh.verts,
                &mesh,
                10.5,
                20.5,
                2.0,
                yaw,
                1.0,
                [0.0; 3],
                0.0,
            );
            let [x, height, z] = b.verts[0].pos;
            assert!((x - (10.5 + east)).abs() < 1e-5, "yaw {yaw} east");
            assert!((z - (20.5 + north)).abs() < 1e-5, "yaw {yaw} north");
            assert_eq!(height, 2.0);
        }
    }

    #[test]
    fn animation_advances_by_cycles() {
        let mut anim = Animation::new(819, vec![2, 4, 2, 4]);
        anim.advance(60.0, &vec![2, 4, 2, 4]); // 3 cycles
        assert_eq!(anim.frame, 1, "first frame lasts 2 cycles");
        anim.advance(40.0, &vec![2, 4, 2, 4]); // 2 cycles of frame 2
        assert_eq!(anim.frame, 1);
        anim.advance(50.0, &vec![2, 4, 2, 4]);
        assert_eq!(anim.frame, 2);
    }

    #[test]
    fn animation_finishes_after_last_frame() {
        let mut anim = Animation::new(1, vec![1, 1]);
        anim.advance(20.0, &vec![1, 1]);
        assert_eq!(anim.frame, 1);
        anim.advance(20.0, &vec![1, 1]);
        assert!(anim.finished);
        assert_eq!(anim.frame, 1, "one-shot stays on the last frame");
    }
}

/// Rasterize a small player-widget preview only when the design changes. This
/// works in either renderer and uses the same mesh/recolors as the world model.
pub fn design_preview(model: &ModelMesh) -> crate::render::Screen {
    use crate::render::{pack, Screen};
    let mut screen = Screen::new(110, 142);
    if model.verts.is_empty() {
        return screen;
    }
    let (s, c) = 0.32f32.sin_cos();
    let mut verts: Vec<_> = model
        .verts
        .iter()
        .map(|&[x, y, z]| [x * c - z * s, y, x * s + z * c])
        .collect();
    let bounds = |axis| {
        verts
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v[axis]), hi.max(v[axis]))
            })
    };
    let (lx, hx) = bounds(0);
    let (ly, hy) = bounds(1);
    let scale = (96.0 / (hx - lx).max(1.0)).min(134.0 / (hy - ly).max(1.0));
    for v in &mut verts {
        v[0] = (v[0] - (lx + hx) * 0.5) * scale + 55.0;
        v[1] = (v[1] - (ly + hy) * 0.5) * scale + 71.0;
    }
    let mut depth = vec![f32::INFINITY; screen.width * screen.height];
    let edge =
        |a: [f32; 3], b: [f32; 3], x, y| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    for (&tri, color) in model.tri.iter().zip(&model.colors) {
        let [a, b, c] = tri.map(|i| verts[usize::from(i)]);
        let area = edge(a, b, c[0], c[1]);
        if area.abs() < 0.01 {
            continue;
        }
        let color = color.map(|channel| (channel * 255.0) as u8);
        let shade = pack(color[0], color[1], color[2]);
        let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let x1 = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(screen.width);
        let y1 = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(screen.height);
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
                let z = weights[0] * a[2] + weights[1] * b[2] + weights[2] * c[2];
                let i = y * screen.width + x;
                if z < depth[i] {
                    depth[i] = z;
                    screen.buf[i] = shade;
                }
            }
        }
    }
    screen
}

#[cfg(test)]
mod native_cache_tests {
    use super::*;

    #[test]
    #[ignore = "needs the 530 cache packaged by the release workflow"]
    fn real_cache_native_designer_and_animation() {
        let dir = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let mut cache = ModelCache::new(Some(Path::new(&dir)));
        assert!(cache.kits.contains_key(&0), "male default hair kit");
        assert!(cache.kits.contains_key(&45), "female default hair kit");
        let male = cache.player_mesh(None).expect("male appearance");
        let female = cache
            .player_mesh(Some(CharacterDesign {
                gender: 1,
                ..CharacterDesign::default()
            }))
            .expect("female appearance");
        assert_ne!(male.mesh.verts, female.mesh.verts);
        let male_preview = design_preview(&male.mesh);
        let female_preview = design_preview(&female.mesh);
        assert!(male_preview.buf.iter().any(|&px| px != 0));
        assert!(female_preview.buf.iter().any(|&px| px != 0));
        assert_ne!(male_preview.buf, female_preview.buf);
        let seq = cache.seq(819).expect("original walk sequence");
        let from_pose = |cache: &mut ModelCache, frame: u32| {
            let skeleton = cache.skeleton((frame >> 16) as u16).expect("walk skeleton");
            animate_mesh(&male, &skeleton, frame as u16)
        };
        let initial = from_pose(&mut cache, seq.frame_ids[0]);
        assert!(seq.frame_ids[1..]
            .iter()
            .any(|&id| from_pose(&mut cache, id) != initial));
    }
}

#[cfg(test)]
mod real_texture_tests {
    use super::*;

    #[test]
    #[ignore = "needs the real 530 cache packaged by the release workflow"]
    fn real_cache_native_brick_texture_has_original_pixels() {
        let dir = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let cache = DiskCache::open(Path::new(&dir)).unwrap();
        let original = cache.sprite_pack(453).unwrap().unwrap();
        let brick = rs2009_protocol::texture::render_texture(&cache, 6, 64)
            .expect("cache texture 6 is sprite-backed brick");
        let sprite = &original.children[0];
        let (w, h) = (
            usize::from(original.max_width),
            usize::from(original.max_height),
        );
        let (sw, sh) = (usize::from(sprite.width), usize::from(sprite.height));
        let (ox, oy) = (usize::from(sprite.offset_x), usize::from(sprite.offset_y));
        assert_eq!(brick.len(), 64 * 64 * 4);
        let mut colors = std::collections::HashSet::new();
        for y in 0..64 {
            for x in 0..64 {
                let (sx, sy) = ((63 - x) * w / 64, y * h / 64);
                let src = sx
                    .checked_sub(ox)
                    .zip(sy.checked_sub(oy))
                    .filter(|&(x, y)| x < sw && y < sh)
                    .map(|(x, y)| sprite.pixels[y * sw + x])
                    .unwrap_or(0);
                let [_, r, g, b] = original.palette[usize::from(src)].to_be_bytes();
                let rgb = [r, g, b].map(|v| ((f64::from(v) / 255.0).powf(0.7) * 255.0) as u8);
                assert_eq!(&brick[(y * 64 + x) * 4..][..3], &rgb);
                colors.insert([r, g, b]);
            }
        }
        assert!(colors.len() > 8);
    }
}
