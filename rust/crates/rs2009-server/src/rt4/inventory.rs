//! Validated original backpack options entering existing native operations.
use super::*;
use rs2009_protocol::rt4::{
    inventory::{Action, OptionIndex},
    item_use::INVENTORY_HASH,
};

pub(super) fn interact(
    w: &mut WorldState,
    name: &str,
    op: u8,
    data: &[u8],
    cache: Option<&DiskCache>,
) -> Result<(), NetError> {
    let request = Action::decode(op, data)?;
    if !valid_reference(w, name, request) {
        return Ok(());
    }
    if let Some(cache) = cache {
        if let Ok(Some(def)) = cache.item_def(request.item.item_id) {
            dispatch(w, name, request, Some(&def));
        }
    } else {
        dispatch(w, name, request, None);
    }
    Ok(())
}

fn valid_reference(w: &WorldState, name: &str, request: Action) -> bool {
    let item = request.item;
    item.interface_hash == INVENTORY_HASH
        && item.slot < 28
        && w.players
            .get(name)
            .and_then(|p| p.inventory.get(usize::from(item.slot)))
            .is_some_and(|stack| stack.id == item.item_id && stack.amount > 0)
}

fn dispatch(
    w: &mut WorldState,
    name: &str,
    request: Action,
    def: Option<&rs2009_protocol::item::ItemDef>,
) -> bool {
    if !valid_reference(w, name, request) {
        return false;
    }
    let item = request.item;
    let slot = item.slot as u8;
    let action = if let Some(def) = def {
        let Some(action) =
            rs2009_protocol::rt4::inventory::definition_action(def, request.option.slot())
        else {
            return false;
        };
        action
    } else {
        // Preserve the cache-free adapter's existing supported operations.
        match request.option {
            OptionIndex::Second => item_action::EQUIP,
            OptionIndex::Fifth => item_action::DROP,
            OptionIndex::First if crate::herblore::herb_by_grimy(item.item_id).is_some() => {
                item_action::CLEAN
            }
            OptionIndex::First if matches!(item.item_id, 526 | 528 | 530 | 532 | 534 | 536) => {
                item_action::BURY
            }
            OptionIndex::First => item_action::EAT,
            OptionIndex::Third | OptionIndex::Fourth => return false,
        }
    };
    w.item_action(name, slot, action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::saves::ItemStack;
    use rs2009_protocol::rt4::item_use::ItemRef;
    const USER: &str = "inventory";

    fn world(id: u16, amount: u32) -> WorldState {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.props.xp_rates_enabled = false;
        w.login_player(USER, "pw").unwrap();
        let p = w.players.get_mut(USER).unwrap();
        p.inventory = vec![ItemStack { id, amount }];
        p.equipment.clear();
        w
    }
    fn request(option: OptionIndex, id: u16) -> Action {
        Action {
            option,
            item: ItemRef {
                slot: 0,
                interface_hash: INVENTORY_HASH,
                item_id: id,
            },
        }
    }
    fn send(w: &mut WorldState, action: Action) {
        let (op, bytes) = action.encode();
        assert!(!command(w, USER, op, &bytes, None, None).unwrap());
    }
    fn definition(slot: usize, label: &str) -> rs2009_protocol::item::ItemDef {
        let mut def = rs2009_protocol::item::ItemDef::default();
        def.inventory_options = Default::default();
        def.inventory_options[slot] = Some(label.into());
        def
    }

    #[test]
    fn item_definitions_dispatch_supported_actions_in_all_five_slots() {
        let mut w = world(1277, 1);
        let mut xp = w.players[USER].skills.xp;
        xp[packets::skill_id::HERBLORE] = crate::skills::xp_for_level(99);
        w.players.get_mut(USER).unwrap().skills = crate::skills::SkillSet::from_xp(xp);
        for (id, label) in [
            (1277, "Wield"),
            (526, "Bury"),
            (995, "Drop"),
            (199, "Clean"),
            (379, "Eat"),
        ] {
            for slot in 0..5 {
                let player = w.players.get_mut(USER).unwrap();
                player.inventory = vec![ItemStack { id, amount: 1 }];
                player.equipment.clear();
                player.current_hp = 1;
                let request = request(OptionIndex::from_slot(slot).unwrap(), id);
                let def = definition(slot, label);
                assert!(
                    dispatch(&mut w, USER, request, Some(&def)),
                    "{id} {label} {slot}"
                );
                assert_eq!(
                    w.players[USER].inventory_count(id),
                    0,
                    "{id} {label} {slot}"
                );
            }
        }
    }

    #[test]
    fn item_definition_dispatch_rejects_unsupported_wrong_and_stale_actions() {
        let mut w = world(526, 1);
        let xp = w.players[USER].skills.xp;
        let ground = w.ground_items.len();
        for slot in 0..5 {
            let action = request(OptionIndex::from_slot(slot).unwrap(), 526);
            for label in ["Destroy", "Hidden", "Read", "Discard", "Bury-later"] {
                assert!(!dispatch(
                    &mut w,
                    USER,
                    action,
                    Some(&definition(slot, label))
                ));
            }
            assert!(!dispatch(
                &mut w,
                USER,
                action,
                Some(&definition((slot + 1) % 5, "Bury"))
            ));
            for case in 0..6 {
                let mut action = action;
                match case {
                    0 => action.item.interface_hash |= 1,
                    1 => action.item.item_id = 995,
                    2 => action.item.slot = 28,
                    3 => action.item.slot = 256,
                    4 => action.item.slot = u16::MAX,
                    _ => action.item.interface_hash = 387 << 16,
                }
                assert!(!dispatch(
                    &mut w,
                    USER,
                    action,
                    Some(&definition(slot, "Bury"))
                ));
            }
        }
        assert_eq!(
            w.players[USER].inventory,
            vec![ItemStack { id: 526, amount: 1 }]
        );
        assert_eq!(w.players[USER].skills.xp, xp);
        assert_eq!(w.ground_items.len(), ground);
        assert!(!dispatch(
            &mut w,
            "absent",
            request(OptionIndex::First, 526),
            Some(&definition(0, "Bury"))
        ));
    }

    #[test]
    #[ignore = "requires selected original item definition metadata"]
    fn original_item_definition_options_reach_authenticated_shared_operations() {
        let cache =
            DiskCache::open(std::env::var("RS2009_ITEM_DEFINITION_CACHE").unwrap()).unwrap();
        let mut w = world(1277, 1);
        let mut xp = w.players[USER].skills.xp;
        xp[packets::skill_id::HERBLORE] = crate::skills::xp_for_level(99);
        w.players.get_mut(USER).unwrap().skills = crate::skills::SkillSet::from_xp(xp);
        for (id, option) in [
            (1277, OptionIndex::Second),
            (526, OptionIndex::First),
            (995, OptionIndex::Fifth),
            (199, OptionIndex::First),
            (379, OptionIndex::First),
        ] {
            let player = w.players.get_mut(USER).unwrap();
            player.inventory = vec![ItemStack { id, amount: 1 }];
            player.equipment.clear();
            player.current_hp = 1;
            let (op, bytes) = request(option, id).encode();
            assert!(!command(&mut w, USER, op, &bytes, None, Some(&cache)).unwrap());
            assert_eq!(w.players[USER].inventory_count(id), 0, "original {id}");
        }
        // A forged second menu option on bones must not silently become equip.
        w.players.get_mut(USER).unwrap().inventory = vec![ItemStack { id: 526, amount: 1 }];
        let (op, bytes) = request(OptionIndex::Second, 526).encode();
        assert!(!command(&mut w, USER, op, &bytes, None, Some(&cache)).unwrap());
        assert_eq!(w.players[USER].inventory_count(526), 1);
    }

    #[test]
    fn rt4_inventory_options_equip_drop_and_bury_reach_shared_world() {
        let mut w = world(1277, 1);
        send(&mut w, request(OptionIndex::Second, 1277));
        assert!(w.players[USER].inventory.is_empty());
        assert_eq!(
            w.players[USER].equipment,
            vec![ItemStack {
                id: 1277,
                amount: 1
            }]
        );
        // The consumed reference cannot equip a second copy.
        send(&mut w, request(OptionIndex::Second, 1277));
        assert_eq!(w.players[USER].equipment.len(), 1);
        let mut w = world(526, 1);
        let before = w.players[USER].skills.xp[5];
        send(&mut w, request(OptionIndex::First, 526));
        assert!(w.players[USER].inventory.is_empty());
        assert_eq!(w.players[USER].skills.xp[5], before + 5);
        let mut w = world(995, 7);
        let ground = w.ground_items.len();
        send(&mut w, request(OptionIndex::Fifth, 995));
        assert!(w.players[USER].inventory.is_empty());
        assert_eq!(w.ground_items.len(), ground + 1);
        send(&mut w, request(OptionIndex::Fifth, 995));
        assert_eq!(w.ground_items.len(), ground + 1);
    }
    #[test]
    fn rt4_inventory_rejects_foreign_stale_absent_zero_and_oversized_slots() {
        for option in [
            OptionIndex::First,
            OptionIndex::Second,
            OptionIndex::Third,
            OptionIndex::Fourth,
            OptionIndex::Fifth,
        ] {
            for case in 0..8 {
                let mut w = world(1277, 1);
                let mut action = request(option, 1277);
                match case {
                    0 => action.item.interface_hash = 95 << 16,
                    1 => action.item.interface_hash |= 1,
                    2 => action.item.item_id = 995,
                    3 => action.item.slot = 28,
                    4 => action.item.slot = 256,
                    5 => action.item.slot = u16::MAX,
                    6 => w.players.get_mut(USER).unwrap().inventory[0].amount = 0,
                    _ => w.players.get_mut(USER).unwrap().inventory.clear(),
                }
                let inventory = w.players[USER].inventory.clone();
                let ground = w.ground_items.len();
                send(&mut w, action);
                assert_eq!(
                    w.players[USER].inventory, inventory,
                    "{option:?} case {case}"
                );
                assert!(w.players[USER].equipment.is_empty());
                assert_eq!(w.ground_items.len(), ground);
            }
        }
        let mut w = world(1277, 1);
        w.players.get_mut(USER).unwrap().inventory.resize(
            257,
            ItemStack {
                id: 1277,
                amount: 1,
            },
        );
        for slot in [28, 256] {
            let mut action = request(OptionIndex::Fifth, 1277);
            action.item.slot = slot;
            send(&mut w, action);
        }
        assert_eq!(w.players[USER].inventory.len(), 257);
        let (op, data) = request(OptionIndex::Fifth, 1277).encode();
        assert!(interact(&mut w, "absent", op, &data, None).is_ok());
    }
    #[test]
    fn rt4_inventory_malformed_packets_cannot_mutate_any_option() {
        let mut w = world(1277, 1);
        for op in rs2009_protocol::rt4::inventory::OPCODES {
            for len in (0..8).chain([9, 16]) {
                assert!(command(&mut w, USER, op, &vec![0; len], None, None).is_err());
                assert_eq!(
                    w.players[USER].inventory,
                    vec![ItemStack {
                        id: 1277,
                        amount: 1
                    }]
                );
                assert!(w.players[USER].equipment.is_empty());
            }
        }
    }
    #[test]
    fn rt4_inventory_unimplemented_option_three_and_four_do_not_consume_items() {
        for option in [OptionIndex::Third, OptionIndex::Fourth] {
            let mut w = world(526, 1);
            let before = w.players[USER].skills.xp;
            send(&mut w, request(option, 526));
            assert_eq!(
                w.players[USER].inventory,
                vec![ItemStack { id: 526, amount: 1 }]
            );
            assert_eq!(w.players[USER].skills.xp, before);
        }
    }
}
