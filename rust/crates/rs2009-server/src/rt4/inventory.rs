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
) -> Result<(), NetError> {
    let request = Action::decode(op, data)?;
    let item = request.item;
    if item.interface_hash != INVENTORY_HASH || item.slot >= 28 {
        return Ok(());
    }
    let slot = item.slot as u8;
    if !w
        .players
        .get(name)
        .and_then(|p| p.inventory.get(usize::from(slot)))
        .is_some_and(|stack| stack.id == item.item_id && stack.amount > 0)
    {
        return Ok(());
    }
    let action = match request.option {
        OptionIndex::Second => item_action::EQUIP,
        OptionIndex::Fifth => item_action::DROP,
        OptionIndex::First if crate::herblore::herb_by_grimy(item.item_id).is_some() => {
            item_action::CLEAN
        }
        OptionIndex::First if matches!(item.item_id, 526 | 528 | 530 | 532 | 534 | 536) => {
            item_action::BURY
        }
        OptionIndex::First => item_action::EAT,
        // Decoding option numbers does not establish an item's option behavior.
        // Third/fourth options still need their source-defined interactions.
        OptionIndex::Third | OptionIndex::Fourth => return Ok(()),
    };
    w.item_action(name, slot, action);
    Ok(())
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
        assert!(interact(&mut w, "absent", op, &data).is_ok());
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
