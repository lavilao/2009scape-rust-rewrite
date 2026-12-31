//! Native models for the activity actors and star impact sites.
use super::construction::Model;
use crate::{mesh::MeshBuilder, world::WorldMap};
use rs2009_protocol::{
    activities::*,
    packets::{NpcView, ObjectView},
};

pub(super) fn draw(mesh: &mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> bool {
    if !matches!(obj.obj_id, STAR | CRATER) {
        return false;
    }
    let mut m = Model::at(mesh, map, obj);
    m.block([0.; 3], [1., 0.04, 1.], [0.18, 0.14, 0.13]);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        m.block(
            [0.5 * a.cos(), 0.01, 0.5 * a.sin()],
            [0.27, 0.16, 0.27],
            [0.45, 0.34, 0.3],
        );
    }
    if obj.obj_id == STAR {
        m.block([0., 0.04, 0.], [0.71, 0.64, 0.71], [0.23, 0.28, 0.48]);
        for (x, z, h) in [(-0.2, 0.1, 0.9), (0., -0.16, 1.2), (0.23, 0.15, 0.76)] {
            m.block([x, 0.56, z], [0.18, h - 0.56, 0.21], [0.41, 0.84, 1.]);
            m.block([x, h, z], [0.10, 0.09, 0.14], [1., 0.91, 0.58]);
        }
    }
    true
}

pub(super) fn actor(mesh: &mut MeshBuilder, map: &mut WorldMap, entity: &NpcView) -> bool {
    let id = entity.npc_id;
    if npc(id).is_none() {
        return false;
    }
    let tile = ObjectView {
        x: entity.x,
        y: entity.y,
        plane: entity.plane,
        obj_id: id,
        depleted: 0,
    };
    let mut m = Model::at(mesh, map, &tile);
    let black = [0.1, 0.09, 0.13];
    let white = [0.93, 0.92, 0.87];
    let gold = [0.98, 0.71, 0.26];
    let cloth = match id {
        HOLIDAY => [0.83, 0.13, 0.1],
        id if id == HOLIDAY + 1 => white,
        id if id == HOLIDAY + 2 => black,
        CHAMPION..QUALIFIER => [0.63, 0.16, 0.27],
        BAR..PENGUIN => [0.63, 0.42, 0.23],
        SPRITE => [0.42, 0.88, 1.],
        _ => [0.23, 0.45, 0.52],
    };
    if (PENGUIN..CHAMPION).contains(&id) {
        let cover = [[0.32, 0.54, 0.2], [0.52, 0.33, 0.19], [0.52, 0.52, 0.59]]
            [(id - PENGUIN) as usize % 3];
        m.block([0., 0.12, 0.], [0.8, 0.56, 0.66], cover);
        m.block([0., 0.63, 0.], [0.37, 0.28, 0.32], black);
        m.block([0., 0.64, 0.19], [0.11, 0.07, 0.13], gold);
        for x in [-0.1, 0.1] {
            m.block([x, 0.73, 0.16], [0.06, 0.07, 0.04], white);
            m.block([x, 0., 0.19], [0.14, 0.12, 0.32], gold);
        }
        return true;
    }
    for side in [-1., 1.] {
        m.block([side * 0.14, 0., 0.], [0.2, 0.55, 0.24], black);
        m.block([side * 0.36, 0.69, 0.], [0.18, 0.49, 0.23], cloth);
    }
    m.block([0., 0.53, 0.], [0.56, 0.66, 0.4], cloth);
    m.block([0., 0.69, 0.], [0.58, 0.1, 0.44], black);
    m.block(
        [0., 1.19, 0.],
        [0.4, 0.39, 0.4],
        if id > HOLIDAY {
            white
        } else {
            [0.8, 0.59, 0.43]
        },
    );
    for x in [-0.1, 0.1] {
        m.block([x, 1.39, 0.20], [0.06, 0.06, 0.04], black);
    }
    if id == HOLIDAY + 1 {
        for x in [-0.12, 0.12] {
            m.block([x, 1.58, 0.], [0.12, 0.38, 0.1], white);
        }
    } else if id == HOLIDAY {
        m.block([0., 1.14, 0.20], [0.36, 0.2, 0.12], white);
        m.block([0., 1.56, 0.], [0.46, 0.17, 0.44], cloth);
        m.block([0., 1.54, 0.], [0.49, 0.06, 0.48], white);
    } else if (CHAMPION..HOLIDAY).contains(&id) {
        m.block(
            [0., 1.5, 0.],
            [0.48, 0.15, 0.46],
            if id < QUALIFIER { gold } else { black },
        );
        m.block([0.41, 0.76, 0.14], [0.08, 0.92, 0.1], white);
    } else {
        m.block([0., 1.52, 0.], [0.46, 0.14, 0.48], cloth);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activities_have_models_and_labels_without_a_cache() {
        let mut map = WorldMap::default();
        for npc_id in LARXUS..STAR {
            let Some(label) = npc(npc_id) else { continue };
            let mut mesh = MeshBuilder::new();
            assert!(actor(
                &mut mesh,
                &mut map,
                &NpcView {
                    index: 1,
                    npc_id,
                    x: 3220,
                    y: 3217,
                    plane: 0,
                    hp_pct: 100,
                    talkable: 1
                }
            ));
            assert!(!mesh.is_empty());
            assert_eq!(crate::game::npc_name(npc_id), label);
        }
        for (obj_id, verb) in [(STAR, "Mine"), (CRATER, "Inspect")] {
            let mut mesh = MeshBuilder::new();
            assert!(draw(
                &mut mesh,
                &mut map,
                &ObjectView {
                    x: 3230,
                    y: 3201,
                    plane: 0,
                    obj_id,
                    depleted: 0
                }
            ));
            assert!(!mesh.is_empty());
            assert_eq!(crate::game::object_verb(obj_id), verb);
        }
        assert_eq!(crate::game::item_name(CAPE), "Champion's cape");
        for id in [CARD, SCROLL, SCROLL + 9, DUST] {
            assert_eq!(crate::game::item_action_label(id), "Check");
        }
        assert_ne!(
            crate::game::item_name(SCROLL),
            crate::game::item_name(SCROLL + 1)
        );
    }
}

#[cfg(test)]
#[test]
fn actor_clicks_talk_to_hosts_and_attack_challengers() {
    use super::{Command, GameState};
    let mut game = GameState::new(None, "Test".into(), "visitor".into());
    for npc_id in LARXUS..STAR {
        if npc(npc_id).is_none() {
            continue;
        }
        let fight = (CHAMPION..HOLIDAY).contains(&npc_id);
        game.npcs.insert(
            1,
            NpcView {
                index: 1,
                npc_id,
                x: 3222,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: u8::from(!fight),
            },
        );
        let (x, y) = game.camera.world_to_screen(765., 503., 3222, 3218);
        let action = if fight {
            Command::AttackNpc(1)
        } else {
            Command::NpcTalk(1)
        };
        assert_eq!(
            game.click(765., 503., x, y, false),
            Some(action),
            "{npc_id}"
        );
    }
}
