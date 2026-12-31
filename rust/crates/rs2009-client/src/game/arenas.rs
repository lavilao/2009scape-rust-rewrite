//! Models for the native activity sites which have no cache loc definitions.
use super::construction::Model;
use crate::{mesh::MeshBuilder, world::WorldMap};
use rs2009_protocol::{arenas::*, packets::ObjectView};

const STONE: [f32; 3] = [0.48, 0.49, 0.55];
const WOOD: [f32; 3] = [0.46, 0.22, 0.12];
const GOLD: [f32; 3] = [0.99, 0.74, 0.20];
const ROOMS: [[f32; 3]; 4] = [
    [0.31, 0.81, 0.96],
    GOLD,
    [0.58, 0.83, 0.33],
    [0.81, 0.46, 0.99],
];

pub(super) fn draw(b: &mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> bool {
    let id = obj.obj_id;
    if site(id).is_none() {
        return false;
    }
    let mut m = Model::at(b, map, obj);
    m.block([0.; 3], [1.15, 0.12, 0.80], STONE);
    match id {
        CHEST | SHOP => {
            m.block([0., 0.12, 0.], [1., 0.54, 0.67], WOOD);
            for x in [-0.33, 0.33] {
                m.block([x, 0.12, 0.], [0.09, 0.58, 0.70], GOLD);
            }
            if id == CHEST {
                m.block([0., 0.43, 0.], [1.03, 0.06, 0.72], GOLD);
                m.block([0., 0.66, 0.], [0.92, 0.12, 0.5], WOOD);
            } else {
                m.block([0., 0.7, 0.], [1.2, 0.12, 0.74], STONE);
                m.block([0., 0.82, 0.], [0.35, 0.1, 0.45], GOLD);
            }
        }
        ALTAR | CHALLENGE => {
            for (x, colour) in [(-0.4, ROOMS[0]), (0., ROOMS[2]), (0.4, [0.88, 0.21, 0.14])] {
                let h = if id == ALTAR { 0.85 } else { 0.12 };
                m.block([x, 0.12, 0.], [0.26, h, 0.28], STONE);
                m.block([x, h + 0.12, 0.], [0.22, 0.22, 0.22], colour);
            }
        }
        STATION..RETURN => {
            let color = ROOMS[usize::from(id - STATION)];
            m.block([0., 0.12, 0.], [0.50, 0.70, 0.50], STONE);
            m.block([0., 0.82, 0.], [0.84, 0.12, 0.74], GOLD);
            m.block([0., 1.11, 0.], [0.38, 0.38, 0.38], color);
        }
        _ => {
            let inset = match id {
                CRYPT..CHEST => WOOD,
                PORTAL..STATION => ROOMS[usize::from(id - PORTAL)],
                _ => [0.92, 0.92, 0.98],
            };
            for x in [-0.5, 0.5] {
                m.block([x, 0.12, 0.], [0.18, 1.42, 0.42], STONE);
                m.block([x, 1.54, 0.], [0.25, 0.10, 0.49], GOLD);
            }
            m.block([0., 1.64, 0.], [1.24, 0.20, 0.50], STONE);
            m.block([0., 0.12, 0.], [0.86, 1.52, 0.12], inset);
            if id < CHEST {
                m.block([0., 0.12, 0.], [0.05, 1.52, 0.16], STONE);
                m.block([0., 0.74, 0.], [0.19, 0.14, 0.22], GOLD);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arenas_have_visible_sites_and_actions_without_a_cache() {
        let mut map = WorldMap::default();
        for (i, &(label, verb, x, y)) in SITES.iter().enumerate() {
            let obj_id = CRYPT + i as u16;
            let obj = ObjectView {
                x,
                y,
                plane: 0,
                obj_id,
                depleted: 0,
            };
            let mut b = MeshBuilder::new();
            assert!(draw(&mut b, &mut map, &obj));
            assert!(!b.is_empty());
            assert_eq!(crate::game::object_name(obj_id), label);
            assert_eq!(crate::game::object_verb(obj_id), verb);
        }
        assert_eq!(crate::game::npc_name(KOLODION), "Kolodion");
        assert_eq!(crate::game::item_name(6889), "Mage's book");
    }
}
