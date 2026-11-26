//! What one community knows: the world as seen by a player, as JSON for UIs.
//!
//! State is public (ADR-0018), so "fog of war" here is presentation: exact
//! figures for yourself, your allies and communities you scout; rough ones
//! for everyone else (ADR-0020).

use crate::orders::{BUILD_COST, BUILD_TURNS};
use crate::setup::daily_allowance;
use crate::*;
use serde_json::{json, Value};

/// Supplies, credit, knowledge per Produce turn.
pub fn produce_yield(c: &Community) -> (i64, i64, i64) {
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

/// Grip removed per campaign turn against each house.
pub fn campaign_per_turn(cfg: &Config, c: &Community) -> Vec<(House, i64)> {
    House::ALL
        .iter()
        .map(|&h| {
            let base = if c.focus.iter().any(|&f| h.countered_by(f)) {
                8
            } else {
                4
            };
            (
                h,
                base * (100 + c.res.people.min(300) / 2) / 100 * cfg.campaign_grip_pct / 100,
            )
        })
        .collect()
}

/// Houses likely to target this community today (engine targeting without jitter), and the raid cap.
pub fn raid_outlook(w: &World, id: CommunityId) -> (Vec<House>, i64) {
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
        .copied()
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
        .collect();
    (houses, cap)
}

pub fn morale_word(m: i64) -> &'static str {
    match m {
        0..=249 => "collapsing",
        250..=449 => "low",
        450..=699 => "fair",
        _ => "high",
    }
}

fn round10(v: i64) -> i64 {
    (v + 5) / 10 * 10
}

/// The full view for community `me`.
pub fn player_view(w: &World, me: CommunityId) -> Value {
    let cfg = &w.config;
    let Some(c) = w.communities.get(&me) else {
        return json!({ "ok": false, "error": format!("no community with id {me}") });
    };
    let allowance = daily_allowance(cfg, c);
    let upkeep = c.res.people / cfg.upkeep_divisor.max(1);
    let days_food = if upkeep > 0 { c.res.supplies / upkeep } else { 99 };
    let (ys, yc, yk) = produce_yield(c);
    let (raid_houses, raid_cap) = raid_outlook(w, me);
    let freed = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() < cfg.accord_grip_threshold)
        .count() as i64;
    let need = (cfg.accord_region_share * w.regions.len() as i64 + 999) / 1000;

    let mut warnings = Vec::new();
    if !c.shattered {
        if days_food < 2 {
            warnings.push("Food runs out within 2 days — members will leave.");
        }
        if c.morale < 300 {
            warnings.push("Morale is low — under 250 members start leaving. Gather restores it.");
        }
        if c.exposure > 600 {
            warnings.push("Exposure is high — the Concord is likely to raid you. Lie low.");
        }
    }

    let regions: Vec<Value> = w
        .regions
        .iter()
        .map(|r| {
            let mut infl: Vec<(i64, CommunityId)> = r.influence.iter().map(|(&k, &v)| (v, k)).collect();
            infl.sort_by(|a, b| b.cmp(a));
            json!({
                "id": r.id,
                "name": r.name,
                "grip": r.grip,
                "avg_grip": r.avg_grip(),
                "freed": r.avg_grip() < cfg.accord_grip_threshold,
                "to_free": (r.avg_grip() - cfg.accord_grip_threshold + 1).max(0),
                "compliance": r.compliance,
                "my_influence": r.influence_of(me),
                "present": w.present(me, r.id),
                "influence": infl.iter().map(|(v, k)| json!({
                    "id": k, "name": w.communities[k].name, "value": v, "me": *k == me,
                })).collect::<Vec<_>>(),
                "respite": House::ALL.iter().filter(|h| r.respite_until[h.idx()] > w.day).map(|h| format!("{h:?}")).collect::<Vec<_>>(),
                "commons": r.commons.iter().map(|m| json!({
                    "kind": m.kind, "built": m.built, "health": m.health,
                    "pledges": m.pledges.values().sum::<i64>(), "needed": cfg.commons_pledges,
                })).collect::<Vec<_>>(),
                "issues": r.issues.iter().map(|i| json!({
                    "id": i.id, "tier": i.tier, "need": i.need, "progress": i.progress,
                    "required": i.required, "remaining": i.required - i.progress,
                    "grip_cut": cfg.issue_grip * i.tier, "my_focus": c.has(i.need),
                    "contributors": i.contributions.iter().map(|(k, v)| json!({"id": k, "name": w.communities[k].name, "value": v})).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();

    let over = w.outcome.is_some();
    let mut others: Vec<&Community> = w.communities.values().collect();
    others.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    let communities: Vec<Value> = others
        .iter()
        .enumerate()
        .map(|(rank, o)| {
            let exact = over || w.sees(me, o.id);
            let mut v = json!({
                "id": o.id, "name": o.name, "focus": o.focus, "score": o.score, "rank": rank + 1,
                "betrayals": o.betrayals, "shattered": o.shattered, "protected": o.is_protected(w.day),
                "me": o.id == me, "ally": w.allies(me).contains(&o.id), "exact": exact,
                "pact": w.pact_between(me, o.id).map(|p| p.kind),
            });
            if exact {
                v["people"] = json!(o.res.people);
                v["trust"] = json!(o.res.trust);
                v["morale"] = json!(o.morale);
                v["exposure"] = json!(o.exposure);
            } else {
                v["people"] = json!(round10(o.res.people));
                v["trust"] = json!(round10(o.res.trust));
            }
            v["morale_word"] = json!(morale_word(o.morale));
            v
        })
        .collect();

    let pacts: Vec<Value> = w
        .pacts
        .iter()
        .filter(|p| matches!(p.status, PactStatus::Active | PactStatus::Proposed))
        .filter(|p| p.status == PactStatus::Active || p.involves(me))
        .map(|p| {
            json!({
                "id": p.id, "kind": p.kind, "a": p.a, "b": p.b,
                "a_name": w.communities[&p.a].name, "b_name": w.communities[&p.b].name,
                "bond": p.bond, "days": p.days, "until_day": p.until_day + 1,
                "status": match p.status { PactStatus::Active => "active", _ => "offer" },
                "mine": p.involves(me), "to_me": p.b == me && p.status == PactStatus::Proposed,
            })
        })
        .collect();

    let authors: Vec<Value> = w
        .accord_authors
        .iter()
        .map(|id| json!({"id": id, "name": w.communities[id].name}))
        .collect();

    json!({
        "ok": true,
        "day": (w.day + 1).min(cfg.max_days),
        "max_days": cfg.max_days,
        "outcome": w.outcome,
        "authors": authors,
        "legitimacy": w.concord.legitimacy,
        "accord": {
            "freed": freed, "total": w.regions.len(), "need": need,
            "threshold": cfg.accord_grip_threshold, "held": w.accord_streak, "hold_days": cfg.accord_defence_days,
        },
        "me": {
            "id": c.id, "name": c.name, "focus": c.focus, "home": c.home, "score": c.score,
            "res": c.res, "exposure": c.exposure, "morale": c.morale, "turns": c.turns,
            "allowance": allowance, "bank_cap": allowance * cfg.bank_multiplier,
            "protected_until": c.protected_until + 1, "protected": c.is_protected(w.day),
            "shattered": c.shattered, "betrayals": c.betrayals,
            "yesterday": c.yesterday, "upkeep": upkeep, "days_food": days_food,
            "yield": { "supplies": ys, "credit": yc, "knowledge": yk },
            "issue_per_turn": 1 + c.res.people.min(200) / 10,
            "campaign_per_turn": campaign_per_turn(cfg, c).iter().map(|(h, v)| json!({"house": h, "grip": v})).collect::<Vec<_>>(),
            "raid": { "houses": raid_houses, "cap": raid_cap, "chance_pct": c.exposure / 10 * if c.has(Focus::Wardens) { 3 } else { 4 } / 4 },
            "warnings": warnings,
        },
        "regions": regions,
        "communities": communities,
        "pacts": pacts,
        "scouts": w.scouts.iter().filter(|s| s.owner == me).map(|s| json!({"target": s.target, "name": w.communities[&s.target].name, "until_day": s.until_day + 1})).collect::<Vec<_>>(),
        "costs": {
            "build_turns": BUILD_TURNS, "build": BUILD_COST,
            "trade_rate_pct": cfg.trade_rate_pct, "gather_morale": cfg.gather_morale, "gather_supplies": cfg.gather_supplies,
            "scout_days": cfg.scout_days, "inform_reward": cfg.inform_reward, "commons_pledges": cfg.commons_pledges,
        },
    })
}
