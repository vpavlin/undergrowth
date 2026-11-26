use std::collections::BTreeMap;
use ug_engine::*;

fn world(seed: u64) -> World {
    let config = Config {
        seed,
        max_days: 30,
        ..Config::default()
    };
    let regions = vec!["North".into(), "South".into()];
    let specs = (0..4)
        .map(|i| CommunitySpec {
            name: format!("C{i}"),
            focus: vec![Focus::ALL[i * 2]],
            home: (i % 2) as RegionId,
        })
        .collect();
    World::new(config, regions, specs)
}

fn orders(w: &World) -> BTreeMap<CommunityId, Vec<Order>> {
    w.communities
        .values()
        .map(|c| {
            let issue = w.regions[c.home as usize].issues[0].id;
            (
                c.id,
                vec![
                    Order::Produce { turns: 4 },
                    Order::Recruit {
                        region: c.home,
                        turns: 4,
                    },
                    Order::TackleIssue {
                        region: c.home,
                        issue,
                        turns: 4,
                        knowledge: 0,
                    },
                    Order::Campaign {
                        region: c.home,
                        house: House::Watch,
                        turns: 4,
                    },
                ],
            )
        })
        .collect()
}

fn play(seed: u64) -> Vec<String> {
    let mut w = world(seed);
    let mut roots = vec![hash_world(&w)];
    while w.outcome.is_none() {
        let o = orders(&w);
        roots.push(recalculate(&mut w, &o).root);
    }
    roots
}

#[test]
fn same_seed_same_roots() {
    assert_eq!(play(7), play(7));
}

#[test]
fn different_seed_different_roots() {
    assert_ne!(play(7), play(8));
}

#[test]
fn roots_chain() {
    let mut w = world(1);
    let genesis = hash_world(&w);
    let rep = recalculate(&mut w, &BTreeMap::new());
    assert_ne!(rep.root, genesis);
    assert_eq!(w.prev_root, genesis);
    assert_eq!(hash_world(&w), rep.root);
}

#[test]
fn overspending_turns_is_rejected() {
    let mut w = world(1);
    let turns = w.communities[&0].turns;
    let o = BTreeMap::from([(0, vec![Order::Produce { turns: turns + 1 }])]);
    let rep = recalculate(&mut w, &o);
    assert!(rep.private.iter().any(|(_, e)| e.contains("not enough turns")));
}

#[test]
fn protection_blocks_hostile_orders() {
    let mut w = world(1);
    let o = BTreeMap::from([(0, vec![Order::Poach { target: 2, turns: 2 }])]);
    let rep = recalculate(&mut w, &o);
    assert!(rep.private.iter().any(|(_, e)| e.contains("protection period")));
}

#[test]
fn turns_bank_up_to_cap() {
    let mut w = world(1);
    for _ in 0..10 {
        recalculate(&mut w, &BTreeMap::new());
    }
    let c = &w.communities[&0];
    let allowance = w.config.base_turns + if c.has(Focus::Weavers) { 2 } else { 0 };
    assert_eq!(c.turns, allowance * w.config.bank_multiplier);
}
