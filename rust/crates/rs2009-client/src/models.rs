//! Real 530 cache models on the GPU pipeline (ADR 001): model decoding
//! lives in `rs2009-protocol::model`; this module caches meshes by id,
//! composites NPC/player models, places them in the world (128 model units
//! per tile, +Y up) and plays real cache animation sequences (frame
//! transforms applied on the CPU each frame, like the period clients).

use crate::mesh::MeshBuilder;
use rs2009_protocol::cache::{hsl_to_rgb, DiskCache, TextureColors};
use rs2009_protocol::model::{decode_frame, FaceMaterial, ModelData, NpcDef, SeqDef, Skeleton};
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
    /// Per-vertex animation label (None = static model).
    pub skins: Option<Vec<u8>>,
}

impl ModelMesh {
    /// Builds the mesh from raw model data. Skip hidden faces, apply
    /// overrides, and use the cache's average color for textured faces.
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
        let (tri, colors) = model
            .tri
            .iter()
            .copied()
            .zip(&model.tri_color)
            .enumerate()
            .filter_map(|(i, (triangle, &hsl))| {
                let base = replace(hsl, recolors);
                let material = model.tri_material.get(i).copied().unwrap_or_default();
                let color = match material {
                    FaceMaterial::Hidden => return None,
                    FaceMaterial::Color => base,
                    FaceMaterial::Texture(id) => {
                        texture_colors.get(replace(id, retextures)).unwrap_or(base)
                    }
                };
                Some((triangle, rs_hsl_to_rgb(color)))
            })
            .unzip();
        let verts: Vec<[f32; 3]> = (0..model.vx.len())
            .map(|i| [model.vx[i] as f32, model.vy[i] as f32, model.vz[i] as f32])
            .collect();
        Self {
            verts,
            tri,
            colors,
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
            mesh.tri.extend(
                part.tri
                    .iter()
                    .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
            );
            if let Some(skins) = &part.skins {
                skinned = true;
                labels.extend_from_slice(skins);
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
pub struct ModelCache {
    cache: Option<DiskCache>,
    texture_colors: TextureColors,
    models: HashMap<u16, Option<Arc<ModelMesh>>>,
    loc_models: HashMap<(u16, u8), Option<Arc<ModelMesh>>>, // (obj, loc type)
    npc_defs: HashMap<u16, Option<NpcDef>>,
    npcs: HashMap<u16, Arc<CompositeMesh>>,
    seqs: HashMap<u16, Option<SeqDef>>,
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
        Self {
            cache,
            texture_colors,
            models: HashMap::new(),
            loc_models: HashMap::new(),
            npc_defs: HashMap::new(),
            npcs: HashMap::new(),
            seqs: HashMap::new(),
            skeletons: HashMap::new(),
        }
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

    /// The mesh of object `obj_id` for loc shape `loc_type`
    /// (recolors applied). `None` when the object has no model for that
    /// shape or the cache is absent.
    pub fn loc_model(&mut self, obj_id: u16, loc_type: u8) -> Option<Arc<ModelMesh>> {
        let key = (obj_id, loc_type);
        if let Some(m) = self.loc_models.get(&key) {
            return m.clone();
        }
        let resolved = self.disk().and_then(|c| {
            let def = c.loc_def(obj_id).ok().flatten()?;
            let model_id = def.model_for_type(loc_type)?;
            let raw = c.model(model_id).ok().flatten()?;
            Some(Arc::new(ModelMesh::from_model(
                &raw,
                &def.recolors,
                &def.retextures,
                &self.texture_colors,
            )))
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
    pub fn seq(&mut self, id: u16) -> Option<SeqDef> {
        if let Some(s) = self.seqs.get(&id) {
            return s.clone();
        }
        let seq = self.disk().and_then(|c| c.seq_def(id).ok().flatten());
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
    let s = scale / 128.0;
    let (sin, cos) = match rotation & 3 {
        0 => (0.0f32, 1.0f32),
        1 => (1.0, 0.0),
        2 => (0.0, -1.0),
        _ => (-1.0, 0.0),
    };
    let color_of = |c: [f32; 3]| {
        [
            c[0] + (tint[0] - c[0]) * tint_amount,
            c[1] + (tint[1] - c[1]) * tint_amount,
            c[2] + (tint[2] - c[2]) * tint_amount,
        ]
    };
    for (tri, color) in mesh.tri.iter().zip(mesh.colors.iter()) {
        let base = builder.verts.len() as u32;
        for &v in tri {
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
        skins: mesh.mesh.skins.clone(),
        tri: vec![],
        tri_color: vec![],
        tri_material: vec![],
        tri_alpha: None,
    };
    if let Some(frame) = skeleton
        .frames
        .get(frame_idx as usize)
        .and_then(|f| f.as_ref())
    {
        if !mesh.groups.is_empty() {
            data.apply_frame(&mesh.groups, frame, &skeleton.framemap);
        }
    }
    data.vx
        .iter()
        .zip(data.vy.iter().zip(data.vz.iter()))
        .map(|(&x, (&y, &z))| [x as f32, y as f32, z as f32])
        .collect()
}

/// Re-decodes frame `idx` of `skel` from its raw payload (used when the
/// cached skeleton needs a frame that failed the initial decode).
pub fn decode_frame_raw(data: &[u8], skel: &Skeleton) -> Option<rs2009_protocol::model::FrameDef> {
    decode_frame(data, &skel.framemap).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // becomes one tile north
        assert!((b.verts[0].pos[0] - 10.0).abs() < 1e-4);
        assert!(
            (b.verts[0].pos[2] - 19.0).abs() < 1e-4,
            "x+128 lands one tile north"
        );
        // model y=-64 (above the origin) renders half a tile above ground
        assert!(
            (b.verts[1].pos[1] - 2.5).abs() < 1e-4,
            "height /128 + ground"
        );
        assert!(
            (b.verts[2].pos[0] - 11.0).abs() < 1e-4,
            "+Z south stays south"
        );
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
        let _ = decode_frame_raw; // keep the import alive
    }
}
