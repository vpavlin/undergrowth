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
