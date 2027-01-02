//! Original item-on-item requests entering the shared inventory recipe path.
use super::*;
use rs2009_protocol::rt4::item_use::{ItemRef, UseWithItem, INVENTORY_HASH};

pub(super) fn interact(w: &mut WorldState, name: &str, data: &[u8]) -> Result<(), NetError> {
    let request = UseWithItem::decode(data)?;
    let Some(player) = w.players.get(name) else {
        return Ok(());
    };
    let current_slot = |item: ItemRef| {
        if item.interface_hash != INVENTORY_HASH || item.slot >= 28 {
            return None;
        }
        let slot = u8::try_from(item.slot).ok()?;
        let stack = player.inventory.get(usize::from(slot))?;
        (stack.id == item.item_id && stack.amount > 0).then_some(slot)
    };
    let (Some(used), Some(target)) = (current_slot(request.used), current_slot(request.target))
    else {
        return Ok(());
    };
    if used != target {
        w.use_item_on_item(name, used, target);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::saves::ItemStack;
    const USER: &str = "mixing";

    fn world() -> WorldState {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player(USER, "pw").unwrap();
        w.players.get_mut(USER).unwrap().inventory = vec![
            ItemStack {
                id: 7810,
                amount: 1,
            },
            ItemStack {
                id: 1931,
                amount: 1,
            },
        ];
        w
    }
    fn request() -> UseWithItem {
        UseWithItem {
            used: ItemRef {
                slot: 0,
                interface_hash: INVENTORY_HASH,
                item_id: 7810,
            },
            target: ItemRef {
                slot: 1,
                interface_hash: INVENTORY_HASH,
                item_id: 1931,
            },
        }
    }

    #[test]
    fn rt4_item_use_reaches_normal_recipe_once_and_accepts_reverse_order() {
        let mut w = world();
        let original = w.players[USER].inventory.clone();
        let packet = request().encode();
        assert!(!command(&mut w, USER, 27, &packet, None, None).unwrap());
        assert_eq!(w.players[USER].inventory_count(7810), 0);
        assert_eq!(w.players[USER].inventory_count(1931), 0);
        assert_eq!(w.players[USER].inventory_count(7811), 1);
        assert_eq!(w.players[USER].inventory_count(1935), 1);
        let result = w.players[USER].inventory.clone();
        assert!(!command(&mut w, USER, 27, &packet, None, None).unwrap());
        assert_eq!(w.players[USER].inventory, result);
        w.players.get_mut(USER).unwrap().inventory = original;
        let mut reversed = request();
        std::mem::swap(&mut reversed.used, &mut reversed.target);
        command(&mut w, USER, 27, &reversed.encode(), None, None).unwrap();
        assert_eq!(w.players[USER].inventory, result);
    }

    #[test]
    fn rt4_item_use_repeats_normal_stack_recipes_while_matching_inputs_remain() {
        let mut w = world();
        w.players.get_mut(USER).unwrap().inventory = vec![
            ItemStack { id: 52, amount: 30 },
            ItemStack {
                id: 314,
                amount: 30,
            },
        ];
        let mut request = request();
        request.used.item_id = 52;
        request.target.item_id = 314;
        let data = request.encode();
        for total in [15, 30] {
            command(&mut w, USER, 27, &data, None, None).unwrap();
            assert_eq!(w.players[USER].inventory_count(52), 30 - total);
            assert_eq!(w.players[USER].inventory_count(314), 30 - total);
            assert_eq!(w.players[USER].inventory_count(53), total);
        }
        let finished = w.players[USER].inventory.clone();
        command(&mut w, USER, 27, &data, None, None).unwrap();
        assert_eq!(w.players[USER].inventory, finished);
    }

    #[test]
    fn rt4_item_use_checks_both_interfaces_ids_slots_and_quantities_before_mutation() {
        let mut w = world();
        let original = w.players[USER].inventory.clone();
        for field in 0..9 {
            let mut request = request();
            match field {
                0 => request.used.interface_hash = 95 << 16,
                1 => request.target.interface_hash = INVENTORY_HASH | 1,
                2 => request.used.item_id = 1935,
                3 => request.target.item_id = 7811,
                4 => request.used.slot = 256,
                5 => request.target.slot = u16::MAX,
                6 => request.target = request.used,
                7 => request.used.slot = 28,
                _ => request.target.interface_hash = u32::MAX,
            }
            command(&mut w, USER, 27, &request.encode(), None, None).unwrap();
            assert_eq!(w.players[USER].inventory, original, "field {field}");
        }
        for slot in 0..2 {
            w.players.get_mut(USER).unwrap().inventory = original.clone();
            w.players.get_mut(USER).unwrap().inventory[slot].amount = 0;
            let before = w.players[USER].inventory.clone();
            command(&mut w, USER, 27, &request().encode(), None, None).unwrap();
            assert_eq!(w.players[USER].inventory, before);
        }
        command(&mut w, "absent", 27, &request().encode(), None, None).unwrap();
    }

    #[test]
    fn rt4_item_use_rejects_outside_backpack_even_when_storage_has_extra_rows() {
        for slot in [28u16, 255, 256] {
            for used_side in [true, false] {
                let mut w = world();
                let mut r = request();
                r.used.item_id = 52;
                r.target.item_id = 314;
                let outside = if used_side {
                    &mut r.used
                } else {
                    &mut r.target
                };
                outside.slot = slot;
                let filler = ItemStack { id: 995, amount: 1 };
                let inventory = &mut w.players.get_mut(USER).unwrap().inventory;
                *inventory = vec![
                    ItemStack { id: 52, amount: 30 },
                    ItemStack {
                        id: 314,
                        amount: 30,
                    },
                    ItemStack { id: 53, amount: 1 },
                ];
                inventory.resize(usize::from(slot) + 1, filler);
                inventory[usize::from(slot)] = ItemStack {
                    id: outside.item_id,
                    amount: 30,
                };
                let before = inventory.clone();
                command(&mut w, USER, 27, &r.encode(), None, None).unwrap();
                assert_eq!(
                    w.players[USER].inventory, before,
                    "slot {slot}, used {used_side}"
                );
            }
        }
    }

    #[test]
    fn rt4_item_use_rejects_truncation_and_trailing_data_without_changes() {
        let mut w = world();
        let original = w.players[USER].inventory.clone();
        let data = request().encode();
        for length in 0..data.len() {
            assert!(command(&mut w, USER, 27, &data[..length], None, None).is_err());
            assert_eq!(w.players[USER].inventory, original);
        }
        let mut trailing = data;
        trailing.push(0);
        assert!(command(&mut w, USER, 27, &trailing, None, None).is_err());
        assert_eq!(w.players[USER].inventory, original);
    }
}
