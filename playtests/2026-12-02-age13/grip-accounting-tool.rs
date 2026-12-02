//! Day-by-day grip accounting for an age: where did the Concord's grip go?
use ug_engine::net::open_source;
use ug_engine::protocol::fold;

fn num_after(s: &str, pat: &str) -> Option<i64> {
    let i = s.find(pat)? + pat.len();
    let t: String = s[i..].chars().take_while(|c| c.is_ascii_digit()).collect();
    t.parse().ok()
}

fn main() {
    let url = std::env::args().nth(1).expect("age url");
    let days: u32 = std::env::args().nth(2).map(|d| d.parse().unwrap()).unwrap_or(30);
    let log = open_source(&url);
    let age = log.age().unwrap();
    let entries = log.read().unwrap();
    let now = log.now_slot().unwrap();
    println!("{} · {} regions · {} bots · players: see table", age.name, age.regions.len(), age.npcs.len());
    println!("day | free | total grip | Δ grip | crackdowns + | campaigns − | issues solved | other (issues, drift, contests) | legit");
    let mut prev: Option<i64> = None;
    for d in 0..days {
        let slot = age.fold_slot(d);
        if slot > now { break; }
        let f = fold(&age, &entries, slot);
        if f.reports.len() as u32 <= d { break; }
        let w = &f.world;
        let total: i64 = w.regions.iter().map(|r| r.grip.iter().sum::<i64>()).sum();
        let free = w.regions.iter().filter(|r| r.avg_grip() < w.config.accord_grip_threshold).count();
        let ev = &f.reports[d as usize].events;
        let mut crack = 0;
        let mut camp = 0;
        let mut solved = 0;
        for e in ev {
            if e.contains("cracked down in") {
                crack += num_after(e, "grip +").unwrap_or(0) * if e.contains("every house") { 4 } else { 1 };
            }
            if e.contains("campaigned against") {
                if let (Some(a), Some(b)) = (num_after(e, "(grip "), num_after(e, " → ")) { camp += a - b; }
            }
            if e.contains("solved a tier") { solved += 1; }
        }
        let delta = prev.map(|p| total - p);
        let other = delta.map(|dl| dl - crack + camp);
        println!("{:>3} | {:>4} | {:>10} | {:>6} | {:>12} | {:>11} | {:>13} | {:>31} | {}",
            d + 1, free, total, delta.map(|x| x.to_string()).unwrap_or("-".into()), crack, camp, solved,
            other.map(|x| x.to_string()).unwrap_or("-".into()), w.concord.legitimacy);
        prev = Some(total);
    }
}
