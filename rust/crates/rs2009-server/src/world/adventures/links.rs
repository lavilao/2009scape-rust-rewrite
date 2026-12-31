use super::*;
use rs2009_protocol::adventures::routes::{route, BASE, ROUTES};
pub(in crate::world) fn links() -> impl Iterator<Item = (u16, Position)> {
    ROUTES
        .iter()
        .flat_map(|r| [r.start, r.end])
        .enumerate()
        .map(|(i, (x, y))| (BASE + i as u16, tile(x, y)))
}
impl WorldState {
    pub(in crate::world) fn adventure_route(&mut self, user: &str, id: u16, pos: Position) -> bool {
        let Some((r, back)) = route(id) else {
            return false;
        };
        let (from, to) = if back {
            (r.end, r.start)
        } else {
            (r.start, r.end)
        };
        let p = &self.players[user];
        if pos != tile(from.0, from.1) || p.position.plane != 0 || chebyshev(&p.position, &pos) > 1
        {
            return false;
        }
        if !back {
            if let Some((quest, required)) = r.gate {
                if p.stage(quest) < required {
                    let action = if required == STAGE_COMPLETE {
                        "Finish"
                    } else {
                        "Continue"
                    };
                    self.message(
                        user,
                        &format!(
                            "{action} {} to use this route.",
                            adventures::find(quest).unwrap().name
                        ),
                    );
                    return true;
                }
            }
        }
        self.teleport_player_plane(
            user,
            to.0,
            to.1,
            0,
            &format!("You travel via the {}.", r.name),
        );
        true
    }
}
