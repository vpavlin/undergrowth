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

#[test]
fn generated_maps_are_connected_uncrossed_and_deterministic() {
    for n in [3usize, 6, 12, 20, 40] {
        for seed in 0..20u64 {
            let (pos, links) = generate_map(n, seed);
            assert_eq!(pos.len(), n);
            assert_eq!((pos.clone(), links.clone()), generate_map(n, seed));
            // connected
            let mut seen = vec![false; n];
            let mut stack = vec![0usize];
            while let Some(x) = stack.pop() {
                if std::mem::replace(&mut seen[x], true) {
                    continue;
                }
                for &[a, b] in &links {
                    if a as usize == x { stack.push(b as usize) }
                    if b as usize == x { stack.push(a as usize) }
                }
            }
            assert!(seen.iter().all(|&s| s), "n={n} seed={seed} not connected");
            // degree 1..=4, and 2+ for most regions
            let deg = |i: usize| links.iter().filter(|l| l[0] as usize == i || l[1] as usize == i).count();
            assert!((0..n).all(|i| (1..=4).contains(&deg(i))), "n={n} seed={seed}");
            // no two borders cross
            let o = |a: [i64; 2], b: [i64; 2], c: [i64; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).signum();
            for (i, &[a, b]) in links.iter().enumerate() {
                for &[c, d] in &links[i + 1..] {
                    if [c, d].contains(&a) || [c, d].contains(&b) {
                        continue;
                    }
                    let (p1, p2, p3, p4) = (pos[a as usize], pos[b as usize], pos[c as usize], pos[d as usize]);
                    assert!(!(o(p1, p2, p3) * o(p1, p2, p4) < 0 && o(p3, p4, p1) * o(p3, p4, p2) < 0), "crossing n={n} seed={seed}");
                }
            }
        }
    }
    assert_ne!(generate_map(12, 1).1, generate_map(12, 2).1, "different ages, different maps");
    assert_ne!(region_names(12, 1), region_names(12, 2));
}

#[test]
fn recruiting_follows_the_borders() {
    let mut cfg = cfg();
    cfg.links = vec![[0, 1]];
    let regions = vec!["North".into(), "South".into(), "Far".into()];
    let specs = vec![CommunitySpec { name: "C0".into(), focus: vec![Focus::Growers], home: 0 }];
    let mut w = World::new(cfg, regions, specs);
    w.regions[0].influence.insert(0, 50);
    assert!(w.can_recruit(0, 0) && w.can_recruit(0, 1), "home and its neighbour");
    assert!(!w.can_recruit(0, 2), "Far borders nothing we hold");
    let rep = day(&mut w, vec![(0, vec![Order::Recruit { region: 2, turns: 2 }])]);
    assert!(rep.events.iter().chain(rep.private.iter().map(|(_, m)| m)).any(|e| e.contains("border")), "{:?}", rep);
    w.config.links.clear();
    assert!(w.can_recruit(0, 2), "no map: anywhere");
}

#[test]
fn a_seated_house_cracks_down_where_its_plan_says() {
    let seated = Config { crackdown_grip: 0, house_seats: 4, house_crackdown_grip: 400, ..cfg() };
    let run = |defend: bool| {
        let mut w = world(2, seated.clone());
        w.regions[1].grip = [300; 4];
        w.house_plans.insert(House::Watch, HousePlan { watch: vec![0], crackdown: Some(1), emergency: None, dismantle: None });
        let rep = day(&mut w, vec![]);
        assert!(rep.events.iter().any(|e| e.contains("The Watch gathers against South")), "{:?}", rep.events);
        w.house_plans.clear(); // the fold clears plans after each day
        let before = w.regions[1].grip[House::Watch.idx()];
        let orders = if defend {
            vec![(0, vec![Order::Campaign { region: 1, house: House::Watch, turns: 8 }]), (1, vec![Order::Campaign { region: 1, house: House::Watch, turns: 8 }])]
        } else {
            vec![]
        };
        w.regions[1].influence.insert(0, 50);
        w.regions[1].influence.insert(1, 50);
        let rep = day(&mut w, orders);
        assert!(rep.events.iter().any(|e| e.contains("cracked down in South") || e.contains("held South")), "{:?}", rep.events);
        w.regions[1].grip[House::Watch.idx()] - before
    };
    let undefended = run(false);
    let defended = run(true);
    assert!(undefended >= 390, "the Watch's own grip +400 (less a little drift): {undefended}");
    assert!(defended < undefended, "campaigns against the Watch there blunt it: {defended} vs {undefended}");
}

#[test]
fn rules_10_one_shared_crackdown_only_where_the_concord_is_losing() {
    let cfg = Config {
        crackdown_grip: 0,
        house_seats: 4,
        house_crackdown_grip: 400,
        concord_crackdowns_per_day: 1,
        crackdown_below: 450,
        crackdown_legitimacy: 15,
        ..cfg()
    };
    let mut w = world(2, cfg);
    w.regions[0].grip = [300; 4]; // nearly free: a target
    w.regions[1].grip = [800; 4]; // firmly held: not a target
    w.house_plans.insert(House::Watch, HousePlan { watch: vec![], crackdown: Some(0), emergency: None, dismantle: None });
    w.house_plans.insert(House::Ministry, HousePlan { watch: vec![], crackdown: Some(0), emergency: None, dismantle: None });
    w.house_plans.insert(House::Creditor, HousePlan { watch: vec![], crackdown: Some(1), emergency: None, dismantle: None });
    let legit = w.concord.legitimacy;
    let rep = day(&mut w, vec![]);
    let announced: Vec<&String> = rep.events.iter().filter(|e| e.contains("gathers against")).collect();
    assert_eq!(announced.len(), 1, "one crackdown a day in total: {announced:?}");
    assert!(announced[0].contains("North"), "the most-proposed region, and the held one is refused: {announced:?}");
    assert!(announced[0].starts_with("The Watch"), "the first proposing house in house order");
    assert!(w.concord.legitimacy <= legit - 15 + 6, "a crackdown costs legitimacy (+6 daily recovery)");
}
