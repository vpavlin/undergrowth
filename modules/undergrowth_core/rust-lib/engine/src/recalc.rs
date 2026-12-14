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
    /// Public chronicle lines, in order.
    pub events: Vec<String>,
    /// Private feedback only the given community sees (void orders, aid).
    pub private: Vec<(CommunityId, String)>,
    /// The day's secret log: everything that happened out of public view.
    /// Only its hash is stored in the world (`World::sealed`); the text is
    /// published when the age ends (the archive opens).
    pub secrets: Vec<String>,
    /// State root after this day.
    pub root: String,
}

pub fn recalculate(world: &mut World, orders: &Orders) -> DayReport {
    assert!(world.outcome.is_none(), "the age is already over");
    let day = world.day;
    let parent = hash_world(world);
    let mut rng = Rng::from_root(&decode_root(&parent), &[world.config.seed, day as u64]);
    let mut ev = Vec::new();
    let mut private = Vec::new();
    let mut secrets = Vec::new();

    for c in world.communities.values_mut() {
        c.yesterday = Snapshot {
            people: c.res.people,
            supplies: c.res.supplies,
            morale: c.morale,
            exposure: c.exposure,
        };
    }

    let accepted = validate(world, orders, &mut private);

    pacts(world, &accepted, &mut ev, &mut private);
    produce(world, &accepted);
    trade(world, &accepted, &mut private);
    aid(world, &accepted, &mut private);
    crate::parts::resolve(world, &accepted, &mut rng, &mut ev, &mut private);
    gather(world, &accepted);
    lie_low(world, &accepted);
    recruit(world, &accepted);
    let completed = issues(world, &accepted, &mut ev);
    commons(world, &accepted, &mut ev);
    crate::parts::build_sites(world, &mut ev);
    keep(world, &accepted, &mut ev);
    let defence = campaigns(world, &accepted, &mut ev);
    conflict(world, &accepted, &mut rng, &mut ev);
    intel(world, &accepted, &mut rng, &mut ev, &mut private, &mut secrets);
    concord(world, &mut rng, &mut ev, &mut private, &defence);
    bribes(world, &mut rng, &mut private);
    upkeep(world, &mut ev);
    shatter(world, &mut ev);
    expire_pacts(world, &mut ev, &mut private);
    refill_issues(world, completed, &mut rng);
    refill_turns(world);
    accord(world, &mut ev);

    world.day += 1;
    if world.outcome.is_none() && world.day >= world.config.max_days {
        world.outcome = Some(Outcome::ConcordHolds { day: world.day });
        ev.push("The age ends. The Concord still stands.".into());
    }
    // Everything private goes into the sealed log.
    for (to, m) in &private {
        secrets.push(format!("[to {}] {m}", name(world, *to)));
    }
    world.sealed.push(seal(&secrets));
    world.prev_root = parent;
    let root = hash_world(world);
    DayReport {
        day,
        events: ev,
        private,
        secrets,
        root,
    }
}

/// Commitment to a day's secret log: SHA-256 of its JSON encoding.
pub fn seal(secrets: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(secrets).expect("secrets serialise");
    Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Check orders without resolving the day: returns the messages the player
/// would get for void or redirected orders.
pub fn preview(world: &World, cid: CommunityId, orders: &[Order]) -> Vec<String> {
    let mut w = world.clone();
    let mut msgs = Vec::new();
    let mine = Orders::from([(cid, orders.to_vec())]);
    validate(&mut w, &mine, &mut msgs);
    let mut out: Vec<String> = msgs.into_iter().map(|(_, m)| m).collect();
    // Then play the day on a copy with only these orders: what can't be paid for when the day
    // resolves (bonds, pledges, aid) shows up now, worded as the Chronicle would say it.
    if !orders.is_empty() && world.outcome.is_none() {
        let mut w = world.clone();
        let rep = recalculate(&mut w, &mine);
        let me = name(world, cid);
        let failed = |m: &str| m.contains("could not") || m.contains("couldn't");
        for m in rep.private.into_iter().filter(|(c, m)| *c == cid && failed(m)).map(|(_, m)| m) {
            if !out.contains(&m) && !m.contains(" was void: ") {
                out.push(m);
            }
        }
        for e in rep.events.into_iter().filter(|e| e.starts_with(&me) && failed(e)) {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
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

/// `recruiting`: regions this community is recruiting into earlier in the
/// same order list — that counts as presence for later orders.
fn check(w: &World, cid: CommunityId, o: &Order, recruiting: &[RegionId]) -> Option<String> {
    let me = &w.communities[&cid];
    let region_ok = |r: RegionId| (r as usize) < w.regions.len();
    let present = |r: RegionId| w.present(cid, r) || recruiting.contains(&r);
    if o.turn_cost() <= 0 {
        return reject(w, cid, o, "no turns committed");
    }
    match *o {
        Order::Keep { region, ref key, .. } => {
            if !region_ok(region) {
                return reject(w, cid, o, "no such region");
            }
            // v4: KEEP tends the whole region (the key doesn't matter); v2/v3: one solved issue.
            let tend = w.config.issue_tree.as_ref().is_some_and(crate::tree::tending);
            if !tend && !w.regions[region as usize].solved.contains_key(key) {
                return reject(w, cid, o, "nothing solved by that name to keep there");
            }
            if !present(region) {
                return reject(w, cid, o, "no presence in that region");
            }
            None
        }
        Order::Recruit { region, .. } | Order::Campaign { region, .. } if !region_ok(region) => {
            reject(w, cid, o, "no such region")
        }
        Order::Recruit { region, .. } if !w.can_recruit(cid, region) => reject(
            w,
            cid,
            o,
            "that region doesn't border any region you (or an ally) are in — grow along the map's borders",
        ),
        Order::TackleIssue { region, issue, .. } => {
            if !region_ok(region) {
                return reject(w, cid, o, "no such region");
            }
            let r = &w.regions[region as usize];
            if !present(region) {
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
            if !present(region) {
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
        Order::Aid {
            target,
            supplies,
            credit,
            knowledge,
        } => {
            if target == cid || !w.communities.get(&target).is_some_and(|t| !t.shattered) {
                return reject(w, cid, o, "no such community to aid");
            }
            if supplies < 0 || credit < 0 || knowledge < 0 || supplies + credit + knowledge == 0 {
                return reject(w, cid, o, "nothing to give");
            }
            None
        }
        Order::Trade { credit } if credit <= 0 => reject(w, cid, o, "no credit offered"),
        Order::ProposePact { target, bond, days, .. } => {
            if target == cid || !w.communities.get(&target).is_some_and(|t| !t.shattered) {
                return reject(w, cid, o, "no such community");
            }
            if bond < 0 || !(3..=30).contains(&days) {
                return reject(w, cid, o, "bond must be ≥ 0 and length 3–30 days");
            }
            // An active pact ending within a day can be renewed.
            let open = w.pacts.iter().any(|p| {
                p.involves(cid)
                    && p.involves(target)
                    && (p.status == PactStatus::Proposed || (p.status == PactStatus::Active && p.until_day > w.day + 1))
            });
            if open {
                return reject(w, cid, o, "a pact or offer between you already exists");
            }
            None
        }
        Order::Scout { target, .. } | Order::Inform { target } => {
            if target == cid || !w.communities.get(&target).is_some_and(|t| !t.shattered) {
                return reject(w, cid, o, "no such community");
            }
            None
        }
        Order::AcceptPact { pact } => match w.pacts.iter().find(|p| p.id == pact) {
            Some(p) if p.b == cid && p.status == PactStatus::Proposed => None,
            _ => reject(w, cid, o, "no open offer with that id to you"),
        },
        Order::BreakPact { pact } => match w.pacts.iter().find(|p| p.id == pact) {
            Some(p) if p.involves(cid) && p.status == PactStatus::Active => None,
            _ => reject(w, cid, o, "no active pact of yours with that id"),
        },
        Order::Craft { .. } | Order::Send { .. } | Order::Swap { .. } => {
            if !w.config.parts {
                return reject(w, cid, o, "parts aren't part of this age");
            }
            crate::parts::check(w, cid, o).and_then(|why| reject(w, cid, o, &why))
        }
        _ => None,
    }
}

fn validate(w: &mut World, orders: &Orders, ev: &mut Vec<(CommunityId, String)>) -> Orders {
    let mut accepted = Orders::new();
    for (&cid, list) in orders {
        match w.communities.get(&cid) {
            Some(c) if !c.shattered => {}
            _ => continue,
        }
        let mut budget = w.communities[&cid].turns;
        let mut ok = Vec::new();
        let mut recruiting = Vec::new();
        for o in list {
            let o = &redirect_issue(w, cid, o, ev);
            if let Some(msg) = check(w, cid, o, &recruiting) {
                ev.push((cid, msg));
                continue;
            }
            if o.turn_cost() > budget {
                ev.push((cid, reject(w, cid, o, "not enough turns").unwrap()));
                continue;
            }
            budget -= o.turn_cost();
            if let Order::Recruit { region, .. } = *o {
                recruiting.push(region);
            }
            ok.push(o.clone());
        }
        w.communities.get_mut(&cid).unwrap().turns = budget;
        accepted.insert(cid, ok);
    }
    accepted
}

/// An issue that has already been solved: put the effort into the open
/// issue in that region closest to completion instead of voiding the order.
fn redirect_issue(w: &World, cid: CommunityId, o: &Order, ev: &mut Vec<(CommunityId, String)>) -> Order {
    if let Order::TackleIssue {
        region,
        issue,
        turns,
        knowledge,
    } = *o
    {
        if let Some(r) = w.regions.get(region as usize) {
            if !r.issues.iter().any(|i| i.id == issue) {
                if let Some(best) = r
                    .issues
                    .iter()
                    .max_by_key(|i| (i.progress * 1000 / i.required.max(1), i.id))
                {
                    ev.push((
                        cid,
                        format!(
                            "Issue #{issue} in {} {}; your effort went to issue #{} instead.",
                            r.name,
                            if issue < w.next_issue_id {
                                "was already solved"
                            } else {
                                "doesn't exist"
                            },
                            best.id
                        ),
                    ));
                    return Order::TackleIssue {
                        region,
                        issue: best.id,
                        turns,
                        knowledge,
                    };
                }
            }
        }
    }
    o.clone()
}

fn each(orders: &Orders) -> impl Iterator<Item = (CommunityId, &Order)> {
    orders.iter().flat_map(|(&c, l)| l.iter().map(move |o| (c, o)))
}

// ------------------------------------------------------------------- phases

fn kind_name(k: PactKind) -> &'static str {
    match k {
        PactKind::Truce => "truce",
        PactKind::Alliance => "alliance",
    }
}

/// Break a pact: the breaker's bond goes to the partner (who also gets their
/// own back), the breaker loses a quarter of its trust and carries a public
/// betrayal mark.
pub(crate) fn break_pact(w: &mut World, idx: usize, by: CommunityId, ev: &mut Vec<String>) {
    let day = w.day;
    let p = &mut w.pacts[idx];
    if p.status != PactStatus::Active {
        return;
    }
    p.status = PactStatus::Broken { by, day };
    let (partner, bond, kind) = (p.other(by), p.bond, p.kind);
    let b = w.communities.get_mut(&by).unwrap();
    b.res.trust -= b.res.trust / 4;
    b.betrayals += 1;
    let bname = b.name.clone();
    let t = w.communities.get_mut(&partner).unwrap();
    t.res.credit += bond * 2;
    let tname = t.name.clone();
    ev.push(format!(
        "{bname} broke its {} with {tname}. The bond of {bond} credit is forfeit to {tname}.",
        kind_name(kind)
    ));
}

fn pacts(w: &mut World, orders: &Orders, ev: &mut Vec<String>, private: &mut Vec<(CommunityId, String)>) {
    for (cid, o) in each(orders) {
        let Order::BreakPact { pact } = *o else { continue };
        if let Some(i) = w.pacts.iter().position(|p| p.id == pact) {
            break_pact(w, i, cid, ev);
        }
    }
    for (cid, o) in each(orders) {
        let Order::AcceptPact { pact } = *o else { continue };
        let Some(i) = w
            .pacts
            .iter()
            .position(|p| p.id == pact && p.status == PactStatus::Proposed)
        else {
            continue;
        };
        let bond = w.pacts[i].bond;
        let c = w.communities.get_mut(&cid).unwrap();
        if c.res.credit < bond {
            private.push((
                cid,
                format!("You could not post the {bond} credit bond for pact #{pact}."),
            ));
            continue;
        }
        c.res.credit -= bond;
        let day = w.day;
        let p = &mut w.pacts[i];
        p.status = PactStatus::Active;
        p.until_day = day + p.days - 1;
        let (a, b, kind, days) = (p.a, p.b, p.kind, p.days);
        ev.push(format!(
            "{} and {} sealed a {}-day {} (bond {bond} credit each).",
            name(w, a),
            name(w, b),
            days,
            kind_name(kind)
        ));
    }
    for (cid, o) in each(orders) {
        let Order::ProposePact {
            target,
            kind,
            bond,
            days,
        } = *o
        else {
            continue;
        };
        let c = w.communities.get_mut(&cid).unwrap();
        if c.res.credit < bond {
            private.push((
                cid,
                format!("You could not post the {bond} credit bond for your pact offer."),
            ));
            continue;
        }
        c.res.credit -= bond;
        let id = w.pacts.iter().map(|p| p.id + 1).max().unwrap_or(0);
        w.pacts.push(Pact {
            id,
            kind,
            a: cid,
            b: target,
            bond,
            days,
            proposed_day: w.day,
            until_day: 0,
            status: PactStatus::Proposed,
        });
        let (me, them) = (name(w, cid), name(w, target));
        private.push((
            cid,
            format!(
                "You offered {them} a {days}-day {} with a {bond} credit bond (pact #{id}).",
                kind_name(kind)
            ),
        ));
        private.push((
            target,
            format!(
                "{me} offers you a {days}-day {} with a {bond} credit bond each (pact #{id}). Accept with AcceptPact today or it lapses.",
                kind_name(kind)
            ),
        ));
    }
}

fn expire_pacts(w: &mut World, ev: &mut Vec<String>, private: &mut Vec<(CommunityId, String)>) {
    let day = w.day;
    for i in 0..w.pacts.len() {
        let p = w.pacts[i].clone();
        let gone = |w: &World, c| w.communities[&c].shattered;
        match p.status {
            PactStatus::Proposed if day > p.proposed_day || gone(w, p.b) => {
                w.pacts[i].status = PactStatus::Lapsed;
                if let Some(a) = w.communities.get_mut(&p.a) {
                    a.res.credit += p.bond;
                }
                private.push((p.a, format!("Your pact offer #{} lapsed; bond returned.", p.id)));
            }
            PactStatus::Active if day >= p.until_day || gone(w, p.a) || gone(w, p.b) => {
                w.pacts[i].status = PactStatus::Kept;
                for c in [p.a, p.b] {
                    let c = w.communities.get_mut(&c).unwrap();
                    if !c.shattered {
                        c.res.credit += p.bond;
                        c.res.trust += 5;
                    }
                }
                ev.push(format!(
                    "The {} between {} and {} ran its course, kept by both.",
                    kind_name(p.kind),
                    name(w, p.a),
                    name(w, p.b)
                ));
            }
            _ => {}
        }
    }
}

fn produce(w: &mut World, orders: &Orders) {
    for (cid, o) in each(orders) {
        let Order::Produce { turns } = *o else { continue };
        let top = crate::tree::top_effects(w, cid);
        // rules-14: a home region's production perks (a seed swap, a well pump) for everyone living there.
        let home = crate::tree::region_effects(w, w.communities[&cid].home as usize).0;
        let c = w.communities.get_mut(&cid).unwrap();
        let (mut s, mut cr, mut k) = (
            3 + top.produce_supplies + home.produce_supplies,
            1 + top.produce_credit + home.produce_credit,
            1 + top.produce_knowledge + home.produce_knowledge,
        );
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
        c.res.supplies += turns * s * scale / 100;
        c.res.credit += turns * cr * scale / 100;
        c.res.knowledge += turns * k * scale / 100;
    }
}

fn trade(w: &mut World, orders: &Orders, private: &mut Vec<(CommunityId, String)>) {
    for (cid, o) in each(orders) {
        let Order::Trade { credit } = *o else { continue };
        let home = w.communities[&cid].home as usize;
        let ledger = w.regions[home].has_commons(CommonsKind::Ledger);
        let devalued = hit_by(w, Emergency::Devaluation, home);
        let trade_pct = crate::tree::top_effects(w, cid).trade_pct;
        let c = w.communities.get_mut(&cid).unwrap();
        let spent = credit.min(c.res.credit);
        let mut rate = w.config.trade_rate_pct;
        if ledger {
            rate += rate / 2;
        }
        if devalued {
            rate /= 2;
        }
        rate = rate * (100 + trade_pct).max(0) / 100;
        let got = spent * rate / 100;
        c.res.credit -= spent;
        c.res.supplies += got;
        private.push((cid, format!("You traded {spent} credit for {got} supplies.")));
    }
}

fn aid(w: &mut World, orders: &Orders, private: &mut Vec<(CommunityId, String)>) {
    for (cid, o) in each(orders) {
        let Order::Aid {
            target,
            supplies,
            credit,
            knowledge,
        } = *o
        else {
            continue;
        };
        let giver = w.communities.get_mut(&cid).unwrap();
        let s = supplies.min(giver.res.supplies);
        let cr = credit.min(giver.res.credit);
        let k = knowledge.min(giver.res.knowledge);
        giver.res.supplies -= s;
        giver.res.credit -= cr;
        giver.res.knowledge -= k;
        // Envoys know how to make help go further — and get noticed for it.
        let envoy = giver.has(Focus::Envoys);
        let bonus = |v: i64| if envoy { v + v / 4 } else { v };
        let total = s + cr + k;
        giver.score += if envoy { total / 8 } else { total / 15 };
        giver.res.trust += if envoy { total / 25 } else { total / 50 };
        let gname = giver.name.clone();
        let t = w.communities.get_mut(&target).unwrap();
        let (s2, c2, k2) = (bonus(s), bonus(cr), bonus(k));
        t.res.supplies += s2;
        t.res.credit += c2;
        t.res.knowledge += k2;
        t.morale = (t.morale + 20).min(1000);
        let tname = t.name.clone();
        private.push((
            cid,
            format!("You sent aid to {tname}: {s2} supplies, {c2} credit, {k2} knowledge."),
        ));
        private.push((
            target,
            format!("{gname} quietly sent you aid: {s2} supplies, {c2} credit, {k2} knowledge."),
        ));
    }
}

fn gather(w: &mut World, orders: &Orders) {
    let (per_m, per_s) = (w.config.gather_morale, w.config.gather_supplies);
    for (cid, o) in each(orders) {
        let Order::Gather { turns } = *o else { continue };
        let c = w.communities.get_mut(&cid).unwrap();
        // Limited by the supplies available to share.
        let affordable = if per_s > 0 { c.res.supplies / per_s } else { turns };
        let t = turns.min(affordable);
        c.res.supplies -= t * per_s;
        c.morale = (c.morale + t * per_m).min(1000);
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
        let recruit_pct = crate::tree::region_effects(w, region as usize).0.recruit_pct;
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
        c.res.people += base * mult / 1000 * (100 + recruit_pct).max(0) / 100 + from_diaspora;
        *r.influence.entry(cid).or_insert(0) += turns * 3;
        c.exposure += if c.has(Focus::Wardens) { turns * 4 } else { turns * 8 };
        clamp_permille(&mut c.exposure);
    }
}

/// rules-11: is a state of emergency of this kind in force today (it lands on its day and lasts
/// `emergency_days`)?
pub fn emergency_active(w: &World, kind: Emergency) -> bool {
    let days = w.config.emergency_days.max(1) as u32;
    w.config.emergency_grip > 0 && w.emergencies.iter().any(|e| e.kind == kind && w.day >= e.day && w.day < e.day + days)
}

/// rules-11: does this region suffer the emergency (in force and no standing shield there)?
fn hit_by(w: &World, kind: Emergency, region: usize) -> bool {
    emergency_active(w, kind) && !w.regions[region].has_commons(kind.shield())
}

/// Returns (region index, tier) of each completed issue, for replacement.
fn issues(w: &mut World, orders: &Orders, ev: &mut Vec<String>) -> Vec<(usize, i64)> {
    for (cid, o) in each(orders) {
        let Order::TackleIssue {
            region,
            issue,
            turns,
            knowledge,
        } = *o
        else {
            continue;
        };
        let kp = w.config.knowledge_progress;
        let blackout = hit_by(w, Emergency::Blackout, region as usize);
        let progress_pct = crate::tree::region_effects(w, region as usize).0.progress_pct;
        let c = w.communities.get_mut(&cid).unwrap();
        let r = &mut w.regions[region as usize];
        let Some(i) = r.issues.iter_mut().find(|i| i.id == issue) else {
            continue;
        };
        let mut p = turns * (1 + c.res.people.min(200) / 10);
        if c.has(i.need) {
            p *= 2;
        }
        let k = knowledge.clamp(0, c.res.knowledge);
        c.res.knowledge -= k;
        p += k * kp;
        p = p * (100 + progress_pct).max(0) / 100;
        if blackout {
            p /= 2;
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
            let issue_cut = w.config.issue_grip * t * w.cut_scale_pm() / 1000;
            let r = &mut w.regions[ri];
            let grip_before: i64 = r.grip.iter().sum();
            for g in r.grip.iter_mut() {
                *g -= issue_cut;
                clamp_permille(g);
            }
            let cut = grip_before - r.grip.iter().sum::<i64>();
            r.compliance -= w.config.issue_compliance * t;
            clamp_permille(&mut r.compliance);
            for (&cid, &contrib) in &issue.contributions {
                let share = contrib * 1000 / total;
                let c = w.communities.get_mut(&cid).unwrap();
                if c.shattered {
                    continue;
                }
                // Score is grip removed, split by contribution.
                c.score += cut * share / 1000;
                c.res.trust += (5 * t * share / 1000).max(1) + if joint { 2 * t } else { 0 };
                c.res.people += 3 * t * share / 1000;
                c.exposure += 5 * t;
                c.morale = (c.morale + 30).min(1000);
                if joint && c.has(Focus::Envoys) {
                    c.res.trust += 2 * t;
                }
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
            if !issue.key.is_empty() {
                crate::tree::solve(w, ri, &issue);
            }
            completed.push((ri, t));
        }
    }
    completed
}

/// rules-12: KEEP a solved tree issue: its perk stays active and it can't be dismantled for a while.
fn keep(w: &mut World, orders: &Orders, ev: &mut Vec<String>) {
    let day = w.day;
    // v4 (ADR-0044 §6): turns from anyone present pool per region; a full pool tends every
    // service there for `maintain_every_days`.
    let need = w.config.issue_tree.as_ref().map_or(0, |t| t.rules.tend_turns);
    for (_, o) in each(orders) {
        if let Order::Keep { region, ref key, turns } = *o {
            if need > 0 {
                if let Some(r) = w.regions.get_mut(region as usize) {
                    r.tend_pool += turns;
                }
            } else if let Some(s) = w.regions.get_mut(region as usize).and_then(|r| r.solved.get_mut(key)) {
                s.kept = day;
            }
        }
    }
    if need > 0 {
        for r in w.regions.iter_mut().filter(|r| r.tend_pool >= need) {
            r.tended = day;
            r.tend_pool = 0;
            ev.push(format!("{}'s services were tended: they keep running for another stretch.", r.name));
        }
    }
}

fn commons(w: &mut World, orders: &Orders, ev: &mut Vec<String>) {
    for (cid, o) in each(orders) {
        match *o {
            Order::BuildCommons { region, kind } => {
                // rules-14: a workshop in the region makes pledges cheaper (v3 trees only).
                let pct = match w.config.issue_tree.as_ref() {
                    Some(t) if t.version >= 3 => crate::tree::region_effects(w, region as usize).0.build_cost_pct,
                    _ => 0,
                };
                let scale = |v: i64| v * (100 + pct).max(0) / 100;
                let cost = &Resources { supplies: scale(BUILD_COST.supplies), credit: scale(BUILD_COST.credit), knowledge: scale(BUILD_COST.knowledge), ..BUILD_COST };
                let c = w.communities.get_mut(&cid).unwrap();
                if c.res.supplies < cost.supplies || c.res.credit < cost.credit || c.res.knowledge < cost.knowledge {
                    ev.push(format!("{} could not afford to pledge toward a {:?}.", c.name, kind));
                    continue;
                }
                c.res.supplies -= cost.supplies;
                c.res.credit -= cost.credit;
                c.res.knowledge -= cost.knowledge;
                c.score += w.config.commons_score;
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
                // quick games: a pledge opens the site; the parts build it (parts::build_sites)
                if !w.config.parts && m.pledges.values().sum::<i64>() >= needed {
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

/// Returns the grip each region's campaigns cut today, before clamping (rules-6: it blunts a
/// crackdown there, so holding a freed region with campaigns counts even at grip 0).
fn campaigns(w: &mut World, orders: &Orders, ev: &mut Vec<String>) -> BTreeMap<(RegionId, usize), i64> {
    let mut defence: BTreeMap<(RegionId, usize), i64> = BTreeMap::new();
    for (cid, o) in each(orders) {
        let Order::Campaign { region, house, turns } = *o else {
            continue;
        };
        let blackout = hit_by(w, Emergency::Blackout, region as usize);
        let perk_pct = crate::tree::region_effects(w, region as usize).1.get(&house).copied().unwrap_or(0);
        let c = w.communities.get_mut(&cid).unwrap();
        let matched = c.focus.iter().any(|&f| house.countered_by(f));
        let base = if matched { 8 } else { 4 };
        let mut power = turns * base * (100 + c.res.people.min(300) / 2) / 100;
        if blackout {
            power /= 2;
        }
        power = power * (100 + perk_pct).max(0) / 100;
        let ce = w.config.campaign_exposure;
        c.exposure += if c.has(Focus::Wardens) {
            turns * ce / 2
        } else {
            turns * ce
        };
        clamp_permille(&mut c.exposure);
        c.res.trust += turns * w.config.campaign_trust_per_10 / 10;
        let cname = c.name.clone();
        let day = w.day;
        let scale = w.cut_scale_pm();
        let r = &mut w.regions[region as usize];
        r.compliance -= power * w.config.campaign_compliance_pct / 100;
        clamp_permille(&mut r.compliance);
        r.respite_until[house.idx()] = r.respite_until[house.idx()].max(day + 1 + w.config.campaign_respite_days);
        let g = &mut r.grip[house.idx()];
        let before = *g;
        let cut = power * w.config.campaign_grip_pct / 100 * scale / 1000;
        *defence.entry((region, house.idx())).or_insert(0) += cut;
        *g -= cut;
        clamp_permille(g);
        let removed = before - *g;
        w.communities.get_mut(&cid).unwrap().score += removed;
        let r = &w.regions[region as usize];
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
    defence
}

fn conflict(w: &mut World, orders: &Orders, rng: &mut Rng, ev: &mut Vec<String>) {
    let snapshot: Vec<BTreeMap<CommunityId, i64>> = w.regions.iter().map(|r| r.influence.clone()).collect();
    let morale_snapshot: BTreeMap<CommunityId, i64> = w.communities.iter().map(|(&k, c)| (k, c.morale)).collect();
    let mut infl_delta: BTreeMap<(usize, CommunityId), i64> = BTreeMap::new();
    // Communities rally when besieged: every earlier attack today on the same
    // target in the same region makes the next one harder.
    let mut sieges: BTreeMap<(usize, CommunityId), i64> = BTreeMap::new();
    // Successful pushes against each community today (for `contest_cap`).
    let mut pushed: BTreeMap<CommunityId, i64> = BTreeMap::new();

    for (cid, o) in each(orders) {
        match *o {
            Order::Contest { region, target, turns } => {
                let ri = region as usize;
                // Attacking a pact partner is betrayal: it breaks the pact,
                // but the partner is caught off guard.
                let betrayal = w.pacts.iter().position(|p| p.binds(cid, target));
                if let Some(i) = betrayal {
                    break_pact(w, i, cid, ev);
                }
                let def_inf = snapshot[ri].get(&target).copied().unwrap_or(0);
                let defender_wardens = w.communities[&target].has(Focus::Wardens);
                let mut att = turns * 3 + rng.below(turns * 3 + 1);
                let mut def = def_inf / 8 + rng.below(def_inf / 8 + 1);
                if defender_wardens {
                    def += def / 2;
                }
                if betrayal.is_some() {
                    att *= 2;
                } else {
                    // Allies present in the region stand with the defender.
                    let support: i64 = w
                        .allies(target)
                        .iter()
                        .filter(|&&a| a != cid)
                        .map(|a| snapshot[ri].get(a).copied().unwrap_or(0) / 8)
                        .sum();
                    def += support;
                    let prior = sieges.entry((ri, target)).or_insert(0);
                    def += def * *prior / 2;
                    *prior += 1;
                }
                let (an, tn, rn) = (name(w, cid), name(w, target), w.regions[ri].name.clone());
                let capped = w.config.contest_cap > 0 && pushed.get(&target).copied().unwrap_or(0) >= w.config.contest_cap;
                if capped {
                    ev.push(format!("{an} tried to push {tn} out of {rn}, but {tn} had already been pushed today and held firm."));
                } else if att > def {
                    *pushed.entry(target).or_insert(0) += 1;
                    let most = if w.config.contest_take_pct > 0 {
                        (def_inf * w.config.contest_take_pct / 100).max(1)
                    } else {
                        def_inf
                    };
                    let moved = ((att - def) * 2).min(most);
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
                if let Some(i) = w.pacts.iter().position(|p| p.binds(cid, target)) {
                    break_pact(w, i, cid, ev);
                }
                let m = morale_snapshot[&target];
                let (an, tn) = (name(w, cid), name(w, target));
                let home = w.communities[&target].home as usize;
                let threshold = w.config.poach_threshold;
                if m < threshold {
                    let t = &w.communities[&target];
                    let moved = (turns * (threshold - m) / 100).min(t.res.people / 4);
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

// -------------------------------------------------------------------- intel

fn intel(
    w: &mut World,
    orders: &Orders,
    rng: &mut Rng,
    ev: &mut Vec<String>,
    private: &mut Vec<(CommunityId, String)>,
    secrets: &mut Vec<String>,
) {
    let day = w.day;
    // Existing scouts may be caught.
    let mut kept = Vec::new();
    for post in std::mem::take(&mut w.scouts) {
        if day > post.until_day || w.communities[&post.target].shattered || w.communities[&post.owner].shattered {
            continue;
        }
        let t = &w.communities[&post.target];
        let mut catch = w.config.scout_catch_pct;
        if t.has(Focus::Wardens) {
            catch += 20;
        }
        if w.regions[t.home as usize].has_commons(CommonsKind::Mesh) {
            catch += 10;
        }
        if rng.below(100) < catch {
            scout_caught(w, post.owner, post.target, ev);
        } else {
            kept.push(post);
        }
    }
    w.scouts = kept;

    for (cid, o) in each(orders) {
        match *o {
            Order::Scout { target, turns } => {
                let mut odds = (40 + 10 * turns).min(90);
                if w.communities[&target].has(Focus::Wardens) {
                    odds -= 25;
                }
                let tn = name(w, target);
                if rng.below(100) < odds {
                    w.scouts.retain(|s| !(s.owner == cid && s.target == target));
                    let until_day = day + w.config.scout_days;
                    w.scouts.push(ScoutPost {
                        owner: cid,
                        target,
                        until_day,
                    });
                    private.push((
                        cid,
                        format!("Your scout is inside {tn}. Reports run through day {}.", until_day + 1),
                    ));
                } else if rng.below(100) < 50 {
                    scout_caught(w, cid, target, ev);
                } else {
                    private.push((
                        cid,
                        format!("Your scout could not get into {tn}, but slipped away unseen."),
                    ));
                }
            }
            Order::Inform { target } => {
                let (iname, tname) = (name(w, cid), name(w, target));
                // A scout inside the informer sees it happen.
                let watched = w.scouts.iter().any(|s| s.owner == target && s.target == cid);
                let offer = w
                    .offers
                    .iter()
                    .position(|f| f.to == cid && f.target == target && f.day + 1 == day);
                let pay = match offer {
                    Some(i) => w.offers.remove(i).credit,
                    None => w.config.inform_reward,
                };
                let t = w.communities.get_mut(&target).unwrap();
                t.exposure = (t.exposure + w.config.inform_exposure).min(1000);
                let wardens = t.has(Focus::Wardens);
                w.communities.get_mut(&cid).unwrap().res.credit += pay;
                secrets.push(format!("{iname} informed on {tname} to the Concord for {pay} credit."));
                let mut catch = w.config.inform_catch_pct;
                if wardens {
                    catch += 20;
                }
                if watched || rng.below(100) < catch {
                    let c = w.communities.get_mut(&cid).unwrap();
                    c.res.trust -= c.res.trust / 3;
                    c.betrayals += 1;
                    ev.push(format!(
                        "{iname} was caught informing on {tname} to the Concord{}.",
                        if watched { " — seen by a scout" } else { "" }
                    ));
                    if let Some(i) = w.pacts.iter().position(|p| p.binds(cid, target)) {
                        break_pact(w, i, cid, ev);
                    }
                    divide_and_rule(w, w.communities[&target].home as usize);
                } else {
                    private.push((
                        cid,
                        format!("The Concord paid you {pay} credit for what you told them about {tname}."),
                    ));
                    private.push((
                        target,
                        "Someone informed on you to the Concord. Your exposure jumped — you don't know who.".into(),
                    ));
                }
            }
            _ => {}
        }
    }
}

fn scout_caught(w: &mut World, owner: CommunityId, target: CommunityId, ev: &mut Vec<String>) {
    let (on, tn) = (name(w, owner), name(w, target));
    let c = w.communities.get_mut(&owner).unwrap();
    c.res.trust -= c.res.trust / 10;
    ev.push(format!("A scout from {on} was caught spying on {tn}."));
    w.scouts.retain(|s| !(s.owner == owner && s.target == target));
    let home = w.communities[&target].home as usize;
    divide_and_rule(w, home);
}

/// The Patronage looks for someone to turn against the current leader.
fn bribes(w: &mut World, rng: &mut Rng, private: &mut Vec<(CommunityId, String)>) {
    let day = w.day;
    w.offers.retain(|f| f.day + 1 >= day);
    let alive: Vec<&Community> = w.communities.values().filter(|c| !c.shattered).collect();
    let Some(leader) = alive.iter().max_by_key(|c| (c.score, c.id)).map(|c| c.id) else {
        return;
    };
    if alive.len() < 3 || w.communities[&leader].score == 0 || !rng.chance(500) {
        return;
    }
    // The hungriest or unhappiest community is the easiest to buy.
    let mark = alive
        .iter()
        .filter(|c| c.id != leader)
        .min_by_key(|c| (c.morale + c.res.credit * 5 + rng.below(200), c.id))
        .map(|c| c.id)
        .unwrap();
    let credit = w.config.bribe_reward;
    w.offers.push(ConcordOffer {
        to: mark,
        target: leader,
        credit,
        day,
    });
    private.push((
        mark,
        format!(
            "A Patronage agent approaches you quietly: inform on {} (Inform order) tomorrow and receive {credit} credit.",
            name(w, leader)
        ),
    ));
}

// ------------------------------------------------------------------ concord

fn concord(
    w: &mut World,
    rng: &mut Rng,
    ev: &mut Vec<String>,
    private: &mut Vec<(CommunityId, String)>,
    defence: &BTreeMap<(RegionId, usize), i64>,
) {
    let day = w.day;
    let strength: i64 = w
        .communities
        .values()
        .filter(|c| !c.shattered)
        .map(|c| c.res.people + c.res.trust)
        .sum();
    let mut per_house = 1 + strength / w.config.attention_per_strength.max(1);
    let mut raid_cap = w.config.raids_per_community;
    if w.accord_streak > 0 {
        per_house *= 2; // the final crackdown
        raid_cap *= 2;
    }
    let mut raided: BTreeMap<CommunityId, i64> = BTreeMap::new();

    for house in House::ALL {
        let h = house.idx();
        // rules-9: a seat chose whom this house watches today (raids come only from these).
        if let Some(plan) = w.house_plans.get(&house) {
            let picked: Vec<CommunityId> = plan
                .watch
                .iter()
                .copied()
                .filter(|id| w.communities.get(id).is_some_and(|c| !c.shattered && !c.is_protected(day)))
                .take(per_house as usize)
                .collect();
            raid_watched(w, rng, ev, private, house, &picked, raid_cap, &mut raided);
            continue;
        }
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

        let picked: Vec<CommunityId> = scored.iter().take(per_house as usize).map(|&(_, c)| c).collect();
        raid_watched(w, rng, ev, private, house, &picked, raid_cap, &mut raided);
    }

    crackdowns(w, rng, ev, defence);

    // Recovery: legitimacy slowly returns; grip and compliance creep back.
    w.concord.legitimacy = (w.concord.legitimacy + w.config.legitimacy_recovery).min(1000);
    clamp_permille(&mut w.concord.legitimacy);
    // Table scaling: a shorter age recovers proportionally faster, so its total drift is the same.
    let drift = (w.config.grip_drift * w.concord.legitimacy + 999) / 1000;
    let day = w.day;
    let recovery: Vec<i64> = (0..w.regions.len()).map(|ri| crate::tree::region_effects(w, ri).0.grip_recovery_pct).collect();
    for (ri, r) in w.regions.iter_mut().enumerate() {
        let drift = drift * (100 + recovery[ri]).max(0) / 100;
        for (h, g) in r.grip.iter_mut().enumerate() {
            if day >= r.respite_until[h] {
                *g = (*g + drift).min(1000);
            }
        }
        r.compliance = (r.compliance + 2).min(1000);
    }
}

/// Raids by one house on the communities it watches today (bots' choice or a seat's plan).
#[allow(clippy::too_many_arguments)]
fn raid_watched(
    w: &mut World,
    rng: &mut Rng,
    ev: &mut Vec<String>,
    private: &mut Vec<(CommunityId, String)>,
    house: House,
    watched: &[CommunityId],
    raid_cap: i64,
    raided: &mut BTreeMap<CommunityId, i64>,
) {
    for &cid in watched {
            if raided.get(&cid).copied().unwrap_or(0) >= raid_cap {
                continue;
            }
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
            let raid_pct = crate::tree::region_effects(w, home).0.raid_pct;
            chance = chance * (100 + raid_pct).max(0) / 100;
            if !rng.chance(chance) {
                continue;
            }
            *raided.entry(cid).or_insert(0) += 1;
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
            private.push((cid, format!("You were raided by {}: {what}. Morale -30.", house.name())));
    }
}

/// rules-6: the Concord pushes back. Today's announced crackdown lands (every house's grip in that
/// region rises by `crackdown_grip`, less what campaigns there cut today), then the next one is
/// announced — against one of the two freed regions closest to falling back — so the table has a
/// day to decide whether to defend it.
fn crackdowns(w: &mut World, rng: &mut Rng, ev: &mut Vec<String>, defence: &BTreeMap<(RegionId, usize), i64>) {
    if w.config.house_seats > 0 {
        house_crackdowns(w, ev, defence);
        return;
    }
    let size = w.config.crackdown_grip;
    if size <= 0 {
        return;
    }
    let day = w.day;
    if let Some(cd) = w.crackdown.take() {
        if cd.day == day {
            let blunted = defence.iter().filter(|((r, _), _)| *r == cd.region).map(|(_, v)| *v).sum::<i64>().min(size);
            let hit = size - blunted;
            let r = &mut w.regions[cd.region as usize];
            if hit > 0 {
                for g in r.grip.iter_mut() {
                    *g = (*g + hit).min(1000);
                }
                r.compliance = (r.compliance + hit / 2).min(1000);
                ev.push(if blunted > 0 {
                    format!(
                        "The Concord cracked down in {}: every house's grip +{hit} (campaigns there blunted {blunted} of {size}).",
                        r.name
                    )
                } else {
                    format!("The Concord cracked down in {}: every house's grip +{hit}. Nobody defended it.", r.name)
                });
            } else {
                ev.push(format!(
                    "The undergrowth held {} against the Concord's crackdown: campaigns there blunted all of it.",
                    r.name
                ));
            }
        } else if cd.day > day {
            w.crackdown = Some(cd);
            return;
        }
    }
    if w.outcome.is_some() {
        return;
    }
    let threshold = w.config.accord_grip_threshold;
    let mut freed: Vec<(i64, RegionId)> = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() < threshold)
        .map(|r| (threshold - r.avg_grip(), r.id))
        .collect();
    let total = w.regions.len() as i64;
    if freed.is_empty() || (freed.len() as i64) * 1000 < w.config.crackdown_from_pm * total {
        return;
    }
    freed.sort();
    let pick = freed[rng.below(freed.len().min(2) as i64) as usize].1;
    let r = &w.regions[pick as usize];
    ev.push(format!(
        "The Concord gathers its houses against {}: tomorrow it cracks down there (+{size} grip to every house) — campaigns in {} tomorrow blunt it.",
        r.name, r.name
    ));
    w.crackdown = Some(Crackdown { region: pick, day: day + 1 });
}

/// rules-9: the houses' own crackdowns. Today's land (that house's grip in the region rises by
/// `house_crackdown_grip`, less what campaigns against that house there cut today); then each
/// house's plan may announce one for tomorrow — public, so the table has a day to answer.
/// rules-11 (ADR-0043): a state of emergency announced yesterday lands today: every house's grip
/// rises in each region without the matching commons; a devaluation or bank closure takes credit
/// or supplies from communities whose home lacks it (a blackout halves work there instead, in
/// `issues` and `campaigns`, while it lasts). Then at most one new emergency is announced for
/// tomorrow — the first house in house order proposing a kind not yet used — at a legitimacy cost.
fn emergencies(w: &mut World, ev: &mut Vec<String>) {
    let g = w.config.emergency_grip;
    if g <= 0 {
        return;
    }
    let day = w.day;
    if let Some(e) = w.emergencies.iter().find(|e| e.day == day).cloned() {
        let shield = e.kind.shield();
        let mut hit = Vec::new();
        for r in w.regions.iter_mut().filter(|r| !r.has_commons(shield)) {
            for v in r.grip.iter_mut() {
                *v = (*v + g).min(1000);
            }
            hit.push(r.name.clone());
        }
        let pct = w.config.emergency_loss_pct.clamp(0, 100);
        let homes: Vec<(CommunityId, bool)> = w.communities.values().map(|c| (c.id, w.regions[c.home as usize].has_commons(shield))).collect();
        for (cid, shielded) in homes {
            if shielded || pct == 0 {
                continue;
            }
            let c = w.communities.get_mut(&cid).unwrap();
            match e.kind {
                Emergency::Devaluation => c.res.credit -= c.res.credit * pct / 100,
                Emergency::BankClosure => c.res.supplies -= c.res.supplies * pct / 100,
                Emergency::Blackout => {}
            }
        }
        let what = match e.kind {
            Emergency::Blackout => format!("work there is halved for {} days", w.config.emergency_days.max(1)),
            Emergency::Devaluation => format!("communities whose home has no Ledger lose {pct}% of their credit, and trade there is halved for {} days", w.config.emergency_days.max(1)),
            Emergency::BankClosure => format!("communities whose home has no Vault lose {pct}% of their supplies"),
        };
        ev.push(format!(
            "STATE OF EMERGENCY: {} by {}. Every house's grip +{g} in {} region(s) without a {:?} ({}); {what}.",
            e.kind.name(),
            e.house.name(),
            hit.len(),
            shield,
            if hit.is_empty() { "none".to_string() } else { hit.join(", ") }
        ));
    }
    if w.emergencies.iter().any(|e| e.day > day) {
        return; // one announced already
    }
    let max = if w.config.emergency_max > 0 { w.config.emergency_max as usize } else { Emergency::ALL.len() };
    if w.emergencies.len() >= max {
        return; // the age's budget is spent
    }
    let proposal = w
        .house_plans
        .iter()
        .find_map(|(h, p)| p.emergency.filter(|k| !w.emergencies.iter().any(|e| e.kind == *k)).map(|k| (*h, k)));
    if let Some((house, kind)) = proposal {
        w.concord.legitimacy = (w.concord.legitimacy - w.config.emergency_legitimacy).max(0);
        w.emergencies.push(EmergencyRec { kind, house, day: day + 1 });
        ev.push(format!(
            "{} declares {} for tomorrow: every region without a standing {:?} will be hit. Build or finish one there today if you can.",
            capitalise(house.name()),
            kind.name(),
            kind.shield()
        ));
    }
}

fn house_crackdowns(w: &mut World, ev: &mut Vec<String>, defence: &BTreeMap<(RegionId, usize), i64>) {
    emergencies(w, ev);
    crate::tree::dismantles(w, ev);
    let size = w.config.house_crackdown_grip.max(1);
    let day = w.day;
    let (today, later): (Vec<HouseCrackdown>, Vec<HouseCrackdown>) =
        std::mem::take(&mut w.house_crackdowns).into_iter().partition(|c| c.day == day);
    w.house_crackdowns = later.into_iter().filter(|c| c.day > day).collect();
    for c in today {
        let h = c.house.idx();
        // rules-10: a weakened Concord meets stiffer resistance — campaigns count ×(2 − legit/1000).
        let raw = defence.get(&(c.region, h)).copied().unwrap_or(0);
        let raw = if w.config.crackdown_legitimacy > 0 { raw * (2000 - w.concord.legitimacy.clamp(0, 1000)) / 1000 } else { raw };
        let blunted = raw.min(size);
        let hit = size - blunted;
        let Some(r) = w.regions.get_mut(c.region as usize) else { continue };
        r.grip[h] = (r.grip[h] + hit).min(1000);
        r.compliance = (r.compliance + hit / 4).min(1000);
        ev.push(if hit == 0 {
            format!("The undergrowth held {} against {}'s crackdown: campaigns against it there blunted all of it.", r.name, c.house.name())
        } else {
            format!("{} cracked down in {}: its grip +{hit} (campaigns against it there blunted {blunted} of {size}).", capitalise(c.house.name()), r.name)
        });
    }
    if w.outcome.is_some() {
        return;
    }
    let mut plans: Vec<(House, RegionId)> = w.house_plans.iter().filter_map(|(h, p)| p.crackdown.map(|r| (*h, r))).collect();
    // rules-10: only where the regime is losing ground (free or nearly free regions).
    if w.config.crackdown_below > 0 {
        let below = w.config.crackdown_below;
        plans.retain(|(_, r)| w.regions.get(*r as usize).is_some_and(|reg| reg.avg_grip() < below));
    }
    // rules-10: the Concord's crackdowns are shared — the most-proposed regions first (ties: the
    // first proposing house in house order), up to the daily number.
    if w.config.concord_crackdowns_per_day > 0 {
        let mut votes: BTreeMap<RegionId, (usize, House)> = BTreeMap::new();
        for (h, r) in &plans {
            let e = votes.entry(*r).or_insert((0, *h));
            e.0 += 1;
            if *h < e.1 {
                e.1 = *h;
            }
        }
        let mut ranked: Vec<(usize, RegionId, House)> = votes.into_iter().map(|(r, (n, h))| (n, r, h)).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)).then(a.1.cmp(&b.1)));
        plans = ranked.into_iter().take(w.config.concord_crackdowns_per_day as usize).map(|(_, r, h)| (h, r)).collect();
    }
    for (house, region) in plans {
        if (region as usize) >= w.regions.len() || w.house_crackdowns.iter().any(|c| c.house == house) {
            continue;
        }
        if w.config.crackdown_legitimacy > 0 {
            w.concord.legitimacy = (w.concord.legitimacy - w.config.crackdown_legitimacy).max(0);
        }
        let name = w.regions[region as usize].name.clone();
        ev.push(format!(
            "{} gathers against {name}: tomorrow it cracks down there (+{size} to its grip) — campaigns against {} in {name} tomorrow blunt it.",
            capitalise(house.name()),
            house.name()
        ));
        w.house_crackdowns.push(HouseCrackdown { house, region, day: day + 1 });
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

    // rules-12: a home region's upkeep perk (a food co-op) lowers what members eat.
    let upkeep_pct: BTreeMap<CommunityId, i64> = if w.config.issue_tree.is_some() {
        w.communities.values().map(|c| (c.id, crate::tree::region_effects(w, c.home as usize).0.upkeep_pct)).collect()
    } else {
        BTreeMap::new()
    };
    for c in w.communities.values_mut().filter(|c| !c.shattered) {
        // Living in fear wears people down.
        if c.exposure > w.config.fear_threshold {
            c.morale -= (c.exposure - w.config.fear_threshold) / 20;
        }
        c.exposure -= 10;
        if meshed.contains(&c.id) {
            c.exposure -= 20;
        }
        clamp_permille(&mut c.exposure);

        let eat = c.res.people / w.config.upkeep_divisor.max(1);
        c.res.supplies -= eat * (100 + upkeep_pct.get(&c.id).copied().unwrap_or(0)).max(0) / 100;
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
    // rules-12: the tree decides what's open (no random refill).
    if w.config.issue_tree.is_some() {
        crate::tree::sync(w);
        return;
    }
    for (ri, tier) in completed {
        let id = w.next_issue_id;
        w.next_issue_id += 1;
        let i = new_issue(&w.config, rng, id, (tier + 1).min(5), &w.regions[ri].issues);
        w.regions[ri].issues.push(i);
    }
    let want = w.config.issues_per_region;
    for ri in 0..w.regions.len() {
        while w.regions[ri].issues.len() < want {
            let id = w.next_issue_id;
            w.next_issue_id += 1;
            let i = new_issue(&w.config, rng, id, 1, &w.regions[ri].issues);
            w.regions[ri].issues.push(i);
        }
    }
}

fn refill_turns(w: &mut World) {
    let cfg = w.config.clone();
    // rules-14 (ADR-0044): free time from solved issues.
    let extra: BTreeMap<CommunityId, i64> = w.communities.keys().map(|&id| (id, crate::tree::extra_turns(w, id))).collect();
    for c in w.communities.values_mut().filter(|c| !c.shattered) {
        let a = daily_allowance(&cfg, c) + extra.get(&c.id).copied().unwrap_or(0);
        c.turns = (c.turns + a).min(a * cfg.bank_multiplier);
    }
}

/// Who would author the Accord if it were ratified now: the top three by score, with
/// `player_author_seats` (rules-6) kept for the best-scoring players.
pub fn authors_now(w: &World) -> Vec<CommunityId> {
    let mut ranked: Vec<(i64, CommunityId)> =
        w.communities.values().filter(|c| !c.shattered).map(|c| (c.score, c.id)).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let seats = w.config.player_author_seats.clamp(0, 3) as usize;
    let mut authors: Vec<CommunityId> = ranked
        .iter()
        .filter(|(score, id)| *score > 0 && w.players.contains(id))
        .take(seats)
        .map(|&(_, id)| id)
        .collect();
    for &(_, id) in &ranked {
        if authors.len() >= 3 {
            break;
        }
        if !authors.contains(&id) {
            authors.push(id);
        }
    }
    authors.sort_by_key(|id| ranked.iter().position(|(_, x)| x == id));
    authors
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
            w.accord_authors = authors_now(w);
            let names: Vec<String> = w.accord_authors.iter().map(|&id| name(w, id)).collect();
            ev.push(format!(
                "The Accord is ratified and holds. The Concord's age is over. Its authors: {}.",
                names.join(", ")
            ));
        }
    } else if w.accord_streak > 0 {
        w.accord_streak = 0;
        ev.push("The Concord's crackdown broke the ratification. The Accord collapses.".into());
    }
}
