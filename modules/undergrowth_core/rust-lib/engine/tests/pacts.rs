use std::collections::BTreeMap;
use ug_engine::*;

fn world() -> World {
    let config = Config {
        seed: 5,
        max_days: 80,
        protection_days: 0,
        raid_severity_pct: 0,
        ..Config::default()
    };
    let regions = vec!["North".into(), "South".into()];
    let specs = (0..3)
        .map(|i| CommunitySpec {
            name: format!("C{i}"),
            focus: vec![Focus::Growers],
            home: 0,
        })
        .collect();
    let mut w = World::new(config, regions, specs);
    for c in w.communities.values_mut() {
        c.res.credit = 100;
        c.res.supplies = 500;
    }
    w
}

fn day(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) -> DayReport {
    recalculate(w, &orders.into_iter().collect::<BTreeMap<_, _>>())
}

fn seal(w: &mut World, kind: PactKind, days: u32) -> PactId {
    day(
        w,
        vec![(
            0,
            vec![Order::ProposePact {
                target: 1,
                kind,
                bond: 20,
                days,
            }],
        )],
    );
    let id = w.pacts.last().unwrap().id;
    day(w, vec![(1, vec![Order::AcceptPact { pact: id }])]);
    id
}

#[test]
fn proposal_locks_bond_and_lapses() {
    let mut w = world();
    let before = w.communities[&0].res.credit;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![Order::ProposePact {
                target: 1,
                kind: PactKind::Truce,
                bond: 20,
                days: 5,
            }],
        )],
    );
    assert_eq!(w.communities[&0].res.credit, before - 20);
    assert!(rep.private.iter().any(|(id, m)| *id == 1 && m.contains("offers you")));
    day(&mut w, vec![]);
    assert_eq!(w.pacts[0].status, PactStatus::Lapsed);
    assert_eq!(w.communities[&0].res.credit, before);
}

#[test]
fn kept_pact_returns_bonds_and_trust() {
    let mut w = world();
    let id = seal(&mut w, PactKind::Truce, 3);
    assert_eq!(w.pacts[0].status, PactStatus::Active);
    let trust = w.communities[&1].res.trust;
    for _ in 0..3 {
        day(&mut w, vec![]);
    }
    let p = w.pacts.iter().find(|p| p.id == id).unwrap();
    assert_eq!(p.status, PactStatus::Kept);
    assert_eq!(w.communities[&1].res.credit, 100);
    assert_eq!(w.communities[&1].res.trust, trust + 5);
}

#[test]
fn attacking_a_partner_is_public_betrayal() {
    let mut w = world();
    let id = seal(&mut w, PactKind::Truce, 10);
    let trust = w.communities[&0].res.trust;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![Order::Contest {
                region: 0,
                target: 1,
                turns: 4,
            }],
        )],
    );
    let p = w.pacts.iter().find(|p| p.id == id).unwrap();
    assert!(matches!(p.status, PactStatus::Broken { by: 0, .. }));
    assert_eq!(w.communities[&0].betrayals, 1);
    assert!(w.communities[&0].res.trust < trust || trust == 0);
    // Victim gets both bonds back: its own and the breaker's.
    assert_eq!(w.communities[&1].res.credit, 120);
    assert!(rep.events.iter().any(|e| e.contains("broke its truce")));
}

#[test]
fn allies_share_presence() {
    let mut w = world();
    // C1 moves its presence to South only.
    w.regions[0].influence.remove(&1);
    w.regions[1].influence.insert(1, 50);
    seal(&mut w, PactKind::Alliance, 10);
    let issue = w.regions[1].issues[0].id;
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![Order::TackleIssue {
                region: 1,
                issue,
                turns: 2,
                knowledge: 0,
            }],
        )],
    );
    assert!(
        rep.private.iter().all(|(_, m)| !m.contains("void")),
        "unexpected: {:?}",
        rep.private
    );
}

#[test]
fn cannot_double_up_pacts() {
    let mut w = world();
    seal(&mut w, PactKind::Truce, 10);
    let rep = day(
        &mut w,
        vec![(
            1,
            vec![Order::ProposePact {
                target: 0,
                kind: PactKind::Alliance,
                bond: 5,
                days: 5,
            }],
        )],
    );
    assert!(rep.private.iter().any(|(_, m)| m.contains("already exists")));
}

#[test]
fn the_order_check_warns_about_bonds_you_cannot_post() {
    let mut w = world();
    w.communities.get_mut(&0).unwrap().res.credit = 20;
    let offer = |t| Order::ProposePact { target: t, kind: PactKind::Alliance, bond: 15, days: 15 };
    assert!(preview(&w, 0, &[offer(1)]).is_empty(), "one bond of 15 fits in 20 credit");
    let msgs = preview(&w, 0, &[offer(1), offer(2)]);
    assert_eq!(msgs.len(), 1, "the second bond can't be posted: {msgs:?}");
    assert!(msgs[0].contains("could not post the 15 credit bond"), "{msgs:?}");
    assert_eq!(w.communities[&0].res.credit, 20, "the check changes nothing");
}
