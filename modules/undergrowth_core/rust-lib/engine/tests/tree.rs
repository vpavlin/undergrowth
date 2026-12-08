//! rules-12 (ADR-0042): issue trees.
use std::collections::BTreeMap;
use ug_engine::tree::{self, DismantleTarget};
use ug_engine::*;

fn world() -> World {
    let config = Config { seed: 7, max_days: 60, house_seats: 4, house_crackdown_grip: 400, issue_tree: Some(tree::builtin()), ..Config::default() };
    World::new(config, vec!["North".into(), "South".into(), "East".into()], vec![
        CommunitySpec { name: "A".into(), focus: vec![Focus::Envoys], home: 0 },
        CommunitySpec { name: "B".into(), focus: vec![Focus::Wardens], home: 1 },
    ])
}

fn day(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) -> DayReport {
    recalculate(w, &orders.into_iter().collect::<BTreeMap<_, _>>())
}

/// Finish an open tree issue by key (as if someone had worked it), crediting community 0.
fn finish(w: &mut World, ri: usize, key: &str) {
    let i = w.regions[ri].issues.iter_mut().find(|i| i.key == key).unwrap_or_else(|| panic!("{key} not open in {ri}"));
    i.progress = i.required;
    i.contributions.insert(0, i.required);
}

fn open(w: &World, ri: usize) -> Vec<String> {
    let mut v: Vec<String> = w.regions[ri].issues.iter().map(|i| i.key.clone()).collect();
    v.sort();
    v
}

#[test]
fn a_tree_age_starts_with_the_common_tier_1_slots_open_and_types_dealt() {
    let w = world();
    for r in &w.regions {
        assert!(!r.kind.is_empty(), "every region has a type");
        let keys: Vec<String> = { let mut v: Vec<String> = r.issues.iter().map(|i| i.key.clone()).collect(); v.sort(); v };
        assert_eq!(keys, vec!["food", "money", "network", "welcome"], "{}: only the tier-1 common slots", r.name);
        assert!(r.issues.iter().all(|i| i.tier == 1));
    }
    let kinds: std::collections::BTreeSet<&str> = w.regions.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds.len(), 3, "three regions get three different types");
}

#[test]
fn requirements_and_the_tier_gate_open_issues_in_order() {
    let mut w = world();
    finish(&mut w, 0, "food");
    day(&mut w, vec![]);
    assert!(w.regions[0].solved.contains_key("food"));
    assert!(open(&w, 0).contains(&"making".to_string()), "making needs food: {:?}", open(&w, 0));
    assert!(!open(&w, 0).iter().any(|k| k == "safety"), "safety needs network");
    // A regional tier-3 issue waits for all common tier-1 slots (tier gate), whatever it requires.
    let regional_t3 = |w: &World| w.regions[0].issues.iter().any(|i| i.tier == 3);
    for k in ["money", "network", "welcome"] {
        assert!(!regional_t3(&w), "no tier 3 before every tier-1 slot is solved");
        finish(&mut w, 0, k);
        day(&mut w, vec![]);
    }
    assert!(regional_t3(&w), "with all tier-1 slots solved, a regional tier 3 opens: {:?}", open(&w, 0));
    // finance (common tier 3) also needs a Ledger standing.
    finish(&mut w, 0, "making");
    day(&mut w, vec![]);
    assert!(!open(&w, 0).contains(&"finance".to_string()), "finance waits for a Ledger");
    w.regions[0].commons.push(Commons { kind: CommonsKind::Ledger, pledges: Default::default(), built: true, health: 1000 });
    day(&mut w, vec![]);
    assert!(open(&w, 0).contains(&"finance".to_string()), "with a Ledger it opens");
}

#[test]
fn perks_need_upkeep_and_keep_renews_them() {
    let mut w = world();
    finish(&mut w, 0, "network");
    day(&mut w, vec![]);
    finish(&mut w, 0, "safety");
    day(&mut w, vec![]);
    assert_eq!(tree::region_effects(&w, 0).0.raid_pct, -10, "safety's perk: raids −10% in the region");
    for _ in 0..4 {
        day(&mut w, vec![]);
    }
    assert_eq!(tree::region_effects(&w, 0).0.raid_pct, 0, "unkept for 4 days: the perk lapses");
    day(&mut w, vec![(0, vec![Order::Keep { region: 0, key: "safety".into(), turns: 1 }])]);
    assert_eq!(tree::region_effects(&w, 0).0.raid_pct, -10, "kept: active again");
}

#[test]
fn the_concord_can_dismantle_a_neglected_issue_and_dependents_pause() {
    let mut w = world();
    finish(&mut w, 0, "food");
    day(&mut w, vec![]);
    assert!(open(&w, 0).contains(&"making".to_string()));
    w.regions[0].issues.iter_mut().find(|i| i.key == "making").unwrap().progress = 30;
    for _ in 0..3 {
        day(&mut w, vec![]); // food not kept for 3 days
    }
    let legit = w.concord.legitimacy;
    w.house_plans.insert(House::Watch, HousePlan { watch: vec![], crackdown: None, emergency: None, dismantle: Some(DismantleTarget { region: 0, key: "food".into() }) });
    let rep = day(&mut w, vec![]);
    assert!(rep.events.iter().any(|e| e.contains("dismantled")), "{:?}", rep.events);
    assert!(!w.regions[0].solved.contains_key("food"), "food is unsolved again");
    assert!(open(&w, 0).contains(&"food".to_string()), "and open again, with kept progress");
    assert!(!open(&w, 0).contains(&"making".to_string()), "making paused (needs food)");
    assert_eq!(w.regions[0].paused.get("making").map(|p| p.progress), Some(30), "its progress is kept");
    assert!(w.concord.legitimacy < legit, "costs legitimacy");
    // Rebuild food: making comes back with its progress.
    finish(&mut w, 0, "food");
    day(&mut w, vec![]);
    assert_eq!(w.regions[0].issues.iter().find(|i| i.key == "making").map(|i| i.progress), Some(30));
}

#[test]
fn a_kept_issue_cannot_be_dismantled() {
    let mut w = world();
    finish(&mut w, 0, "food");
    day(&mut w, vec![]);
    day(&mut w, vec![(0, vec![Order::Keep { region: 0, key: "food".into(), turns: 1 }])]);
    w.house_plans.insert(House::Watch, HousePlan { watch: vec![], crackdown: None, emergency: None, dismantle: Some(DismantleTarget { region: 0, key: "food".into() }) });
    day(&mut w, vec![]);
    assert!(w.regions[0].solved.contains_key("food"), "kept yesterday: protected");
}

// ---- rules-14 (ADR-0044): every issue moves a number.

#[test]
fn every_issue_in_the_v3_tree_has_an_effect() {
    let t = tree::builtin();
    assert!(t.version >= 3);
    for s in &t.common {
        for o in &s.options {
            assert!(s.perk.is_some() || o.perk.is_some(), "common option {} has no effect", o.key);
        }
    }
    for ty in t.types.values() {
        for n in &ty.issues {
            assert!(n.perk.is_some(), "{} has no effect", n.key);
        }
    }
    for k in &t.keystones {
        assert!(k.perk.is_some(), "keystone {} has no effect", k.key);
    }
}

#[test]
fn a_v2_tree_serialises_as_before_so_old_world_ids_stay() {
    // The rules-12 tree as it shipped: parse and re-serialise; the new fields must not appear.
    let v2: serde_json::Value = serde_json::from_str(include_str!("fixtures/issue-tree-v2.json")).unwrap();
    let parsed: tree::IssueTree = serde_json::from_value(v2.clone()).unwrap();
    let again = serde_json::to_value(&parsed).unwrap();
    let s = again.to_string();
    for f in ["\"turns\"", "\"progress_pct\"", "\"max_extra_turns\""] {
        assert!(!s.contains(f), "{f} leaked into a v2 tree's serialisation");
    }
    assert!(!again["common"][0]["options"][0].as_object().unwrap().contains_key("perk"), "options gained a perk field");
}

/// Solve whatever common slot `slot` drew in region `ri`, with community 0 as the top contributor.
fn solve_slot(w: &mut World, ri: usize, slot: &str) {
    finish(w, ri, slot);
    day(w, vec![]);
    assert!(w.regions[ri].solved.contains_key(slot), "{slot} solved");
}

#[test]
fn free_time_perks_add_daily_turns_up_to_the_cap() {
    let mut w = world();
    let base = ug_engine::setup::daily_allowance(&w.config, &w.communities[&0]);
    assert_eq!(tree::extra_turns(&w, 0), 0);
    // Give every slot option a +1 turn top perk for this test, then solve the tier-1 slots.
    let mut t = w.config.issue_tree.clone().unwrap();
    for s in t.common.iter_mut() {
        s.perk = Some(tree::Perk { region: None, top: Some(tree::Effects { turns: 1, ..Default::default() }) });
        for o in s.options.iter_mut() { o.perk = None; }
    }
    t.rules.max_extra_turns = 3;
    w.config.issue_tree = Some(t);
    for k in ["money", "food", "network", "welcome"] {
        solve_slot(&mut w, 0, k);
    }
    assert_eq!(tree::extra_turns(&w, 0), 3, "four +1 perks, capped at 3");
    assert_eq!(tree::extra_turns(&w, 1), 0, "B didn't work on them");
    w.communities.get_mut(&0).unwrap().turns = 0;
    day(&mut w, vec![]);
    assert_eq!(w.communities[&0].turns, base + 3, "the next day's refill includes the free time");
}

#[test]
fn home_region_perks_feed_and_speed_everyone_living_there() {
    let mut w = world();
    let mut t = w.config.issue_tree.clone().unwrap();
    for s in t.common.iter_mut() {
        for o in s.options.iter_mut() { o.perk = None; }
        s.perk = None;
    }
    let food = t.common.iter_mut().find(|s| s.slot == "food").unwrap();
    food.perk = Some(tree::Perk { region: Some(tree::Effects { produce_supplies: 2, upkeep_pct: -50, progress_pct: 100, ..Default::default() }), top: None });
    w.config.issue_tree = Some(t);
    solve_slot(&mut w, 1, "food"); // B's home
    // Production: B (home 1) gets +2 supplies per PRODUCE turn; A (home 0) doesn't.
    let (a0, b0) = (w.communities[&0].res.supplies, w.communities[&1].res.supplies);
    let (ae, be) = (w.communities[&0].res.people / w.config.upkeep_divisor, w.communities[&1].res.people / w.config.upkeep_divisor);
    day(&mut w, vec![(0, vec![Order::Produce { turns: 1 }]), (1, vec![Order::Produce { turns: 1 }])]);
    let gain_a = w.communities[&0].res.supplies - a0 + ae;
    let gain_b = w.communities[&1].res.supplies - b0 + be / 2;
    assert!(gain_b > gain_a, "B produced more at home ({gain_b} vs {gain_a})");
    // Progress: an issue in region 1 moves twice as fast.
    let iid = w.regions[1].issues[0].id;
    let before = w.regions[1].issues[0].progress;
    day(&mut w, vec![(1, vec![Order::TackleIssue { region: 1, issue: iid, turns: 1, knowledge: 0 }])]);
    let i = w.regions[1].issues.iter().find(|i| i.id == iid).map(|i| i.progress).unwrap_or(0);
    let plain = 1 + w.communities[&1].res.people.min(200) / 10;
    assert!(i - before >= plain * 2 - 1, "progress doubled: {} vs plain {plain}", i - before);
}
