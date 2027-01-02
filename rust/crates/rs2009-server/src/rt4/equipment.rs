//! Original worn slots translated at the native equipment boundary.
use super::*;
use crate::{items::ItemDefs, player::Player};
use rs2009_protocol::{
    packets::InvItemView,
    rt4::equipment::{Remove, WORN_HASH},
};

pub(super) fn views(player: &Player, defs: &ItemDefs) -> Vec<InvItemView> {
    player
        .equipment
        .iter()
        .filter(|stack| stack.amount > 0)
        .filter_map(|stack| {
            Some(InvItemView {
                slot: defs.rt4_equipment_slot(stack.id)?,
                item_id: stack.id,
                amount: stack.amount,
                name: defs.name(stack.id).into(),
            })
        })
        .collect()
}

pub(super) fn interact(w: &mut WorldState, name: &str, data: &[u8]) -> Result<(), NetError> {
    let request = Remove::decode(data)?;
    if request.interface_hash != WORN_HASH || request.slot >= 14 {
        return Ok(());
    }
    let native_slot = w
        .players
        .get(name)
        .and_then(|player| {
            player.equipment.iter().position(|stack| {
                stack.id == request.item_id
                    && stack.amount > 0
                    && w.item_defs.rt4_equipment_slot(stack.id).map(u16::from) == Some(request.slot)
            })
        })
        .and_then(|slot| u8::try_from(slot).ok());
    if let Some(slot) = native_slot {
        w.item_action(name, slot, item_action::UNEQUIP);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_db::saves::ItemStack;
    const USER: &str = "equipment";
    fn world() -> WorldState {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player(USER, "pw").unwrap();
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.equipment = vec![
            ItemStack {
                id: 1171,
                amount: 1,
            },
            ItemStack {
                id: 1277,
                amount: 1,
            },
        ];
        w
    }
    fn request() -> Remove {
        Remove {
            slot: 3,
            item_id: 1277,
            interface_hash: WORN_HASH,
        }
    }
    fn send(w: &mut WorldState, request: Remove) {
        let (op, data) = request.encode();
        assert!(!command(w, USER, op, &data, None, None).unwrap());
    }
    #[test]
    fn rt4_equipment_removal_resolves_physical_slot_independently_of_native_order() {
        let mut w = world();
        let rows = views(&w.players[USER], &w.item_defs);
        assert_eq!(
            rows.iter().map(|i| (i.slot, i.item_id)).collect::<Vec<_>>(),
            [(5, 1171), (3, 1277)]
        );
        send(&mut w, request());
        assert_eq!(w.players[USER].inventory_count(1277), 1);
        assert_eq!(
            w.players[USER].equipment,
            vec![ItemStack {
                id: 1171,
                amount: 1
            }]
        );
        send(&mut w, request());
        assert_eq!(w.players[USER].inventory_count(1277), 1);
        let shield = Remove {
            slot: 5,
            item_id: 1171,
            ..request()
        };
        send(&mut w, shield);
        assert!(w.players[USER].equipment.is_empty());
        assert_eq!(w.players[USER].inventory_count(1171), 1);
    }
    #[test]
    fn rt4_equipment_rejects_forged_stale_foreign_hidden_and_zero_references() {
        let mut w = world();
        for case in 0..8 {
            let mut r = request();
            match case {
                0 => r.interface_hash = 149 << 16,
                1 => r.interface_hash = 387 << 16,
                2 => r.item_id = 1171,
                3 => r.slot = 1, // native vector position is not the wire slot
                4 => r.slot = 6, // source hidden position
                5 => r.slot = 256,
                6 => r.slot = u16::MAX,
                _ => w.players.get_mut(USER).unwrap().equipment[1].amount = 0,
            }
            let before = w.players[USER].equipment.clone();
            send(&mut w, r);
            assert_eq!(w.players[USER].equipment, before, "case {case}");
            assert!(w.players[USER].inventory.is_empty());
        }
        let (_, data) = request().encode();
        assert!(interact(&mut w, "absent", &data).is_ok());
    }
    #[test]
    fn rt4_equipment_full_backpack_rejects_removal_atomically_then_recovers() {
        let mut w = world();
        w.players.get_mut(USER).unwrap().inventory = vec![ItemStack { id: 526, amount: 1 }; 28];
        let before = w.players[USER].equipment.clone();
        send(&mut w, request());
        assert_eq!(w.players[USER].equipment, before);
        assert_eq!(w.players[USER].inventory.len(), 28);
        w.players.get_mut(USER).unwrap().inventory.clear();
        send(&mut w, request());
        assert_eq!(w.players[USER].inventory_count(1277), 1);
    }
    #[test]
    fn rt4_equipment_bad_lengths_cannot_remove_items() {
        let mut w = world();
        for len in (0..8).chain([9, 16]) {
            assert!(command(&mut w, USER, 81, &vec![0; len], None, None).is_err());
            assert_eq!(w.players[USER].equipment.len(), 2);
            assert!(w.players[USER].inventory.is_empty());
        }
    }
    #[test]
    fn rt4_loaded_original_legs_hands_and_ring_equip_without_replacing_each_other() {
        let mut w = world();
        w.players.get_mut(USER).unwrap().equipment.clear();
        let path =
            std::env::temp_dir().join(format!("rs2009-rt4-equip-{}.json", std::process::id()));
        let entries = serde_json::json!([
            {"id":"60000","name":"Legs fixture","equipment_slot":"7"},
            {"id":"60001","name":"Hands fixture","equipment_slot":"9"},
            {"id":"60002","name":"Ring fixture","equipment_slot":"12"}
        ]);
        std::fs::write(&path, entries.to_string()).unwrap();
        w.item_defs = ItemDefs::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        w.players.get_mut(USER).unwrap().inventory = (60000..=60002)
            .map(|id| ItemStack { id, amount: 1 })
            .collect();
        for _ in 0..3 {
            assert!(w.item_action(USER, 0, item_action::EQUIP));
        }
        assert_eq!(w.players[USER].equipment.len(), 3);
        let rows = views(&w.players[USER], &w.item_defs);
        assert_eq!(rows.iter().map(|i| i.slot).collect::<Vec<_>>(), [7, 9, 12]);
        for (slot, id) in [(9, 60001), (7, 60000), (12, 60002)] {
            send(
                &mut w,
                Remove {
                    slot,
                    item_id: id,
                    ..request()
                },
            );
            assert_eq!(w.players[USER].inventory_count(id), 1);
        }
        assert!(w.players[USER].equipment.is_empty());
    }
}
