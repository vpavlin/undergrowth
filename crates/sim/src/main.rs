//! ug-sim — run Undergrowth worlds with bot players.
//!
//!   ug-sim run   [options]   one world, printing the Daily Chronicle
//!   ug-sim batch [options]   many worlds, printing balance statistics
//!
//! Step mode — a world on disk, played one day at a time by humans or agents:
//!   ug-sim new     --world DIR --players 0,3 [options]   create; listed ids are external players
//!   ug-sim brief   --world DIR --as ID                   what community ID sees today
//!   ug-sim submit  --world DIR --as ID --orders FILE|-   submit today's orders (JSON array)
//!   ug-sim say     --world DIR --as ID --to ID|all --text "..."   send a message
//!   ug-sim wait    --world DIR --day N [--timeout S]     block until day N is resolved
//!   ug-sim advance --world DIR                           resolve today now; bots fill missing orders
//!   ug-sim status  --world DIR                           day, outcome, who has submitted
//!   ug-sim archive --world DIR                           after the age: every secret, verified against its seal
//!
//! Test flight (networked, same protocol as the Basecamp app): ug-sim tf help-text in crates/sim/src/tf.rs
//!
//! Options:
//!   --seed N          world seed (run) / first seed (batch)      [1]
//!   --runs N          number of worlds in batch mode             [100]
//!   --days N          length of the age                          [90]
//!   --communities N   number of communities                      [12]
//!   --regions N       number of regions                          [6]
//!   --raiders P       permille chance a bot is a raider          [150]
//!   --set key=value   override a Config value (repeatable); key=@FILE reads the value from a file
//!   --age FILE        start from a published age.json (settings, map, bots) [+ --age-players N, 6]
//!   --quiet           run: only print daily summary lines
//!   --json            run: print final world state as JSON

use ug_engine::bots;
mod smart;
mod drand_http;
mod step;
mod tf;

use std::collections::BTreeMap;
use ug_engine::*;

const REGION_NAMES: [&str; 12] = [
    "Ashford",
    "Brinemouth",
    "Coldwater",
    "Dunmere",
    "Eastvale",
    "Fernhollow",
    "Greyport",
    "Harrowgate",
    "Ironbridge",
    "Juniper Flats",
    "Kettlemoor",
    "Lowmarket",
];
const COMMUNITY_NAMES: [&str; 16] = [
    "The Lantern Co-op",
    "Saltroad Commune",
    "Hearthkeepers",
    "The Quiet Mill",
    "Northside Assembly",
    "Seedbank Circle",
    "The Tinkers' Hall",
    "Riverwatch",
    "Common Table",
    "The Night School",
    "Oak & Wire",
    "Free Kitchen",
    "The Long Ledger",
    "Beacon Hill",
    "Stonefield Union",
    "The Open Door",
];

struct Opts {
    seed: u64,
    runs: u64,
    days: u32,
    communities: usize,
    regions: usize,
    raiders: i64,
    quiet: bool,
    json: bool,
    set: Vec<(String, String)>,
    world: Option<std::path::PathBuf>,
    players: Vec<CommunityId>,
    as_id: Option<CommunityId>,
    orders: Option<String>,
    to: Option<String>,
    text: Option<String>,
    day: Option<u32>,
    timeout: u64,
    /// --age FILE: start from a published age.json (its settings, regions and bots), plus
    /// `age_players` extra bot communities standing in for the players.
    age: Option<std::path::PathBuf>,
    age_players: usize,
}

fn parse() -> (String, Opts) {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "run".into());
    let mut o = Opts {
        seed: 1,
        runs: 100,
        days: 90,
        communities: 12,
        regions: 6,
        raiders: 150,
        quiet: false,
        json: false,
        set: Vec::new(),
        world: None,
        players: Vec::new(),
        as_id: None,
        orders: None,
        to: None,
        text: None,
        day: None,
        timeout: 90,
        age: None,
        age_players: 6,
    };
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| die(&format!("{a} needs a value")));
        match a.as_str() {
            "--seed" => o.seed = num(&val()),
            "--runs" => o.runs = num(&val()),
            "--days" => o.days = num(&val()),
            "--communities" => o.communities = num(&val()),
            "--regions" => o.regions = num(&val()),
            "--raiders" => o.raiders = num(&val()),
            "--set" => {
                let kv = val();
                let (k, v) = kv.split_once('=').unwrap_or_else(|| die("--set needs key=value"));
                o.set.push((k.into(), v.into()));
            }
            "--world" => o.world = Some(val().into()),
            "--age" => o.age = Some(val().into()),
            "--age-players" => o.age_players = num::<usize>(&val()),
            "--players" => o.players = val().split(',').filter(|s| !s.is_empty()).map(num).collect(),
            "--as" => o.as_id = Some(num(&val())),
            "--orders" => o.orders = Some(val()),
            "--to" => o.to = Some(val()),
            "--text" => o.text = Some(val()),
            "--day" => o.day = Some(num(&val())),
            "--timeout" => o.timeout = num(&val()),
            "--quiet" => o.quiet = true,
            "--json" => o.json = true,
            "-h" | "--help" => {
                println!(
                    "{}",
                    include_str!("main.rs")
                        .lines()
                        .take(27)
                        .map(|l| l.trim_start_matches("//!").trim_start_matches(' '))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                std::process::exit(0);
            }
            _ => die(&format!("unknown option {a}")),
        }
    }
    if o.regions == 0 || o.regions > REGION_NAMES.len() {
        die(&format!("--regions must be 1..={}", REGION_NAMES.len()));
    }
    if o.communities == 0 || o.communities > 1000 {
        die("--communities must be 1..=1000");
    }
    (mode, o)
}

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().unwrap_or_else(|_| die(&format!("not a number: {s}")))
}

fn die(msg: &str) -> ! {
    eprintln!("ug-sim: {msg}");
    std::process::exit(2)
}

fn make_world(o: &Opts, seed: u64) -> World {
    let age: Option<ug_engine::protocol::AgeConfig> = o.age.as_ref().map(|f| {
        let t = std::fs::read_to_string(f).unwrap_or_else(|e| die(&format!("{}: {e}", f.display())));
        serde_json::from_str(&t).unwrap_or_else(|e| die(&format!("{}: {e}", f.display())))
    });
    let mut config = match &age {
        Some(a) => {
            let mut v = serde_json::to_value(&a.config).unwrap();
            v["seed"] = seed.into();
            v
        }
        None => serde_json::to_value(Config { seed, max_days: o.days, ..Config::default() }).unwrap(),
    };
    for (k, v) in &o.set {
        // Optional keys are omitted from JSON when off, so they may be absent here.
        const OPTIONAL: [&str; 17] = ["distinct_needs", "table_density_pm", "table_days", "contest_cap", "contest_take_pct", "crackdown_grip", "crackdown_from_pm", "talk_exposure", "talk_exposure_cap", "player_author_seats", "issue_tree", "join_until_orders", "emergency_grip", "emergency_days", "emergency_legitimacy", "emergency_loss_pct", "emergency_max"];
        if config.get(k).is_none() && !OPTIONAL.contains(&k.as_str()) {
            die(&format!("unknown config key {k}"));
        }
        // key=@file reads the value from a file (e.g. --set issue_tree=@content/issue-tree.json).
        let text = match v.strip_prefix('@') {
            Some(f) => std::fs::read_to_string(f).unwrap_or_else(|e| die(&format!("{f}: {e}"))),
            None => v.clone(),
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|_| die(&format!("bad value for {k}: {v}")));
        config[k.as_str()] = v;
    }
    let config: Config = serde_json::from_value(config).unwrap();
    if let Some(mut a) = age {
        a.config = config;
        let mut w = a.base_world();
        for i in 0..o.age_players {
            let name = format!("Player {}", i + 1);
            w.add_community(&name, vec![Focus::ALL[(i * 5 + 2) % 8], Focus::ALL[(i * 3 + 7) % 8]]);
        }
        return w;
    }
    let regions = REGION_NAMES[..o.regions].iter().map(|s| s.to_string()).collect();
    let specs = (0..o.communities)
        .map(|i| CommunitySpec {
            name: COMMUNITY_NAMES.get(i).map(|n| n.to_string()).unwrap_or_else(|| format!("Commune {}", i + 1)),
            focus: vec![Focus::ALL[i % 8], Focus::ALL[(i * 3 + 1) % 8]],
            home: (i % o.regions) as RegionId,
        })
        .collect();
    World::new(config, regions, specs)
}

fn summary(w: &World) -> String {
    let alive = w.communities.values().filter(|c| !c.shattered).count();
    let grip: i64 = w.regions.iter().map(|r| r.avg_grip()).sum::<i64>() / w.regions.len() as i64;
    let people: i64 = w.communities.values().map(|c| c.res.people).sum();
    let commons: usize = w
        .regions
        .iter()
        .map(|r| r.commons.iter().filter(|m| m.built).count())
        .sum();
    format!(
        "grip {grip:>3}  legitimacy {:>4}  alive {alive:>2}  people {people:>4}  commons {commons:>2}  diaspora {:>3}",
        w.concord.legitimacy, w.diaspora
    )
}

fn play(w: &mut World, o: &Opts, mut on_day: impl FnMut(&World, &DayReport)) {
    while w.outcome.is_none() {
        let mut orders = bots::all_orders(w, o.raiders);
        // --age: the stand-in players play the tree-aware player bot (smart.rs).
        for c in w.communities.values().filter(|c| c.name.starts_with("Player ") && !c.shattered) {
            orders.insert(c.id, smart::orders(w, c));
        }
        let report = recalculate(w, &orders);
        on_day(w, &report);
    }
}

fn run(o: &Opts) {
    let mut w = make_world(o, o.seed);
    println!(
        "═══ A new age begins · seed {} · genesis {} ═══",
        o.seed,
        &hash_world(&w)[..16]
    );
    play(&mut w, o, |w, rep| {
        if !o.quiet {
            println!("\n── The Daily Chronicle · Day {} ──", rep.day + 1);
            for e in &rep.events {
                println!("  • {e}");
            }
        }
        println!("day {:>3}  {}  root {}", rep.day + 1, summary(w), &rep.root[..12]);
    });
    println!("\n═══ {:?} ═══", w.outcome.unwrap());
    let mut rows: Vec<&Community> = w.communities.values().collect();
    rows.sort_by_key(|c| std::cmp::Reverse(c.res.people + c.res.trust));
    for c in rows {
        let infl: i64 = w.regions.iter().map(|r| r.influence_of(c.id)).sum();
        println!(
            "  {:<20} {:<24} people {:>4} trust {:>4} influence {:>5}{}",
            c.name,
            format!("{:?}", c.focus),
            c.res.people,
            c.res.trust,
            infl,
            if c.shattered { "  (shattered)" } else { "" }
        );
    }
    if o.json {
        println!("{}", serde_json::to_string_pretty(&w).unwrap());
    }
}

fn batch(o: &Opts) {
    let mut accords = Vec::new();
    let mut shattered_total = 0;
    let mut by_focus: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    let mut by_style: BTreeMap<String, (i64, i64, i64)> = BTreeMap::new();
    let mut score_rank: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    let (mut sealed, mut kept, mut broken) = (0, 0, 0);
    let mut free_end = 0i64;
    let mut enough_day: Vec<u32> = Vec::new();
    let mut pl = (0i64, 0i64, 0i64); // people, extra turns, count
    let mut tiers: BTreeMap<i64, i64> = BTreeMap::new();
    let mut caught = 0;
    for seed in o.seed..o.seed + o.runs {
        let mut w = make_world(o, seed);
        // The first day enough regions were free for the Accord (the hold then has to follow).
        let need = (w.regions.len() as i64 * w.config.accord_region_share + 999) / 1000;
        let mut first: Option<u32> = None;
        play(&mut w, o, |w, rep| {
            let thr = w.config.accord_grip_threshold;
            if first.is_none() && w.regions.iter().filter(|r| r.avg_grip() < thr).count() as i64 >= need {
                first = Some(rep.day + 1);
            }
        });
        if let Some(d) = first {
            enough_day.push(d);
        }
        if let Some(Outcome::Accord { day }) = w.outcome {
            accords.push(day);
        }
        caught += w.communities.values().map(|c| c.betrayals as i64).sum::<i64>();
        for p in &w.pacts {
            match p.status {
                PactStatus::Active => sealed += 1,
                PactStatus::Kept => {
                    sealed += 1;
                    kept += 1
                }
                PactStatus::Broken { .. } => {
                    sealed += 1;
                    broken += 1
                }
                _ => {}
            }
        }
        // Free regions at the end; stand-in players' size, free time and the tree's tiers.
        let thr = w.config.accord_grip_threshold;
        free_end += w.regions.iter().filter(|r| r.avg_grip() < thr).count() as i64;
        for c in w.communities.values().filter(|c| c.name.starts_with("Player ")) {
            pl.0 += c.res.people;
            pl.1 += ug_engine::tree::extra_turns(&w, c.id);
            pl.2 += 1;
        }
        if let Some(tr) = w.config.issue_tree.as_ref() {
            for r in &w.regions {
                for n in ug_engine::tree::nodes(tr, w.config.seed, &r.kind) {
                    if r.solved.contains_key(&n.key) {
                        *tiers.entry(n.tier).or_insert(0) += 1;
                    }
                }
            }
        }
        for c in w.communities.values() {
            shattered_total += c.shattered as i64;
            let strength = c.res.people + c.res.trust;
            for f in &c.focus {
                let e = by_focus.entry(format!("{f:?}")).or_default();
                e.0 += strength;
                e.1 += 1;
            }
            let st = format!("{:?}", bots::style_of(&w, c, o.raiders));
            let e = by_style.entry(st.clone()).or_default();
            e.0 += strength;
            e.1 += 1;
            e.2 += c.shattered as i64;
            let r = score_rank.entry(st).or_default();
            r.0 += c.score;
            r.1 += 1;
        }
    }
    let n = o.runs as f64;
    println!("worlds            {}", o.runs);
    println!("accord rate       {:.0}%", accords.len() as f64 * 100.0 / n);
    if !accords.is_empty() {
        accords.sort();
        println!(
            "accord day        min {}  median {}  max {}",
            accords[0],
            accords[accords.len() / 2],
            accords[accords.len() - 1]
        );
    }
    println!("shattered / world {:.2}", shattered_total as f64 / n);
    println!("free regions at the end (avg) {:.1}", free_end as f64 / n);
    enough_day.sort();
    println!(
        "enough regions free (for the Accord) reached in {:.0}% of worlds{}",
        enough_day.len() as f64 * 100.0 / n,
        if enough_day.is_empty() { String::new() } else { format!(", first on day: median {} (25% by {})", enough_day[enough_day.len() / 2], enough_day[enough_day.len() / 4]) }
    );
    if pl.2 > 0 {
        println!("players (smart bots)  people {:.0}  extra turns {:.1}", pl.0 as f64 / pl.2 as f64, pl.1 as f64 / pl.2 as f64);
    }
    if !tiers.is_empty() {
        println!("tree issues solved / world  {}", tiers.iter().map(|(t, k)| format!("T{t} {:.1}", *k as f64 / n)).collect::<Vec<_>>().join("  "));
    }
    println!(
        "pacts / world     sealed {:.1}  kept {:.1}  broken {:.1}",
        sealed as f64 / n,
        kept as f64 / n,
        broken as f64 / n
    );
    println!("betrayal marks / world {:.1}", caught as f64 / n);
    println!("final strength (people + trust, avg) by bot style:");
    for (st, (sum, count, sh)) in by_style {
        let (sc, _) = score_rank[&st];
        println!(
            "  {st:<12} {:>6.1}   n={count:<5} shattered {:>4.1}%   score {:>6.1}",
            sum as f64 / count as f64,
            sh as f64 * 100.0 / count as f64,
            sc as f64 / count as f64
        );
    }
    println!("final strength by focus (either slot):");
    for (f, (sum, count)) in by_focus {
        println!("  {f:<12} {:>6.1}", sum as f64 / count as f64);
    }
}

/// `ug-sim quick-dump DIR DAYS [SEED]`: play a quick game (hex map, ADR-0048) with the player
/// bot in your seat and write the view's snapshot before each day's end (snap-NN.json, NN = day)
/// — data for the quick-game UI mockups.
fn quick_dump(a: &[String]) {
    let dir = std::path::PathBuf::from(a.first().unwrap_or_else(|| die("quick-dump DIR DAYS [SEED]")));
    let days: u32 = a.get(1).map(|s| num(s)).unwrap_or(6);
    let seed: u64 = a.get(2).map(|s| num(s)).unwrap_or(7);
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = ug_engine::practice::Practice::named("quick.json");
    p.set_dir(dir.to_str().unwrap());
    let over = std::env::var("QUICK_CONFIG").unwrap_or_else(|_| "{}".into());
    p.start(&format!(r#"{{"seed": {seed}, "hex": 2, "days": 14, "communities": 7, "name": "Cinder Collective", "config": {over}}}"#)).unwrap_or_else(|e| die(&e));
    for _ in 0..days {
        if !p.snapshot()["view"]["outcome"].is_null() {
            break;
        }
        let orders = {
            let (w, me) = p.world().unwrap();
            let c = &w.communities[&me];
            let mut o = ug_engine::parts::bot_orders(w, c);
            let mut rest = c.clone();
            rest.turns -= o.iter().map(|x| x.turn_cost()).sum::<i64>();
            o.extend(smart::orders(w, &rest));
            o
        };
        p.set_orders(&serde_json::to_string(&orders).unwrap()).unwrap_or_else(|e| die(&e));
        let snap = p.snapshot();
        let day = snap["view"]["day"].as_u64().unwrap_or(0);
        std::fs::write(dir.join(format!("snap-{day:02}.json")), serde_json::to_string_pretty(&snap).unwrap()).unwrap();
        if p.end_day().is_err() {
            break;
        }
    }
    let snap = p.snapshot();
    let day = snap["view"]["day"].as_u64().unwrap_or(0);
    std::fs::write(dir.join(format!("snap-{day:02}.json")), serde_json::to_string_pretty(&snap).unwrap()).unwrap();
    println!("{}", dir.display());
}

/// `ug-sim quick-human SEED [FOCUS FOCUS]`: a scripted player that uses only what the quick game's
/// screen offers (MAKE, PLEDGE, SEND, SWAP with the first AI community holding the part) to build a
/// Mesh, then a Ledger, then a Vault at home; the rest of its turns as the player bot. Prints the
/// day each one stands, or where it got stuck.
fn quick_human(a: &[String]) {
    use ug_engine::parts::{self, Part};
    let seed: u64 = a.first().map(|s| num(s)).unwrap_or(1);
    let focus = if a.len() >= 3 { format!(r#"["{}", "{}"]"#, a[1], a[2]) } else { r#"["Weavers", "Archivists"]"#.into() };
    let dir = std::env::temp_dir().join(format!("ug-qh-{}-{seed}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = ug_engine::practice::Practice::named("quick.json");
    p.set_dir(dir.to_str().unwrap());
    p.start(&format!(r#"{{"seed": {seed}, "hex": 2, "days": 14, "communities": 7, "focus": {focus}}}"#)).unwrap_or_else(|e| die(&e));
    let goals = [CommonsKind::Mesh, CommonsKind::Ledger, CommonsKind::Vault];
    let mut done: Vec<(CommonsKind, u32)> = Vec::new();
    let mut log = Vec::new();
    for _ in 0..14 {
        let (w, me) = p.world().unwrap();
        if w.outcome.is_some() {
            break;
        }
        let c = &w.communities[&me];
        let home = c.home;
        let r = &w.regions[home as usize];
        for &g in &goals {
            if r.has_commons(g) && !done.iter().any(|d| d.0 == g) {
                done.push((g, w.day));
            }
        }
        let Some(&goal) = goals.iter().find(|g| !r.has_commons(**g)) else { break };
        let mut orders: Vec<Order> = Vec::new();
        let mut t = c.turns;
        let site = r.commons.iter().any(|m| m.kind == goal && !m.pledges.is_empty());
        if !site {
            orders.push(Order::BuildCommons { region: home, kind: goal });
            t -= ug_engine::orders::BUILD_TURNS;
        }
        let miss = parts::missing(w, r, goal);
        let mut held = c.parts.clone();
        let mine = parts::crafts(c);
        let mut note = Vec::new();
        for (part, n) in &miss {
            let h = held.get(part).copied().unwrap_or(0);
            if h > 0 {
                let k = h.min(*n);
                orders.push(Order::Send { part: *part, count: k, region: home });
                *held.get_mut(part).unwrap() -= k;
                t -= 1;
                note.push(format!("send {k} {}", part.name()));
            } else if mine.contains(part) {
                let k = (*n).min(t / 2).max(0);
                if k > 0 {
                    orders.push(Order::Craft { part: *part, turns: 2 * k });
                    t -= 2 * k;
                    note.push(format!("make {k} {}", part.name()));
                }
            } else {
                let give = held.iter().find(|&(&q, &v)| q != *part && v > 0).map(|(&q, _)| q);
                let partner = w.communities.values().find(|o| o.id != me && !o.shattered && o.parts.get(part).copied().unwrap_or(0) > 0);
                match (give, partner) {
                    (Some(g), Some(o)) => {
                        orders.push(Order::Swap { with: o.id, give: g, get: *part });
                        *held.get_mut(&g).unwrap() -= 1;
                        t -= 1;
                        note.push(format!("swap {}→{} with {}", g.name(), part.name(), o.name));
                    }
                    _ => {
                        // nobody to swap with (or nothing to give): make it yourself, slower
                        let cost = parts::craft_cost(c, *part);
                        let k = (*n).min(t / cost).max(0);
                        if k > 0 {
                            orders.push(Order::Craft { part: *part, turns: cost * k });
                            t -= cost * k;
                            note.push(format!("make {k} {} ({cost}t each, not your kind)", part.name()));
                        }
                    }
                }
            }
        }
        log.push(format!("day {:>2} {:?}: missing {:?} → {}", w.day, goal, miss.iter().map(|(p, n)| format!("{n} {}", p.name())).collect::<Vec<_>>(), note.join(", ")));
        let mut rest = c.clone();
        rest.turns = t.max(0);
        orders.extend(smart::orders(w, &rest));
        p.set_orders(&serde_json::to_string(&orders).unwrap()).unwrap_or_else(|e| die(&e));
        p.end_day().unwrap_or_else(|e| die(&e));
    }
    let (w, me) = p.world().unwrap();
    let r = &w.regions[w.communities[&me].home as usize];
    for &g in &goals {
        if r.has_commons(g) && !done.iter().any(|d| d.0 == g) {
            done.push((g, w.day));
        }
    }
    let _ = Part::ALL;
    if std::env::var("QH_LOG").is_ok() {
        for l in &log {
            println!("{l}");
        }
    }
    println!("seed {seed} focus {focus}: built {:?}", done.iter().map(|(k, d)| format!("{k:?} by day {d}")).collect::<Vec<_>>());
}

fn main() {
    // Exit quietly when the output is cut short (`ug-sim … | head`) instead of panicking.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.first().map(String::as_str) == Some("quick-human") {
        quick_human(&raw[1..]);
        return;
    }
    if raw.first().map(String::as_str) == Some("quick-dump") {
        quick_dump(&raw[1..]);
        return;
    }
    if raw.first().map(String::as_str) == Some("tf") {
        tf::main(raw[1..].to_vec());
        return;
    }
    let (mode, o) = parse();
    match mode.as_str() {
        "run" => run(&o),
        "batch" => batch(&o),
        "new" | "brief" | "submit" | "say" | "wait" | "advance" | "status" | "archive" => step::main(&mode, &o),
        m => die(&format!("unknown mode {m} (use run or batch)")),
    }
}
