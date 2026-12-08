//! A tree-aware "player" bot for balance sweeps (ug-sim only; never part of a world's fold).
//!
//! It stands in for the players of an age (the LLM or human tables), not for the age's own bot
//! communities, whose orders are part of the deterministic fold and must not change. It plays the
//! way good tables did in the AI test ages: feed yourself, defend crackdowns, KEEP the perks you
//! rely on, build the commons the tree asks for, put most turns into ONE issue (preferring
//! issues whose effects pay back: free time, food, production), grow into a neighbour, produce.
use std::collections::BTreeMap;
use ug_engine::orders::BUILD_COST;
use ug_engine::tree::{self, Effects, Perk};
use ug_engine::*;

/// How much an effect is worth to a player choosing what to work on (rough, in "turns").
fn effect_value(e: &Effects) -> i64 {
    e.turns * 40
        + (-e.upkeep_pct).max(0) * 2
        + (e.produce_supplies + e.produce_credit + e.produce_knowledge) * 15
        + e.progress_pct
        + (-e.raid_pct).max(0) / 2
        + e.recruit_pct / 2
        + (-e.grip_recovery_pct).max(0)
        + e.trade_pct / 4
        + e.campaign.as_ref().map_or(0, |c| c.pct / 2)
        + (-e.build_cost_pct).max(0) / 2
}

fn perk_value(p: &Option<Perk>) -> i64 {
    p.as_ref().map_or(0, |p| p.region.as_ref().map_or(0, effect_value) + p.top.as_ref().map_or(0, effect_value))
}

fn presence(w: &World, c: &Community) -> Vec<RegionId> {
    w.regions.iter().filter(|r| w.present(c.id, r.id)).map(|r| r.id).collect()
}

pub fn orders(w: &World, c: &Community) -> Vec<Order> {
    let mut t = c.turns;
    let mut out = Vec::new();
    let mut spend = |o: Order, t: &mut i64| {
        let cost = o.turn_cost();
        if cost > 0 && cost <= *t {
            *t -= cost;
            out.push(o);
        }
    };
    let cfg = &w.config;
    let eat = c.res.people / cfg.upkeep_divisor.max(1);

    // 1. Food for two days.
    let food_need = eat * 2;
    if c.res.supplies < food_need {
        if c.res.credit > 30 {
            spend(Order::Trade { credit: c.res.credit - 30 }, &mut t);
        }
        let short = (food_need - c.res.supplies - (c.res.credit - 30).max(0) * 2).max(0);
        if short > 0 {
            spend(Order::Produce { turns: (short / 4 + 1).min(t / 2).max(1) }, &mut t);
        }
    }
    if c.exposure > 600 {
        spend(Order::LieLow { turns: (t / 4).max(1) }, &mut t);
    }
    let here = presence(w, c);
    if here.is_empty() {
        spend(Order::Recruit { region: c.home, turns: t }, &mut t);
        return out;
    }

    // 2. Defend a crackdown where we are.
    if let Some(cd) = w.house_crackdowns.iter().find(|x| x.day == w.day && here.contains(&x.region)) {
        spend(Order::Campaign { region: cd.region, house: cd.house, turns: (t / 3).max(1) }, &mut t);
    }

    // 3. Tree: KEEP what's about to lapse (where we are), note the commons the tree wants.
    let mut wanted_commons: Vec<(RegionId, CommonsKind)> = Vec::new();
    let mut node_value: BTreeMap<(RegionId, String), i64> = BTreeMap::new();
    if let Some(tr) = cfg.issue_tree.as_ref() {
        let every = tr.rules.maintain_every_days;
        let kturns = tr.rules.maintain_turns.max(1);
        // v4: tend a region whose services stop soon — the strongest player there does it
        // (as if the table had agreed who puts the turns in).
        if tree::tending(tr) {
            for &rid in &here {
                let r = &w.regions[rid as usize];
                if let Some(d) = tree::services_due(w, rid as usize).filter(|&d| d <= 1) {
                    let _ = d;
                    let me_first = w
                        .communities
                        .values()
                        .filter(|o| o.name.starts_with("Player ") && !o.shattered && r.influence_of(o.id) > 0)
                        .max_by_key(|o| (r.influence_of(o.id), o.id))
                        .is_some_and(|o| o.id == c.id);
                    let need = tr.rules.tend_turns - r.tend_pool;
                    if me_first && need > 0 {
                        spend(Order::Keep { region: rid, key: String::new(), turns: need }, &mut t);
                    }
                }
            }
        }
        for &rid in &here {
            let r = &w.regions[rid as usize];
            let nodes = tree::nodes(tr, cfg.seed, &r.kind);
            for n in &nodes {
                node_value.insert((rid, n.key.clone()), perk_value(&n.perk));
                if let Some(s) = r.solved.get(&n.key) {
                    if tree::tending(tr) {
                        continue;
                    }
                    let mine = s.top.contains(&c.id) || n.perk.as_ref().is_some_and(|p| p.region.is_some());
                    if every > 0 && mine && n.perk.is_some() && w.day + 1 >= s.kept + every {
                        spend(Order::Keep { region: rid, key: n.key.clone(), turns: kturns }, &mut t);
                    }
                } else {
                    for &k in &n.needs_commons {
                        if !r.has_commons(k) {
                            wanted_commons.push((rid, k));
                        }
                    }
                }
            }
        }
    }

    // 4. Maintain built commons; pledge to one the tree asks for (or any, now and then).
    for &rid in &here {
        for m in w.regions[rid as usize].commons.iter().filter(|m| m.built && m.health < 400) {
            spend(Order::Maintain { region: rid, kind: m.kind, turns: 2 }, &mut t);
        }
    }
    let rich = c.res.supplies >= BUILD_COST.supplies + food_need && c.res.credit >= BUILD_COST.credit && c.res.knowledge >= BUILD_COST.knowledge;
    if rich {
        if let Some(&(rid, kind)) = wanted_commons.first() {
            spend(Order::BuildCommons { region: rid, kind }, &mut t);
        }
    }

    // 5. One issue, deep: value of its effect, fit, how close it is.
    let best = here
        .iter()
        .flat_map(|&rid| w.regions[rid as usize].issues.iter().map(move |i| (rid, i)))
        .max_by_key(|(rid, i)| {
            let fit = if c.has(i.need) { 2 } else { 1 };
            let perk = node_value.get(&(*rid, i.key.clone())).copied().unwrap_or(0);
            let left = (i.required - i.progress).max(1);
            ((perk + 20) * fit * 1000 / left, *rid, i.id)
        })
        .map(|(rid, i)| (rid, i.id));
    if let Some((rid, iid)) = best {
        spend(Order::TackleIssue { region: rid, issue: iid, turns: t * 3 / 5, knowledge: (c.res.knowledge - 30).max(0) / 2 }, &mut t);
    }

    // 6. Grow: into a bordering region while we're in few, else at home; then produce.
    let target = if here.len() < 3 {
        w.borders(c.home).into_iter().find(|&r| !here.contains(&r) && w.can_recruit(c.id, r)).unwrap_or(c.home)
    } else {
        c.home
    };
    spend(Order::Recruit { region: target, turns: t / 2 }, &mut t);
    spend(Order::Produce { turns: t }, &mut t);
    out
}
