//! The daily recalculation (ADR-0004).
//!
//! Phases run in a fixed order; within a phase, communities act in id order.
//! Conflict uses a snapshot taken before the phase so that order of
//! processing does not change who can defend with what.

use crate::model::*;
use crate::orders::{Order, BUILD_COST};
use crate::rng::Rng;
use crate::setup::{daily_allowance, new_issue};
use crate::{decode_root, hash_world};
use std::collections::BTreeMap;

pub type Orders = BTreeMap<CommunityId, Vec<Order>>;

#[derive(Debug, Clone)]
pub struct DayReport {
    /// The day that was resolved.
    pub day: u32,
    /// Chronicle lines, in order.
    pub events: Vec<String>,
    /// State root after this day.
    pub root: String,
}

pub fn recalculate(world: &mut World, orders: &Orders) -> DayReport {
    assert!(world.outcome.is_none(), "the age is already over");
    let day = world.day;
    let parent = hash_world(world);
    let mut rng = Rng::from_root(&decode_root(&parent), &[world.config.seed, day as u64]);
    let mut ev = Vec::new();

    let accepted = validate(world, orders, &mut ev);

    produce(world, &accepted);
    lie_low(world, &accepted);
    recruit(world, &accepted);
    let completed = issues(world, &accepted, &mut ev);
    commons(world, &accepted, &mut ev);
    campaigns(world, &accepted, &mut ev);
    conflict(world, &accepted, &mut rng, &mut ev);
    concord(world, &mut rng, &mut ev);
    upkeep(world, &mut ev);
    shatter(world, &mut ev);
    refill_issues(world, completed, &mut rng);
    refill_turns(world);
    accord(world, &mut ev);

    world.day += 1;
    if world.outcome.is_none() && world.day >= world.config.max_days {
        world.outcome = Some(Outcome::ConcordHolds { day: world.day });
        ev.push("The age ends. The Concord still stands.".into());
    }
    world.prev_root = parent;
    let root = hash_world(world);
    DayReport { day, events: ev, root }
}

fn name(w: &World, c: CommunityId) -> String {
    w.communities
        .get(&c)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| format!("#{c}"))
}

fn pct(v: i64, p: i64) -> i64 {
    v * p / 100
}

fn clamp_permille(v: &mut i64) {
    *v = (*v).clamp(0, 1000);
}

// ---------------------------------------------------------------- validation

fn reject(w: &World, cid: CommunityId, o: &Order, why: &str) -> Option<String> {
    Some(format!("{}'s order {:?} was void: {}.", name(w, cid), o, why))
}

fn check(w: &World, cid: CommunityId, o: &Order) -> Option<String> {
    let me = &w.communities[&cid];
    let region_ok = |r: RegionId| (r as usize) < w.regions.len();
    if o.turn_cost() <= 0 {
        return reject(w, cid, o, "no turns committed");
    }
    match *o {
        Order::Recruit { region, .. } | Order::Campaign { region, .. } if !region_ok(region) => {
            reject(w, cid, o, "no such region")
        }
        Order::TackleIssue { region, issue, .. } => {
            if !region_ok(region) {
                return reject(w, cid, o, "no such region");
            }
            let r = &w.regions[region as usize];
            if r.influence_of(cid) <= 0 {
                return reject(w, cid, o, "no presence in that region");
            }
            if !r.issues.iter().any(|i| i.id == issue) {
                return reject(w, cid, o, "no such issue");
            }
            None
        }
        Order::BuildCommons { region, .. } | Order::Maintain { region, .. } => {
            if !region_ok(region) {
                return reject(w, cid, o, "no such region");
            }
            if w.regions[region as usize].influence_of(cid) <= 0 {
                return reject(w, cid, o, "no presence in that region");
            }
            if let Order::Maintain { kind, .. } = *o {
                if !w.regions[region as usize].has_commons(kind) {
                    return reject(w, cid, o, "nothing built to maintain");
                }
            }
            None
        }
        Order::Contest { target, .. } | Order::Poach { target, .. } => {
            if target == cid {
                return reject(w, cid, o, "cannot target yourself");
            }
            let Some(t) = w.communities.get(&target) else {
                return reject(w, cid, o, "no such community");
            };
            if t.shattered {
                return reject(w, cid, o, "target is already shattered");
            }
            if t.is_protected(w.day) || me.is_protected(w.day) {
                return reject(w, cid, o, "protection period");
            }
            if let Order::Contest { region, .. } = *o {
                if !region_ok(region) {
                    return reject(w, cid, o, "no such region");
                }
                if w.regions[region as usize].influence_of(target) <= 0 {
                    return reject(w, cid, o, "target has no presence there");
                }
            }
            None
        }
        _ => None,
    }
}

fn validate(w: &mut World, orders: &Orders, ev: &mut Vec<String>) -> Orders {
    let mut accepted = Orders::new();
    for (&cid, list) in orders {
        match w.communities.get(&cid) {
            Some(c) if !c.shattered => {}
            _ => continue,
        }
        let mut budget = w.communities[&cid].turns;
        let mut ok = Vec::new();
        for o in list {
            if let Some(msg) = check(w, cid, o) {
                ev.push(msg);
                continue;
            }
            if o.turn_cost() > budget {
                ev.push(reject(w, cid, o, "not enough turns").unwrap());
                continue;
            }
            budget -= o.turn_cost();
            ok.push(o.clone());
        }
        w.communities.get_mut(&cid).unwrap().turns = budget;
        accepted.insert(cid, ok);
    }
    accepted
}

fn each(orders: &Orders) -> impl Iterator<Item = (CommunityId, &Order)> {
    orders.iter().flat_map(|(&c, l)| l.iter().map(move |o| (c, o)))
}

// ------------------------------------------------------------------- phases

fn produce(w: &mut World, orders: &Orders) {
    for (cid, o) in each(orders) {
        let Order::Produce { turns } = *o else { continue };
        let c = w.communities.get_mut(&cid).unwrap();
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
        let scale = 100 + c.res.people.min(200) / 2;
        c.res.supplies += turns * s * scale / 100;
        c.res.credit += turns * cr * scale / 100;
        c.res.knowledge += turns * k * scale / 100;
    }
}

fn lie_low(w: &mut World, orders: &Orders) {
    for (cid, o) in each(orders) {
        let Order::LieLow { turns } = *o else { continue };
        let c = w.communities.get_mut(&cid).unwrap();
        let per = if c.has(Focus::Wardens) { 30 } else { 15 };
        c.exposure -= turns * per;
        clamp_permille(&mut c.exposure);
    }
}

fn recruit(w: &mut World, orders: &Orders) {
    let legit = w.concord.legitimacy;
    for (cid, o) in each(orders) {
        let Order::Recruit { region, turns } = *o else { continue };
        let r = &mut w.regions[region as usize];
        let c = w.communities.get_mut(&cid).unwrap();
        let mut base = turns * 2;
        if c.has(Focus::Organisers) {
            base += turns * 2;
        }
        // Low compliance and low legitimacy make people easier to reach.
        let mult = (1600 - r.compliance - legit / 2).clamp(200, 1500);
        let from_diaspora = w.diaspora.min(turns);
        w.diaspora -= from_diaspora;
        c.res.people += base * mult / 1000 + from_diaspora;
        *r.influence.entry(cid).or_insert(0) += turns * 3;
        c.exposure += if c.has(Focus::Wardens) { turns * 4 } else { turns * 8 };
        clamp_permille(&mut c.exposure);
    }
}

/// Returns (region index, tier) of each completed issue, for replacement.
fn issues(w: &mut World, orders: &Orders, ev: &mut Vec<String>) -> Vec<(usize, i64)> {
    for (cid, o) in each(orders) {
        let Order::TackleIssue { region, issue, turns } = *o else {
            continue;
        };
        let c = &w.communities[&cid];
        let r = &mut w.regions[region as usize];
        let Some(i) = r.issues.iter_mut().find(|i| i.id == issue) else {
            continue;
        };
        let mut p = turns * (1 + c.res.people.min(200) / 10);
        if c.has(i.need) {
            p *= 2;
        }
        i.progress += p;
        *i.contributions.entry(cid).or_insert(0) += p;
    }

    let mut completed = Vec::new();
    for ri in 0..w.regions.len() {
        let (done, keep): (Vec<Issue>, Vec<Issue>) = std::mem::take(&mut w.regions[ri].issues)
            .into_iter()
            .partition(|i| i.progress >= i.required);
        w.regions[ri].issues = keep;
        for issue in done {
            let t = issue.tier;
            let total: i64 = issue.contributions.values().sum::<i64>().max(1);
            let joint = issue.contributions.len() > 1;
            let r = &mut w.regions[ri];
            for g in r.grip.iter_mut() {
                *g -= w.config.issue_grip * t;
                clamp_permille(g);
            }
            r.compliance -= w.config.issue_compliance * t;
            clamp_permille(&mut r.compliance);
            for (&cid, &contrib) in &issue.contributions {
                let share = contrib * 1000 / total;
                let c = w.communities.get_mut(&cid).unwrap();
                c.res.trust += (5 * t * share / 1000).max(1) + if joint { 2 * t } else { 0 };
                c.res.people += 3 * t * share / 1000;
                c.exposure += 5 * t;
                clamp_permille(&mut c.exposure);
                *w.regions[ri].influence.entry(cid).or_insert(0) += 20 * t * share / 1000;
            }
            let names: Vec<String> = issue.contributions.keys().map(|&c| name(w, c)).collect();
            ev.push(format!(
                "In {}, {} solved a tier-{} issue needing {:?}{}.",
                w.regions[ri].name,
                names.join(" and "),
                t,
                issue.need,
                if joint { " together" } else { "" }
            ));
            completed.push((ri, t));
        }
    }
    completed
}

fn commons(w: &mut World, orders: &Orders, ev: &mut Vec<String>) {
    for (cid, o) in each(orders) {
        match *o {
            Order::BuildCommons { region, kind } => {
                let c = w.communities.get_mut(&cid).unwrap();
                let cost = &BUILD_COST;
                if c.res.supplies < cost.supplies || c.res.credit < cost.credit || c.res.knowledge < cost.knowledge {
                    ev.push(format!("{} could not afford to pledge toward a {:?}.", c.name, kind));
                    continue;
                }
                c.res.supplies -= cost.supplies;
                c.res.credit -= cost.credit;
                c.res.knowledge -= cost.knowledge;
                let needed = w.config.commons_pledges;
                let r = &mut w.regions[region as usize];
                if !r.commons.iter().any(|m| m.kind == kind) {
                    r.commons.push(Commons {
                        kind,
                        pledges: BTreeMap::new(),
                        built: false,
                        health: 0,
                    });
                }
                let m = r.commons.iter_mut().find(|m| m.kind == kind).unwrap();
                if m.built {
                    m.health = (m.health + 300).min(1000);
                    continue;
                }
                *m.pledges.entry(cid).or_insert(0) += 1;
                if m.pledges.values().sum::<i64>() >= needed {
                    m.built = true;
                    m.health = 1000;
                    let builders: Vec<CommunityId> = m.pledges.keys().copied().collect();
                    let rname = r.name.clone();
                    let names: Vec<String> = builders.iter().map(|&c| name(w, c)).collect();
                    ev.push(format!(
                        "A {:?} now runs in {}, built by {}.",
                        kind,
                        rname,
                        names.join(" and ")
                    ));
                }
            }
            Order::Maintain { region, kind, turns } => {
                let r = &mut w.regions[region as usize];
                if let Some(m) = r.commons.iter_mut().find(|m| m.kind == kind && m.built) {
                    m.health = (m.health + turns * 50).min(1000);
                }
            }
            _ => {}
        }
    }

    // Decay.
    for r in w.regions.iter_mut() {
        for m in r.commons.iter_mut().filter(|m| m.built) {
            m.health -= 60;
            if m.health <= 0 {
                m.built = false;
                m.health = 0;
                m.pledges.clear();
                ev.push(format!(
                    "The {:?} in {} fell into disrepair and went dark.",
                    m.kind, r.name
                ));
            }
        }
    }
}

fn campaigns(w: &mut World, orders: &Orders, ev: &mut Vec<String>) {
    for (cid, o) in each(orders) {
        let Order::Campaign { region, house, turns } = *o else {
            continue;
        };
        let c = w.communities.get_mut(&cid).unwrap();
        let matched = c.focus.iter().any(|&f| house.countered_by(f));
        let base = if matched { 8 } else { 4 };
        let power = turns * base * (100 + c.res.people.min(300) / 2) / 100;
        c.exposure += if c.has(Focus::Wardens) { turns * 5 } else { turns * 10 };
        clamp_permille(&mut c.exposure);
        c.res.trust += turns * w.config.campaign_trust_per_10 / 10;
        let cname = c.name.clone();
        let r = &mut w.regions[region as usize];
        let g = &mut r.grip[house.idx()];
        let before = *g;
        *g -= power * w.config.campaign_grip_pct / 100;
        clamp_permille(g);
        w.concord.legitimacy -= power / 40;
        clamp_permille(&mut w.concord.legitimacy);
        ev.push(format!(
            "{} campaigned against {} in {} (grip {} → {}).",
            cname,
            house.name(),
            r.name,
            before,
            r.grip[house.idx()]
        ));
    }
}

fn conflict(w: &mut World, orders: &Orders, rng: &mut Rng, ev: &mut Vec<String>) {
    let snapshot: Vec<BTreeMap<CommunityId, i64>> = w.regions.iter().map(|r| r.influence.clone()).collect();
    let morale_snapshot: BTreeMap<CommunityId, i64> = w.communities.iter().map(|(&k, c)| (k, c.morale)).collect();
    let mut infl_delta: BTreeMap<(usize, CommunityId), i64> = BTreeMap::new();

    for (cid, o) in each(orders) {
        match *o {
            Order::Contest { region, target, turns } => {
                let ri = region as usize;
                let def_inf = snapshot[ri].get(&target).copied().unwrap_or(0);
                let defender_wardens = w.communities[&target].has(Focus::Wardens);
                let att = turns * 3 + rng.below(turns * 3 + 1);
                let mut def = def_inf / 8 + rng.below(def_inf / 8 + 1);
                if defender_wardens {
                    def += def / 2;
                }
                let (an, tn, rn) = (name(w, cid), name(w, target), w.regions[ri].name.clone());
                if att > def {
                    let moved = ((att - def) * 2).min(def_inf);
                    *infl_delta.entry((ri, target)).or_insert(0) -= moved;
                    *infl_delta.entry((ri, cid)).or_insert(0) += moved;
                    w.communities.get_mut(&target).unwrap().morale -= 20;
                    ev.push(format!("{an} pushed {tn} back in {rn}, taking {moved} influence."));
                } else {
                    ev.push(format!("{an} tried to push {tn} out of {rn} and failed."));
                }
                w.communities.get_mut(&cid).unwrap().exposure += turns * 5;
                divide_and_rule(w, ri);
            }
            Order::Poach { target, turns } => {
                let m = morale_snapshot[&target];
                let (an, tn) = (name(w, cid), name(w, target));
                let home = w.communities[&target].home as usize;
                if m < 450 {
                    let t = &w.communities[&target];
                    let moved = (turns * (450 - m) / 100).min(t.res.people / 4);
                    w.communities.get_mut(&target).unwrap().res.people -= moved;
                    let a = w.communities.get_mut(&cid).unwrap();
                    a.res.people += moved;
                    a.res.trust = (a.res.trust - 2).max(0);
                    ev.push(format!("{moved} disillusioned members left {tn} for {an}."));
                } else {
                    ev.push(format!("{an} tried to lure members from {tn}; nobody came."));
                }
                divide_and_rule(w, home);
            }
            _ => {}
        }
    }

    for ((ri, cid), d) in infl_delta {
        let e = w.regions[ri].influence.entry(cid).or_insert(0);
        *e = (*e + d).max(0);
    }
    for r in w.regions.iter_mut() {
        r.influence.retain(|_, v| *v > 0);
    }
}

fn divide_and_rule(w: &mut World, ri: usize) {
    let d = w.config.divide_and_rule;
    for g in w.regions[ri].grip.iter_mut() {
        *g = (*g + d).min(1000);
    }
}

// ------------------------------------------------------------------ concord

fn concord(w: &mut World, rng: &mut Rng, ev: &mut Vec<String>) {
    let day = w.day;
    let strength: i64 = w
        .communities
        .values()
        .filter(|c| !c.shattered)
        .map(|c| c.res.people + c.res.trust)
        .sum();
    let mut per_house = 1 + strength / w.config.attention_per_strength.max(1);
    if w.accord_streak > 0 {
        per_house *= 2; // the final crackdown
    }

    for house in House::ALL {
        let h = house.idx();
        let mut scored: Vec<(i64, CommunityId)> = w
            .communities
            .values()
            .filter(|c| !c.shattered && !c.is_protected(day))
            .map(|c| {
                let reach: i64 = w.regions.iter().map(|r| r.influence_of(c.id) * r.grip[h] / 1000).sum();
                let score = c.exposure * (reach + 1) * (800 + rng.below(400)) / 1000;
                (score, c.id)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

        for &(_, cid) in scored.iter().take(per_house as usize) {
            let home = w.communities[&cid].home as usize;
            let r = &w.regions[home];
            let c = &w.communities[&cid];
            let mut chance = c.exposure;
            if house == House::Watch && r.has_commons(CommonsKind::Mesh) {
                chance /= 2;
            }
            if c.has(Focus::Wardens) {
                chance = chance * 3 / 4;
            }
            if !rng.chance(chance) {
                continue;
            }
            let ledger = r.has_commons(CommonsKind::Ledger);
            let vault = r.has_commons(CommonsKind::Vault);
            let c = w.communities.get_mut(&cid).unwrap();
            let sev = w.config.raid_severity_pct;
            let what = match house {
                House::Creditor => {
                    let mut loss = pct(pct(c.res.credit, 30) + 5, sev);
                    if ledger {
                        loss /= 3;
                    }
                    let loss = loss.min(c.res.credit);
                    c.res.credit -= loss;
                    c.res.supplies = (c.res.supplies - 10).max(0);
                    format!("froze {loss} credit")
                }
                House::Watch => {
                    let loss = pct(pct(c.res.people, 8), sev).max(1).min(c.res.people);
                    c.res.people -= loss;
                    c.exposure += 80;
                    format!("arrested {loss} members")
                }
                House::Patronage => {
                    let loss = pct(pct(c.res.trust, 20) + 2, sev).min(c.res.trust);
                    c.res.trust -= loss;
                    c.morale -= 40;
                    format!("bought off a leader ({loss} trust lost)")
                }
                House::Ministry => {
                    let mut k = pct(pct(c.res.knowledge, 25), sev);
                    if vault {
                        k /= 3;
                    }
                    let s = pct(pct(c.res.supplies, 15), sev);
                    c.res.knowledge -= k;
                    c.res.supplies -= s;
                    format!("confiscated {k} knowledge and {s} supplies")
                }
            };
            c.morale -= 30;
            clamp_permille(&mut c.exposure);
            clamp_permille(&mut c.morale);
            let cname = c.name.clone();
            w.concord.legitimacy -= w.config.raid_legitimacy_cost;
            ev.push(format!("{} raided {}: {}.", capitalise(house.name()), cname, what));
        }
    }

    // Recovery: legitimacy slowly returns; grip and compliance creep back.
    w.concord.legitimacy = (w.concord.legitimacy + w.config.legitimacy_recovery).min(1000);
    clamp_permille(&mut w.concord.legitimacy);
    let drift = (w.config.grip_drift * w.concord.legitimacy + 999) / 1000;
    for r in w.regions.iter_mut() {
        for g in r.grip.iter_mut() {
            *g = (*g + drift).min(1000);
        }
        r.compliance = (r.compliance + 2).min(1000);
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------- upkeep

fn upkeep(w: &mut World, ev: &mut Vec<String>) {
    let mesh_regions: Vec<&Region> = w.regions.iter().filter(|r| r.has_commons(CommonsKind::Mesh)).collect();
    let meshed: Vec<CommunityId> = w
        .communities
        .keys()
        .copied()
        .filter(|&id| mesh_regions.iter().any(|r| r.influence_of(id) > 0))
        .collect();

    for c in w.communities.values_mut().filter(|c| !c.shattered) {
        c.exposure -= 10;
        if meshed.contains(&c.id) {
            c.exposure -= 20;
        }
        clamp_permille(&mut c.exposure);

        c.res.supplies -= c.res.people / 2;
        if c.res.supplies < 0 {
            let lost = ((-c.res.supplies) / 2 + 1).min(c.res.people);
            c.res.people -= lost;
            w.diaspora += lost;
            c.res.supplies = 0;
            c.morale -= 60;
            ev.push(format!("{} ran out of food; {} members drifted away.", c.name, lost));
        } else if c.morale < 800 {
            c.morale += 15;
        }
        if c.morale < 250 {
            let lost = pct(c.res.people, 5).max(1).min(c.res.people);
            c.res.people -= lost;
            w.diaspora += lost;
            ev.push(format!("Morale is collapsing in {}; {} members left.", c.name, lost));
        }
        clamp_permille(&mut c.morale);
        c.res.trust = c.res.trust.max(0);
        c.res.credit = c.res.credit.max(0);
        c.res.knowledge = c.res.knowledge.max(0);
        c.res.supplies = c.res.supplies.max(0);
    }
}

fn shatter(w: &mut World, ev: &mut Vec<String>) {
    let homeless: Vec<CommunityId> = w
        .communities
        .keys()
        .copied()
        .filter(|&id| w.regions.iter().all(|r| r.influence_of(id) <= 0))
        .collect();
    for c in w
        .communities
        .values_mut()
        .filter(|c| !c.shattered && (c.res.people <= 2 || homeless.contains(&c.id)))
    {
        c.shattered = true;
        w.diaspora += c.res.people;
        c.res.people = 0;
        ev.push(format!(
            "{} has been shattered. Its members scatter into the diaspora.",
            c.name
        ));
        for r in w.regions.iter_mut() {
            r.influence.remove(&c.id);
        }
    }
}

fn refill_issues(w: &mut World, completed: Vec<(usize, i64)>, rng: &mut Rng) {
    for (ri, tier) in completed {
        let id = w.next_issue_id;
        w.next_issue_id += 1;
        w.regions[ri]
            .issues
            .push(new_issue(&w.config, rng, id, (tier + 1).min(5)));
    }
    let want = w.config.issues_per_region;
    for ri in 0..w.regions.len() {
        while w.regions[ri].issues.len() < want {
            let id = w.next_issue_id;
            w.next_issue_id += 1;
            w.regions[ri].issues.push(new_issue(&w.config, rng, id, 1));
        }
    }
}

fn refill_turns(w: &mut World) {
    let cfg = w.config.clone();
    for c in w.communities.values_mut().filter(|c| !c.shattered) {
        let a = daily_allowance(&cfg, c);
        c.turns = (c.turns + a).min(a * cfg.bank_multiplier);
    }
}

fn accord(w: &mut World, ev: &mut Vec<String>) {
    let freed = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() < w.config.accord_grip_threshold)
        .count() as i64;
    let total = w.regions.len() as i64;
    if freed * 1000 >= w.config.accord_region_share * total {
        w.accord_streak += 1;
        if w.accord_streak == 1 {
            ev.push(format!(
                "{freed} of {total} regions have slipped the Concord's grip. The Accord is put to ratification."
            ));
        }
        if w.accord_streak >= w.config.accord_defence_days {
            w.outcome = Some(Outcome::Accord { day: w.day + 1 });
            ev.push("The Accord is ratified and holds. The Concord's age is over.".into());
        }
    } else if w.accord_streak > 0 {
        w.accord_streak = 0;
        ev.push("The Concord's crackdown broke the ratification. The Accord collapses.".into());
    }
}
