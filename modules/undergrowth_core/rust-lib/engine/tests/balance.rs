//! rules-6, the balance package (ADR-0037): crackdowns and player author seats.
use std::collections::BTreeMap;
use ug_engine::*;

fn world(n: usize, cfg: Config) -> World {
    let regions = vec!["North".into(), "South".into()];
    let specs = (0..n)
        .map(|i| CommunitySpec { name: format!("C{i}"), focus: vec![Focus::Growers], home: 0 })
        .collect();
    let mut w = World::new(cfg, regions, specs);
    for c in w.communities.values_mut() {
        c.res.supplies = 500;
        c.res.people = 120;
    }
    w
}

fn cfg() -> Config {
    Config {
        seed: 7,
        max_days: 40,
        protection_days: 0,
        raid_severity_pct: 0,
        crackdown_grip: 200,
        ..Config::default()
    }
}

fn day(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) -> DayReport {
    recalculate(w, &orders.into_iter().collect::<BTreeMap<_, _>>())
}

/// North freed (grip 0), South firmly held.
fn freed_north(w: &mut World) {
    w.regions[0].grip = [0; 4];
    w.regions[1].grip = [900; 4];
}

#[test]
fn a_crackdown_is_announced_then_lands_on_an_undefended_region() {
    let mut w = world(2, cfg());
    freed_north(&mut w);
    let rep = day(&mut w, vec![]);
    assert!(rep.events.iter().any(|e| e.contains("gathers its houses against North")), "{:?}", rep.events);
    assert_eq!(w.crackdown, Some(Crackdown { region: 0, day: 1 }));
    let before = w.regions[0].avg_grip();
    let rep = day(&mut w, vec![]);
    assert!(rep.events.iter().any(|e| e.contains("cracked down in North")), "{:?}", rep.events);
    assert!(w.regions[0].avg_grip() >= before + 200);
}

#[test]
fn campaigns_in_the_region_blunt_the_crackdown() {
    let undefended = {
        let mut w = world(2, cfg());
        freed_north(&mut w);
        day(&mut w, vec![]);
        day(&mut w, vec![]);
        w.regions[0].avg_grip()
    };
    let mut w = world(2, cfg());
    freed_north(&mut w);
    day(&mut w, vec![]);
    let defend = |id| (id, vec![Order::Campaign { region: 0, house: House::Watch, turns: 8 }]);
    let rep = day(&mut w, vec![defend(0), defend(1)]);
    assert!(rep.events.iter().any(|e| e.contains("blunted")), "{:?}", rep.events);
    assert!(w.regions[0].avg_grip() < undefended, "{} vs {undefended}", w.regions[0].avg_grip());
}

#[test]
fn no_crackdowns_without_the_rule() {
    let mut w = world(2, Config { crackdown_grip: 0, ..cfg() });
    freed_north(&mut w);
    day(&mut w, vec![]);
    assert_eq!(w.crackdown, None);
}

#[test]
fn players_take_the_reserved_author_seats() {
    let mut w = world(5, Config { player_author_seats: 2, ..cfg() });
    for (id, score) in [(0, 500), (1, 400), (2, 300), (3, 100), (4, 50)] {
        w.communities.get_mut(&id).unwrap().score = score;
    }
    assert_eq!(authors_now(&w), vec![0, 1, 2], "no players known: by score");
    w.players = vec![3, 4];
    assert_eq!(authors_now(&w), vec![0, 3, 4]);
    w.config.player_author_seats = 0;
    assert_eq!(authors_now(&w), vec![0, 1, 2], "older ages: by score alone");
}
