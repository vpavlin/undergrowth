//! Test-flight client: play a networked age from the command line (for people
//! and AI agents). Same protocol and engine as the Basecamp app.
//!
//!   ug-sim tf key     --id FILE
//!   ug-sim tf join    --world URL --id FILE --name NAME --focus Growers,Envoys
//!   ug-sim tf brief   --world URL --id FILE [--rules] [--all | --short]   (also reveals yesterday's orders when due)
//!   ug-sim tf orders  --world URL --id FILE --orders FILE|-   (set and seal today's orders)
//!   ug-sim tf say     --world URL --id FILE [--to NAME] --text "..."
//!   ug-sim tf wait    --world URL --id FILE [--timeout S]     (until the phase changes; reveals when due)
//!   ug-sim tf talk    --world URL --id FILE [--n 40] [--find WORD]   (the table's talk, newest first)
//!   ug-sim tf house   --world URL --id FILE              (a Concord seat's brief; seal with `orders`)
//!   ug-sim tf status  --world URL
//!   ug-sim tf vote    --world URL --id FILE --set days=30,regions=6   (Accord authors, after the age)
//!   ug-sim tf next    --world URL [--id FILE] [--show]   (the next age's address; publishes it if needed)
//!   ug-sim tf age-new --world URL --name NAME [--catalog issues.json --days N --day-secs S --reveal-secs S --start-in S --npcs N --regions N --seed N --max-players N --no-table-scale --succession BREAK_SECS --hold-days N --no-balance --no-map --min-players N --concord SEATS.json]

use crate::die;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ug_engine::net::*;
use ug_engine::protocol::{fold, Body};
use ug_engine::*;

struct Args(BTreeMap<String, String>);

impl Args {
    fn parse(it: impl Iterator<Item = String>) -> Args {
        let mut m = BTreeMap::new();
        let mut it = it.peekable();
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                let v = if it.peek().is_some_and(|n| !n.starts_with("--")) {
                    it.next().unwrap()
                } else {
                    "true".into()
                };
                m.insert(k.to_string(), v);
            }
        }
        Args(m)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    fn need(&self, k: &str) -> &str {
        self.get(k).unwrap_or_else(|| die(&format!("--{k} is required")))
    }
    fn num(&self, k: &str) -> Option<u64> {
        self.get(k)
            .map(|v| v.parse().unwrap_or_else(|_| die(&format!("--{k} must be a number"))))
    }
}

fn state_path(id: &str) -> PathBuf {
    PathBuf::from(format!("{id}.state.json"))
}

fn session(a: &Args) -> Net<Box<dyn WorldLog + Send>> {
    let world = a.need("world");
    let id = a.need("id");
    let mut net = Net::open(open_source(world), read_identity(&PathBuf::from(id)), world).unwrap_or_else(|e| die(&e));
    if let Some(st) = std::fs::read_to_string(state_path(id))
        .ok()
        .and_then(|s| serde_json::from_str::<NetState>(&s).ok())
    {
        if st.source == world {
            net.state = st;
        }
    }
    let invite = a.get("invite").map(String::from).or_else(|| net.state.invite.clone());
    net.set_invite(invite);
    // Timelocked seals over drand's public HTTP API (UNDERGROWTH_NO_DRAND=1 turns it off): seal
    // with a timelock, and reveal anyone's timelocked seal once its round has passed.
    if std::env::var("UNDERGROWTH_NO_DRAND").map_or(true, |v| v != "1") {
        net.timelock = Some(Box::new(crate::drand_http::HttpDrand));
    }
    net
}

fn save(a: &Args, net: &Net<Box<dyn WorldLog + Send>>) {
    ug_engine::net::write_private(
        &state_path(a.need("id")),
        &serde_json::to_vec_pretty(&net.state).unwrap(),
    );
}

pub fn main(args: Vec<String>) {
    let mut it = args.into_iter();
    let cmd = it
        .next()
        .unwrap_or_else(|| die("tf needs a command: key, join, brief, orders, say, keepers, wait, status, age-new"));
    let a = Args::parse(it);
    match cmd.as_str() {
        "service-key" => {
            // The entry an age config needs to list this identity as a reveal service (ADR-0031).
            let id = read_identity(&PathBuf::from(a.need("id")));
            let svc = json!({
                "name": a.get("name").unwrap_or("Reveal service"),
                "key": id.public_key(),
                "enc": ug_engine::protocol::enc_public_hex(&ug_engine::protocol::service_enc_key(&id.secret_bytes())),
            });
            println!("{svc}");
        }
        "reveal-service" => {
            // Run a reveal service: reveal every seal that names this identity as a keeper, in each
            // reveal window, for as long as it runs. The identity must be listed in the age.
            let mut net = session(&a);
            println!(
                "Reveal service for {} — key {}",
                a.need("world"),
                net.identity.fingerprint()
            );
            loop {
                let _ = net.refresh(Duration::ZERO);
                match net.tick() {
                    Ok(_) => {}
                    Err(e) => eprintln!("({e})"),
                }
                save(&a, &net);
                if net.snapshot()["net"]["phase"] == "over" {
                    println!("The age is over.");
                    return;
                }
                std::thread::sleep(Duration::from_secs(a.num("every").unwrap_or(10)));
            }
        }
        "talk" => {
            // Read the table's talk: --n messages (default 40), --find WORD to search.
            let mut net = session(&a);
            let _ = net.tick();
            let snap = net.snapshot();
            let n = a.num("n").unwrap_or(40) as usize;
            let find = a.get("find").map(|f| f.to_lowercase());
            let mut shown = 0;
            for m in snap["said"].as_array().into_iter().flatten() {
                let text = s(&m["text"]);
                if find.as_ref().is_some_and(|f| !text.to_lowercase().contains(f) && !s(&m["from"]).to_lowercase().contains(f)) {
                    continue;
                }
                println!(
                    "{}{}{}: {}",
                    if m["private"] == true { "🔒 " } else if m["mention"] == true { "@ " } else { "" },
                    s(&m["from"]),
                    if m["to"].is_null() { String::new() } else { format!(" → {}", s(&m["to"])) },
                    text
                );
                shown += 1;
                if shown >= n {
                    break;
                }
            }
            if shown == 0 {
                println!("(no talk{})", if find.is_some() { " matching that" } else { "" });
            }
            save(&a, &net);
        }
        "house" => {
            // rules-9: the brief for a Concord seat (reveals yesterday's plan when due).
            let mut net = session(&a);
            match net.house_brief() {
                Ok(t) => print!("{t}"),
                Err(e) => die(&e),
            }
            save(&a, &net);
        }
        "key" => {
            let id = read_identity(&PathBuf::from(a.need("id")));
            println!("public key  {}\nfingerprint {}", id.public_key(), id.fingerprint());
        }
        "age-new" => {
            let world = a.need("world");
            let log = open_source(world);
            let now = log.now_slot().or_else(|_| Ok::<u64, String>(unix_now())).unwrap();
            let spec = json!({
                "name": a.get("name").unwrap_or("Test flight"),
                "days": a.num("days").unwrap_or(30), "day_secs": a.num("day-secs").unwrap_or(600),
                "reveal_secs": a.num("reveal-secs").unwrap_or(120), "npcs": a.num("npcs").unwrap_or(4),
                "regions": a.num("regions").unwrap_or(6), "seed": a.num("seed").unwrap_or(now),
                "max_players": a.num("max-players").unwrap_or(64),
                "table_scale": a.get("no-table-scale").is_none(),
                "balance": a.get("no-balance").is_none(),
                "map": a.get("no-map").is_none(),
                "min_players": a.num("min-players"),
                // rules-9: Concord seats from a JSON file [{"house":"Watch","key":"<hex>"}, …]
                "concord_seats": a.get("concord").map(|f| serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap_or_else(|_| die(&format!("cannot read {f}")))).unwrap_or_else(|e| die(&format!("concord: {e}")))),
                "hold_days": a.num("hold-days"),
                // rules-11 (ADR-0043): the Concord's states of emergency (needs --concord).
                "emergencies": a.get("emergencies").is_some(),
                // rules-12 (ADR-0042): issue trees — "--issue-tree" (built-in) or "--issue-tree FILE".
                "issue_tree": match a.get("issue-tree") {
                    None => Value::Null,
                    Some("") | Some("true") => json!(true),
                    Some(f) => serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap_or_else(|_| die(&format!("cannot read {f}")))).unwrap_or_else(|e| die(&format!("issue tree: {e}"))),
                },
                "succession": a.num("succession").map(|b| json!({"break_secs": b, "name": a.get("name").unwrap_or("Test flight")})),
                "start_at": now + a.num("start-in").unwrap_or(0),
                "reveal_services": a.get("reveal-service").map(|f| {
                    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap_or_else(|_| die(&format!("cannot read {f}")))).unwrap_or_else(|e| die(&format!("reveal service: {e}")));
                    if v.is_array() { v } else { json!([v]) }
                }),
                "catalog": a.get("catalog").map(|f| serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap_or_else(|_| die(&format!("cannot read {f}")))).unwrap_or_else(|e| die(&format!("catalog: {e}")))),
            });
            let age = age_from_spec(&spec, now).unwrap_or_else(|e| die(&e));
            let r = if world.starts_with("http") {
                HttpLog::new(world).publish_age(&age)
            } else {
                DirLog::new(world).publish_age(&age)
            };
            r.unwrap_or_else(|e| die(&e));
            println!("Age \"{}\" published at {world}\nworld id {}\nstarts at slot {} ({}s from now), {} days of {}s (reveal window {}s)",
                age.name, age.world_id(), age.start_slot, age.start_slot.saturating_sub(now), age.config.max_days, age.day_slots, age.reveal_slots);
        }
        "vote" => {
            // ADR-0030: --set days=30,regions=6 (Accord authors, first half of the break).
            let mut net = session(&a);
            let amend: std::collections::BTreeMap<String, i64> = a
                .need("set")
                .split(',')
                .filter(|kv| !kv.trim().is_empty())
                .map(|kv| {
                    let (k, v) = kv.split_once('=').unwrap_or_else(|| die("--set key=value,key=value"));
                    (k.trim().to_string(), v.trim().parse().unwrap_or_else(|_| die(&format!("{k}: not a number"))))
                })
                .collect();
            net.vote(amend).unwrap_or_else(|e| die(&e));
            save(&a, &net);
            println!("Vote cast. You can change it until voting closes.");
        }
        "next" => {
            // ADR-0030: the next age — publish it if nobody has yet, and print its address.
            // Works without --id (a throwaway identity: publishing needs no player).
            let net = if a.get("id").is_some() {
                session(&a)
            } else {
                let world = a.need("world");
                Net::open(open_source(world), Identity::new(), world).unwrap_or_else(|e| die(&e))
            };
            let info = net.succession_info();
            if info.is_null() {
                die("This age has no succession rule.");
            }
            if info["over"] != true {
                die("The age isn't over yet.");
            }
            if info["final"] != true {
                println!(
                    "Voting on \"{}\" closes in {}s; it starts in {}s. Tally so far: {}",
                    s(&info["next_name"]), info["seconds_to_close"], info["seconds_to_start"], info["tally"]
                );
                println!(
                    "{}",
                    if info["can_vote"] == true {
                        "You are an Accord author: vote with `ug-sim tf vote --set days=20,regions=10,…` (keys below)."
                    } else {
                        "Only the Accord's authors vote; you can't. Run `tf next` again after voting closes to publish and join the next age."
                    }
                );
                if info["can_vote"] == true {
                    for m in info["menu"].as_array().into_iter().flatten() {
                        println!("  {} ({}–{}): {}", s(&m["key"]), m["min"], m["max"], s(&m["what"]));
                    }
                }
                return;
            }
            if a.get("show").is_some() {
                // Print the next age's config (to compare clients) without publishing it.
                if let Ok(Some((n, addr))) = net.next_age() {
                    println!("{addr}\nworld id {}\n{}", n.world_id(), serde_json::to_string_pretty(&n).unwrap());
                }
                return;
            }
            let addr = net.publish_next().unwrap_or_else(|e| die(&e));
            println!("{}\n{addr}\nstarts in {}s — join with: ug-sim tf join --world {addr} --id <your key> --name … --focus …", s(&info["next_name"]), info["seconds_to_start"]);
        }
        "join" => {
            let mut net = session(&a);
            let focus: Vec<Focus> = a
                .need("focus")
                .split(',')
                .map(|f| serde_json::from_value(json!(f.trim())).unwrap_or_else(|_| die(&format!("unknown focus {f}"))))
                .collect();
            net.join(a.need("name"), focus).unwrap_or_else(|e| die(&e));
            save(&a, &net);
            println!("Joined. You enter the world at the next day boundary (or at the start, if it hasn't started).");
        }
        "say" => {
            let mut net = session(&a);
            // --to NAME[,NAME...]: privately to one player or a group (rules-2 ages).
            let snap = net.snapshot();
            let key_of = |t: &str| -> String {
                snap["net"]["players"]
                    .as_array()
                    .and_then(|ps| {
                        ps.iter()
                            .find(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(t)))
                    })
                    .and_then(|p| p["key"].as_str().map(String::from))
                    .unwrap_or_else(|| die(&format!("no player named {t}")))
            };
            let to: Vec<String> = a
                .get("to")
                .filter(|t| *t != "all")
                .map(|t| {
                    t.split(',')
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(key_of)
                        .collect()
                })
                .unwrap_or_default();
            // --region ID: the region's channel (everyone with presence there); --group ID: a lasting group.
            let region = a.get("region").map(|r| r.parse::<u32>().unwrap_or_else(|_| die("--region needs a region id")));
            net.say_in(to, a.get("group"), region, a.need("text")).unwrap_or_else(|e| die(&e));
            println!("Said.");
        }
        "orders" => {
            let mut net = session(&a);
            let _ = net.tick();
            let raw = match a.get("orders") {
                None | Some("-") => std::io::read_to_string(std::io::stdin()).unwrap(),
                Some(p) => std::fs::read_to_string(p).unwrap_or_else(|_| die(&format!("cannot read {p}"))),
            };
            let orders: Vec<Order> =
                serde_json::from_str(&raw).unwrap_or_else(|e| die(&format!("orders must be a JSON array: {e}")));
            net.set_orders(orders)
                .unwrap_or_else(|e| die(&format!("NOTHING WAS SEALED — {e} Fix the orders and run `tf orders` again.")));
            let sealed = net
                .request_seal()
                .unwrap_or_else(|e| die(&format!("NOTHING WAS SEALED — {e}")));
            save(&a, &net);
            let snap = net.snapshot();
            match sealed {
                Some(day) => println!("Sealed orders for day {} ({} turn{}). You can re-seal until the window closes; your client reveals them automatically when you next run brief/wait/orders in the reveal window.", day + 1, snap["pending_turns"], if snap["pending_turns"] == 1 { "" } else { "s" }),
                None => println!("Orders saved ({} turn{}), but the order window isn't open yet. They are sealed as soon as it opens — run `tf wait` (or brief) then so your client does it.", snap["pending_turns"], if snap["pending_turns"] == 1 { "" } else { "s" }),
            }
            for m in snap["check"].as_array().into_iter().flatten() {
                println!("  ⚠ {}", m.as_str().unwrap_or(""));
            }
        }
        "brief" => {
            let mut net = session(&a);
            if let Ok(Some(d)) = net.tick() {
                println!("(revealed your orders for day {})", d + 1);
            }
            if let Ok(Some(d)) = net.auto_seal() {
                println!("(sealed your saved orders for day {})", d + 1);
            }
            save(&a, &net);
            let cfg = net.log.age().map(|a| a.config).unwrap_or_default();
            print!("{}", render(&net.snapshot(), a.get("rules").is_some().then_some(&cfg), a.get("all").is_some(), a.get("short").is_some()));
            // You've now seen the talk and mentions: don't warn about the same ones again.
            let _ = net.mark_read();
            save(&a, &net);
        }
        "keepers" => {
            let mut net = session(&a);
            if let Some(names) = a.get("set") {
                let snap = net.snapshot();
                let players = snap["net"]["players"].as_array().cloned().unwrap_or_default();
                let keys: Vec<String> = names
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty() && *n != "none")
                    .map(|n| {
                        players
                            .iter()
                            .find(|p| p["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n)))
                            .and_then(|p| p["key"].as_str().map(String::from))
                            .unwrap_or_else(|| die(&format!("no player named {n}")))
                    })
                    .collect();
                net.set_keepers(keys).unwrap_or_else(|e| die(&e));
                save(&a, &net);
            }
            let snap = net.snapshot();
            let names = |v: &Value| {
                v.as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| x["name"].as_str().or(x.as_str()).unwrap_or("").to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            println!(
                "Your keepers (reveal your orders if you're offline): {}",
                or_none(names(&snap["net"]["keepers"]))
            );
            println!("You keep the seals of: {}", or_none(names(&snap["net"]["wards"])));
            println!("Keepers take effect from your next seal. Run brief/wait in the reveal window so your client reveals for your wards.");
        }
        "turns" => {
            // Replay an age and add up where the players' turns went, by purpose, by issue tier,
            // and by how close the region was to being freed (avg grip before the day). Read-only.
            let log = open_source(a.need("world"));
            let age = log.age().unwrap_or_else(|e| die(&e));
            let entries = log.read().unwrap_or_else(|e| die(&e));
            let now = log.now_slot().unwrap_or_else(|e| die(&e));
            let last = fold(&age, &entries, now);
            let thr = last.world.config.accord_grip_threshold;
            let band = |g: i64| if g < thr { "freed" } else if g < thr + 100 { "near(<+100)" } else if g < thr + 250 { "mid(<+250)" } else { "far" };
            let mut cat: BTreeMap<String, i64> = BTreeMap::new();
            let mut halves: [BTreeMap<String, i64>; 2] = [BTreeMap::new(), BTreeMap::new()];
            let mut free_by_day: Vec<usize> = Vec::new();
            let days = last.world.day;
            for d in 0..days {
                let before = if d == 0 { age.base_world() } else { fold(&age, &entries, age.fold_slot(d - 1)).world };
                free_by_day.push(before.regions.iter().filter(|r| r.avg_grip() < thr).count());
                for key in last.players.keys() {
                    let Some(orders) = ug_engine::protocol::opened_orders(&age, &entries, key, d) else { continue };
                    for o in &orders {
                        let t = o.turn_cost();
                        let label = match o {
                            Order::TackleIssue { region, issue, .. } => {
                                let r = before.regions.get(*region as usize);
                                let tier = r.and_then(|r| r.issues.iter().find(|i| i.id == *issue)).map(|i| i.tier).unwrap_or(0);
                                format!("tackle T{tier} · {}", r.map_or("?", |r| band(r.avg_grip())))
                            }
                            Order::Campaign { region, .. } => format!("campaign · {}", before.regions.get(*region as usize).map_or("?", |r| band(r.avg_grip()))),
                            Order::Recruit { .. } => "recruit".into(),
                            Order::Produce { .. } | Order::Gather { .. } | Order::Trade { .. } => "produce/gather/trade".into(),
                            Order::Keep { key, .. } if key.is_empty() => "tend".into(),
                            Order::Keep { .. } => "keep (per issue)".into(),
                            Order::BuildCommons { .. } | Order::Maintain { .. } => "commons".into(),
                            Order::LieLow { .. } => "lie low".into(),
                            _ => "other".into(),
                        };
                        *cat.entry(label.clone()).or_insert(0) += t;
                        *halves[if d < days / 2 { 0 } else { 1 }].entry(label).or_insert(0) += t;
                    }
                }
            }
            let total: i64 = cat.values().sum::<i64>().max(1);
            println!("{} · {} days · players' turns {total}", age.name, days);
            println!("free regions before each day: {:?}", free_by_day);
            let h0: i64 = halves[0].values().sum::<i64>().max(1);
            let h1: i64 = halves[1].values().sum::<i64>().max(1);
            println!("{:<34} {:>6} {:>6}   1st half  2nd half", "where the turns went", "turns", "share");
            for (k, v) in &cat {
                println!("{:<34} {:>6} {:>5.1}%   {:>6.1}%  {:>6.1}%", k, v, *v as f64 * 100.0 / total as f64,
                    *halves[0].get(k).unwrap_or(&0) as f64 * 100.0 / h0 as f64, *halves[1].get(k).unwrap_or(&0) as f64 * 100.0 / h1 as f64);
            }
        }
        "world-id" => {
            // The full world id (sha256 of the age config) of --world.
            let log = open_source(a.need("world"));
            println!("{}", log.age().unwrap_or_else(|e| die(&e)).world_id());
        }
        "lez-create" => {
            // Create the age's account on LEZ (once, by its creator): --world lez:<world file>.
            let w = a.need("world");
            let path = w.strip_prefix("lez:").unwrap_or_else(|| die("--world must be lez:<world file>"));
            let log = ug_engine::lez::LezLog::open(path).unwrap_or_else(|e| die(&e));
            let tx = log.create_age().unwrap_or_else(|e| die(&e));
            println!("Age created on LEZ (tx {tx}).");
            // The age config on Logos Storage, its CID announced on LEZ (signed for this world):
            // clients that know only the world id find, fetch and check it. --id signs the AgeRef.
            if let (Some(file), Some(id)) = (a.get("age"), a.get("id")) {
                use ug_engine::net::WorldLog;
                let bytes = std::fs::read(file).unwrap_or_else(|e| die(&format!("{file}: {e}")));
                let age = log.age().unwrap_or_else(|e| die(&e));
                let cid = log.upload_age(&bytes).unwrap_or_else(|e| die(&e));
                let me = read_identity(&PathBuf::from(id));
                let e = ug_engine::protocol::sign(&age.world_id(), Body::AgeRef { cid: cid.clone() }, &me.secret_bytes());
                log.append(&e).unwrap_or_else(|e| die(&e));
                println!("age.json on Logos Storage as {cid}; AgeRef posted on LEZ.");
            }
            // --relay URL: publish the players' world file on Logos Storage; its CID is the address.
            if let Some(relay) = a.get("relay") {
                let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default()).unwrap_or_default();
                let mut w = serde_json::json!({"relay": relay});
                for k in ["world", "program", "selector", "sequencer", "indexer", "storage"] {
                    w[k] = cfg[k].clone();
                }
                if w["world"].is_null() {
                    use ug_engine::net::WorldLog;
                    w["world"] = serde_json::json!(log.age().unwrap_or_else(|e| die(&e)).world_id());
                }
                let cid = log.upload(serde_json::to_string_pretty(&w).unwrap().as_bytes(), "world.json").unwrap_or_else(|e| die(&e));
                println!("World address (share this): lez:{cid}");
            }
        }
        "inspect" => {
            // Replay a world day by day and show one community: what it sealed and revealed,
            // its turns and key resources after each day. Read-only; needs no key.
            let log = open_source(a.need("world"));
            let age = log.age().unwrap_or_else(|e| die(&e));
            let entries = log.read().unwrap_or_else(|e| die(&e));
            let now = log.now_slot().unwrap_or_else(|e| die(&e));
            let name = a.need("name").to_lowercase();
            let last = fold(&age, &entries, now);
            let (key, id) = last
                .players
                .iter()
                .find(|(_, id)| last.world.communities[*id].name.to_lowercase() == name)
                .map(|(k, id)| (k.clone(), *id))
                .unwrap_or_else(|| die(&format!("no player named {name}")));
            println!(
                "{} · {} (id {id}) · key {}",
                age.name,
                last.world.communities[&id].name,
                &key[..12]
            );
            println!(
                "regions at the end (grip Creditor/Watch/Patronage/Ministry · avg · freed below {}):",
                last.world.config.accord_grip_threshold
            );
            for r in &last.world.regions {
                println!(
                    "  {:<14} {:>4}/{:>4}/{:>4}/{:>4} · avg {:>4}",
                    r.name,
                    r.grip[0],
                    r.grip[1],
                    r.grip[2],
                    r.grip[3],
                    r.avg_grip()
                );
            }
            println!("day  sealed  revealed  turns→  people  supplies  credit  morale  events about it");
            for d in 0..last.world.day {
                let f = fold(&age, &entries, age.fold_slot(d));
                let c = &f.world.communities[&id];
                let sealed = entries
                    .iter()
                    .filter(|l| l.entry.key == key && matches!(&l.entry.body, Body::Commit { day, .. } if *day == d))
                    .count();
                // The orders that counted: the last commit of the day, opened by a reveal or (rules-15) the beacon.
                let orders = ug_engine::protocol::opened_orders(&age, &entries, &key, d);
                let revealed = orders.is_some();
                if let Some(o) = &orders {
                    let cost: i64 = o.iter().map(|x| x.turn_cost()).sum();
                    println!(
                        "      orders ({cost} turns): {}",
                        serde_json::to_string(o).unwrap_or_default()
                    );
                }
                let ev: Vec<&String> = f
                    .reports
                    .last()
                    .map(|r| r.events.iter().filter(|e| e.contains(&c.name)).collect())
                    .unwrap_or_default();
                println!(
                    "{:>3}  {:>6}  {:>8}  {:>6}  {:>6}  {:>8}  {:>6}  {:>6}  {}",
                    d + 1,
                    sealed,
                    if sealed == 0 {
                        "-"
                    } else if revealed {
                        "yes"
                    } else {
                        "NO"
                    },
                    c.turns,
                    c.res.people,
                    c.res.supplies,
                    c.res.credit,
                    c.morale,
                    ev.iter().map(|e| e.as_str()).collect::<Vec<_>>().join(" | ")
                );
            }
        }
        "status" => {
            let net =
                Net::open(open_source(a.need("world")), Identity::new(), a.need("world")).unwrap_or_else(|e| die(&e));
            let snap = net.snapshot();
            let n = &snap["net"];
            println!(
                "{} · {} · root {} · day {} of {} · {} · {} players, {} joining",
                s(&n["age"]),
                &s(&n["world_id"])[..8.min(s(&n["world_id"]).len())],
                &s(&snap["root"])[..12.min(s(&snap["root"]).len())],
                n["day"],
                n["max_days"],
                match s(&n["phase"]).as_str() {
                    "over" => "THE AGE IS OVER".to_string(),
                    "reveal" if n["phase_day"] == 1 => format!("starting — day 1's order window opens in {}s", n["seconds_to_next_phase"]),
                    p => format!("{p} ({}s to next phase)", n["seconds_to_next_phase"]),
                },
                n["players"].as_array().map_or(0, |p| p.len()),
                n["joining"]
            );
            for p in n["players"].as_array().into_iter().flatten() {
                println!(
                    "  {} {}  {}",
                    // Reveal window: ▣ revealed · ■ sealed, not yet revealed · □ didn't seal.
                    match p["reveal"].as_str() {
                        Some("revealed") => "▣",
                        Some("waiting") => "■",
                        Some(_) => "□",
                        None if p["sealed"] == true => "■",
                        None => "□",
                    },
                    p["name"].as_str().unwrap_or(""),
                    p["fingerprint"].as_str().unwrap_or("")
                );
            }
        }
        "wait" => {
            let mut net = session(&a);
            let start = Instant::now();
            let timeout = Duration::from_secs(a.num("timeout").unwrap_or(90));
            let first = net.snapshot();
            if first["net"]["phase"] == "over" {
                println!("The age is over — nothing to wait for.");
                return;
            }
            let (p0, d0) = (first["net"]["phase"].clone(), first["net"]["phase_day"].clone());
            loop {
                if let Ok(Some(d)) = net.tick() {
                    println!("(revealed your orders for day {})", d + 1);
                }
                if let Ok(Some(d)) = net.auto_seal() {
                    println!("(sealed your saved orders for day {})", d + 1);
                }
                save(&a, &net);
                let s = net.snapshot();
                if s["net"]["phase"] == "over" {
                    println!("THE AGE IS OVER — run `tf brief` for the outcome (and `tf next` for the next age).");
                    return;
                }
                if s["net"]["phase"] != p0 || s["net"]["phase_day"] != d0 {
                    println!(
                        "Phase changed: now {} of day {} ({}s left).",
                        s["net"]["phase"], s["net"]["phase_day"], s["net"]["seconds_to_next_phase"]
                    );
                    return;
                }
                if start.elapsed() > timeout {
                    println!(
                        "Still {} of day {} ({}s left). Call wait again.",
                        s["net"]["phase"], s["net"]["phase_day"], s["net"]["seconds_to_next_phase"]
                    );
                    std::process::exit(3);
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        }
        c => die(&format!("unknown tf command {c}")),
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        x => x.to_string(),
    }
}

/// Text briefing from a networked snapshot.
/// `all`: list every community and chronicle line (otherwise big tables are trimmed).
/// `short`: only your regions, the players, and news about you (for players who brief often).
fn render(snap: &Value, rules: Option<&ug_engine::Config>, all: bool, short: bool) -> String {
    let mut o = String::new();
    let mut line = |t: String| {
        o.push_str(&t);
        o.push('\n');
    };
    let n = &snap["net"];
    if !n["error"].is_null() {
        line(format!("Cannot reach the world: {}", s(&n["error"])));
        return o;
    }
    line(format!(
        "=== {} · world {} ===",
        s(&n["age"]),
        &s(&n["world_id"])[..8.min(s(&n["world_id"]).len())]
    ));
    let phase = s(&n["phase"]);
    line(match phase.as_str() {
        "waiting" => format!(
            "The age has not started: {}s to go. Join now to be there from day 1.",
            n["starts_in"]
        ),
        "over" => {
            // The Accord can end the age early: say on which day, not "day 30".
            let ended = snap["view"]["outcome"].as_object().and_then(|o| o.values().next()).and_then(|v| v["day"].as_u64());
            match (snap["view"]["outcome"].get("Accord"), ended) {
                (Some(_), Some(d)) => format!("THE ACCORD ENDED THE AGE on day {d} of {}. No further orders.", n["max_days"]),
                (_, Some(d)) => format!("THE AGE IS OVER (day {d} of {}). No further orders.", n["max_days"]),
                _ => format!("Day {} of {} — THE AGE IS OVER. No further orders.", n["day"], n["max_days"]),
            }
        }
        // The age opens with an empty reveal window: nothing to reveal yet.
        "reveal" if n["phase_day"] == 1 => format!(
            "Day 1 of {} — the age has begun. Day 1's ORDER window opens in {}s: seal your orders then (or queue them now with `tf orders` and run `tf wait`).",
            n["max_days"], n["seconds_to_next_phase"]
        ),
        "reveal" => format!(
            "Day {} of {} — REVEAL window ({}s left): day {}'s orders are being revealed; day {} orders open after it. Numbers below are as of the end of day {}.",
            n["day"],
            n["max_days"],
            n["seconds_to_next_phase"],
            n["day"],
            n["day"].as_u64().unwrap_or(0) + 1,
            n["day"].as_u64().unwrap_or(1).saturating_sub(1)
        ),
        _ => format!(
            "Day {} of {} — ORDER window, {}s left. You have {}sealed orders today.",
            n["day"],
            n["max_days"],
            n["seconds_to_next_phase"],
            if n["sealed_today"] == true { "" } else { "NOT " }
        ),
    });
    line(format!(
        "Your status: {} · state root {}",
        s(&n["status"]),
        &s(&snap["root"])[..12.min(s(&snap["root"]).len())]
    ));
    // The same warnings and tips Basecamp shows (food, morale, shatter risk, protection…).
    for a in snap["advice"].as_array().into_iter().flatten() {
        let mark = if a["level"] == "warn" { "⚠" } else { "·" };
        line(format!("{mark} {}", s(&a["text"])));
    }
    let v = &snap["view"];
    if v.is_null() {
        line(if s(&n["status"]) == "joining" {
            "You have joined; you enter the world at the next day boundary.".into()
        } else {
            "You are not in this age yet: ug-sim tf join --world URL --id FILE --name NAME --focus A,B".into()
        });
    } else {
        let me = &v["me"];
        line(format!(
            "You are {} (id {}) · focus {} · score {}",
            s(&me["name"]),
            me["id"],
            me["focus"],
            me["score"]
        ));
        if !v["outcome"].is_null() {
            line(format!(
                "THE AGE IS OVER: {} — Accord authors: {}",
                v["outcome"], v["authors"]
            ));
            let su = &snap["succession"];
            if su["over"] == true {
                line(format!(
                    "NEXT AGE: \"{}\" — {}",
                    s(&su["next_name"]),
                    if su["final"] == true {
                        format!("settled; starts in {}s. Its address: `tf next --world …`", su["seconds_to_start"])
                    } else {
                        format!("votes close in {}s, it starts in {}s. Winning so far: {}", su["seconds_to_close"], su["seconds_to_start"], su["tally"])
                    }
                ));
                if su["can_vote"] == true {
                    line("  YOU ARE AN AUTHOR — vote with `tf vote --set key=value,…` (a value wins with more than half of the authors; anything not won carries over):".into());
                    for m in su["menu"].as_array().into_iter().flatten() {
                        line(format!("    {:<12} {}–{}  {}", s(&m["key"]), m["min"], m["max"], s(&m["what"])));
                    }
                }
            }
        }
        let r = &me["res"];
        line(format!(
            "Turns to spend today: {} (orders may total at most this; +{}/day, unspent turns bank up to {}) · People {} · Trust {} · Supplies {} (eat {}/day, {} days of food) · Credit {} · Knowledge {}",
            me["turns"], me["allowance"], me["bank_cap"], r["people"], r["trust"], r["supplies"], me["upkeep"], me["days_food"], r["credit"], r["knowledge"]
        ));
        line(format!(
            "Exposure {} · Morale {} · {} · raids: {}",
            me["exposure"],
            me["morale"],
            if me["protected"] == true {
                format!("protected until day {}", me["protected_until"])
            } else {
                "not protected".into()
            },
            {
                let houses: Vec<String> = me["raid"]["houses"].as_array().into_iter().flatten().map(s).collect();
                if houses.is_empty() {
                    "none of the houses has you in its sights today".to_string()
                } else {
                    format!(
                        "{} may raid you today, ~{}% chance each (it rises with exposure; LIE LOW lowers exposure)",
                        houses.join(", "),
                        me["raid"]["chance_pct"]
                    )
                }
            }
        ));
        line(format!(
            "Per turn: Produce → {}s {}c {}k · issue progress {} (×2 with matching focus) · campaign grip {}",
            me["yield"]["supplies"],
            me["yield"]["credit"],
            me["yield"]["knowledge"],
            me["issue_per_turn"],
            me["campaign_per_turn"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| format!("{} -{}", s(&c["house"]), c["grip"]))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        // The older warnings repeat what the advice above says (food, morale, raids): only
        // without advice (older cores) print them.
        if snap["advice"].as_array().is_none_or(|a| a.is_empty()) {
            for w in me["warnings"].as_array().into_iter().flatten() {
                line(format!("⚠ {}", s(w)));
            }
        }
        let ac = &v["accord"];
        line(format!(
            "Concord legitimacy {} · Accord: {}/{} regions freed (need {}, avg grip < {}), held {}/{} days",
            v["legitimacy"], ac["freed"], ac["total"], ac["need"], ac["threshold"], ac["held"], ac["hold_days"]
        ));
        line(String::new());
        line("REGIONS (grip Creditor/Watch/Patronage/Ministry)".into());
        if short && v["has_map"] == true {
            let reach: Vec<String> = v["regions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["can_recruit"] == true && r["present"] != true)
                .map(|r| format!("[{}] {}", r["id"], s(&r["name"])))
                .collect();
            line(format!("  within reach (you can RECRUIT there next): {}", if reach.is_empty() { "—".into() } else { reach.join(", ") }));
        }
        for r in v["regions"].as_array().into_iter().flatten() {
            if short && r["present"] != true {
                continue;
            }
            let g = &r["grip"];
            line(format!("[{}] {} — {}", r["id"], s(&r["name"]), s(&r["blurb"])));
            // Who holds influence here (public: anyone reading the log can work it out) — the
            // strongest three, and the weakest, who raiders push first; [id] for Contest orders.
            let holders: Vec<&Value> = r["influence"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
            if !holders.is_empty() {
                let fmt = |h: &Value| format!("{} [{}] {}", s(&h["name"]), h["id"], h["value"]);
                let top: Vec<String> = holders.iter().take(3).map(|h| fmt(h)).collect();
                let weakest = holders.last().filter(|_| holders.len() > 3).map(|h| format!(" · weakest: {}", fmt(h))).unwrap_or_default();
                line(format!("    held by: {} ({} communities){weakest}", top.join(", "), holders.len()));
            }
            // rules-6 map: the regions this one borders, and whether you can grow here.
            if v["has_map"] == true {
                let names: Vec<String> = r["borders"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|b| b.as_u64())
                    .filter_map(|b| v["regions"].as_array().and_then(|rs| rs.get(b as usize)))
                    .map(|o| format!("[{}] {}", o["id"], s(&o["name"])))
                    .collect();
                line(format!(
                    "    borders: {} · RECRUIT here: {}",
                    names.join(", "),
                    if r["can_recruit"] == true { "yes" } else { "no (not next to you)" }
                ));
            }
            line(format!(
                "    [{}] {} · grip {}/{}/{}/{} avg {} {} · compliance {} · you {} · commons {}",
                r["id"],
                s(&r["name"]),
                g[0],
                g[1],
                g[2],
                g[3],
                r["avg_grip"],
                if r["freed"] == true {
                    "FREED".to_string()
                } else {
                    format!("(needs -{})", r["to_free"])
                },
                r["compliance"],
                r["my_influence"],
                r["commons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| format!(
                        "{}{}",
                        s(&c["kind"]),
                        if c["built"] == true {
                            format!("♥{}", c["health"])
                        } else {
                            format!(" {}/{}", c["pledges"], c["needed"])
                        }
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            for i in r["issues"].as_array().into_iter().flatten() {
                line(format!(
                    "    issue #{} \"{}\" ({}) needs {} · {}/{} ({} to go) · worth ~{} score shared{}{}",
                    i["id"],
                    s(&i["title"]),
                    if i["chain"].is_null() { format!("T{} · tree [{}]", i["tier"], s(&i["key"])) } else { format!("{} {}/{}", s(&i["chain"]), i["step"], i["steps"]) },
                    s(&i["need"]),
                    i["progress"],
                    i["required"],
                    i["remaining"],
                    i["grip_cut"].as_i64().unwrap_or(0) * 4,
                    {
                        let cs: Vec<String> = i["contributors"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|c| format!("{}{} {}", s(&c["name"]), if c["me"] == true { " (you)" } else { "" }, c["value"]))
                            .collect();
                        if cs.is_empty() { String::new() } else { format!(" · working on it: {}", cs.join(", ")) }
                    },
                    format!(
                        "{}{}",
                        if i["my_focus"] == true { " · YOUR FOCUS" } else { "" },
                        if r["present"] == false {
                            " · no presence here: RECRUIT here first or a TackleIssue is void"
                        } else {
                            ""
                        }
                    )
                ));
                line(format!("        {}", s(&i["story"])));
            }
            // rules-12: the region's issue tree — what's solved (and kept), what's locked and why.
            let t = &r["tree"];
            if t.is_object() {
                let nodes: Vec<&Value> = t["nodes"].as_array().into_iter().flatten().collect();
                let solved: Vec<String> = nodes.iter().filter(|x| x["status"] == "solved").map(|x| {
                    let lapse = x["lapses_in"].as_u64();
                    format!("{} [{}]{}", s(&x["title"]), s(&x["key"]), match lapse { Some(0) => " — perk LAPSED: Keep it".to_string(), Some(1) => " — perk lapses tomorrow: Keep it".to_string(), Some(d) => format!(" (kept, {d}d)"), None => String::new() })
                }).collect();
                line(format!("    TREE ({}): {} of {} solved{}", s(&t["label"]), solved.len(), nodes.len(), if solved.is_empty() { String::new() } else { format!(": {}", solved.join(" · ")) }));
                for x in nodes.iter().filter(|x| x["status"] == "locked" || x["status"] == "paused") {
                    let miss: Vec<String> = x["missing"].as_array().into_iter().flatten().map(s).collect();
                    let perk: Vec<String> = x["perk"].as_array().into_iter().flatten().map(s).collect();
                    line(format!(
                        "      🔒 T{} {} [{}] needs {}{}{}",
                        x["tier"], s(&x["title"]), s(&x["key"]), s(&x["need"]),
                        if miss.is_empty() { String::new() } else { format!(" · waits for: {}", miss.join(" + ")) },
                        if perk.is_empty() { String::new() } else { format!(" · ★ {}", perk.join("; ")) }
                    ));
                }
                if t["tend"].is_object() {
                    let due = t["tend"]["due_in"].as_u64();
                    if let Some(d) = due {
                        line(format!(
                            "      SERVICES (free time, food, production) {} · tending: {}/{} turns pooled · TEND: {{\"Keep\":{{\"region\":{},\"key\":\"\",\"turns\":1}}}} — anyone present can add; {} turns in total renew every service here for {} days; other perks work for good",
                            match d { 0 => "STOPPED: tend now".to_string(), 1 => "stop tomorrow".to_string(), d => format!("run {d} more days") },
                            t["tend"]["pool"], t["tend"]["turns"], r["id"], t["tend"]["turns"], t["maintain_every_days"]
                        ));
                    }
                } else if !solved.is_empty() {
                    line(format!("      keep a solved one: {{\"Keep\":{{\"region\":{},\"key\":\"KEY\",\"turns\":{}}}}} — perks lapse after {} days unkept, and the Concord can dismantle unkept ones", r["id"], 1, t["maintain_every_days"]));
                }
            }
        }
        line(String::new());
        line("COMMUNITIES (by score; ≈ = rough; (bot) = a bot community — it plays by fixed rules and can't receive messages; orders use the [id])".into());
        let player_ids: Vec<u64> = n["players"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p["id"].as_u64())
            .collect();
        let mut hidden = 0;
        for (rank, c) in v["communities"].as_array().into_iter().flatten().enumerate() {
            let bot = !player_ids.contains(&c["id"].as_u64().unwrap_or(u64::MAX));
            // Big tables: the top 15, every player, you, those you see exactly (allies, scouts),
            // and anyone with a betrayal mark; the rest are bots summed up below.
            let keep = all
                || (rank < 15 && !short)
                || !bot
                || c["me"] == true
                || c["exact"] == true
                || c["betrayals"].as_u64().unwrap_or(0) > 0;
            if !keep {
                hidden += 1;
                continue;
            }
            line(format!(
                "  [{}] {:<22} {:<26} score {:>5} · people {}{} · morale {}{}{}{}",
                c["id"],
                format!("{}{}", s(&c["name"]), if bot { " (bot)" } else { "" }),
                s(&c["focus"]),
                c["score"],
                if c["exact"] == true { "" } else { "≈" },
                c["people"],
                s(&c["morale_word"]),
                if c["me"] == true { "  ← you" } else { "" },
                if c["betrayals"].as_u64().unwrap_or(0) > 0 {
                    format!("  BETRAYED {}", c["betrayals"])
                } else {
                    String::new()
                },
                if c["shattered"] == true { "  SHATTERED" } else { "" }
            ));
        }
        if hidden > 0 {
            line(format!("  … and {hidden} more bot communities (tf brief --all lists them)"));
        }
        for p in v["pacts"].as_array().into_iter().flatten() {
            line(format!(
                "  pact #{} {} {} ↔ {} bond {} ({}{})",
                p["id"],
                s(&p["kind"]),
                s(&p["a_name"]),
                s(&p["b_name"]),
                p["bond"],
                s(&p["status"]),
                if p["to_me"] == true {
                    " — OFFER TO YOU: AcceptPact"
                } else {
                    ""
                }
            ));
        }
    }
    line(String::new());
    line("THE TABLE (■ sealed today)".into());
    for p in n["players"].as_array().into_iter().flatten() {
        line(format!(
            "  {} [{}] {}{}",
            if p["sealed"] == true { "■" } else { "□" },
            p["id"],
            s(&p["name"]),
            if p["me"] == true { " (you)" } else { "" }
        ));
    }
    if let Some(ch) = snap["chronicle"].as_array().and_then(|c| c.first()) {
        line(String::new());
        line(format!("YESTERDAY'S CHRONICLE (day {})", ch["day"]));
        let events: Vec<&Value> = ch["events"].as_array().into_iter().flatten().collect();
        let me = s(&v["me"]["name"]);
        let cap = if all { usize::MAX } else if short { 5 } else { 30 };
        let mut shown = 0;
        for e in &events {
            // Past the cap, keep only lines that mention you.
            if shown < cap || (!me.is_empty() && s(e).contains(&me)) {
                line(format!("  • {}", s(e)));
                shown += 1;
            }
        }
        if shown < events.len() {
            line(format!("  … {} more events (tf brief --all)", events.len() - shown));
        }
        for e in ch["private"].as_array().into_iter().flatten() {
            line(format!("  ⌁ for your eyes only: {}", s(e)));
        }
    }
    let said: Vec<&Value> = snap["said"]
        .as_array()
        .map(|a| a.iter().take(15).collect())
        .unwrap_or_default();
    if !said.is_empty() {
        line(String::new());
        line("TALK (newest first; 🔒 = private to the people named, opened with the archive when the age ends; @Name mentions)".into());
        for m in said {
            line(format!(
                "  {}{}{}: {}",
                if m["private"] == true {
                    "🔒 "
                } else if m["mention"] == true {
                    "@ "
                } else {
                    ""
                },
                s(&m["from"]),
                if m["to"].is_null() {
                    String::new()
                } else {
                    format!(" → {}", s(&m["to"]))
                },
                s(&m["text"])
            ));
        }
    }
    if let Some(cfg) = rules {
        line(String::new());
        line(crate::step::rules(cfg).replace(
            "  • Talk to others with: ug-sim say --world DIR --as YOUR_ID --to ID|all --text \"...\"",
            "  • Seal orders: ug-sim tf orders --world URL --id FILE --orders - (JSON array on stdin). Talk: ug-sim tf say --world URL --id FILE [--to NAME[,NAME]] --text \"...\" (to several = a private group)",
        ));
    } else {
        line(String::new());
        line("(rules and the order format: add --rules)".into());
    }
    o
}

fn or_none(s: String) -> String {
    if s.is_empty() {
        "nobody".into()
    } else {
        s
    }
}
