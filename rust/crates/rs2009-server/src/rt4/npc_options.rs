use super::*;
use rs2009_protocol::rt4::npc_options::{Action, OptionIndex};

/// The packet selects a definition's original menu slot. Its opcode alone
/// does not identify Talk-to, Attack or Pickpocket.
pub(super) fn interact(
    w: &mut WorldState,
    name: &str,
    action: Action,
    cache: Option<&DiskCache>,
) -> bool {
    let Some(player) = w.players.get(name) else {
        return false;
    };
    let Some(npc) = w.npcs.iter().find(|n| {
        n.index == action.index
            && n.alive()
            && n.position.plane == player.position.plane
            && n.position.x.abs_diff(player.position.x) <= 15
            && n.position.y.abs_diff(player.position.y) <= 15
    }) else {
        return false;
    };
    if let Some(cache) = cache {
        let Ok(Some(def)) = cache.npc_def(npc.npc_id) else {
            return false;
        };
        return dispatch(w, name, action, &def);
    }
    // Preserve the existing cache-free transport's two supported commands.
    // Additional actions require explicit definition metadata.
    match action.option {
        OptionIndex::First => w.talk_to(name, action.index),
        OptionIndex::Second => w.attack_npc(name, action.index),
        _ => false,
    }
}

fn dispatch(w: &mut WorldState, name: &str, action: Action, def: &rs2009_protocol::NpcDef) -> bool {
    let Some(label) = def.options[action.option.slot()].as_deref() else {
        return false;
    };
    if label.eq_ignore_ascii_case("Talk-to") {
        w.talk_to(name, action.index)
    } else if label.eq_ignore_ascii_case("Attack") {
        w.attack_npc(name, action.index)
    } else if label.eq_ignore_ascii_case("Pickpocket") {
        w.pickpocket(name, action.index)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "options";
    fn fixture() -> (WorldState, u16, mpsc::UnboundedReceiver<Vec<u8>>) {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.terrain = None;
        w.login_player(USER, "pw").unwrap();
        let npc = w.npcs.iter().find(|n| n.npc_id == 1).unwrap();
        let (index, position) = (npc.index, npc.position);
        let player = w.players.get_mut(USER).unwrap();
        player.position = position;
        player.tutorial_step = None;
        let (tx, rx) = mpsc::unbounded_channel();
        assert!(w.attach_session(USER, tx));
        (w, index, rx)
    }
    fn definition(slot: usize, label: &str) -> rs2009_protocol::NpcDef {
        let mut def = rs2009_protocol::NpcDef::default();
        def.options[slot] = Some(label.into());
        def
    }
    fn action(slot: usize, index: u16) -> Action {
        let source = Action {
            option: OptionIndex::from_slot(slot).unwrap(),
            index,
        };
        let (op, bytes) = source.encode();
        Action::decode(op, &bytes).unwrap()
    }

    #[test]
    fn all_five_original_slots_dispatch_attack_by_metadata() {
        let (mut w, index, _) = fixture();
        for slot in 0..5 {
            w.players.get_mut(USER).unwrap().combat_target = None;
            assert!(dispatch(
                &mut w,
                USER,
                action(slot, index),
                &definition(slot, "Attack")
            ));
            assert_eq!(w.players[USER].combat_target, Some(index));
        }
    }

    #[test]
    fn all_five_original_slots_dispatch_talk_by_metadata() {
        let (mut w, index, _) = fixture();
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().npc_id = 494; // Banker
        for slot in 0..5 {
            assert!(dispatch(
                &mut w,
                USER,
                action(slot, index),
                &definition(slot, "Talk-to")
            ));
            assert_eq!(w.players[USER].combat_target, None);
        }
    }

    #[test]
    fn all_five_original_slots_preserve_authoritative_thieving_level_gates() {
        let (mut w, index, mut rx) = fixture();
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().npc_id = 7; // Farmer, level 10
        for slot in 0..5 {
            assert!(dispatch(
                &mut w,
                USER,
                action(slot, index),
                &definition(slot, "Pickpocket")
            ));
            let texts = std::iter::from_fn(|| rx.try_recv().ok())
                .filter(|f| f.first() == Some(&packets::OPCODE_MESSAGE))
                .map(|f| packets::decode_chat(&f[1..]).unwrap())
                .collect::<Vec<_>>();
            assert!(texts
                .iter()
                .any(|t| t == "You need a Thieving level of 10 to do that."));
            assert_eq!(w.players[USER].combat_target, None);
        }
    }

    #[test]
    fn unsupported_talk_content_cannot_fall_through_to_combat() {
        let (mut w, index, _) = fixture();
        for slot in 0..5 {
            assert!(!dispatch(
                &mut w,
                USER,
                action(slot, index),
                &definition(slot, "Talk-to")
            ));
            assert_eq!(w.players[USER].combat_target, None);
        }
    }

    #[test]
    fn empty_unsupported_and_wrong_menu_slots_do_not_become_attack_or_talk() {
        let (mut w, index, mut rx) = fixture();
        for slot in 0..5 {
            for label in ["Trade", "Hidden", "Attack-later"] {
                assert!(!dispatch(
                    &mut w,
                    USER,
                    action(slot, index),
                    &definition(slot, label)
                ));
            }
            let other = (slot + 1) % 5;
            assert!(!dispatch(
                &mut w,
                USER,
                action(slot, index),
                &definition(other, "Attack")
            ));
        }
        assert_eq!(w.players[USER].combat_target, None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn absent_dead_distant_and_wrong_plane_npcs_are_rejected_before_dispatch() {
        let (mut w, index, mut rx) = fixture();
        let request = action(1, index);
        assert!(!interact(&mut w, "absent", request, None));
        assert!(!interact(&mut w, USER, action(1, u16::MAX), None));
        let npc = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
        npc.hp = 0;
        npc.respawn_at = Some(1);
        assert!(!interact(&mut w, USER, request, None));
        let npc = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
        npc.hp = 10;
        npc.respawn_at = None;
        npc.position.plane = 1;
        assert!(!interact(&mut w, USER, request, None));
        let npc = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
        npc.position.plane = 0;
        npc.position.x += 16;
        assert!(!interact(&mut w, USER, request, None));
        assert_eq!(w.players[USER].combat_target, None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    #[ignore = "requires the selected original NPC definition cache"]
    fn original_farmer_third_option_reaches_thieving_instead_of_attack() {
        let cache = DiskCache::open(std::env::var("RS2009_NPC_DEFINITION_CACHE").unwrap()).unwrap();
        let (mut w, index, mut rx) = fixture();
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().npc_id = 7;
        let request = action(2, index);
        let (op, bytes) = request.encode();
        assert!(!command(&mut w, USER, op, &bytes, None, Some(&cache)).unwrap());
        assert_eq!(w.players[USER].combat_target, None);
        let texts = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|f| f.first() == Some(&packets::OPCODE_MESSAGE))
            .map(|f| packets::decode_chat(&f[1..]).unwrap())
            .collect::<Vec<_>>();
        assert!(texts
            .iter()
            .any(|t| t == "You need a Thieving level of 10 to do that."));
    }
}
