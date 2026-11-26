//! ug-sim — run Undergrowth worlds with bot players.
//!
//!   ug-sim run   [options]   one world, printing the Daily Chronicle
//!   ug-sim batch [options]   many worlds, printing balance statistics
//!
//! Options:
//!   --seed N          world seed (run) / first seed (batch)      [1]
//!   --runs N          number of worlds in batch mode             [100]
//!   --days N          length of the age                          [90]
//!   --communities N   number of communities                      [12]
//!   --regions N       number of regions                          [6]
//!   --raiders P       permille chance a bot is a raider          [150]
//!   --set key=value   override a Config value (repeatable)
//!   --quiet           run: only print daily summary lines
//!   --json            run: print final world state as JSON

mod bots;

use std::collections::BTreeMap;
use ug_engine::*;

const REGION_NAMES: [&str; 12] = [
    "Ashford", "Brinemouth", "Coldwater", "Dunmere", "Eastvale", "Fernhollow", "Greyport", "Harrowgate",
    "Ironbridge", "Juniper Flats", "Kettlemoor", "Lowmarket",
];
const COMMUNITY_NAMES: [&str; 16] = [
    "The Lantern Co-op", "Saltroad Commune", "Hearthkeepers", "The Quiet Mill", "Northside Assembly",
    "Seedbank Circle", "The Tinkers' Hall", "Riverwatch", "Common Table", "The Night School",
    "Oak & Wire", "Free Kitchen", "The Long Ledger", "Beacon Hill", "Stonefield Union", "The Open Door",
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
}

fn parse() -> (String, Opts) {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "run".into());
    let mut o = Opts { seed: 1, runs: 100, days: 90, communities: 12, regions: 6, raiders: 150, quiet: false, json: false, set: Vec::new() };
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
            "--quiet" => o.quiet = true,
            "--json" => o.json = true,
            "-h" | "--help" => {
                println!("{}", include_str!("main.rs").lines().take(16).map(|l| l.trim_start_matches("//!").trim_start_matches(' ')).collect::<Vec<_>>().join("\n"));
                std::process::exit(0);
            }
            _ => die(&format!("unknown option {a}")),
        }
    }
    if o.regions == 0 || o.regions > REGION_NAMES.len() {
        die(&format!("--regions must be 1..={}", REGION_NAMES.len()));
    }
    if o.communities == 0 || o.communities > COMMUNITY_NAMES.len() {
        die(&format!("--communities must be 1..={}", COMMUNITY_NAMES.len()));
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
    let mut config = serde_json::to_value(Config { seed, max_days: o.days, ..Config::default() }).unwrap();
    for (k, v) in &o.set {
        let slot = config.get_mut(k).unwrap_or_else(|| die(&format!("unknown config key {k}")));
        *slot = serde_json::from_str(v).unwrap_or_else(|_| die(&format!("bad value for {k}: {v}")));
    }
    let config: Config = serde_json::from_value(config).unwrap();
    let regions = REGION_NAMES[..o.regions].iter().map(|s| s.to_string()).collect();
    let specs = (0..o.communities)
        .map(|i| CommunitySpec {
            name: COMMUNITY_NAMES[i].into(),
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
    let commons: usize = w.regions.iter().map(|r| r.commons.iter().filter(|m| m.built).count()).sum();
    format!(
        "grip {grip:>3}  legitimacy {:>4}  alive {alive:>2}  people {people:>4}  commons {commons:>2}  diaspora {:>3}",
        w.concord.legitimacy, w.diaspora
    )
}

fn play(w: &mut World, o: &Opts, mut on_day: impl FnMut(&World, &DayReport)) {
    while w.outcome.is_none() {
        let orders = bots::all_orders(w, o.raiders);
        let report = recalculate(w, &orders);
        on_day(w, &report);
    }
}

fn run(o: &Opts) {
    let mut w = make_world(o, o.seed);
    println!("═══ A new age begins · seed {} · genesis {} ═══", o.seed, &hash_world(&w)[..16]);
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
    for seed in o.seed..o.seed + o.runs {
        let mut w = make_world(o, seed);
        play(&mut w, o, |_, _| {});
        if let Some(Outcome::Accord { day }) = w.outcome {
            accords.push(day);
        }
        for c in w.communities.values() {
            shattered_total += c.shattered as i64;
            let e = by_focus.entry(format!("{:?}", c.focus[0])).or_default();
            e.0 += c.res.people + c.res.trust;
            e.1 += 1;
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
    println!("final strength by primary focus (people + trust, avg):");
    for (f, (sum, count)) in by_focus {
        println!("  {f:<12} {:>6.1}", sum as f64 / count as f64);
    }
}

fn main() {
    let (mode, o) = parse();
    match mode.as_str() {
        "run" => run(&o),
        "batch" => batch(&o),
        m => die(&format!("unknown mode {m} (use run or batch)")),
    }
}
