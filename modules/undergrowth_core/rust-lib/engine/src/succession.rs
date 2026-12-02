//! Succession of ages (ADR-0030): nobody starts the next age — it follows from the last one.
//!
//! When an age with a [`Succession`] rule ends, every client computes the same next age config
//! from the final world: it starts after a break, its seed is the final state root, and
//! everything else carries over unless amended. In the first half of the break the Accord's
//! authors (players only — bots don't vote) may post signed [`crate::protocol::Body::Vote`]
//! entries on a fixed menu of amendments; a value wins if more than half of them chose it.
//! Without a winning vote on the Concord's strength, a lost age eases the next one a little and
//! a won age tightens it, keeping ages near a fair chance.

use crate::net::{npc_info, REGIONS};
use crate::protocol::{AgeConfig, Fold};
use crate::{hash_world, Outcome};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The succession rule carried by an age.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Succession {
    /// This age's number in the chain (1 = the first).
    pub number: u32,
    /// The chain's name; ages are called "<name> · Age <n>".
    pub name: String,
    /// Seconds between the end of an age and the start of the next. Votes close halfway.
    pub break_secs: u64,
}

/// The amendment menu: key, allowed range (inclusive), what it changes.
pub const AMENDMENTS: [(&str, i64, i64, &str); 9] = [
    ("days", 5, 150, "length of the age in days"),
    ("day_secs", 60, 172_800, "length of a day in seconds"),
    ("reveal_secs", 10, 86_400, "reveal window in seconds (at most half a day)"),
    ("regions", 3, 12, "number of regions"),
    ("npcs", 0, 200, "number of bot communities"),
    ("concord_pm", 500, 8000, "how far small tables' cuts are boosted (table scale reference, ‰; higher = easier)"),
    ("break_secs", 600, 604_800, "break between ages in seconds"),
    ("continue", 0, 1, "1 = another age follows the next one, 0 = the chain ends after it"),
    ("min_players", 0, 64, "players the next age waits for before it starts (rules-8)"),
];

/// Accord: next table scale reference ×0.9 (harder); Concord: ×1.15 (easier).
const WON_PM: i64 = 900;
const LOST_PM: i64 = 1150;

/// Slot at which the age ended (the fold of its last day), if it has ended.
pub fn end_slot(age: &AgeConfig, fold: &Fold) -> Option<u64> {
    let days = match fold.world.outcome? {
        Outcome::Accord { day } | Outcome::ConcordHolds { day } => day,
    };
    Some(age.fold_slot(days.saturating_sub(1)))
}

/// Votes close (and the next config is final) halfway through the break.
pub fn votes_close(age: &AgeConfig, fold: &Fold) -> Option<u64> {
    Some(end_slot(age, fold)? + age.succession.as_ref()?.break_secs / 2)
}

/// Player keys allowed to vote: the Accord's authors that are players. None if the Concord held
/// (until human Concord players exist, ADR-0008).
pub fn voters(age: &AgeConfig, fold: &Fold) -> Vec<String> {
    // rules-10: when the Concord holds, its seats vote on the next age (ADR-0030, ADR-0041).
    if age.rules_level() >= 10 && matches!(fold.world.outcome, Some(Outcome::ConcordHolds { .. })) {
        return age.concord_seats.iter().map(|s| s.key.clone()).collect();
    }
    if !matches!(fold.world.outcome, Some(Outcome::Accord { .. })) {
        return Vec::new();
    }
    fold.players
        .iter()
        .filter(|(_, id)| fold.world.accord_authors.contains(id))
        .map(|(k, _)| k.clone())
        .collect()
}

/// The winning amendments: each voter's latest vote in the window counts; a value wins a key if
/// more than half of all voters chose it. Out-of-range values are ignored.
pub fn tally(age: &AgeConfig, fold: &Fold) -> BTreeMap<String, i64> {
    let (Some(from), Some(until)) = (end_slot(age, fold), votes_close(age, fold)) else {
        return BTreeMap::new();
    };
    let voters = voters(age, fold);
    let mut latest: BTreeMap<&str, &BTreeMap<String, i64>> = BTreeMap::new();
    for (slot, key, amend) in &fold.votes {
        if *slot >= from && *slot < until && voters.contains(key) {
            latest.insert(key, amend);
        }
    }
    let stepped = age.rules_level() >= 7;
    let mut won = BTreeMap::new();
    for (name, lo, hi, _) in AMENDMENTS {
        // rules-7: the Concord's strength only adjusts itself (like difficulty), never by vote.
        if stepped && name == "concord_pm" {
            continue;
        }
        if name == "min_players" && age.rules_level() < 8 {
            continue;
        }
        let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
        for amend in latest.values() {
            if let Some(&v) = amend.get(name) {
                if (lo..=hi).contains(&v) {
                    *counts.entry(v).or_default() += 1;
                }
            }
        }
        // rules-7: ending the chain needs every author; everything else a majority.
        // rules-8: a majority of the authors who voted (silent authors don't block).
        let cast = if age.rules_level() >= 8 { latest.len() } else { voters.len() };
        let needed = |n: usize| if stepped && name == "continue" { n == voters.len() } else { n * 2 > cast };
        if let Some((&v, _)) = counts.iter().find(|(_, &n)| needed(n)) {
            won.insert(name.to_string(), if stepped { step(age, name, v).clamp(lo, hi) } else { v });
        }
    }
    won
}

/// rules-7: how far one age can move a setting — like a difficulty adjustment, each age changes
/// the next by a bounded step, so a few winners can't remake the world at once. A vote beyond
/// the step is clamped to it.
pub fn step(age: &AgeConfig, name: &str, v: i64) -> i64 {
    let range = |lo: i64, hi: i64| v.clamp(lo, hi.max(lo));
    match name {
        "days" => {
            let cur = age.config.max_days as i64;
            range(cur - (cur / 4).max(1), cur + (cur / 4).max(1))
        }
        "day_secs" => {
            let cur = age.day_slots as i64;
            range(cur / 2, cur * 2)
        }
        "reveal_secs" => {
            let cur = age.reveal_slots as i64;
            range(cur / 2, cur * 2)
        }
        "regions" => {
            let cur = age.regions.len() as i64;
            range(cur - 2, cur + 2)
        }
        "min_players" => {
            let cur = age.min_players as i64;
            range(cur - 2, cur + 2)
        }
        "npcs" => {
            let cur = age.npcs.len() as i64;
            range(cur - (cur / 4).max(2), cur + (cur / 4).max(2))
        }
        "break_secs" => {
            let cur = age.succession.as_ref().map(|s| s.break_secs as i64).unwrap_or(v);
            range(cur / 2, cur * 2)
        }
        _ => v,
    }
}

/// The next age, or None if this age has no succession rule, isn't over, or ended the chain.
pub fn next_age(age: &AgeConfig, fold: &Fold) -> Option<AgeConfig> {
    let rule = age.succession.as_ref()?;
    let end = end_slot(age, fold)?;
    let won = tally(age, fold);
    let accord = matches!(fold.world.outcome, Some(Outcome::Accord { .. }));
    let root = hash_world(&fold.world);
    let mut next = age.clone();
    let get = |k: &str| won.get(k).copied();

    next.config.seed = u64::from_str_radix(&root[..16], 16).unwrap_or(0);
    next.config.max_days = get("days").map(|v| v as u32).unwrap_or(age.config.max_days);
    if let Some(v) = get("day_secs") {
        next.day_slots = v as u64;
    }
    next.reveal_slots = get("reveal_secs").map(|v| v as u64).unwrap_or(age.reveal_slots).min(next.day_slots / 2).max(10);
    if let Some(n) = get("regions") {
        let n = n as usize;
        next.regions = (0..n)
            .map(|i| age.regions.get(i).cloned().unwrap_or_else(|| REGIONS[i % REGIONS.len()].to_string()))
            .collect();
    }
    // rules-6: an age with a map gets a new one, and new region names, every age.
    if !age.config.links.is_empty() {
        let n = next.regions.len();
        let (map, links) = crate::setup::generate_map(n, next.config.seed);
        next.config.map = map;
        next.config.links = links;
        next.regions = crate::setup::region_names(n, next.config.seed);
    }
    if let Some(n) = get("min_players") {
        next.min_players = n as usize;
    }
    if let Some(n) = get("npcs") {
        next.npcs = (0..n as usize).map(|i| age.npcs.get(i).cloned().unwrap_or_else(|| npc_info(i))).collect();
    }
    if age.config.table_density_pm > 0 {
        next.config.table_density_pm = get("concord_pm").unwrap_or_else(|| {
            (age.config.table_density_pm * if accord { WON_PM } else { LOST_PM } / 1000).clamp(500, 8000)
        });
    }
    let break_secs = get("break_secs").map(|v| v as u64).unwrap_or(rule.break_secs);
    next.start_slot = end + rule.break_secs;
    next.name = format!("{} · Age {}", rule.name, rule.number + 1);
    next.succession = (get("continue") != Some(0)).then(|| Succession {
        number: rule.number + 1,
        name: rule.name.clone(),
        break_secs,
    });
    Some(next)
}

/// Where the next age lives, next to this one: `w-<first 16 hex of its world id>`.
pub fn next_dir(next: &AgeConfig) -> String {
    format!("w-{}", &next.world_id()[..16])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::age_from_spec;
    use crate::protocol::fold;

    fn age() -> AgeConfig {
        age_from_spec(
            &serde_json::json!({"name": "Chain", "days": 5, "day_secs": 600, "reveal_secs": 60, "npcs": 6, "regions": 4,
                "start_at": 1000, "seed": 7, "succession": {"break_secs": 3600}}),
            1000,
        )
        .unwrap()
    }

    #[test]
    fn next_age_is_deterministic_and_follows_the_end() {
        let a = age();
        let f = fold(&a, &[], a.end_slot() + 10);
        assert!(f.world.outcome.is_some());
        let n1 = next_age(&a, &f).unwrap();
        let n2 = next_age(&a, &fold(&a, &[], a.end_slot() + 99)).unwrap();
        assert_eq!(n1, n2, "same log → same next age");
        assert_eq!(n1.start_slot, end_slot(&a, &f).unwrap() + 3600);
        assert_eq!(n1.name, "Chain · Age 2");
        assert_eq!(n1.succession.as_ref().unwrap().number, 2);
        assert_ne!(n1.world_id(), a.world_id());
        assert_ne!(n1.config.seed, a.config.seed);
        // A lost age eases the next one; an age without the rule has no successor.
        if matches!(f.world.outcome, Some(Outcome::ConcordHolds { .. })) {
            assert!(n1.config.table_density_pm > a.config.table_density_pm);
        }
        let mut plain = a.clone();
        plain.succession = None;
        assert!(next_age(&plain, &f).is_none());
    }

    #[test]
    fn authors_vote_by_majority_in_the_window() {
        let mut a = age();
        a.rules = Some("rules-6".into()); // before step limits (rules-7)
        let mut f = fold(&a, &[], a.end_slot() + 10);
        f.world.outcome = Some(Outcome::Accord { day: 5 });
        f.world.accord_authors = vec![1, 2, 3];
        for (k, id) in [("alice", 1), ("bob", 2), ("carol", 3)] {
            f.players.insert(k.into(), id);
        }
        let end = end_slot(&a, &f).unwrap();
        let v = |pairs: &[(&str, i64)]| pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>();
        f.votes.push((end + 1, "alice".into(), v(&[("days", 30), ("regions", 6)])));
        f.votes.push((end + 2, "bob".into(), v(&[("days", 30), ("regions", 8)])));
        f.votes.push((end + 3, "mallory".into(), v(&[("days", 99)]))); // not an author
        f.votes.push((end + 3600, "carol".into(), v(&[("regions", 8)]))); // after votes close
        let won = tally(&a, &f);
        assert_eq!(won.get("days"), Some(&30));
        assert_eq!(won.get("regions"), None, "6 vs 8: no majority of three voters");
        let n = next_age(&a, &f).unwrap();
        assert_eq!(n.config.max_days, 30);
        assert!(n.config.table_density_pm < a.config.table_density_pm, "a won age tightens");
    }

    #[test]
    fn rules_7_moves_each_setting_by_a_bounded_step() {
        let mut a = age();
        a.rules = Some("rules-7".into());
        let mut f = fold(&a, &[], a.end_slot() + 10);
        f.world.outcome = Some(Outcome::Accord { day: 5 });
        f.world.accord_authors = vec![1, 2, 3];
        for (k, id) in [("alice", 1), ("bob", 2), ("carol", 3)] {
            f.players.insert(k.into(), id);
        }
        let end = end_slot(&a, &f).unwrap();
        let v = |pairs: &[(&str, i64)]| pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>();
        // Two authors try to remake the world in one step.
        let grab = v(&[("days", 150), ("regions", 12), ("day_secs", 172_800), ("concord_pm", 8000), ("continue", 0)]);
        f.votes.push((end + 1, "alice".into(), grab.clone()));
        f.votes.push((end + 2, "bob".into(), grab));
        let won = tally(&a, &f);
        let days = a.config.max_days as i64;
        assert_eq!(won.get("days"), Some(&(days + (days / 4).max(1))), "days: at most +25%");
        assert_eq!(won.get("regions"), Some(&((a.regions.len() as i64 + 2).min(12))), "regions: at most +2");
        assert_eq!(won.get("day_secs"), Some(&(a.day_slots as i64 * 2)), "day length: at most ×2");
        assert_eq!(won.get("concord_pm"), None, "the Concord's strength isn't voted on");
        assert_eq!(won.get("continue"), None, "ending the chain needs every author");
        // With the third author, the chain can end.
        f.votes.push((end + 3, "carol".into(), v(&[("continue", 0)])));
        assert_eq!(tally(&a, &f).get("continue"), Some(&0));
        // Older ages keep the old rule: the vote goes through as cast.
        let mut old = a.clone();
        old.rules = Some("rules-6".into());
        assert_eq!(tally(&old, &f).get("days"), Some(&150));
    }

    #[test]
    fn rules_8_counts_the_authors_who_voted() {
        let mut a = age();
        a.rules = Some("rules-8".into());
        let mut f = fold(&a, &[], a.end_slot() + 10);
        f.world.outcome = Some(Outcome::Accord { day: 5 });
        f.world.accord_authors = vec![1, 2];
        for (k, id) in [("alice", 1), ("bob", 2)] {
            f.players.insert(k.into(), id);
        }
        let end = end_slot(&a, &f).unwrap();
        let v = |pairs: &[(&str, i64)]| pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>();
        // Only alice votes: bob's silence doesn't block her.
        f.votes.push((end + 1, "alice".into(), v(&[("min_players", 3), ("continue", 0)])));
        let won = tally(&a, &f);
        assert_eq!(won.get("min_players"), Some(&2), "0 → at most +2 per age");
        assert_eq!(won.get("continue"), None, "ending the chain still needs every author");
        assert_eq!(next_age(&a, &f).unwrap().min_players, 2);
    }
}
