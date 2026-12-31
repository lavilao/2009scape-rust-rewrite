//! Private room floors, low cutaway walls and furniture. The procedural
//! geometry also works when there is no map cache for the reserved parcels.
use crate::{mesh::MeshBuilder, world::WorldMap};
use rs2009_protocol::{construction::*, packets::ObjectView};

type Color = [f32; 3];

pub(super) fn floor(id: u16) -> bool {
    (GARDEN..=CHAPEL).contains(&id)
}

pub(super) fn draw_rooms(
    screen: &mut crate::render::Screen,
    camera: &crate::world::Camera,
    objects: &[ObjectView],
) {
    let size = (f32::from(WIDTH) * camera.zoom).round() as i32;
    for obj in objects.iter().filter(|o| floor(o.obj_id)) {
        let (sx, sy) =
            camera.world_to_screen(screen.width as f32, screen.height as f32, obj.x, obj.y);
        let (x, y) = (sx as i32 - size / 2, sy as i32 - size / 2);
        let color = match obj.obj_id {
            GARDEN => 0x547e40,
            CHAPEL => 0xb5aca0,
            WORKSHOP => 0x876441,
            _ => 0xb8834d,
        };
        screen.fill_rect(x, y, size, size, color);
        screen.rect_outline(x, y, size, size, 0x423428);
    }
}
const OAK: Color = [0.68, 0.42, 0.21];
const DARK: Color = [0.34, 0.20, 0.13];
const STONE: Color = [0.78, 0.72, 0.62];
const GOLD: Color = [0.96, 0.76, 0.31];

pub(super) struct Model<'a> {
    mesh: &'a mut MeshBuilder,
    x: f32,
    z: f32,
    h: f32,
}
impl<'a> Model<'a> {
    pub(super) fn at(mesh: &'a mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> Self {
        Self {
            mesh,
            x: f32::from(obj.x) + 0.5,
            z: f32::from(obj.y) + 0.5,
            h: map.corner_height(obj.x, obj.y, obj.plane),
        }
    }

    // Offsets use the tile centre and the terrain height as their origin.
    pub(super) fn block(&mut self, offset: [f32; 3], size: [f32; 3], color: Color) {
        let [dx, dy, dz] = offset;
        let [w, h, d] = size;
        let x = self.x + dx - w * 0.5;
        let z = self.z + dz - d * 0.5;
        let y = self.h + dy;
        let corners = [[x, y, z], [x + w, y, z], [x + w, y, z + d], [x, y, z + d]];
        let top = corners.map(|[x, y, z]| [x, y + h, z]);
        self.mesh.quad(top[0], top[1], top[2], top[3], color);
        for i in 0..4 {
            let next = (i + 1) % 4;
            self.mesh.quad(
                corners[i],
                corners[next],
                top[next],
                top[i],
                color.map(|v| v * [0.68, 0.81, 0.72, 0.62][i]),
            );
        }
    }
    fn room(&mut self, id: u16) {
        let floor = match id {
            GARDEN => [0.36, 0.54, 0.26],
            CHAPEL => STONE,
            WORKSHOP => [0.54, 0.39, 0.24],
            _ => OAK,
        };
        for i in -3..=3 {
            self.block(
                [0., 0., i as f32],
                [7., 0.022, 0.985],
                floor.map(|v| if i % 2 == 0 { v } else { v * 0.92 }),
            );
        }
        let trim = if id == GARDEN {
            [0.23, 0.41, 0.14]
        } else {
            DARK
        };
        for side in [-1., 1.] {
            for section in [-2., 2.] {
                for (y, h, color) in [
                    (0.022, 0.36, if id == GARDEN { trim } else { STONE }),
                    (0.382, 0.08, trim),
                ] {
                    self.block([side * 3.31, y, section], [0.22, h, 2.85], color);
                    self.block([section, y, side * 3.31], [2.85, h, 0.22], color);
                }
            }
        }
        if id == CHAPEL || id == PARLOUR {
            self.block([0., 0.024, 0.], [2.7, 0.006, 4.1], GOLD);
            self.block([0., 0.031, 0.], [2.5, 0.006, 3.9], [0.55, 0.14, 0.12]);
        }
    }
    fn seat(&mut self, id: u16) {
        let w = if id == BENCH { 1.65 } else { 0.82 };
        let h = if id == BENCH { 0.76 } else { 0.45 };
        let color = if id == CRUDE_CHAIR {
            [0.56, 0.38, 0.22]
        } else {
            OAK
        };
        for side in [-1., 1.] {
            for leg in [-1., 1.] {
                self.block([side * w * 0.36, 0.04, leg * 0.28], [0.11, h, 0.11], DARK);
            }
        }
        self.block([0., h, 0.], [w, 0.13, 0.82], color);
        if id == BENCH {
            self.block(
                [-0.45, h + 0.13, 0.],
                [0.35, 0.18, 0.48],
                [0.26, 0.27, 0.29],
            );
        } else {
            self.block([0., h + 0.13, 0.32], [w, 0.76, 0.11], color);
            if id == OAK_CHAIR {
                self.block(
                    [0., h + 0.13, -0.05],
                    [0.76, 0.09, 0.64],
                    [0.61, 0.13, 0.11],
                );
            }
        }
    }
}

pub(super) fn draw(b: &mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> bool {
    if !(ENTRANCE..=CHAPEL).contains(&obj.obj_id) {
        return false;
    }
    let mut model = Model::at(b, map, obj);
    match obj.obj_id {
        GARDEN..=CHAPEL => model.room(obj.obj_id),
        ENTRANCE | PORTAL => {
            model.block([0., 0., 0.], [1.55, 0.15, 0.82], STONE);
            for side in [-0.54, 0.54] {
                model.block([side, 0.15, 0.], [0.25, 1.65, 0.36], STONE);
                model.block([side, 1.7, 0.], [0.35, 0.15, 0.46], GOLD);
            }
            model.block([0., 1.85, 0.], [1.5, 0.23, 0.36], STONE);
            model.block([0., 0.15, 0.], [0.89, 1.7, 0.11], [0.3, 0.8, 0.95]);
        }
        CRUDE_CHAIR..=BENCH => model.seat(obj.obj_id),
        ALTAR => {
            model.block([0., 0.04, 0.], [1.18, 0.7, 0.65], DARK);
            model.block([0., 0.74, 0.], [1.48, 0.18, 0.85], STONE);
            for x in [-0.5, 0.5] {
                model.block([x, 0.92, 0.], [0.12, 0.35, 0.12], GOLD);
            }
        }
        _ => {
            model
                .mesh
                .ground_marker(obj.x, obj.y, model.h + 0.04, GOLD, 0.97);
            model.block([0., 0.08, 0.], [0.1, 0.66, 0.1], DARK);
            model.block(
                [0., 0.64, 0.],
                [0.84, 0.46, 0.1],
                if obj.obj_id == PLOT {
                    OAK
                } else {
                    [0.23, 0.65, 0.72]
                },
            );
            for size in [[0.28, 0.06, 0.14], [0.06, 0.28, 0.14]] {
                model.block([0., 0.86 - size[1] / 2., 0.], size, GOLD);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn construction_scenery_has_meshes_and_interaction_labels_without_cache() {
        let mut map = WorldMap::default();
        for obj_id in ENTRANCE..=CHAPEL {
            let mut b = MeshBuilder::new();
            let obj = ObjectView {
                x: 8255,
                y: 14399,
                plane: 0,
                obj_id,
                depleted: 0,
            };
            assert!(draw(&mut b, &mut map, &obj));
            assert!(!b.is_empty());
            assert!(b.verts.iter().all(|v| v.pos.iter().all(|p| p.is_finite())));
            if obj_id < GARDEN {
                let (text, verb) = label(obj_id).unwrap();
                assert_eq!(super::super::object_name(obj_id), text);
                assert_eq!(super::super::object_verb(obj_id), verb);
            }
        }
    }
}
