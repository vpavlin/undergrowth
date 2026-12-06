use std::collections::BTreeMap;
use ug_engine::*;

fn world() -> World {
    let config = Config {
        seed: 3,
        max_days: 60,
        ..Config::default()
    };
    let regions = vec!["North".into(), "South".into()];
    let specs = vec![
        CommunitySpec {
            name: "A".into(),
            focus: vec![Focus::Envoys],
            home: 0,
        },
        CommunitySpec {
            name: "B".into(),
            focus: vec![Focus::Weavers],
            home: 1,
        },
    ];
    World::new(config, regions, specs)
}

fn day(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) -> DayReport {
    recalculate(w, &orders.into_iter().collect::<BTreeMap<_, _>>())
}

#[test]
fn trade_converts_credit_to_supplies() {
    let mut w = world();
    let before = w.communities[&0].res.clone();
    let rep = day(&mut w, vec![(0, vec![Order::Trade { credit: 10 }])]);
    let after = &w.communities[&0].res;
    assert_eq!(after.credit, before.credit - 10);
    // +20 from trade, minus upkeep.
    assert_eq!(after.supplies, before.supplies + 20 - before.people / 3);
    assert!(rep.private.iter().any(|(id, m)| *id == 0 && m.contains("traded")));
}

#[test]
fn aid_is_private_and_envoys_add_a_quarter() {
    let mut w = world();
    let b_before = w.communities[&1].res.supplies;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![Order::Aid {
                target: 1,
                supplies: 20,
                credit: 0,
                knowledge: 0,
            }],
        )],
    );
    let b = &w.communities[&1];
    assert_eq!(b.res.supplies, b_before + 25 - b.yesterday.people / 3);
    assert!(rep.events.iter().all(|e| !e.contains("aid")), "aid must not be public");
    assert!(rep.private.iter().any(|(id, _)| *id == 1));
    assert!(w.communities[&0].score > 0);
}

#[test]
fn gather_restores_morale_for_supplies() {
    let mut w = world();
    w.communities.get_mut(&0).unwrap().morale = 300;
    day(&mut w, vec![(0, vec![Order::Gather { turns: 2 }])]);
    // +80 from gathering, +15 daily recovery while fed.
    assert_eq!(w.communities[&0].morale, 395);
}

#[test]
fn recruiting_counts_as_presence_for_later_orders() {
    let mut w = world();
    let issue = w.regions[1].issues[0].id;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![
                Order::Recruit { region: 1, turns: 2 },
                Order::TackleIssue {
                    region: 1,
                    issue,
                    turns: 2,
                    knowledge: 0,
                },
            ],
        )],
    );
    assert!(rep.private.is_empty(), "unexpected void: {:?}", rep.private);
}

#[test]
fn tackling_before_recruiting_is_still_void() {
    let mut w = world();
    let issue = w.regions[1].issues[0].id;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![
                Order::TackleIssue {
                    region: 1,
                    issue,
                    turns: 2,
                    knowledge: 0,
                },
                Order::Recruit { region: 1, turns: 2 },
            ],
        )],
    );
    assert!(rep.private.iter().any(|(_, m)| m.contains("no presence")));
}

#[test]
fn campaign_gives_respite_from_grip_recovery() {
    let mut w = world();
    day(
        &mut w,
        vec![(
            1,
            vec![Order::Campaign {
                region: 1,
                house: House::Watch,
                turns: 4,
            }],
        )],
    );
    let after_campaign = w.regions[1].grip[House::Watch.idx()];
    let creditor = w.regions[1].grip[House::Creditor.idx()];
    day(&mut w, vec![]);
    assert_eq!(
        w.regions[1].grip[House::Watch.idx()],
        after_campaign,
        "watch grip should not recover"
    );
    assert!(
        w.regions[1].grip[House::Creditor.idx()] > creditor,
        "other houses still recover"
    );
}

#[test]
fn knowledge_adds_issue_progress() {
    let mut w = world();
    let issue = w.regions[0].issues[0].id;
    w.communities.get_mut(&0).unwrap().res.knowledge = 30;
    day(
        &mut w,
        vec![(
            0,
            vec![Order::TackleIssue {
                region: 0,
                issue,
                turns: 1,
                knowledge: 5,
            }],
        )],
    );
    let i = w.regions[0].issues.iter().find(|i| i.id == issue).unwrap();
    let per_turn = 3 * if w.communities[&0].has(i.need) { 2 } else { 1 };
    assert_eq!(i.progress, per_turn + 5);
    assert_eq!(w.communities[&0].res.knowledge, 25);
}

#[test]
fn table_scaling_cuts_deeper_for_small_tables_and_short_ages() {
    let table = |communities: usize, regions: usize, days: u32, on: bool| {
        let config = Config {
            seed: 1,
            max_days: days,
            table_density_pm: if on { 2000 } else { 0 },
            table_days: if on { 60 } else { 0 },
            ..Config::default()
        };
        let names = (0..regions).map(|i| format!("R{i}")).collect();
        let specs = (0..communities)
            .map(|i| CommunitySpec { name: format!("C{i}"), focus: vec![Focus::Growers], home: (i % regions) as u32 })
            .collect();
        World::new(config, names, specs).cut_scale_pm()
    };
    assert_eq!(table(6, 6, 30, false), 1000, "off: unchanged");
    assert_eq!(table(200, 12, 30, false), 1000, "off: unchanged");
    // Reference: 2 per region over 60 days ≈ 1.18×.
    assert!((1150..=1200).contains(&table(12, 6, 60, true)));
    // Sparse and short: deeper cuts; crowded: never below 0.85×.
    assert!(table(6, 6, 30, true) > table(6, 6, 60, true));
    assert!(table(6, 6, 60, true) > table(12, 6, 60, true));
    assert_eq!(table(200, 12, 60, true), 850);
}

#[test]
fn warnings_for_protection_ending_shatter_risk_and_shattered() {
    let text = |w: &World| -> String {
        ug_engine::view::advise(w, 0, &[], 6).iter().map(|a| a["text"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n")
    };
    let mut w = world();
    let until = w.communities[&0].protected_until;
    w.day = until.saturating_sub(2);
    assert!(text(&w).contains("protection ends in 2 day"), "{}", text(&w));
    w.day = until + 1;
    for r in w.regions.iter_mut() {
        if let Some(v) = r.influence.get_mut(&0) {
            *v = 30;
        }
    }
    assert!(text(&w).contains("SHATTER RISK"), "{}", text(&w));
    w.communities.get_mut(&0).unwrap().shattered = true;
    assert!(text(&w).contains("SHATTERED"), "{}", text(&w));
}

/// rules-11 (ADR-0043): an emergency is announced the day a house proposes it, lands the next
/// day on every region without the matching commons (grip +emergency_grip on every house; a
/// devaluation takes credit from communities whose home lacks a Ledger), costs legitimacy, and
/// can be used once per age.
#[test]
fn emergencies_hit_regions_without_the_commons_once_per_age() {
    let config = Config { seed: 3, max_days: 60, house_seats: 4, house_crackdown_grip: 400, emergency_grip: 60, emergency_days: 3, emergency_legitimacy: 60, emergency_loss_pct: 30, ..Config::default() };
    let mut w = World::new(config, vec!["North".into(), "South".into()], vec![
        CommunitySpec { name: "A".into(), focus: vec![Focus::Envoys], home: 0 },
        CommunitySpec { name: "B".into(), focus: vec![Focus::Weavers], home: 1 },
    ]);
    // North has a standing Ledger; South has none.
    w.regions[0].commons.push(Commons { kind: CommonsKind::Ledger, pledges: Default::default(), built: true, health: 1000 });
    let credit_a = w.communities[&0].res.credit;
    let credit_b = w.communities[&1].res.credit;
    let legit = w.concord.legitimacy;
    w.house_plans.insert(House::Creditor, HousePlan { watch: vec![], crackdown: None, emergency: Some(Emergency::Devaluation), dismantle: None });
    day(&mut w, vec![]);
    assert_eq!(w.emergencies.len(), 1, "announced");
    assert_eq!(w.emergencies[0].day, w.day, "lands tomorrow (= the new today)");
    assert!(w.concord.legitimacy <= legit - 45, "costs legitimacy (60, less a day's recovery): {legit} → {}", w.concord.legitimacy);
    let before: Vec<[i64; 4]> = w.regions.iter().map(|r| r.grip).collect();
    // Proposing the same kind again does nothing.
    w.house_plans.insert(House::Watch, HousePlan { watch: vec![], crackdown: None, emergency: Some(Emergency::Devaluation), dismantle: None });
    let rep = day(&mut w, vec![]);
    assert!(rep.events.iter().any(|e| e.contains("STATE OF EMERGENCY")), "{:?}", rep.events);
    assert_eq!(w.emergencies.len(), 1, "each kind once per age");
    // South (no Ledger) took +60 on every house on top of daily drift; North didn't.
    for h in 0..4 {
        assert!(w.regions[1].grip[h] >= before[1][h] + 50, "South house {h}: {} → {}", before[1][h], w.regions[1].grip[h]);
        assert!(w.regions[0].grip[h] < before[0][h] + 30, "North house {h}: {} → {}", before[0][h], w.regions[0].grip[h]);
    }
    // B (home South) lost credit; A (home North, Ledger) kept its credit apart from income.
    assert!(w.communities[&1].res.credit < credit_b, "B {} → {}", credit_b, w.communities[&1].res.credit);
    assert!(w.communities[&0].res.credit >= credit_a, "A {} → {}", credit_a, w.communities[&0].res.credit);
}
