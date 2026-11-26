use std::collections::BTreeMap;
use ug_engine::*;

fn world() -> World {
    let config = Config {
        seed: 9,
        max_days: 80,
        protection_days: 0,
        scout_catch_pct: 0,
        inform_catch_pct: 0,
        ..Config::default()
    };
    let specs = (0..3)
        .map(|i| CommunitySpec {
            name: format!("C{i}"),
            focus: vec![Focus::Growers],
            home: 0,
        })
        .collect();
    let mut w = World::new(config, vec!["North".into(), "South".into()], specs);
    for c in w.communities.values_mut() {
        c.res.supplies = 500;
    }
    w
}

fn day(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) -> DayReport {
    recalculate(w, &orders.into_iter().collect::<BTreeMap<_, _>>())
}

#[test]
fn fog_of_war_lifts_for_self_allies_and_scouts() {
    let mut w = world();
    assert!(w.sees(0, 0));
    assert!(!w.sees(0, 1));
    // A scout with many turns gets in (odds capped at 90%) — try until it does.
    for _ in 0..10 {
        day(&mut w, vec![(0, vec![Order::Scout { target: 1, turns: 6 }])]);
        if w.sees(0, 1) {
            break;
        }
    }
    assert!(w.sees(0, 1));
    assert!(!w.sees(1, 0), "scouting is one-way");
}

#[test]
fn inform_pays_raises_exposure_and_stays_secret() {
    let mut w = world();
    let (credit, exposure) = (w.communities[&0].res.credit, w.communities[&1].exposure);
    let rep = day(&mut w, vec![(0, vec![Order::Inform { target: 1 }])]);
    assert_eq!(w.communities[&0].res.credit, credit + w.config.inform_reward);
    assert!(w.communities[&1].exposure > exposure + 100);
    assert!(rep.events.iter().all(|e| !e.contains("inform")), "must not be public");
    assert!(rep.secrets.iter().any(|s| s.contains("C0 informed on C1")));
    assert!(rep
        .private
        .iter()
        .any(|(id, m)| *id == 1 && m.contains("don't know who")));
}

#[test]
fn informer_watched_by_a_scout_is_caught_and_marked() {
    let mut w = world();
    w.scouts.push(ScoutPost {
        owner: 1,
        target: 0,
        until_day: 50,
    });
    let rep = day(&mut w, vec![(0, vec![Order::Inform { target: 1 }])]);
    assert!(rep.events.iter().any(|e| e.contains("caught informing")));
    assert_eq!(w.communities[&0].betrayals, 1);
}

#[test]
fn each_day_is_sealed() {
    let mut w = world();
    let rep = day(&mut w, vec![(0, vec![Order::Inform { target: 1 }])]);
    assert_eq!(w.sealed.len(), 1);
    assert_eq!(w.sealed[0], seal(&rep.secrets));
}

#[test]
fn solved_issue_orders_are_redirected_not_voided() {
    let mut w = world();
    let rep = day(
        &mut w,
        vec![(
            0,
            vec![Order::TackleIssue {
                region: 0,
                issue: 9999,
                turns: 2,
                knowledge: 0,
            }],
        )],
    );
    assert!(rep.private.iter().any(|(_, m)| m.contains("went to issue")));
    assert!(w.regions[0].issues.iter().any(|i| i.contributions.contains_key(&0)));
}

#[test]
fn preview_reports_problems_without_changing_the_world() {
    let w = world();
    let before = hash_world(&w);
    let msgs = preview(&w, 0, &[Order::Inform { target: 0 }]);
    assert!(msgs.iter().any(|m| m.contains("void")));
    assert_eq!(hash_world(&w), before);
}

#[test]
fn high_exposure_erodes_morale() {
    let mut w = world();
    w.communities.get_mut(&0).unwrap().exposure = 900;
    w.communities.get_mut(&0).unwrap().morale = 700;
    day(&mut w, vec![]);
    assert!(w.communities[&0].morale < 700);
}
