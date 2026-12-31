//! Two-colour standards identify competition boards in the 3D scene.
use super::construction::Model;
use crate::{mesh::MeshBuilder, world::WorldMap};
use rs2009_protocol::{competition::Game, packets::ObjectView};

pub(super) fn draw(mesh: &mut MeshBuilder, map: &mut WorldMap, obj: &ObjectView) -> bool {
    if Game::from_id(obj.obj_id).is_none() {
        return false;
    }
    let mut model = Model::at(mesh, map, obj);
    let oak = [0.45, 0.24, 0.11];
    let gold = [0.91, 0.70, 0.23];
    model.block([0.; 3], [1.18, 0.12, 0.64], [0.38, 0.37, 0.35]);
    for (x, team) in [(-0.25, [0.72, 0.11, 0.12]), (0.25, [0.14, 0.28, 0.61])] {
        let post = x * 2.;
        model.block([post, 0.12, 0.], [0.12, 1.65, 0.20], oak);
        model.block([post, 1.77, 0.], [0.17, 0.16, 0.23], gold);
        model.block([x, 0.55, 0.], [0.48, 0.96, 0.08], team);
        model.block([x, 0.55, 0.], [0.48, 0.08, 0.10], gold);
        model.block([x, 0.94, 0.], [0.16, 0.23, 0.12], gold);
    }
    model.block([0., 1.51, 0.], [1.3, 0.12, 0.17], oak);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::competition::{BOARDS, TICKET, TOKEN};

    #[test]
    fn competition_boards_have_actions_and_geometry() {
        let mut map = WorldMap::default();
        for (game, label, x, y) in BOARDS {
            let obj_id = game as u16;
            let obj = ObjectView {
                x,
                y,
                plane: 0,
                obj_id,
                depleted: 0,
            };
            let mut mesh = MeshBuilder::new();
            assert!(draw(&mut mesh, &mut map, &obj));
            assert!(!mesh.is_empty());
            assert_eq!(crate::game::object_name(obj_id), label);
            assert_eq!(crate::game::object_verb(obj_id), "Play");
        }
        assert_eq!(crate::game::item_name(TICKET), "Castle wars ticket");
        assert_eq!(crate::game::item_name(TOKEN), "Fist of guthix token");
    }
}
