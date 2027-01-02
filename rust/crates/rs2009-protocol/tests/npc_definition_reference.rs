//! Opt-in checks against authorized selected original NPC metadata.
//! Only NPC index 18 and config index 2, group 32 are read, plus reference tables.
use rs2009_protocol::DiskCache;

#[test]
#[ignore = "requires the selected original NPC definition cache"]
fn selected_original_npc_definitions_keep_names_models_and_later_fields_aligned() {
    let path = std::env::var("RS2009_NPC_DEFINITION_CACHE")
        .expect("set RS2009_NPC_DEFINITION_CACHE to the selected metadata cache");
    let cache = DiskCache::open(path).expect("open selected metadata cache");
    let mut count = 0;
    for group in [0u16, 4, 14, 65] {
        for offset in 0..128 {
            let id = group * 128 + offset;
            let def = cache
                .npc_def(id)
                .unwrap_or_else(|error| panic!("NPC {id} {error:?}"));
            assert!(def.is_some(), "selected original NPC {id} must exist");
            count += 1;
        }
    }
    assert_eq!(count, 512);
    for (id, name, combat, first_model) in [
        (1, "Man", 2, 215),
        (9, "Guard", 21, 233),
        (41, "Chicken", 1, 23905),
        (81, "Cow", 2, 23889),
        (83, "Greater demon", 92, 17375),
        (613, "Digsite workman", 0, 215),
        (618, "Examiner", 0, 378),
        (1880, "Bandit", 56, 6086),
    ] {
        let def = cache.npc_def(id).unwrap().unwrap();
        assert_eq!(def.name, name, "NPC {id}");
        assert_eq!(def.combat_level, combat, "NPC {id}");
        assert_eq!(def.models.first(), Some(&first_model), "NPC {id}");
    }
}

#[test]
#[ignore = "requires selected NPC and BAS metadata caches"]
fn original_base_animation_sets_and_selected_npcs_resolve_movement() {
    let path = std::env::var("RS2009_NPC_BAS_CACHE").expect("set RS2009_NPC_BAS_CACHE");
    let cache = DiskCache::open(path).unwrap();
    let files = cache.group_files(2, 32).unwrap();
    assert_eq!(files.len(), 1431);
    for (id, bytes) in &files {
        let expected = rs2009_protocol::decode_bas_def(bytes)
            .unwrap_or_else(|error| panic!("original BAS {id} {error:?}"));
        assert_eq!(cache.bas_def(*id).unwrap(), Some(expected));
    }
    assert_eq!(
        cache.bas_def(4).unwrap().unwrap(),
        rs2009_protocol::BasDef {
            idle: Some(808),
            walk: Some(819),
        }
    );
    let npc_cache = DiskCache::open(std::env::var("RS2009_NPC_DEFINITION_CACHE").unwrap()).unwrap();
    for (id, bas_id, idle, walk) in [
        (1, 4, 808, 819),
        (9, 4, 808, 819),
        (41, 62, 5386, 5385),
        (81, 66, 5852, 5848),
        (83, 75, 66, 63),
        (613, 4, 808, 819),
        (618, 4, 808, 819),
    ] {
        let def = npc_cache.npc_def(id).unwrap().unwrap();
        assert_eq!(def.base_animation_set, Some(bas_id));
        assert_eq!(
            cache.bas_def(bas_id).unwrap(),
            Some(rs2009_protocol::BasDef {
                idle: Some(idle),
                walk: Some(walk),
            })
        );
    }
    assert_eq!(
        npc_cache.npc_def(1880).unwrap().unwrap().base_animation_set,
        None
    );
}

#[test]
#[ignore = "requires all original NPC definition metadata groups"]
fn all_original_npc_metadata_definitions_decode_including_source_unknown_bytes() {
    let cache = DiskCache::open(std::env::var("RS2009_NPC_ALL_CACHE").unwrap()).unwrap();
    let table = cache.ref_table(18).unwrap();
    assert_eq!(table.ids.len(), 68);
    let mut count = 0;
    for &group in &table.ids {
        for (offset, data) in cache.group_files(18, group).unwrap() {
            let id = group * 128 + offset;
            let direct = rs2009_protocol::model::decode_npc_def(&data)
                .unwrap_or_else(|e| panic!("original NPC {id} {e:?}"));
            let loaded = cache.npc_def(id).unwrap().unwrap();
            assert_eq!(loaded.name, direct.name);
            assert_eq!(loaded.models, direct.models);
            assert_eq!(loaded.options, direct.options);
            assert_eq!(loaded.base_animation_set, direct.base_animation_set);
            count += 1;
        }
    }
    assert_eq!(count, 8590);
    let npc = cache.npc_def(1688).unwrap().unwrap();
    assert_eq!(npc.name, "Ak-Haranu");
    assert_eq!(npc.base_animation_set, Some(4));
    assert_eq!(npc.models.len(), 9);
}

#[test]
#[ignore = "requires the selected original NPC definition cache"]
fn original_npc_options_keep_talk_attack_and_pickpocket_in_their_menu_slots() {
    let cache = DiskCache::open(std::env::var("RS2009_NPC_DEFINITION_CACHE").unwrap()).unwrap();
    for id in [1, 7, 9] {
        let def = cache.npc_def(id).unwrap().unwrap();
        assert_eq!(
            def.options[0].as_deref(),
            (id == 1).then_some("Talk-to"),
            "NPC {id}"
        );
        assert_eq!(def.options[1].as_deref(), Some("Attack"), "NPC {id}");
        assert_eq!(def.options[2].as_deref(), Some("Pickpocket"), "NPC {id}");
    }
    let chicken = cache.npc_def(41).unwrap().unwrap();
    assert_eq!(chicken.options[0], None);
    assert_eq!(chicken.options[1].as_deref(), Some("Attack"));
    assert_eq!(chicken.options[2], None);
}
