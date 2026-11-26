//! Step mode: a world on disk, advanced one day at a time.
//!
//! External players (humans or AI agents) read a text briefing, submit
//! orders as JSON and wait for the recalculation; all other communities are
//! played by bots. The day resolves as soon as every external player has
//! submitted, or when someone runs `advance`.
//!
//! Layout of the world directory:
//!   world.json            current state (its hash is the current root)
//!   players.json          external player ids and bot settings
//!   orders/day-N/ID.json  submitted orders for day N
//!   chronicle/day-N.txt   events of day N
//!   messages.jsonl        diplomacy messages
//!   roots.txt             "day root" per resolved day

use crate::{bots, die, make_world, summary, Opts};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ug_engine::orders::{BUILD_COST, BUILD_TURNS};
use ug_engine::*;

#[derive(Serialize, Deserialize)]
struct Players {
    players: Vec<CommunityId>,
    raiders: i64,
}

#[derive(Serialize, Deserialize)]
struct Message {
    day: u32,
    from: CommunityId,
    to: Option<CommunityId>,
    text: String,
}

pub fn main(mode: &str, o: &Opts) {
    let dir = o.world.clone().unwrap_or_else(|| die("--world DIR is required"));
    match mode {
        "new" => new(&dir, o),
        "brief" => print!("{}", brief(&dir, me(o))),
        "submit" => submit(&dir, me(o), o),
        "say" => say(&dir, me(o), o),
        "wait" => wait(&dir, o),
        "advance" => {
            if !advance(&dir) {
                die("another process is advancing this world");
            }
        }
        "status" => status(&dir),
        _ => unreachable!(),
    }
}

fn me(o: &Opts) -> CommunityId {
    o.as_id.unwrap_or_else(|| die("--as ID is required"))
}

// ------------------------------------------------------------------ storage

fn load_world(dir: &Path) -> World {
    let s = fs::read_to_string(dir.join("world.json")).unwrap_or_else(|_| die("no world here (run `new` first)"));
    serde_json::from_str(&s).unwrap_or_else(|e| die(&format!("world.json is corrupt: {e}")))
}

fn save_world(dir: &Path, w: &World) {
    let tmp = dir.join("world.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(w).unwrap()).unwrap();
    fs::rename(tmp, dir.join("world.json")).unwrap();
}

fn load_players(dir: &Path) -> Players {
    serde_json::from_str(&fs::read_to_string(dir.join("players.json")).unwrap()).unwrap()
}

/// Display day (1-based) of the day currently open for orders.
fn open_day(w: &World) -> u32 {
    w.day + 1
}

fn orders_dir(dir: &Path, day: u32) -> PathBuf {
    dir.join("orders").join(format!("day-{day}"))
}

fn messages(dir: &Path) -> Vec<Message> {
    fs::read_to_string(dir.join("messages.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

// ----------------------------------------------------------------- commands

fn new(dir: &Path, o: &Opts) {
    if dir.join("world.json").exists() {
        die("a world already exists in that directory");
    }
    fs::create_dir_all(dir).unwrap();
    let w = make_world(o, o.seed);
    for &p in &o.players {
        if !w.communities.contains_key(&p) {
            die(&format!("no community with id {p}"));
        }
    }
    save_world(dir, &w);
    let players = Players {
        players: o.players.clone(),
        raiders: o.raiders,
    };
    fs::write(dir.join("players.json"), serde_json::to_vec_pretty(&players).unwrap()).unwrap();
    fs::write(dir.join("roots.txt"), format!("0 {}\n", hash_world(&w))).unwrap();
    println!(
        "New world in {} · seed {} · genesis root {}",
        dir.display(),
        o.seed,
        hash_world(&w)
    );
    for c in w.communities.values() {
        let who = if o.players.contains(&c.id) {
            "external player"
        } else {
            "bot"
        };
        println!("  [{}] {:<20} {:?} · {}", c.id, c.name, c.focus, who);
    }
}

fn submit(dir: &Path, id: CommunityId, o: &Opts) {
    let w = load_world(dir);
    if let Some(out) = w.outcome {
        die(&format!("the age is over: {out:?}"));
    }
    let players = load_players(dir);
    if !players.players.contains(&id) {
        die(&format!("community {id} is not an external player in this world"));
    }
    let raw = match o.orders.as_deref() {
        None | Some("-") => std::io::read_to_string(std::io::stdin()).unwrap(),
        Some(path) => fs::read_to_string(path).unwrap_or_else(|_| die(&format!("cannot read {path}"))),
    };
    let orders: Vec<Order> = serde_json::from_str(&raw).unwrap_or_else(|e| {
        die(&format!(
            "orders must be a JSON array of orders (see `brief` for the format): {e}"
        ))
    });
    let c = &w.communities[&id];
    let total: i64 = orders.iter().map(|o| o.turn_cost()).sum();
    if total > c.turns {
        die(&format!("these orders cost {total} turns but you have {}", c.turns));
    }
    let day = open_day(&w);
    let od = orders_dir(dir, day);
    fs::create_dir_all(&od).unwrap();
    fs::write(
        od.join(format!("{id}.json")),
        serde_json::to_vec_pretty(&orders).unwrap(),
    )
    .unwrap();
    println!(
        "Orders for day {day} recorded ({total} of {} turns, {} banked).",
        c.turns,
        c.turns - total
    );

    let waiting = missing(dir, &w, &players);
    if waiting.is_empty() {
        if advance(dir) {
            let w = load_world(dir);
            println!("All players were in — day {day} resolved. {}", summary(&w));
        }
    } else {
        println!("Waiting for: {}. Run `wait --day {day}`.", names(&w, &waiting));
    }
}

fn missing(dir: &Path, w: &World, p: &Players) -> Vec<CommunityId> {
    let od = orders_dir(dir, open_day(w));
    p.players
        .iter()
        .copied()
        .filter(|id| !w.communities[id].shattered && !od.join(format!("{id}.json")).exists())
        .collect()
}

fn names(w: &World, ids: &[CommunityId]) -> String {
    ids.iter()
        .map(|i| format!("{} ({i})", w.communities[i].name))
        .collect::<Vec<_>>()
        .join(", ")
}

fn say(dir: &Path, id: CommunityId, o: &Opts) {
    let w = load_world(dir);
    let text = o.text.clone().unwrap_or_else(|| die("--text is required"));
    let to = match o.to.as_deref() {
        None | Some("all") => None,
        Some(t) => {
            let t: CommunityId = t.parse().unwrap_or_else(|_| die("--to must be an id or 'all'"));
            if !w.communities.contains_key(&t) {
                die(&format!("no community with id {t}"));
            }
            Some(t)
        }
    };
    let m = Message {
        day: open_day(&w),
        from: id,
        to,
        text,
    };
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("messages.jsonl"))
        .unwrap();
    writeln!(f, "{}", serde_json::to_string(&m).unwrap()).unwrap();
    println!("Message sent.");
}

fn wait(dir: &Path, o: &Opts) {
    let day = o.day.unwrap_or_else(|| die("--day N is required"));
    let start = Instant::now();
    loop {
        let w = load_world(dir);
        if w.day >= day || w.outcome.is_some() {
            println!(
                "Day {day} is resolved. Today is day {}.{}",
                open_day(&w),
                match w.outcome {
                    Some(out) => format!(" The age is over: {out:?}."),
                    None => String::new(),
                }
            );
            return;
        }
        if start.elapsed() > Duration::from_secs(o.timeout) {
            let p = load_players(dir);
            println!(
                "Still waiting for: {}. Call wait again.",
                names(&w, &missing(dir, &w, &p))
            );
            std::process::exit(3);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Resolve the open day. Returns false if another process holds the lock.
fn advance(dir: &Path) -> bool {
    let lock = dir.join("lock");
    if fs::OpenOptions::new().write(true).create_new(true).open(&lock).is_err() {
        return false;
    }
    let mut w = load_world(dir);
    if w.outcome.is_some() {
        fs::remove_file(&lock).ok();
        return true;
    }
    let p = load_players(dir);
    let day = open_day(&w);
    let od = orders_dir(dir, day);
    let mut orders: BTreeMap<CommunityId, Vec<Order>> = bots::all_orders(&w, p.raiders)
        .into_iter()
        .filter(|(id, _)| !p.players.contains(id))
        .collect();
    for &id in &p.players {
        let submitted = fs::read_to_string(od.join(format!("{id}.json")))
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<Order>>(&s).ok())
            .unwrap_or_default();
        orders.insert(id, submitted);
    }
    let rep = recalculate(&mut w, &orders);
    fs::create_dir_all(dir.join("chronicle")).unwrap();
    fs::write(
        dir.join("chronicle").join(format!("day-{day}.txt")),
        rep.events.join("\n") + "\n",
    )
    .unwrap();
    let mut roots = fs::OpenOptions::new().append(true).open(dir.join("roots.txt")).unwrap();
    writeln!(roots, "{day} {}", rep.root).unwrap();
    save_world(dir, &w);
    fs::remove_file(&lock).ok();
    true
}

fn status(dir: &Path) {
    let w = load_world(dir);
    let p = load_players(dir);
    println!("Day {} of {} · {}", open_day(&w), w.config.max_days, summary(&w));
    match w.outcome {
        Some(out) => println!("The age is over: {out:?}"),
        None => println!("Waiting for: {}", names(&w, &missing(dir, &w, &p))),
    }
}

// -------------------------------------------------------------------- brief

fn brief(dir: &Path, id: CommunityId) -> String {
    let w = load_world(dir);
    let Some(c) = w.communities.get(&id) else {
        die(&format!("no community with id {id}"))
    };
    let cfg = &w.config;
    let mut s = String::new();
    let mut line = |t: String| {
        s.push_str(&t);
        s.push('\n');
    };
    let day = open_day(&w);
    line(format!(
        "=== {} (id {}) · Day {} of {} · focus: {:?} ===",
        c.name, c.id, day, cfg.max_days, c.focus
    ));
    if let Some(out) = w.outcome {
        line(format!("THE AGE IS OVER: {out:?}"));
    }
    if c.shattered {
        line("Your community has been SHATTERED. You can no longer act.".into());
    }
    let allowance = setup::daily_allowance(cfg, c);
    line(format!(
        "Turns available: {} (+{} per day, bank cap {})",
        c.turns,
        allowance,
        allowance * cfg.bank_multiplier
    ));
    line(format!(
        "People {} · Trust {} · Supplies {} (members eat {}/day) · Credit {} · Knowledge {}",
        c.res.people,
        c.res.trust,
        c.res.supplies,
        c.res.people / 2,
        c.res.credit,
        c.res.knowledge
    ));
    line(format!(
        "Exposure {}/1000 · Morale {}/1000 · {}",
        c.exposure,
        c.morale,
        if c.is_protected(w.day) {
            format!(
                "protected until day {} (no hostile actions either way)",
                c.protected_until + 1
            )
        } else {
            "not protected".into()
        }
    ));
    let freed = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() < cfg.accord_grip_threshold)
        .count();
    let need = (cfg.accord_region_share * w.regions.len() as i64 + 999) / 1000;
    line(format!(
        "Concord legitimacy {}/1000 · Accord: {freed} of {} regions freed (need {need} with avg grip < {}), held {}/{} days",
        w.concord.legitimacy,
        w.regions.len(),
        cfg.accord_grip_threshold,
        w.accord_streak,
        cfg.accord_defence_days
    ));

    line(String::new());
    line("REGIONS  (grip per house: Creditor/Watch/Patronage/Ministry)".into());
    for r in &w.regions {
        let commons: Vec<String> = r
            .commons
            .iter()
            .map(|m| {
                if m.built {
                    format!("{:?} (health {})", m.kind, m.health)
                } else {
                    format!(
                        "{:?} (pledges {}/{})",
                        m.kind,
                        m.pledges.values().sum::<i64>(),
                        cfg.commons_pledges
                    )
                }
            })
            .collect();
        line(format!(
            "[{}] {} · grip {}/{}/{}/{} (avg {}) · compliance {} · commons: {}",
            r.id,
            r.name,
            r.grip[0],
            r.grip[1],
            r.grip[2],
            r.grip[3],
            r.avg_grip(),
            r.compliance,
            if commons.is_empty() {
                "none".into()
            } else {
                commons.join(", ")
            }
        ));
        let mut infl: Vec<(i64, CommunityId)> = r.influence.iter().map(|(&k, &v)| (v, k)).collect();
        infl.sort_by(|a, b| b.cmp(a));
        let infl: Vec<String> = infl
            .iter()
            .map(|(v, k)| {
                if *k == id {
                    format!("YOU {v}")
                } else {
                    format!("{} [{k}] {v}", w.communities[k].name)
                }
            })
            .collect();
        line(format!(
            "    influence: {}",
            if infl.is_empty() {
                "none".into()
            } else {
                infl.join(", ")
            }
        ));
        for i in &r.issues {
            let contrib: Vec<String> = i
                .contributions
                .iter()
                .map(|(k, v)| format!("{} {v}", w.communities[k].name))
                .collect();
            line(format!(
                "    issue #{} tier {} needs {:?} · progress {}/{}{}",
                i.id,
                i.tier,
                i.need,
                i.progress,
                i.required,
                if contrib.is_empty() {
                    String::new()
                } else {
                    format!(" · contributors: {}", contrib.join(", "))
                }
            ));
        }
    }

    line(String::new());
    line("COMMUNITIES".into());
    for o in w.communities.values() {
        let status = if o.shattered {
            "SHATTERED".to_string()
        } else if o.is_protected(w.day) {
            "protected".to_string()
        } else {
            String::new()
        };
        line(format!(
            "  [{}] {:<20} {:<26} people {:>4} · trust {:>4} · morale {:>4} {}",
            o.id,
            o.name,
            format!("{:?}", o.focus),
            o.res.people,
            o.res.trust,
            o.morale,
            status
        ));
    }

    if w.day > 0 {
        line(String::new());
        line(format!("YESTERDAY'S CHRONICLE (day {})", w.day));
        let text = fs::read_to_string(dir.join("chronicle").join(format!("day-{}.txt", w.day))).unwrap_or_default();
        for e in text.lines() {
            // Void orders are private feedback: only show your own.
            if e.contains("was void") && !e.starts_with(&format!("{}'s", c.name)) {
                continue;
            }
            line(format!("  • {e}"));
        }
    }

    let msgs: Vec<Message> = messages(dir)
        .into_iter()
        .filter(|m| m.day + 3 >= day && (m.to.is_none() || m.to == Some(id) || m.from == id))
        .collect();
    if !msgs.is_empty() {
        line(String::new());
        line("MESSAGES (last 3 days)".into());
        for m in msgs {
            let to = match m.to {
                None => "all".to_string(),
                Some(t) if t == id => "you".to_string(),
                Some(t) => w.communities[&t].name.clone(),
            };
            line(format!(
                "  day {} · {} → {}: {}",
                m.day, w.communities[&m.from].name, to, m.text
            ));
        }
    }

    line(String::new());
    line(rules(cfg));
    s
}

fn rules(cfg: &Config) -> String {
    format!(
        r#"ORDERS — submit a JSON array; the sum of turns must not exceed your turns. Unspent turns are banked.
  {{"Produce": {{"turns": 4}}}}                     supplies/credit/knowledge (Growers: +food, Mutualists: +credit, Archivists: +knowledge, Makers: +both)
  {{"Recruit": {{"region": 0, "turns": 4}}}}         +people, +3 influence/turn there (works anywhere); raises Exposure. Organisers recruit double
  {{"TackleIssue": {{"region": 0, "issue": 12, "turns": 4}}}}   progress = turns × (1 + people/10), ×2 if you have the needed focus. Needs presence
  {{"BuildCommons": {{"region": 0, "kind": "Mesh"}}}}  {bt} turns + {bs} supplies, {bc} credit, {bk} knowledge. {cp} pledges complete it (can be different communities). Mesh|Vault|Ledger
  {{"Maintain": {{"region": 0, "kind": "Mesh", "turns": 2}}}}   +50 health/turn; commons lose 60 health/day and go dark at 0
  {{"Campaign": {{"region": 0, "house": "Watch", "turns": 4}}}} lowers that house's grip; ×2 if your focus counters it; +1 trust/turn; raises Exposure. Creditor|Watch|Patronage|Ministry
  {{"Contest": {{"region": 0, "target": 5, "turns": 4}}}}       take a rival's influence there (not while either side is protected)
  {{"Poach": {{"target": 5, "turns": 3}}}}                      lure members away; only works if their morale < 450
  {{"LieLow": {{"turns": 3}}}}                                  -15 Exposure/turn (Wardens -30)

KEY RULES
  • Counters: Mutualists→Creditor, Weavers→Watch, Archivists→Patronage, Makers/Growers→Ministry.
  • Solved issues cut every house's grip by {ig}×tier and compliance in the region; rewards are split by contribution; joint solves give everyone bonus trust. A harder issue replaces it.
  • The Concord raids communities with high Exposure and presence in high-grip regions. Raids cost credit, people, trust or knowledge and morale. Mesh halves the Watch's reach; Ledger protects credit; Vault protects knowledge (in your home region). Wardens are harder to catch.
  • Raids and campaigns erode Concord legitimacy; low legitimacy makes recruiting easier and slows the Concord's recovery.
  • Grip creeps back up every day. Any conflict between communities raises grip in that region by {dr} (divide and rule).
  • Upkeep: members eat people/2 supplies per day; starvation drives members away. Morale under 250 makes members leave.
  • A community with no influence anywhere, or 2 or fewer people, is SHATTERED.
  • The parallel side WINS together if enough regions stay freed for {dd} consecutive days (the Accord). Otherwise the Concord wins at day {md}.
  • Talk to others with: ug-sim say --world DIR --as YOUR_ID --to ID|all --text "...""#,
        bt = BUILD_TURNS,
        bs = BUILD_COST.supplies,
        bc = BUILD_COST.credit,
        bk = BUILD_COST.knowledge,
        cp = cfg.commons_pledges,
        ig = cfg.issue_grip,
        dr = cfg.divide_and_rule,
        dd = cfg.accord_defence_days,
        md = cfg.max_days,
    )
}
