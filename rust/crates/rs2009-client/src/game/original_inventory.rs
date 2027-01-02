//! Supported original inventory controls, ordered as MiniMenu.addComponentEntries.
use super::*;
use rs2009_protocol::{item::ItemDef, rt4::inventory::definition_action};

const LABELS: [&str; 8] = [
    "Wear", "Wield", "Equip", "Eat", "Drink", "Bury", "Clean", "Drop",
];

fn option(def: &ItemDef, index: usize) -> Option<(&'static str, u8)> {
    let action = definition_action(def, index)?;
    let source = def.inventory_options[index].as_deref()?;
    Some((
        *LABELS
            .iter()
            .find(|label| label.eq_ignore_ascii_case(source))?,
        action,
    ))
}

#[derive(Debug, PartialEq, Eq)]
enum Primary {
    Action(u8),
    Use,
    Unavailable,
}

fn primary(def: Option<&ItemDef>) -> Primary {
    let Some(def) = def else { return Primary::Use };
    if let Some(index) = def.inventory_options[..3].iter().position(Option::is_some) {
        option(def, index)
            .map(|(_, action)| Primary::Action(action))
            .unwrap_or(Primary::Unavailable)
    } else {
        Primary::Use
    }
}

fn entries(item: &InvItemView, def: Option<&ItemDef>) -> Vec<MenuEntry> {
    let name = def
        .map(|def| &def.name)
        .filter(|name| !name.is_empty() && name.as_str() != "null")
        .unwrap_or(&item.name)
        .clone();
    let mut entries = Vec::new();
    let operation = |index| {
        let (label, action) = option(def?, index)?;
        Some(MenuEntry {
            action_label: label,
            target: name.clone(),
            action: MenuAction::InvItem(item.slot, action),
        })
    };
    // Original insertion is reversed when displayed. First three operations
    // precede Use. The last two remain secondary operations.
    entries.extend((0..3).filter_map(operation));
    entries.push(MenuEntry {
        action_label: "Use",
        target: name.clone(),
        action: MenuAction::UseItem(item.slot),
    });
    entries.extend((3..5).filter_map(operation));
    let examine = item_examine(item.item_id);
    let text = if examine.is_empty() {
        format!("A {}.", name)
    } else {
        examine.to_string()
    };
    entries.push(MenuEntry {
        action_label: "Examine",
        target: name,
        action: MenuAction::Examine(text),
    });
    entries
}

impl GameState {
    pub(super) fn click_original_inventory(
        &mut self,
        item: InvItemView,
        x: i32,
        y: i32,
        right: bool,
    ) -> Option<Command> {
        if item.amount == 0 {
            return None;
        }
        let def = self.item_icons.definition(item.item_id);
        if right {
            self.menu = Some(ContextMenu {
                x,
                y,
                entries: entries(&item, def.as_ref()),
            });
            return None;
        }
        match primary(def.as_ref()) {
            Primary::Action(action) => Some(Command::ItemAction {
                slot: item.slot,
                action,
            }),
            Primary::Use => {
                self.using_item = Some(item.slot);
                None
            }
            Primary::Unavailable => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item() -> InvItemView {
        InvItemView {
            slot: 4,
            item_id: 1277,
            amount: 1,
            name: "fallback".into(),
        }
    }
    fn def(ops: [Option<&str>; 5]) -> ItemDef {
        ItemDef {
            name: "Source sword".into(),
            inventory_options: ops.map(|s| s.map(str::to_owned)),
            ..Default::default()
        }
    }
    #[test]
    fn original_inventory_menu_preserves_order_names_and_use_priority() {
        let def = def([Some("Eat"), Some("Wield"), None, Some("Bury"), Some("Drop")]);
        let menu = entries(&item(), Some(&def));
        assert_eq!(
            menu.iter().map(|e| e.action_label).collect::<Vec<_>>(),
            ["Eat", "Wield", "Use", "Bury", "Drop", "Examine"]
        );
        assert!(menu.iter().all(|e| e.target == "Source sword"));
        assert_eq!(primary(Some(&def)), Primary::Action(item_action::EAT));
        assert_eq!(menu[1].action, MenuAction::InvItem(4, item_action::EQUIP));
        let coins = ItemDef::default();
        assert_eq!(primary(Some(&coins)), Primary::Use);
        assert_eq!(entries(&item(), Some(&coins))[0].action_label, "Use");
    }
    #[test]
    fn unsupported_primary_and_destroy_never_fall_through_to_equipment_or_drop() {
        let mut def = def([Some("Read"), Some("Wear"), None, None, Some("Destroy")]);
        assert_eq!(primary(Some(&def)), Primary::Unavailable);
        let menu = entries(&item(), Some(&def));
        assert_eq!(
            menu.iter().map(|e| e.action_label).collect::<Vec<_>>(),
            ["Wear", "Use", "Examine"]
        );
        def.lent_template = Some(799);
        assert_eq!(primary(Some(&def)), Primary::Unavailable);
        assert!(entries(&item(), Some(&def))
            .iter()
            .all(|e| !matches!(e.action, MenuAction::InvItem(..))));
        assert_eq!(primary(None), Primary::Use);
        assert_eq!(
            entries(&item(), None)
                .iter()
                .map(|e| e.action_label)
                .collect::<Vec<_>>(),
            ["Use", "Examine"]
        );
    }
    #[test]
    #[ignore = "requires selected original item definition metadata"]
    fn original_inventory_clicks_use_original_names_and_operations() {
        let path = std::env::var("RS2009_ITEM_DEFINITION_CACHE").unwrap();
        let mut state = GameState::new(
            Some(std::path::Path::new(&path)),
            "test".into(),
            "test".into(),
        );
        state.original_inventory = true;
        let pack = PackLayout::new(1024, 768);
        let (x, y) = (pack.cells_x() as f32, (pack.inventory_y() + 2) as f32);
        for (id, label, action, name) in [
            (1277, "Wield", item_action::EQUIP, "Bronze sword"),
            (526, "Bury", item_action::BURY, "Bones"),
            (199, "Clean", item_action::CLEAN, "Grimy guam"),
        ] {
            state.inventory = vec![InvItemView {
                slot: 0,
                item_id: id,
                amount: 1,
                name: "fallback".into(),
            }];
            assert_eq!(
                state.click_panel(1024.0, 768.0, x, y, false),
                Some(Command::ItemAction { slot: 0, action })
            );
            assert!(state.click_panel(1024.0, 768.0, x, y, true).is_none());
            let first = &state.menu.as_ref().unwrap().entries[0];
            assert_eq!(first.action_label, label);
            assert_eq!(first.target, name);
        }
        state.inventory[0].item_id = 995;
        assert!(state.click_panel(1024.0, 768.0, x, y, false).is_none());
        assert_eq!(state.using_item, Some(0));
    }
}
