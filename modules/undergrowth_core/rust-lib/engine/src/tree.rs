//! rules-12 (ADR-0042): issue trees. An age may carry a pre-written, public catalogue of issues
//! (`Config::issue_tree`, so its hash is part of the world id): a common layer of slots (one option
//! drawn per age from the seed), a layer per region type, and keystones that also need a
//! bordering region. Issues open when their requirements, commons and tier gates hold; solved
//! issues stay solved and give perks while someone keeps them (Order::Keep); the Concord can
//! dismantle a neglected one. Without a tree, nothing here runs and the old refill applies.

use crate::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// The built-in tree (docs/design/issue-trees/issue-tree.json, copied to content/).
pub fn builtin() -> IssueTree {
    serde_json::from_str(include_str!("../content/issue-tree.json")).expect("built-in issue tree parses")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueTree {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub rules: TreeRules,
    pub common: Vec<Slot>,
    pub types: BTreeMap<String, RegionType>,
    #[serde(default)]
    pub keystones: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TreeRules {
    /// tier → common tiers that must be fully solved in the region first.
    #[serde(default)]
    pub tier_gates: BTreeMap<String, Vec<i64>>,
    #[serde(default)]
    pub maintain_every_days: u32,
    #[serde(default)]
    pub maintain_turns: i64,
    #[serde(default)]
    pub dismantle: DismantleRules,
    /// v3: most extra daily turns perks can give one community.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub max_extra_turns: i64,
    /// v4: turns (from anyone present, pooled) that tend a region's services for
    /// `maintain_every_days`. 0 = the v2/v3 rule (KEEP each issue).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tend_turns: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DismantleRules {
    #[serde(default)]
    pub cooldown_days_per_house: u32,
    #[serde(default)]
    pub progress_kept_pct: i64,
    #[serde(default)]
    pub legitimacy_cost: i64,
    #[serde(default)]
    pub protected_if_maintained_within_days: u32,
    #[serde(default)]
    pub never: Vec<String>,
}

impl DismantleRules {
    /// A tree without a "dismantle" section (v4, owner 2026-12-10: unused in six AI ages) has none.
    pub fn is_off(&self) -> bool {
        *self == DismantleRules::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub slot: String,
    pub tier: i64,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub needs_commons: Vec<CommonsKind>,
    #[serde(default)]
    pub perk: Option<Perk>,
    pub options: Vec<SlotOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotOption {
    pub key: String,
    pub need: Focus,
    pub title: String,
    #[serde(default)]
    pub story: String,
    /// v3: the option's own perk (added to the slot's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perk: Option<Perk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionType {
    pub label: String,
    #[serde(default)]
    pub blurb: String,
    pub issues: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub key: String,
    pub tier: i64,
    pub need: Focus,
    pub title: String,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub needs_commons: Vec<CommonsKind>,
    #[serde(default)]
    pub perk: Option<Perk>,
    #[serde(default)]
    pub capstone: bool,
    /// Keystones: the region type they live in.
    #[serde(default, rename = "in")]
    pub home_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Perk {
    #[serde(default)]
    pub region: Option<Effects>,
    #[serde(default)]
    pub top: Option<Effects>,
    /// v4: a service (free time, food, production) — it needs the region tended to keep working.
    /// Other perks, once solved, work for good.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub service: bool,
}

/// What a perk changes. All in percent or per turn; summed over active perks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Effects {
    #[serde(default)]
    pub raid_pct: i64,
    #[serde(default)]
    pub recruit_pct: i64,
    #[serde(default)]
    pub trade_pct: i64,
    #[serde(default)]
    pub grip_recovery_pct: i64,
    #[serde(default)]
    pub campaign: Option<CampaignPerk>,
    #[serde(default)]
    pub produce_credit: i64,
    #[serde(default)]
    pub produce_supplies: i64,
    #[serde(default)]
    pub produce_knowledge: i64,
    #[serde(default)]
    pub upkeep_pct: i64,
    /// Not applied yet (listed for the catalogue): alliances share presence; commons cheaper.
    #[serde(default)]
    pub alliance_presence: bool,
    #[serde(default)]
    pub build_cost_pct: i64,
    /// v3 (rules-14, ADR-0044): extra daily turns ("free time") — top: for the contributors;
    /// region: for communities whose home is here. Capped by `TreeRules::max_extra_turns`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turns: i64,
    /// v3: issue progress in this region, % (a phone tree makes every later job here faster).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub progress_pct: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignPerk {
    pub house: House,
    pub pct: i64,
}

/// Which layer a resolved node belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layer {
    Common,
    Regional,
    Keystone,
}

/// One node of a region's tree, with the age's draw applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolved {
    /// For common slots: the slot name (what others require); else the node key.
    pub key: String,
    pub tier: i64,
    pub need: Focus,
    pub title: String,
    pub story: String,
    pub requires: Vec<String>,
    pub needs_commons: Vec<CommonsKind>,
    pub perk: Option<Perk>,
    pub capstone: bool,
    pub layer: Layer,
    /// For common slots: "slot · 2 of 3".
    pub slot_info: String,
}

/// A solved tree issue in a region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Solved {
    pub day: u32,
    /// Last day someone kept it (solving counts).
    pub kept: u32,
    /// The top contributors (for `perk.top`).
    pub top: Vec<CommunityId>,
}

/// Progress of an open issue whose requirements broke (a dismantle, a collapsed commons).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paused {
    pub progress: i64,
    pub contributions: BTreeMap<CommunityId, i64>,
}

/// A dismantle the Concord carried out (for cooldowns and the record).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dismantled {
    pub house: House,
    pub region: RegionId,
    pub key: String,
    pub day: u32,
}

/// A house's dismantle proposal: a solved issue in a region.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DismantleTarget {
    pub region: RegionId,
    pub key: String,
}

/// The option drawn for a slot: deterministic from the seed and the slot's name.
pub fn draw(seed: u64, slot: &Slot) -> usize {
    let h = Sha256::digest(format!("{seed}:{}", slot.slot).as_bytes());
    let n = u64::from_be_bytes(h[..8].try_into().unwrap());
    (n % slot.options.len().max(1) as u64) as usize
}

/// The region type for region index `i`: types in key order, dealt round-robin from a seeded start.
pub fn region_type(tree: &IssueTree, seed: u64, i: usize) -> String {
    let keys: Vec<&String> = tree.types.keys().collect();
    if keys.is_empty() {
        return String::new();
    }
    keys[(i + (seed % keys.len() as u64) as usize) % keys.len()].clone()
}

/// The nodes of a region of type `kind`, in a fixed order (layer, tier, key).
/// A slot's perk plus its drawn option's own (v3).
fn merge(a: Option<&Perk>, b: Option<&Perk>) -> Option<Perk> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (Some(x), Some(y)) => {
            let side = |p: &Option<Effects>, q: &Option<Effects>| -> Option<Effects> {
                match (p, q) {
                    (None, None) => None,
                    (Some(e), None) | (None, Some(e)) => Some(e.clone()),
                    (Some(e), Some(f)) => {
                        let mut sum = e.clone();
                        let mut camp = BTreeMap::new();
                        add(&mut sum, f, &mut camp);
                        if sum.campaign.is_none() {
                            sum.campaign = f.campaign.clone();
                        }
                        Some(sum)
                    }
                }
            };
            Some(Perk { region: side(&x.region, &y.region), top: side(&x.top, &y.top), service: x.service || y.service })
        }
    }
}

pub fn nodes(tree: &IssueTree, seed: u64, kind: &str) -> Vec<Resolved> {
    let mut out = Vec::new();
    for s in &tree.common {
        let i = draw(seed, s);
        let Some(o) = s.options.get(i) else { continue };
        out.push(Resolved {
            key: s.slot.clone(),
            tier: s.tier,
            need: o.need,
            title: o.title.clone(),
            story: o.story.clone(),
            requires: s.requires.clone(),
            needs_commons: s.needs_commons.clone(),
            perk: merge(s.perk.as_ref(), o.perk.as_ref()),
            capstone: false,
            layer: Layer::Common,
            slot_info: format!("{} · {} of {}", s.slot, i + 1, s.options.len()),
        });
    }
    let mut add = |n: &Node, layer: Layer| {
        out.push(Resolved {
            key: n.key.clone(),
            tier: n.tier,
            need: n.need,
            title: n.title.clone(),
            story: n.story.clone(),
            requires: n.requires.clone(),
            needs_commons: n.needs_commons.clone(),
            perk: n.perk.clone(),
            capstone: n.capstone,
            layer,
            slot_info: String::new(),
        })
    };
    if let Some(t) = tree.types.get(kind) {
        for n in &t.issues {
            add(n, Layer::Regional);
        }
    }
    for n in tree.keystones.iter().filter(|k| k.home_type.as_deref() == Some(kind)) {
        add(n, Layer::Keystone);
    }
    out.sort_by(|a, b| (a.layer as u8, a.tier, &a.key).cmp(&(b.layer as u8, b.tier, &b.key)));
    out
}

/// Why a node isn't open yet: missing requirements, commons, gate. Empty = open.
pub fn missing(w: &World, ri: usize, n: &Resolved) -> Vec<String> {
    let Some(tree) = w.config.issue_tree.as_ref() else { return Vec::new() };
    let r = &w.regions[ri];
    let all = nodes(tree, w.config.seed, &r.kind);
    let title = |k: &str| all.iter().find(|x| x.key == k).map(|x| x.title.clone()).unwrap_or_else(|| any_title(tree, k));
    let mut miss = Vec::new();
    for req in &n.requires {
        if let Some(base) = req.strip_suffix("@neighbour") {
            let ok = w.borders(r.id).iter().any(|&b| w.regions[b as usize].solved.contains_key(base));
            if !ok {
                miss.push(format!("{} in a bordering region", any_title(tree, base)));
            }
        } else if !r.solved.contains_key(req) {
            miss.push(title(req));
        }
    }
    for c in &n.needs_commons {
        if !r.has_commons(*c) {
            miss.push(format!("a {c:?}"));
        }
    }
    if n.layer != Layer::Common {
        if let Some(g) = tree.rules.tier_gates.get(&n.tier.to_string()) {
            let left = all
                .iter()
                .filter(|x| x.layer == Layer::Common && g.contains(&x.tier) && !r.solved.contains_key(&x.key) && !n.requires.contains(&x.key))
                .count();
            if left > 0 {
                let tiers: Vec<String> = g.iter().map(|t| t.to_string()).collect();
                miss.push(format!("every common tier-{} issue here ({left} more)", tiers.join("/")));
            }
        }
    }
    miss
}

/// A title for any key in the tree (slots by their name, other types' issues, keystones).
fn any_title(tree: &IssueTree, k: &str) -> String {
    tree.types
        .values()
        .flat_map(|t| t.issues.iter())
        .chain(tree.keystones.iter())
        .find(|n| n.key == k)
        .map(|n| n.title.clone())
        .unwrap_or_else(|| format!("the {k} issue"))
}

/// Open what can open, pause what can't. Run after setup and after every day.
pub fn sync(w: &mut World) {
    let Some(tree) = w.config.issue_tree.clone() else { return };
    for ri in 0..w.regions.len() {
        let all = nodes(&tree, w.config.seed, &w.regions[ri].kind);
        for n in &all {
            if w.regions[ri].solved.contains_key(&n.key) {
                continue;
            }
            let open = w.regions[ri].issues.iter().position(|i| i.key == n.key);
            let ok = missing(w, ri, n).is_empty();
            match (open, ok) {
                (Some(pos), false) => {
                    let i = w.regions[ri].issues.remove(pos);
                    w.regions[ri].paused.insert(n.key.clone(), Paused { progress: i.progress, contributions: i.contributions });
                }
                (None, true) => {
                    let id = w.next_issue_id;
                    w.next_issue_id += 1;
                    let p = w.regions[ri].paused.remove(&n.key);
                    w.regions[ri].issues.push(Issue {
                        id,
                        tier: n.tier,
                        need: n.need,
                        required: w.config.issue_cost_base + w.config.issue_cost_tier * n.tier * n.tier,
                        progress: p.as_ref().map_or(0, |p| p.progress),
                        contributions: p.map(|p| p.contributions).unwrap_or_default(),
                        key: n.key.clone(),
                    });
                }
                _ => {}
            }
        }
    }
}

/// A solved node keeps its perk while kept within `maintain_every_days`.
pub fn active(w: &World, s: &Solved) -> bool {
    let every = w.config.issue_tree.as_ref().map_or(0, |t| t.rules.maintain_every_days);
    every == 0 || w.day < s.kept + every
}

/// v4: the tree tends regions (pooled turns) instead of keeping each issue.
pub fn tending(tree: &IssueTree) -> bool {
    tree.rules.tend_turns > 0
}

/// The last day a solved issue counts as looked after: its own KEEP or solve day, or (v4) the
/// region's tending.
pub fn kept_day(tree: &IssueTree, r: &Region, s: &Solved) -> u32 {
    if tending(tree) { s.kept.max(r.tended) } else { s.kept }
}

/// Whether a solved node's perk works today. v4: only services lapse, when the region goes
/// untended; v2/v3: every perk lapses unless kept.
pub fn node_active(w: &World, r: &Region, n: &Resolved, s: &Solved) -> bool {
    let Some(tree) = w.config.issue_tree.as_ref() else { return true };
    if tending(tree) {
        let service = n.perk.as_ref().is_some_and(|p| p.service);
        let every = tree.rules.maintain_every_days;
        !service || every == 0 || w.day < kept_day(tree, r, s) + every
    } else {
        active(w, s)
    }
}

/// v4: days until the region's services lapse (0 = lapsed), if it has any solved.
pub fn services_due(w: &World, ri: usize) -> Option<u32> {
    let tree = w.config.issue_tree.as_ref()?;
    if !tending(tree) {
        return None;
    }
    let r = &w.regions[ri];
    let every = tree.rules.maintain_every_days;
    nodes(tree, w.config.seed, &r.kind)
        .iter()
        .filter(|n| n.perk.as_ref().is_some_and(|p| p.service))
        .filter_map(|n| r.solved.get(&n.key).map(|s| (kept_day(tree, r, s) + every).saturating_sub(w.day)))
        .min()
}

fn add(sum: &mut Effects, e: &Effects, camp: &mut BTreeMap<House, i64>) {
    sum.raid_pct += e.raid_pct;
    sum.recruit_pct += e.recruit_pct;
    sum.trade_pct += e.trade_pct;
    sum.grip_recovery_pct += e.grip_recovery_pct;
    sum.produce_credit += e.produce_credit;
    sum.produce_supplies += e.produce_supplies;
    sum.produce_knowledge += e.produce_knowledge;
    sum.upkeep_pct += e.upkeep_pct;
    sum.build_cost_pct += e.build_cost_pct;
    sum.turns += e.turns;
    sum.progress_pct += e.progress_pct;
    if let Some(c) = &e.campaign {
        *camp.entry(c.house).or_insert(0) += c.pct;
    }
}

/// The region's active perks, summed (campaign bonus per house separately).
pub fn region_effects(w: &World, ri: usize) -> (Effects, BTreeMap<House, i64>) {
    let mut sum = Effects::default();
    let mut camp = BTreeMap::new();
    let Some(tree) = w.config.issue_tree.as_ref() else { return (sum, camp) };
    let r = &w.regions[ri];
    for n in nodes(tree, w.config.seed, &r.kind) {
        if let (Some(s), Some(e)) = (r.solved.get(&n.key), n.perk.as_ref().and_then(|p| p.region.as_ref())) {
            if node_active(w, r, &n, s) {
                add(&mut sum, e, &mut camp);
            }
        }
    }
    (sum, camp)
}

/// v3 (ADR-0044): extra daily turns from active perks — the community's own (top) plus its home
/// region's — capped by the tree's `max_extra_turns`. Zero without a tree or in older trees.
pub fn extra_turns(w: &World, cid: CommunityId) -> i64 {
    let Some(tree) = w.config.issue_tree.as_ref() else { return 0 };
    if tree.version < 3 {
        return 0;
    }
    let Some(c) = w.communities.get(&cid) else { return 0 };
    let t = top_effects(w, cid).turns + region_effects(w, c.home as usize).0.turns;
    t.clamp(0, tree.rules.max_extra_turns.max(0))
}

/// A community's personal perks: the `top` part of active perks it helped solve, everywhere.
pub fn top_effects(w: &World, cid: CommunityId) -> Effects {
    let mut sum = Effects::default();
    let mut camp = BTreeMap::new();
    let Some(tree) = w.config.issue_tree.as_ref() else { return sum };
    for r in &w.regions {
        for n in nodes(tree, w.config.seed, &r.kind) {
            if let (Some(s), Some(e)) = (r.solved.get(&n.key), n.perk.as_ref().and_then(|p| p.top.as_ref())) {
                if s.top.contains(&cid) && node_active(w, r, &n, s) {
                    add(&mut sum, e, &mut camp);
                }
            }
        }
    }
    sum
}

/// Record a finished tree issue (called from the issue step). Top contributors: everyone with at
/// least a third of the progress, and always the largest.
pub fn solve(w: &mut World, ri: usize, issue: &Issue) {
    let max = issue.contributions.values().copied().max().unwrap_or(0);
    let total: i64 = issue.contributions.values().sum::<i64>().max(1);
    let top: Vec<CommunityId> =
        issue.contributions.iter().filter(|(_, &v)| v == max || v * 3 >= total).map(|(&c, _)| c).collect();
    let day = w.day;
    w.regions[ri].solved.insert(issue.key.clone(), Solved { day, kept: day, top });
}

/// rules-12: the houses' dismantle proposals (first house in order with a valid target, once per day).
pub fn dismantles(w: &mut World, ev: &mut Vec<String>) {
    let Some(tree) = w.config.issue_tree.clone() else { return };
    let d = &tree.rules.dismantle;
    if d.is_off() {
        return;
    }
    let day = w.day;
    let plans: Vec<(House, DismantleTarget)> = w.house_plans.iter().filter_map(|(h, p)| p.dismantle.clone().map(|t| (*h, t))).collect();
    for (house, t) in plans {
        let ri = t.region as usize;
        if ri >= w.regions.len() {
            continue;
        }
        if w.dismantled.iter().any(|x| x.house == house && day < x.day + d.cooldown_days_per_house.max(1)) {
            continue;
        }
        let Some(s) = w.regions[ri].solved.get(&t.key).cloned() else { continue };
        if day < kept_day(&tree, &w.regions[ri], &s) + d.protected_if_maintained_within_days {
            continue;
        }
        let all = nodes(&tree, w.config.seed, &w.regions[ri].kind);
        let Some(n) = all.iter().find(|n| n.key == t.key) else { continue };
        let freed = w.regions[ri].avg_grip() < w.config.accord_grip_threshold;
        if n.capstone && freed && d.never.iter().any(|x| x == "capstone_in_freed_region") {
            continue;
        }
        w.regions[ri].solved.remove(&t.key);
        let required = w.config.issue_cost_base + w.config.issue_cost_tier * n.tier * n.tier;
        w.regions[ri].paused.insert(t.key.clone(), Paused { progress: required * d.progress_kept_pct.clamp(0, 100) / 100, contributions: BTreeMap::new() });
        w.concord.legitimacy = (w.concord.legitimacy - d.legitimacy_cost).max(0);
        w.dismantled.push(Dismantled { house, region: t.region, key: t.key.clone(), day });
        ev.push(format!(
            "{} dismantled \"{}\" in {}: it reopens at {}% and its perk is gone until rebuilt; what depended on it pauses.",
            house.name(),
            n.title,
            w.regions[ri].name,
            d.progress_kept_pct
        ));
        break; // one a day
    }
}

/// A perk in words, e.g. ["everyone here: raids −15%", "top contributors: +1 credit per PRODUCE"].
pub fn perk_text(p: &Perk) -> Vec<String> {
    let mut out = Vec::new();
    let mut f = |e: &Effects, who: &str| {
        let mut v = Vec::new();
        if e.raid_pct != 0 { v.push(format!("raid odds {:+}%", e.raid_pct)); }
        if e.recruit_pct != 0 { v.push(format!("recruiting {:+}% people", e.recruit_pct)); }
        if e.trade_pct != 0 { v.push(format!("trade {:+}%", e.trade_pct)); }
        if e.grip_recovery_pct != 0 { v.push(format!("the houses' grip recovers {:+}%", e.grip_recovery_pct)); }
        if let Some(c) = &e.campaign { v.push(format!("campaigns against {} {:+}%", c.house.name(), c.pct)); }
        if e.produce_supplies != 0 { v.push(format!("{:+} supplies per PRODUCE turn", e.produce_supplies)); }
        if e.produce_credit != 0 { v.push(format!("{:+} credit per PRODUCE turn", e.produce_credit)); }
        if e.produce_knowledge != 0 { v.push(format!("{:+} knowledge per PRODUCE turn", e.produce_knowledge)); }
        if e.upkeep_pct != 0 { v.push(format!("food upkeep {:+}%", e.upkeep_pct)); }
        if e.alliance_presence { v.push("allies count as present (not active yet)".into()); }
        if e.build_cost_pct != 0 { v.push(format!("commons pledges cost {:+}%", e.build_cost_pct)); }
        if e.turns != 0 { v.push(format!("{:+} turn(s) a day", e.turns)); }
        if e.progress_pct != 0 { v.push(format!("issue progress here {:+}%", e.progress_pct)); }
        if !v.is_empty() { out.push(format!("{who}: {}", v.join(", "))); }
    };
    if let Some(e) = &p.region { f(e, if e.turns != 0 || e.upkeep_pct != 0 || e.produce_supplies != 0 || e.produce_credit != 0 || e.produce_knowledge != 0 { "everyone who lives here" } else { "everyone here" }); }
    if let Some(e) = &p.top { f(e, "its top contributors"); }
    out
}

/// Title and story of a tree issue in a region.
pub fn describe(w: &World, ri: usize, key: &str) -> Option<(String, String)> {
    let tree = w.config.issue_tree.as_ref()?;
    nodes(tree, w.config.seed, &w.regions[ri].kind).into_iter().find(|n| n.key == key).map(|n| (n.title, n.story))
}

/// The region's tree for the view and the brief: every node with its state.
pub fn region_view(w: &World, ri: usize) -> serde_json::Value {
    use serde_json::json;
    let Some(tree) = w.config.issue_tree.as_ref() else { return serde_json::Value::Null };
    let r = &w.regions[ri];
    let all = nodes(tree, w.config.seed, &r.kind);
    let every = tree.rules.maintain_every_days;
    let name = |c: &CommunityId| w.communities.get(c).map(|x| x.name.clone()).unwrap_or_default();
    let title = |k: &str| all.iter().find(|x| x.key == k).map(|x| x.title.clone()).unwrap_or_else(|| k.trim_end_matches("@neighbour").to_string());
    let list: Vec<serde_json::Value> = all
        .iter()
        .map(|n| {
            let open = r.issues.iter().find(|i| i.key == n.key);
            let solved = r.solved.get(&n.key);
            let status = if solved.is_some() { "solved" } else if open.is_some() { "open" } else if r.paused.contains_key(&n.key) { "paused" } else { "locked" };
            json!({
                "key": n.key, "title": n.title, "story": n.story, "tier": n.tier, "need": n.need,
                "layer": n.layer, "capstone": n.capstone, "slot": n.slot_info, "status": status,
                "issue_id": open.map(|i| i.id),
                "progress": open.map(|i| i.progress).or_else(|| r.paused.get(&n.key).map(|p| p.progress)),
                "required": w.config.issue_cost_base + w.config.issue_cost_tier * n.tier * n.tier,
                "requires": n.requires.iter().map(|k| if k.ends_with("@neighbour") { format!("{} (in a bordering region)", title(k)) } else { title(k) }).collect::<Vec<_>>(),
                "requires_keys": n.requires,
                "needs_commons": n.needs_commons,
                "missing": if solved.is_some() || open.is_some() { Vec::new() } else { missing(w, ri, n) },
                "perk": n.perk.as_ref().map(perk_text).unwrap_or_default(),
                "solved_day": solved.map(|s| s.day + 1),
                "top": solved.map(|s| s.top.iter().map(name).collect::<Vec<_>>()),
                "kept_day": solved.map(|s| s.kept + 1),
                "perk_active": solved.filter(|_| n.perk.is_some()).map(|s| node_active(w, r, n, s)),
                "service": n.perk.as_ref().is_some_and(|p| p.service),
                "lapses_in": solved
                    .filter(|_| every > 0 && n.perk.is_some() && (!tending(tree) || n.perk.as_ref().is_some_and(|p| p.service)))
                    .map(|s| (kept_day(tree, r, s) + every).saturating_sub(w.day)),
            })
        })
        .collect();
    json!({
        "kind": r.kind,
        "label": tree.types.get(&r.kind).map(|t| t.label.clone()).unwrap_or_default(),
        "blurb": tree.types.get(&r.kind).map(|t| t.blurb.clone()).unwrap_or_default(),
        "nodes": list,
        "maintain_every_days": every,
        "tier_gates": tree.rules.tier_gates,
        // v4: tending the region's services (pooled turns from anyone present).
        "tend": if tending(tree) { json!({ "turns": tree.rules.tend_turns, "pool": r.tend_pool, "due_in": services_due(w, ri) }) } else { serde_json::Value::Null },
    })
}
