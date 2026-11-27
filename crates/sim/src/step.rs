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

use crate::{die, make_world, summary, Opts};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ug_engine::bots;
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
        "archive" => print!("{}", archive(&dir)),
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
    for m in preview(&w, id, &orders) {
        println!("  ⚠ {m}");
    }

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
    // Keep every community's orders (bots included) for scouts and the archive.
    fs::create_dir_all(&od).unwrap();
    for (id, list) in &orders {
        fs::write(od.join(format!("{id}.json")), serde_json::to_vec_pretty(list).unwrap()).unwrap();
    }
    // The secret log stays off the public record until the age ends.
    fs::create_dir_all(dir.join("sealed")).unwrap();
    fs::write(
        dir.join("sealed").join(format!("day-{day}.json")),
        serde_json::to_vec_pretty(&rep.secrets).unwrap(),
    )
    .unwrap();
    fs::create_dir_all(dir.join("chronicle")).unwrap();
    fs::write(
        dir.join("chronicle").join(format!("day-{day}.txt")),
        rep.events.join("\n") + "\n",
    )
    .unwrap();
    let pdir = dir.join("private").join(format!("day-{day}"));
    fs::create_dir_all(&pdir).unwrap();
    for (id, msg) in &rep.private {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(pdir.join(format!("{id}.txt")))
            .unwrap();
        writeln!(f, "{msg}").unwrap();
    }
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

fn delta(now: i64, before: i64) -> String {
    match now - before {
        0 => String::new(),
        d if d > 0 => format!(" (+{d})"),
        d => format!(" ({d})"),
    }
}

/// Supplies, credit, knowledge per Produce turn for this community.
fn produce_yield(c: &Community) -> (i64, i64, i64) {
    let (mut s, mut cr, mut k) = (3, 1, 1);
    if c.has(Focus::Growers) {
        s += 3;
    }
    if c.has(Focus::Makers) {
        s += 1;
        cr += 1;
    }
    if c.has(Focus::Mutualists) {
        cr += 2;
    }
    if c.has(Focus::Archivists) {
        k += 2;
    }
    let scale = 100 + c.res.people.min(200) * 3 / 4;
    (s * scale / 100, cr * scale / 100, k * scale / 100)
}

/// How many houses are likely to target this community today, and the cap
/// on successful raids. Mirrors the engine's targeting without the jitter.
fn raid_outlook(w: &World, id: CommunityId) -> (usize, i64) {
    let strength: i64 = w
        .communities
        .values()
        .filter(|c| !c.shattered)
        .map(|c| c.res.people + c.res.trust)
        .sum();
    let mut per_house = 1 + strength / w.config.attention_per_strength.max(1);
    let mut cap = w.config.raids_per_community;
    if w.accord_streak > 0 {
        per_house *= 2;
        cap *= 2;
    }
    let houses = House::ALL
        .iter()
        .filter(|h| {
            let mut ranked: Vec<(i64, CommunityId)> = w
                .communities
                .values()
                .filter(|c| !c.shattered && !c.is_protected(w.day))
                .map(|c| {
                    let reach: i64 = w
                        .regions
                        .iter()
                        .map(|r| r.influence_of(c.id) * r.grip[h.idx()] / 1000)
                        .sum();
                    (c.exposure * (reach + 1), c.id)
                })
                .collect();
            ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            ranked.iter().take(per_house as usize).any(|&(_, c)| c == id)
        })
        .count();
    (houses, cap)
}

fn morale_word(m: i64) -> &'static str {
    match m {
        0..=249 => "collapsing",
        250..=449 => "low",
        450..=699 => "fair",
        _ => "high",
    }
}

/// The opened archive: every day's secret log, checked against the seals
/// committed in the world while the age ran.
fn archive(dir: &Path) -> String {
    let w = load_world(dir);
    let mut out = String::new();
    if w.outcome.is_none() {
        return "The archive is sealed until the age ends.\n".into();
    }
    out.push_str(&format!(
        "ARCHIVE of the age (seed {}) — {:?}\n",
        w.config.seed,
        w.outcome.unwrap()
    ));
    let mut ok = 0;
    for (i, sealed) in w.sealed.iter().enumerate() {
        let day = i + 1;
        let secrets: Vec<String> = fs::read_to_string(dir.join("sealed").join(format!("day-{day}.json")))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let verified = seal(&secrets) == *sealed;
        ok += verified as usize;
        out.push_str(&format!(
            "\n── Day {day} · seal {} {}\n",
            &sealed[..12],
            if verified { "✓ matches" } else { "✗ DOES NOT MATCH" }
        ));
        for s in secrets {
            out.push_str(&format!("  {s}\n"));
        }
    }
    out.push_str(&format!("\n{ok} of {} daily seals verified.\n", w.sealed.len()));
    out
}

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
    let y = &c.yesterday;
    let started = w.day > 0;
    let d = |now: i64, before: i64| if started { delta(now, before) } else { String::new() };

    line(format!(
        "=== {} (id {}) · Day {} of {} · focus: {:?} · contribution score {} ===",
        c.name,
        c.id,
        day.min(cfg.max_days),
        cfg.max_days,
        c.focus,
        c.score
    ));
    if let Some(out) = w.outcome {
        line(format!("THE AGE IS OVER: {out:?}"));
        if !w.accord_authors.is_empty() {
            line(format!("Accord authors: {}", names(&w, &w.accord_authors)));
        }
        line("THE ARCHIVE IS OPEN — every secret of this age is now public:".into());
        for l in archive(dir)
            .lines()
            .filter(|l| l.contains("informed on") || l.contains("Patronage agent") || l.contains("scout is inside"))
        {
            line(format!("  {l}"));
        }
        line("(full record: ug-sim archive --world DIR)".into());
    }
    if c.shattered {
        line("Your community has been SHATTERED. You can no longer act.".into());
    }
    let allowance = setup::daily_allowance(cfg, c);
    let upkeep = c.res.people / cfg.upkeep_divisor.max(1);
    line(format!(
        "Turns available: {} (+{} per day, bank cap {})",
        c.turns,
        allowance,
        allowance * cfg.bank_multiplier
    ));
    line(format!(
        "People {}{} · Trust {} · Supplies {}{} · Credit {} · Knowledge {}",
        c.res.people,
        d(c.res.people, y.people),
        c.res.trust,
        c.res.supplies,
        d(c.res.supplies, y.supplies),
        c.res.credit,
        c.res.knowledge
    ));
    let days_food = if upkeep > 0 { c.res.supplies / upkeep } else { 99 };
    line(format!(
        "Food: members eat {upkeep}/day → {days_food} day(s) of food in store. Trading {} credit buys {} supplies.",
        c.res.credit,
        c.res.credit * cfg.trade_rate_pct / 100
    ));
    line(format!(
        "Exposure {}/1000{} · Morale {}/1000{} · {}",
        c.exposure,
        d(c.exposure, y.exposure),
        c.morale,
        d(c.morale, y.morale),
        if c.is_protected(w.day) {
            format!(
                "protected until day {} (no hostile actions either way)",
                c.protected_until + 1
            )
        } else {
            "not protected".into()
        }
    ));
    let (ys, yc, yk) = produce_yield(c);
    let campaign: Vec<String> = House::ALL
        .iter()
        .map(|h| {
            let base = if c.focus.iter().any(|&f| h.countered_by(f)) {
                8
            } else {
                4
            };
            let per = base * (100 + c.res.people.min(300) / 2) / 100 * cfg.campaign_grip_pct / 100;
            format!("{:?} -{per}", h)
        })
        .collect();
    line(format!(
        "Per turn: Produce → {ys} supplies, {yc} credit, {yk} knowledge · Issue progress {} (×2 if focus matches) · Campaign grip {} (focus bonus included; no presence needed) · Exposure: Recruit +8, Campaign +{}, LieLow -15 (Wardens halve/double), -10/day naturally",
        1 + c.res.people.min(200) / 10,
        campaign.join(", "),
        cfg.campaign_exposure
    ));
    if !c.shattered && !c.is_protected(w.day) {
        let (houses, cap) = raid_outlook(&w, id);
        let mut chance = c.exposure / 10;
        if c.has(Focus::Wardens) {
            chance = chance * 3 / 4;
        }
        line(format!(
            "Raid outlook: {houses} of 4 houses are likely to target you today; each attempt succeeds ~{chance}% (= exposure/10). At most {cap} successful raid(s) per day can hit you."
        ));
    }

    let mut warn = Vec::new();
    if days_food < 2 {
        warn.push("food runs out within 2 days — members will leave");
    }
    if c.morale < 300 {
        warn.push("morale is low — under 250 members start leaving (Gather restores it)");
    }
    if c.exposure > 600 {
        warn.push("exposure is high — the Concord is likely to raid you (LieLow lowers it)");
    }
    for wmsg in warn {
        line(format!("⚠ {wmsg}"));
    }

    let freed = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() < cfg.accord_grip_threshold)
        .count();
    let need = (cfg.accord_region_share * w.regions.len() as i64 + 999) / 1000;
    let clock = if freed as i64 >= need && w.outcome.is_none() {
        let left = cfg.accord_defence_days.saturating_sub(w.accord_streak);
        format!(
            " · RATIFICATION: held {}/{} days — if {need} regions are still freed at the end of day {}, the Accord is ratified (raids are doubled until then)",
            w.accord_streak,
            cfg.accord_defence_days,
            day + left.saturating_sub(1)
        )
    } else {
        format!(
            " · once {need} regions are freed they must stay freed for {} consecutive day-ends",
            cfg.accord_defence_days
        )
    };
    line(format!(
        "Concord legitimacy {}/1000 · Accord: {freed} of {} regions freed (a region is freed when its average grip < {}){clock}",
        w.concord.legitimacy,
        w.regions.len(),
        cfg.accord_grip_threshold,
    ));

    line(String::new());
    line("REGIONS  (grip per house: Creditor/Watch/Patronage/Ministry; grip recovers daily unless a campaign gave respite)".into());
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
        let avg = r.avg_grip();
        let status = if avg < cfg.accord_grip_threshold {
            "FREED".to_string()
        } else {
            format!("needs avg -{} to be freed", avg - cfg.accord_grip_threshold + 1)
        };
        let respite: Vec<String> = House::ALL
            .iter()
            .filter(|h| r.respite_until[h.idx()] > w.day)
            .map(|h| format!("{h:?}"))
            .collect();
        line(format!(
            "[{}] {} · grip {}/{}/{}/{} (avg {avg}, {status}) · compliance {} · commons: {}{}",
            r.id,
            r.name,
            r.grip[0],
            r.grip[1],
            r.grip[2],
            r.grip[3],
            r.compliance,
            if commons.is_empty() {
                "none".into()
            } else {
                commons.join(", ")
            },
            if respite.is_empty() {
                String::new()
            } else {
                format!(" · respite: {}", respite.join(", "))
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
                "    issue #{} tier {} needs {:?} · {}/{} ({} to go) · solving cuts all grip by {}{}{}",
                i.id,
                i.tier,
                i.need,
                i.progress,
                i.required,
                i.required - i.progress,
                cfg.issue_grip * i.tier,
                if c.has(i.need) { " · YOUR FOCUS" } else { "" },
                if contrib.is_empty() {
                    String::new()
                } else {
                    format!(" · contributors: {}", contrib.join(", "))
                }
            ));
        }
    }

    let mine: Vec<&Pact> = w
        .pacts
        .iter()
        .filter(|p| p.involves(id) && matches!(p.status, PactStatus::Active | PactStatus::Proposed))
        .collect();
    line(String::new());
    line("YOUR PACTS".into());
    if mine.is_empty() {
        line("  none".into());
    }
    for p in mine {
        let other = p.other(id);
        let oname = &w.communities[&other].name;
        let text = match p.status {
            PactStatus::Active => format!(
                "#{} {:?} with {} [{}] · bond {} each · runs through day {} · breaking it (or attacking/poaching them) forfeits your bond to them, costs 1/4 of your trust and marks you a betrayer",
                p.id,
                p.kind,
                oname,
                other,
                p.bond,
                p.until_day + 1
            ),
            _ if p.b == id => format!(
                "#{} OFFER from {} [{}]: {}-day {:?}, bond {} each — AcceptPact today or it lapses",
                p.id, oname, other, p.days, p.kind, p.bond
            ),
            _ => format!(
                "#{} your offer to {} [{}]: {}-day {:?}, bond {} (locked) — waiting for acceptance",
                p.id, oname, other, p.days, p.kind, p.bond
            ),
        };
        line(format!("  {text}"));
    }
    let others: Vec<String> = w
        .pacts
        .iter()
        .filter(|p| !p.involves(id) && p.status == PactStatus::Active)
        .map(|p| {
            format!(
                "{} ↔ {} ({:?})",
                w.communities[&p.a].name, w.communities[&p.b].name, p.kind
            )
        })
        .collect();
    if !others.is_empty() {
        line(format!("  Other active pacts: {}", others.join(", ")));
    }

    line(String::new());
    line("COMMUNITIES (by contribution score)".into());
    let mut all: Vec<&Community> = w.communities.values().collect();
    all.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    let over = w.outcome.is_some();
    for o in all {
        let status = if o.shattered {
            "SHATTERED"
        } else if o.is_protected(w.day) {
            "protected"
        } else {
            ""
        };
        let marks = if o.betrayals > 0 {
            format!(" · BETRAYED {} time(s)", o.betrayals)
        } else {
            String::new()
        };
        let detail = if over || w.sees(id, o.id) {
            format!(
                "people {:>4} · trust {:>4} · morale {:>4} · exposure {:>4}",
                o.res.people, o.res.trust, o.morale, o.exposure
            )
        } else {
            format!(
                "people ~{:<4} · trust ~{:<4} · morale {} (rough — ally or scout them for exact figures)",
                (o.res.people + 5) / 10 * 10,
                (o.res.trust + 5) / 10 * 10,
                morale_word(o.morale)
            )
        };
        line(format!(
            "  [{}] {:<20} {:<26} score {:>4} · {detail}{marks} {status}",
            o.id,
            o.name,
            format!("{:?}", o.focus),
            o.score,
        ));
    }

    let posts: Vec<&ScoutPost> = w.scouts.iter().filter(|s| s.owner == id).collect();
    if !posts.is_empty() {
        line(String::new());
        line("INTELLIGENCE (your scouts)".into());
        for post in posts {
            let t = &w.communities[&post.target];
            line(format!(
                "  Inside {} [{}] until day {}: supplies {}, credit {}, knowledge {}, turns banked {}, morale {}, exposure {}",
                t.name,
                t.id,
                post.until_day + 1,
                t.res.supplies,
                t.res.credit,
                t.res.knowledge,
                t.turns,
                t.morale,
                t.exposure
            ));
            if started {
                let orders = fs::read_to_string(orders_dir(dir, w.day).join(format!("{}.json", t.id)))
                    .ok()
                    .and_then(|s| serde_json::from_str::<Vec<Order>>(&s).ok())
                    .unwrap_or_default();
                line(format!(
                    "    their orders yesterday: {}",
                    serde_json::to_string(&orders).unwrap()
                ));
            }
        }
    }

    if started {
        line(String::new());
        line(format!("YESTERDAY'S CHRONICLE (day {})", w.day));
        let text = fs::read_to_string(dir.join("chronicle").join(format!("day-{}.txt", w.day))).unwrap_or_default();
        for e in text.lines() {
            line(format!("  • {e}"));
        }
        let private = fs::read_to_string(
            dir.join("private")
                .join(format!("day-{}", w.day))
                .join(format!("{id}.txt")),
        )
        .unwrap_or_default();
        if !private.is_empty() {
            line("FOR YOUR EYES ONLY".into());
            for e in private.lines() {
                line(format!("  • {e}"));
            }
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

pub(crate) fn rules(cfg: &Config) -> String {
    format!(
        r#"ORDERS — submit a JSON array; the sum of turns must not exceed your turns. Unspent turns are banked. Orders apply in this order: produce, trade, aid, gather, lie low, recruit, issues, commons, campaigns, conflict; then the Concord acts, then upkeep.
  {{"Produce": {{"turns": 4}}}}                          see "Per turn" above for your yields; more members → higher yields
  {{"Trade": {{"credit": 30}}}}                           1 turn: credit → supplies at {tr}% ({tl}% with a Ledger in your home region)
  {{"Aid": {{"target": 5, "supplies": 20, "credit": 0, "knowledge": 0}}}}   1 turn: gift resources; private; earns trust + score; recipient +20 morale. Envoys: gift arrives +25%, double recognition
  {{"Gather": {{"turns": 2}}}}                            +{gm} morale per turn, costs {gs} supplies per turn
  {{"Recruit": {{"region": 0, "turns": 4}}}}               +people and +3 influence/turn there (works anywhere; counts as presence for your later orders today); raises Exposure. Organisers recruit double
  {{"TackleIssue": {{"region": 0, "issue": 12, "turns": 4, "knowledge": 10}}}}   progress per turn as above; each knowledge spent adds {kp} progress. Needs presence
  {{"BuildCommons": {{"region": 0, "kind": "Mesh"}}}}     {bt} turns + {bs} supplies, {bc} credit, {bk} knowledge. {cp} pledges complete it (can be different communities). Mesh: -20 exposure/day for everyone present in the region and halves the Watch's raids on communities based there. Ledger: raids freeze 1/3 as much credit, trade +50%. Vault: Ministry seizes 1/3 as much knowledge
  {{"Maintain": {{"region": 0, "kind": "Mesh", "turns": 2}}}}   +50 health/turn; commons lose 60 health/day and go dark at 0
  {{"Campaign": {{"region": 0, "house": "Watch", "turns": 4}}}} lowers that house's grip (see "Per turn"), lowers compliance, and stops that house's grip recovering there for {rd} days; +1 trust/turn; raises Exposure
  {{"Contest": {{"region": 0, "target": 5, "turns": 4}}}}       take a rival's influence there (not while either side is protected)
  {{"Poach": {{"target": 5, "turns": 3}}}}                      lure members away; only works if their morale < {pt}
  {{"LieLow": {{"turns": 3}}}}                                  -15 Exposure/turn (Wardens -30)
  {{"ProposePact": {{"target": 5, "kind": "Truce", "bond": 15, "days": 10}}}}   1 turn; your bond (credit) is locked now, returned if they don't accept by the end of the next day. Truce|Alliance, 3–30 days
  {{"AcceptPact": {{"pact": 3}}}}                                1 turn; locks your bond; the pact starts today
  {{"BreakPact": {{"pact": 3}}}}                                 1 turn; openly break it (counts as betrayal)
  {{"Scout": {{"target": 5, "turns": 3}}}}                       plant an observer: odds 40% + 10%/turn (max 90%, -25% vs Wardens). For {sd} days you see their exact state and their previous day's orders. Each day a scout may be caught ({sc}%, more vs Wardens or a Mesh) — a public scandal: -10% trust and divide-and-rule in their home region
  {{"Inform": {{"target": 5}}}}                                  1 turn; secretly sell them out to the Concord: their exposure +{ie}, you get {ir} credit (more if the Patronage offered you a bribe for that target). {icp}% chance you're caught (+20% vs Wardens; certain if they have a scout inside you) → public betrayal mark, -1/3 trust, breaks any pact with them

KEY RULES
  • Counters (double campaign effect): Mutualists→Creditor, Weavers→Watch, Archivists→Patronage, Makers/Growers→Ministry.
  • Solved issues cut every house's grip by {ig}×tier and lower compliance; rewards (trust, people, influence, +30 morale) are split by contribution; joint solves give bonus trust. A harder issue (tier+1) replaces it, a new tier-1 issue fills empty slots.
  • Exposure rises with recruiting, campaigning, conflict and solving issues; it falls 10/day (30 if you have presence where a Mesh runs) and with LieLow.
  • Morale: +15/day while fed (up to 800), +30 per solved issue, +20 when aided, Gather. Falls with raids (-30), starvation (-60), being contested (-20). Under 250 members leave.
  • The Concord raids communities with high Exposure and presence in high-grip regions; more raids as the parallel side grows, double during Accord ratification. Mesh halves the Watch's reach; Ledger protects credit; Vault protects knowledge (in your home region). Wardens are harder to catch.
  • Raids and campaigns erode Concord legitimacy; low legitimacy makes recruiting easier and slows the Concord's recovery.
  • Any conflict between communities raises all grip in that region by {dr} (divide and rule).
  • Pacts: a Truce forbids Contest/Poach between the parties. An Alliance also lets each side act (tackle, build, maintain) in regions where the other has presence, and allies with presence in a region add to your defence there. Kept pacts return both bonds and +5 trust each. Breaking one — openly or by attacking/poaching your partner — gives your bond to them, costs 1/4 of your trust and a permanent public betrayal mark; but a betrayal attack doubles your force and ignores siege rallies and allied defence.
  • Fog of war: you see other communities' people, trust and morale only roughly, unless they are your allies or you have a scout inside. Scores, influence, pacts and betrayal marks are public.
  • The Patronage sometimes secretly offers someone a bribe to inform on the current score leader (you'd see it in your private feed).
  • Fear: exposure above {ft} erodes morale every day. Poach works when the target's morale is below {pt}.
  • Every day's secrets (aid, informing, scouting, bribes, private messages) are sealed on the record as a hash. When the age ends THE ARCHIVE OPENS: everything becomes public and verifiable. You can hide during the age, not from history.
  • Accord authors (top 3 by score at ratification) write the founding rules of the next age and enter the permanent hall of fame.
  • Sieges: each extra attack on the same community in the same region on the same day faces +50% defence.
  • A community with no influence anywhere, or 2 or fewer people, is SHATTERED.
  • Contribution score = grip removed: solved issues (the grip cut, split by contribution share), campaigns (grip actually removed), +{cs} per commons pledge, aid (value/15, Envoys value/8). If the Accord is ratified, the top 3 become its authors and shape the next age.
  • The parallel side WINS together if enough regions stay freed for {dd} consecutive days (the Accord). Otherwise the Concord wins at day {md}.
  • Talk to others with: ug-sim say --world DIR --as YOUR_ID --to ID|all --text "...""#,
        cs = cfg.commons_score,
        sd = cfg.scout_days,
        sc = cfg.scout_catch_pct,
        ie = cfg.inform_exposure,
        ir = cfg.inform_reward,
        icp = cfg.inform_catch_pct,
        ft = cfg.fear_threshold,
        pt = cfg.poach_threshold,
        tr = cfg.trade_rate_pct,
        tl = cfg.trade_rate_pct * 3 / 2,
        gm = cfg.gather_morale,
        gs = cfg.gather_supplies,
        kp = cfg.knowledge_progress,
        rd = cfg.campaign_respite_days,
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
