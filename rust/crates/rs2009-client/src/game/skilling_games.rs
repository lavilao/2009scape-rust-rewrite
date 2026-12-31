//! Compact models for the activity sites without a local cache definition.
use super::construction::Model;
use crate::{mesh::MeshBuilder, world::WorldMap};
use rs2009_protocol::{packets::ObjectView, skilling_games::*};

const STONE: [f32; 3] = [0.36, 0.37, 0.40];
const TIMBER: [f32; 3] = [0.44, 0.22, 0.11];
const BRASS: [f32; 3] = [0.94, 0.62, 0.21];
const LEAF: [f32; 3] = [0.20, 0.56, 0.22];

pub(super) fn draw(mesh: &mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> bool {
    let id = obj.obj_id;
    if site(id).is_none() {
        return false;
    }
    let mut m = Model::at(mesh, map, obj);
    match id {
        FURNACE..PURO | FLAME | PYRE => {
            m.block([0.; 3], [0.95, 0.22, 0.95], STONE);
            let kiln = id < BEACON;
            let height = if kiln { 1.1 } else { 0.75 };
            m.block(
                [0., 0.22, 0.],
                [0.65, height, 0.65],
                if kiln { STONE } else { TIMBER },
            );
            m.block([0., height + 0.22, 0.], [0.90, 0.14, 0.90], BRASS);
            if kiln {
                m.block([0., 0.35, 0.35], [0.45, 0.55, 0.07], [0.96, 0.22, 0.03]);
                m.block([0., 1.46, -0.15], [0.31, 0.45, 0.31], STONE);
            } else {
                for x in [-0.21, 0., 0.21] {
                    m.block(
                        [x, height + 0.36, 0.],
                        [0.18, if x == 0. { 0.55 } else { 0.33 }, 0.2],
                        [0.95, 0.36, 0.06],
                    );
                }
            }
        }
        PYRAMID..GARDEN => {
            for i in 0..5 {
                let r = 1. - 0.17 * i as f32;
                m.block(
                    [0., i as f32 * 0.23, 0.],
                    [r, 0.23, r],
                    if i == 4 { BRASS } else { [0.79, 0.61, 0.37] },
                );
            }
        }
        GARDEN..=VINES => {
            m.block([0.; 3], [1., 0.26, 1.], TIMBER);
            let colour = match id - GARDEN {
                0 => [0.38, 0.68, 0.92],
                1 => [0.94, 0.51, 0.71],
                2 => BRASS,
                3 => [0.91, 0.26, 0.18],
                _ => LEAF,
            };
            for x in [-0.29, 0., 0.29] {
                m.block([x, 0.26, 0.], [0.25, 0.42, 0.66], LEAF);
                m.block([x, 0.68, 0.], [0.16, 0.16, 0.16], colour);
            }
        }
        ORBS | PURO => {
            m.block([0.; 3], [0.72, 0.78, 0.72], STONE);
            m.block([0., 0.78, 0.], [0.90, 0.12, 0.90], BRASS);
            for x in [-0.24, 0.24] {
                m.block(
                    [x, 1., 0.],
                    [0.32, 0.32, 0.32],
                    if x < 0. { LEAF } else { BRASS },
                );
            }
        }
        _ => {
            let colour = match id {
                TRAWLER..BREW | FERRY | FERRY_BACK => [0.22, 0.56, 0.82],
                BREW..KITCHEN => [0.73, 0.24, 0.18],
                _ => BRASS,
            };
            m.block([0.; 3], [1., 0.68, 0.69], TIMBER);
            m.block([0., 0.68, 0.], [1.14, 0.10, 0.80], colour);
            for x in [-0.39, 0.39] {
                m.block([x, 0., 0.], [0.08, 0.67, 0.74], BRASS);
            }
            m.block([0., 0.78, -0.29], [0.14, 0.76, 0.13], TIMBER);
            m.block([0.23, 1.22, -0.29], [0.48, 0.32, 0.09], colour);
        }
    }
    true
}

#[cfg(test)]
#[test]
fn game_stations_have_actions_and_visible_geometry() {
    for (id, action) in [(389, "Cook"), (391, "Eat"), (2084, "Drink"), (9044, "Rub")] {
        assert_eq!(crate::game::item_action_label(id), action);
    }
    let mut map = WorldMap::default();
    for (i, &(title, verb, x, y)) in SITES.iter().enumerate() {
        let obj_id = TRAWLER + i as u16;
        let mut mesh = MeshBuilder::new();
        assert!(draw(
            &mut mesh,
            &mut map,
            &ObjectView {
                x,
                y,
                obj_id,
                plane: 0,
                depleted: 0
            }
        ));
        assert!(!mesh.is_empty());
        assert_eq!(crate::game::object_verb(obj_id), verb);
        assert_eq!(crate::game::object_name(obj_id), title);
    }
}

#[cfg(test)]
#[test]
fn station_clicks_send_the_advertised_world_tiles() {
    use super::{Command, GameState, SessionEvent};
    let mut game = GameState::new(None, "Test".into(), "artisan".into());
    let objects = SITES
        .iter()
        .enumerate()
        .map(|(i, &(_, _, x, y))| ObjectView {
            obj_id: TRAWLER + i as u16,
            x,
            y,
            plane: 0,
            depleted: 0,
        })
        .collect();
    game.handle_event(SessionEvent::ObjectList(objects));
    for &(name, _, x, y) in SITES {
        game.camera.center_x = f32::from(x);
        game.camera.center_y = f32::from(y);
        assert_eq!(
            game.click(765., 503., 382.5, 251.5, false),
            Some(Command::ObjectAction { x, y }),
            "{name}"
        );
    }
}
