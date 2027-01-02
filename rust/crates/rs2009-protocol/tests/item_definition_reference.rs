//! Checks against selected authorized original item metadata, without models or audio.
use rs2009_protocol::DiskCache;
#[test]
#[ignore = "requires selected original item definition metadata"]
fn selected_original_items_keep_names_and_menu_slots_aligned() {
    let cache = DiskCache::open(std::env::var("RS2009_ITEM_DEFINITION_CACHE").unwrap()).unwrap();
    let mut count = 0;
    for group in [0, 1, 2, 3, 4, 7, 11, 16, 47] {
        for (file, data) in cache.group_files(19, group).unwrap() {
            let id = group * 256 + file;
            assert!(
                rs2009_protocol::item::ItemDef::decode(&data).is_some(),
                "original item {id}"
            );
            count += 1;
        }
    }
    assert_eq!(count, 2304);
    for (id, slot, label) in [
        (526, 0, "Bury"),
        (1277, 1, "Wield"),
        (199, 0, "Clean"),
        (379, 0, "Eat"),
        (995, 4, "Drop"),
    ] {
        let def = cache.item_def(id).unwrap().unwrap();
        assert_eq!(
            def.inventory_options[slot].as_deref(),
            Some(label),
            "{} {id}",
            def.name
        );
    }
}
