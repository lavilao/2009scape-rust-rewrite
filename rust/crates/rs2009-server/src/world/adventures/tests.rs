use super::*;
use crate::skills::SkillSet;
use rs2009_protocol::adventures::routes::ROUTES;
mod kandarin;
const USER: &str = "traveller";
fn world() -> WorldState {
    let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    w.login_player(USER, "pw").unwrap();
    w
}

#[test]
fn quest_enemies_keep_normal_combat_stats_when_available() {
    use super::super::npc_def;
    let goblin = npc_def(100);
    assert_eq!((goblin.max_hp, goblin.max_hit, goblin.xp), (5, 1, 20.0));
    for id in [677, 8349, 8358] {
        let stats = crate::npcdata::stats(id).unwrap();
        let def = npc_def(id);
        assert_eq!(
            (def.max_hp, def.max_hit, def.xp),
            (stats.max_hp, stats.max_hit, stats.xp)
        );
    }
    for s in adventures::all()
        .flat_map(|q| q.steps)
        .filter(|s| s.kind == Kind::Defeat)
    {
        let def = npc_def(s.id);
        assert!(def.max_hp > 0, "{} must be attackable", s.label);
        if crate::npcdata::stats(s.id).is_none_or(|d| d.max_hp == 0) {
            assert_eq!((def.max_hp, def.max_hit, def.xp), (18, 3, 18.0));
            assert!(def.retaliates);
        }
    }
}

#[test]
fn rewards_send_updated_skill_levels_and_xp_immediately() {
    let mut w = world();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(w.attach_session(USER, tx));
    let mut updates = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|f| f.first() == Some(&packets::OPCODE_SKILLS))
            .collect::<Vec<_>>()
    };
    let expected = |w: &WorldState, skill: usize| {
        let skills = &w.players[USER].skills;
        assert!(skills.xp[skill] > 0);
        packets::encode_skill_update(skill, skills.levels()[skill], skills.xp[skill] as i32)
    };
    let q = adventures::find(27).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    p.quests.insert(q.id, (q.steps.len() - 1) as u8);
    p.quests.insert(31, STAGE_COMPLETE);
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(updates(), [expected(&w, packets::skill_id::COOKING)]);
    assert!(collect_tears(&mut w));
    assert_eq!(updates(), [expected(&w, packets::skill_id::CRAFTING)]);
    assert!(!collect_tears(&mut w));
    assert!(updates().is_empty());
}

fn interact(w: &mut WorldState, s: &Step, choice: u8) {
    let p = w.players.get_mut(USER).unwrap();
    p.position = tile(s.x - 1, s.y);
    if s.kind == Kind::Inspect {
        assert!(w.object_action(USER, s.x, s.y));
        return;
    }
    let n = w
        .npcs
        .iter_mut()
        .find(|n| n.spawn == tile(s.x, s.y) && n.npc_id == s.id)
        .unwrap();
    assert_eq!(n.wander_radius, 0);
    let index = n.index;
    if s.kind == Kind::Talk {
        assert!(super::super::is_talkable(s.id), "{}", s.label);
        assert!(w.talk_to(USER, index));
        w.dialogue_choice(USER, choice);
    } else {
        assert!(!super::super::is_talkable(s.id), "{}", s.label);
        n.hp = 1;
        n.respawn_at = None;
        assert!(w.attack_npc(USER, index));
        for _ in 0..200 {
            w.tick_count += 1;
            w.tick_players();
            w.tick_combat();
            if w.players[USER].combat_target.is_none() {
                break;
            }
        }
    }
}
#[test]
fn every_route_uses_world_actions_and_pays_once() {
    let mut w = world();
    let rows = w.players[USER].journal();
    let frame = packets::encode_quest_list(&rows);
    assert_eq!(packets::decode_quest_list(&frame[1..]).unwrap(), rows);
    assert_eq!(
        rows.iter().map(|q| q.quest).collect::<HashSet<_>>().len(),
        rows.len()
    );
    for q in adventures::all().filter(|q| {
        !matches!(
            q.id,
            19 | 20
                | 21
                | 22
                | 23
                | 24
                | 26
                | 27
                | 28
                | 29
                | 31
                | 32
                | 36
                | 38
                | 39
                | 40
                | 68
                | 204
                | 207
        )
    }) {
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.equipment.clear();
        p.quest_points = 270;
        p.skills = SkillSet::from_xp([14_000_000; 24]);
        p.current_hp = 99;
        p.quests = rows.iter().map(|v| (v.quest, STAGE_COMPLETE)).collect();
        p.quests.remove(&q.id);
        for (i, s) in q.steps.iter().enumerate() {
            for &(id, n) in s.take {
                let p = w.players.get_mut(USER).unwrap();
                if p.count_item(id) < n {
                    assert!(
                        !q.steps[..i]
                            .iter()
                            .any(|prior| prior.give.iter().any(|v| v.0 == id)),
                        "missing prop {id} in {}",
                        q.name
                    );
                    assert!(p.add_item(id, n));
                }
            }
            if !s.answers.is_empty() {
                let before = w.players[USER].inventory.clone();
                interact(&mut w, s, ((s.correct + 1) % s.answers.len()) as u8);
                assert_eq!(w.players[USER].inventory, before);
                assert_eq!(w.players[USER].stage(q.id), i as u8);
            }
            interact(&mut w, s, s.correct as u8);
            let expected = if i + 1 == q.steps.len() {
                STAGE_COMPLETE
            } else {
                (i + 1) as u8
            };
            assert_eq!(
                w.players[USER].stage(q.id),
                expected,
                "{} step {i} at {} ({},{})",
                q.name,
                s.label,
                s.x,
                s.y
            );
        }
        let p = &w.players[USER];
        assert_eq!(p.quest_points, 270 + q.qp, "{}", q.name);
        for &(id, n) in q.items.iter().chain(q.item_choice.first()) {
            assert!(p.count_item(id) >= n, "{} reward {id}", q.name);
        }
        if !q.random_items.is_empty() {
            assert_eq!(
                q.random_items
                    .iter()
                    .map(|&(id, _)| p.count_item(id))
                    .sum::<u32>(),
                1,
                "{} must grant exactly one random piece",
                q.name
            );
        }
        let inventory = p.inventory.clone();
        w.dialogue_choice(USER, 0);
        assert_eq!(w.players[USER].inventory, inventory);
        assert_eq!(w.players[USER].quest_points, 270 + q.qp);
    }
}
#[test]
fn entrances_require_progress_and_retain_a_way_back() {
    let mut w = world();
    for r in ROUTES {
        let (x, y) = r.start;
        let (u, v) = r.end;
        w.players.get_mut(USER).unwrap().position = tile(x - 1, y);
        if let Some((id, stage)) = r.gate {
            w.players
                .get_mut(USER)
                .unwrap()
                .quests
                .insert(id, stage - 1);
            assert!(w.object_action(USER, x, y));
            assert_eq!(w.players[USER].position, tile(x - 1, y));
            w.players.get_mut(USER).unwrap().quests.insert(id, stage);
        }
        assert!(w.object_action(USER, x, y));
        assert_eq!(w.players[USER].position, tile(u, v), "{}", r.name);
        w.players.get_mut(USER).unwrap().quests.clear();
        assert!(w.object_action(USER, u, v));
        assert_eq!(w.players[USER].position, tile(x, y));
    }
}
#[test]
fn gertrude_invalid_replies_preserve_progress_and_full_pack_reward_is_delivered() {
    let mut w = world();
    let q = adventures::find(27).unwrap();
    interact(&mut w, &q.steps[0], 254);
    assert_eq!(w.players[USER].stage(27), 0);
    interact(&mut w, &q.steps[0], 1);
    assert_eq!(w.players[USER].stage(27), 0);
    interact(&mut w, &q.steps[0], 0);
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    interact(&mut w, &q.steps[10], 0);
    assert_eq!(w.players[USER].stage(27), 10);
    let p = w.players.get_mut(USER).unwrap();
    p.quests.insert(27, (q.steps.len() - 1) as u8);
    for _ in 0..27 {
        assert!(p.add_item(526, 1));
    }
    assert!(p.add_item(526, 1));
    let step = q.steps.last().unwrap();
    interact(&mut w, step, 0);
    assert_eq!(w.players[USER].stage(27), 100);
    assert!(w.ground_items.iter().any(|g| g.item_id == 1897));
    assert!(w.ground_items.iter().any(|g| g.item_id == 2003));
    assert!(w.players[USER].summoning.cat.is_some());
    assert_eq!(w.players[USER].quest_points, 1);
}
#[test]
fn gates_lost_items_and_weekly_reward_survive_relogin() {
    let mut w = world();
    let q = adventures::find(207).unwrap();
    interact(&mut w, &q.steps[0], 0);
    assert_eq!(w.players[USER].stage(207), 0);
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.inventory.clear();
    interact(&mut w, &q.steps[0], 0);
    for _ in 0..4 {
        assert!(w.players.get_mut(USER).unwrap().add_item(1761, 1));
        interact(&mut w, &q.steps[1], 0);
    }
    interact(&mut w, &q.steps[2], 0);
    w.players.get_mut(USER).unwrap().position = tile(3479, 3092);
    assert!(w.pickup_item(USER, 3479, 3092, 4615));
    assert!(w.item_action(USER, 0, packets::item_action::READ));
    let shelf = adventures::golem::OBJECTS
        .iter()
        .find(|(s, _)| s.id == 35226)
        .unwrap()
        .0;
    w.players.get_mut(USER).unwrap().position = tile(shelf.x - 1, shelf.y);
    assert!(w.object_action(USER, shelf.x, shelf.y));
    assert_eq!(w.players[USER].inventory_count(4616), 1);
    w.players.get_mut(USER).unwrap().inventory.clear();
    assert!(w.object_action(USER, shelf.x, shelf.y));
    assert_eq!(w.players[USER].inventory_count(4616), 1);
    w.players
        .get_mut(USER)
        .unwrap()
        .quests
        .insert(31, STAGE_COMPLETE);
    let before = w.players[USER].skills.total_xp();
    assert!(collect_tears(&mut w));
    let earned = w.players[USER].skills.total_xp();
    assert!(earned > before);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].stage(207), 3);
    assert_eq!(w.players[USER].count_item(4616), 1);
    assert!(!collect_tears(&mut w));
    assert_eq!(w.players[USER].skills.total_xp(), earned);
    let last_played = w
        .players
        .get_mut(USER)
        .unwrap()
        .tears_of_guthix
        .last_played
        .as_mut()
        .unwrap();
    *last_played = last_played.saturating_sub(6 * 86400);
    assert!(
        !collect_tears(&mut w),
        "time alone is insufficient without new adventures"
    );
    w.players.get_mut(USER).unwrap().quest_points += 1;
    assert!(collect_tears(&mut w));
    assert!(w.players[USER].skills.total_xp() > earned);
}
#[test]
fn scenery_does_not_intercept_existing_facilities() {
    let w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
    let bar = adventures::scenery(61884).unwrap();
    assert!(!w.npcs.iter().any(|n| n.spawn == tile(bar.x, bar.y)));
    let conflicts = sites(true)
        .chain(links::links())
        .filter_map(|(id, pos)| {
            let ids = w
                .objects
                .iter()
                .filter(|o| o.position == pos)
                .map(|o| o.obj_id)
                .collect::<Vec<_>>();
            (ids != [id]).then_some((pos, ids))
        })
        .collect::<Vec<_>>();
    assert!(conflicts.is_empty(), "{conflicts:?}");
}

#[test]
fn tourist_lessons_survive_relogin_and_pay_only_on_valid_replies() {
    use packets::skill_id::{AGILITY, THIEVING};
    let mut w = world();
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = 2.0;
    let q = adventures::find(208).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    let initial = p.skills.xp;
    p.inventory.clear();
    p.quests.insert(q.id, 7);
    interact(&mut w, &q.steps[7], 4);
    assert_eq!(w.players[USER].skills.xp, initial);
    interact(&mut w, &q.steps[7], 1);
    w.dialogue_choice(USER, 1);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    let p = w.players.get_mut(USER).unwrap();
    let mut expected = initial;
    expected[AGILITY] += 9300;
    assert_eq!(p.skills.xp, expected);
    assert_eq!(
        p.journal().iter().find(|v| v.quest == q.id).unwrap().stage,
        8
    );
    assert_eq!(p.quest_points, 0);
    assert_eq!(p.count_item(4611), 0);
    for _ in 0..28 {
        assert!(p.add_item(526, 1));
    }
    interact(&mut w, &q.steps[8], 3);
    let p = w.players.get_mut(USER).unwrap();
    assert_eq!(p.stage(q.id), 8);
    assert_eq!(p.skills.xp, expected);
    p.inventory.clear();
    interact(&mut w, &q.steps[8], 3);
    w.dialogue_choice(USER, 3);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    let p = &w.players[USER];
    expected[THIEVING] += 9300;
    assert_eq!(p.skills.xp, expected);
    assert_eq!(p.quest_points, 2);
    assert_eq!(p.count_item(4611), 1);
    assert_eq!(
        p.journal().iter().find(|v| v.quest == q.id).unwrap().stage,
        STAGE_COMPLETE
    );
}

#[test]
fn tourist_can_repeat_each_skill_for_both_lessons() {
    use packets::skill_id::{AGILITY, FLETCHING, SMITHING, THIEVING};
    let mut w = world();
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = 1.0;
    let q = adventures::find(208).unwrap();
    for (choice, skill) in [FLETCHING, AGILITY, SMITHING, THIEVING]
        .into_iter()
        .enumerate()
    {
        let p = w.players.get_mut(USER).unwrap();
        p.inventory.clear();
        p.quests.insert(q.id, 7);
        let mut expected = p.skills.xp;
        for step in &q.steps[7..] {
            interact(&mut w, step, choice as u8);
            expected[skill] += 4650;
            assert_eq!(w.players[USER].skills.xp, expected);
        }
        assert_eq!(w.players[USER].stage(q.id), STAGE_COMPLETE);
        assert_eq!(w.players[USER].count_item(4611), 1);
    }
}

#[test]
fn quest_prerequisites_resolve_from_an_empty_journal() {
    // Isolate quest dependencies and QP gates from training, items and travel.
    let mut w = world();
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    assert_eq!(p.quest_points, 0);
    loop {
        let completed = p.quests.len();
        for q in &crate::quests::QUESTS {
            if p.stage(q.id) == 0
                && crate::quests::requirement_failure(q, p.quest_points, p.skills.levels())
                    .is_none()
            {
                p.quests.insert(q.id, STAGE_COMPLETE);
                p.quest_points += q.points;
            }
        }
        for q in adventures::all() {
            assert!(q.steps.len() <= usize::from(STAGE_COMPLETE));
            if p.stage(q.id) == 0 && p.can_start(q).is_ok() {
                p.quests.insert(q.id, STAGE_COMPLETE);
                p.quest_points += q.qp;
            }
        }
        if p.quests.len() == completed {
            break;
        }
    }
    let blocked: Vec<_> = p
        .journal()
        .into_iter()
        .filter(|v| v.stage != STAGE_COMPLETE)
        .map(|v| v.quest)
        .collect();
    assert_eq!(blocked, [71]);
    // Rag and Bone Man's source main quest contributes two points.
    assert_eq!(p.quest_points, 147);
    let gated = adventures::find(71).unwrap();
    assert_eq!(gated.min_qp, 270);
    p.quest_points = 269;
    assert!(p.can_start(gated).is_err());
    p.quest_points += 1;
    assert!(p.can_start(gated).is_ok());
}

#[test]
fn heroes_admission_requires_original_quests_points_and_permanent_skills() {
    let mut w = world();
    let q = adventures::find(21).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.quest_points = 55;
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    for &required in q.requires {
        p.quests.insert(required, STAGE_COMPLETE);
    }
    assert!(p.can_start(q).is_ok());
    p.quest_points = 54;
    assert!(p.can_start(q).is_err());
    p.quest_points = 55;
    for &required in q.requires {
        p.quests.insert(required, 1);
        assert!(p.can_start(q).is_err(), "missing prerequisite {required}");
        p.quests.insert(required, STAGE_COMPLETE);
    }
    for &(skill, minimum) in q.skills {
        p.skills.xp[skill] = crate::skills::xp_for_level(minimum) - 1;
        p.skills = SkillSet::from_xp(p.skills.xp);
        assert!(
            p.can_start(q).is_err(),
            "skill {skill} must reach {minimum}"
        );
        p.skills.xp[skill] = crate::skills::xp_for_level(minimum);
        p.skills = SkillSet::from_xp(p.skills.xp);
        assert!(p.can_start(q).is_ok());
        p.skills.drain_level(skill, minimum);
        assert!(
            p.can_start(q).is_ok(),
            "drained skill {skill} retains its base requirement"
        );
    }
}

#[test]
fn asgarnia_original_item_rewards_and_lamp_choices_survive_relogin() {
    use packets::skill_id::ATTACK;
    let mut w = world();
    w.props.default_xp_rate = 1.0;
    w.props.xp_rates_enabled = false;
    w.players.get_mut(USER).unwrap().inventory.clear();
    for (id, expected) in [
        (20, vec![(3097, 1)]),
        (22, vec![(5574, 1)]),
        (23, vec![(13227, 2)]),
    ] {
        let q = adventures::find(id).unwrap();
        let p = w.players.get_mut(USER).unwrap();
        p.quests.insert(id, (q.steps.len() - 1) as u8);
        // Death Plateau's final report now hands over the actual map/combination.
        for &(item, n) in q.steps.last().unwrap().take {
            assert!(p.add_item(item, n));
        }
        interact(&mut w, q.steps.last().unwrap(), 0);
        for (item, n) in expected {
            assert_eq!(w.players[USER].count_item(item), n, "{}", q.name);
        }
    }
    assert_eq!(w.players[USER].count_item(1458), 0);
    assert_eq!(w.players[USER].count_item(5575), 0);
    assert_eq!(w.players[USER].count_item(5576), 0);
    let spend = |w: &mut WorldState| {
        let slot = w.players[USER]
            .inventory
            .iter()
            .position(|v| v.id == 13227)
            .unwrap() as u8;
        assert!(w.item_action(USER, slot, packets::item_action::RUB));
        w.dialogue_choice(USER, 0);
        w.dialogue_choice(USER, 0);
    };
    let before = w.players[USER].skills.xp[ATTACK];
    spend(&mut w);
    assert_eq!(w.players[USER].skills.xp[ATTACK], before);
    assert_eq!(w.players[USER].count_item(13227), 2);
    w.players.get_mut(USER).unwrap().skills = SkillSet::from_xp([14_000_000; 24]);
    spend(&mut w);
    assert_eq!(w.players[USER].skills.xp[ATTACK], 14_010_000);
    assert_eq!(w.players[USER].count_item(13227), 1);
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].count_item(13227), 1);
    spend(&mut w);
    assert_eq!(w.players[USER].skills.xp[ATTACK], 14_020_000);
    assert_eq!(w.players[USER].count_item(13227), 0);
    let q = adventures::find(23).unwrap();
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(w.players[USER].count_item(13227), 0);
}

#[test]
fn troll_reward_requires_space_for_both_nonstackable_lamps() {
    let mut w = world();
    let q = adventures::find(23).unwrap();
    let p = w.players.get_mut(USER).unwrap();
    p.inventory.clear();
    for _ in 0..27 {
        assert!(p.add_item(526, 1));
    }
    p.quests.insert(q.id, (q.steps.len() - 1) as u8);
    let before = p.inventory.clone();
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(w.players[USER].inventory, before);
    assert_eq!(w.players[USER].stage(q.id), (q.steps.len() - 1) as u8);
    assert_eq!(w.players[USER].quest_points, 0);
    w.players.get_mut(USER).unwrap().inventory.pop();
    interact(&mut w, q.steps.last().unwrap(), 0);
    assert_eq!(w.players[USER].count_item(13227), 2);
    assert_eq!(w.players[USER].stage(q.id), STAGE_COMPLETE);
}

#[test]
fn verified_quest_rewards_apply_the_world_rate_and_survive_relogin() {
    use packets::skill_id::*;
    let mut w = world();
    w.props.xp_rates_enabled = true;
    w.props.default_xp_rate = 2.0;
    let p = w.players.get_mut(USER).unwrap();
    p.skills = SkillSet::from_xp([14_000_000; 24]);
    p.inventory.clear();
    p.quest_points = 1;
    let rewards: &[(u8, &[(usize, u32)])] = &[
        (22, &[(PRAYER, 2000), (HERBLORE, 2000), (AGILITY, 2000)]),
        (42, &[(STRENGTH, 44_000)]),
        (43, &[(SLAYER, 10_000)]),
        (
            44,
            &[
                (STRENGTH, 5625),
                (DEFENCE, 5625),
                (ATTACK, 5625),
                (HITPOINTS, 5625),
                (FISHING, 5625),
                (THIEVING, 5625),
                (AGILITY, 5625),
                (CRAFTING, 5625),
                (FLETCHING, 5625),
                (WOODCUTTING, 5625),
            ],
        ),
        (45, &[(RANGED, 9324), (MAGIC, 9324), (STRENGTH, 9324)]),
        (47, &[(STRENGTH, 20_000)]),
    ];
    for &(id, gains) in rewards {
        let q = adventures::find(id).unwrap();
        let p = w.players.get_mut(USER).unwrap();
        let mut expected = p.skills.xp;
        for &(skill, xp) in gains {
            expected[skill] += xp;
        }
        p.quests.insert(id, (q.steps.len() - 1) as u8);
        interact(&mut w, q.steps.last().unwrap(), 0);
        assert_eq!(w.players[USER].stage(id), STAGE_COMPLETE);
        assert_eq!(w.players[USER].skills.xp, expected, "{}", q.name);
        interact(&mut w, q.steps.last().unwrap(), 0);
        assert_eq!(w.players[USER].skills.xp, expected);
    }
    let expected = w.players[USER].skills.xp;
    w.logout_player(USER).unwrap();
    w.login_player(USER, "pw").unwrap();
    assert_eq!(w.players[USER].skills.xp, expected);
    for &(id, _) in rewards {
        assert_eq!(w.players[USER].stage(id), STAGE_COMPLETE);
    }
}

#[test]
fn taverley_dungeon_ladders_are_shared_by_druidic_and_heroes() {
    let mut w = world();
    for (id, y) in [(554, 3397), (669, 9797)] {
        assert_eq!(
            w.objects
                .iter()
                .filter(|o| o.obj_id == id && o.position == tile(2884, y))
                .count(),
            1
        );
        assert_eq!(
            sites(true)
                .filter(|site| *site == (id, tile(2884, y)))
                .count(),
            1
        );
    }
    w.players.get_mut(USER).unwrap().position = tile(2885, 3397);
    assert!(w.object_action(USER, 2884, 3397));
    assert_eq!(w.players[USER].position, tile(2884, 9798));
    w.players.get_mut(USER).unwrap().position = tile(2885, 9797);
    assert!(w.object_action(USER, 2884, 9797));
    assert_eq!(w.players[USER].position, tile(2884, 3398));
    assert_eq!(w.players[USER].stage(19), 0);
    assert_eq!(w.players[USER].stage(21), 0);
}

// Exercise real Juna entry, the timer, visible streams, and drinking. No direct
// XP grant or manufactured tear count substitutes for the former weekly helper.
fn collect_tears(w: &mut WorldState) -> bool {
    use rs2009_protocol::adventures::tears_of_guthix as tq;
    let p = w.players.get_mut(USER).unwrap();
    p.equipment.clear();
    p.quest_points = p.quest_points.max(43);
    p.position = Position {
        x: 3251,
        y: 9516,
        plane: 2,
    };
    assert!(w.object_action(USER, tq::JUNA.x, tq::JUNA.y));
    w.dialogue_choice(USER, 0);
    if w.players[USER].tears_session.is_none() {
        return false;
    }
    for _ in 0..600 {
        if !w.tears_locked(USER) {
            let (_, _, states) = w.tears_view(USER).unwrap();
            let i = states.iter().position(|&s| s == 1).unwrap();
            let (x, y) = tq::WALLS[i];
            w.players.get_mut(USER).unwrap().position = Position {
                x: x - 1,
                y,
                plane: 2,
            };
            assert!(w.object_action(USER, x, y));
        }
        w.tick_count += 1;
        w.tears_tick();
        if w.players[USER].tears_session.is_none() {
            return true;
        }
    }
    panic!("timed Tears activity did not finish");
}
