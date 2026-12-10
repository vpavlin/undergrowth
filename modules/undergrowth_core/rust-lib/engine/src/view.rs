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
pub fn campaign_per_turn(w: &World, c: &Community) -> Vec<(House, i64)> {
    let cfg = &w.config;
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
                base * (100 + c.res.people.min(300) / 2) / 100 * cfg.campaign_grip_pct / 100 * w.cut_scale_pm() / 1000,
            )
        })
        .collect()
}

/// The first region (by id) where `me` is one of the three weakest unprotected communities by
/// total influence — the pool raiding bots pick from (`bots.rs`, Style::Raider) — and how many
/// other communities are present there. None while protected or comfortably placed.
fn among_weakest(w: &World, me: CommunityId) -> Option<(String, usize)> {
    let total = |id: CommunityId| -> i64 { w.regions.iter().map(|r| r.influence_of(id)).sum() };
    let mine = total(me);
    for r in &w.regions {
        if r.influence_of(me) <= 0 {
            continue;
        }
        let rivals: Vec<CommunityId> = r
            .influence
            .keys()
            .copied()
            .filter(|&o| o != me && w.communities.get(&o).is_some_and(|c| !c.shattered && !c.is_protected(w.day)))
            .collect();
        if rivals.len() < 3 {
            continue;
        }
        let weaker = rivals.iter().filter(|&&o| (total(o), o) < (mine, me)).count();
        if weaker < 3 {
            return Some((r.name.clone(), rivals.len()));
        }
    }
    None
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

/// The full view for community `me`, with the built-in content catalog.
pub fn player_view(w: &World, me: CommunityId) -> Value {
    player_view_with(w, me, crate::content::default_catalog())
}

/// The full view for community `me`, describing issues with `catalog`.
/// rules-14: what one commons pledge costs in a region (a workshop there makes it cheaper; v3 trees).
fn pledge_cost(w: &World, ri: usize) -> Value {
    let pct = match w.config.issue_tree.as_ref() {
        Some(t) if t.version >= 3 => crate::tree::region_effects(w, ri).0.build_cost_pct,
        _ => 0,
    };
    let sc = |v: i64| v * (100 + pct).max(0) / 100;
    json!({"supplies": sc(BUILD_COST.supplies), "credit": sc(BUILD_COST.credit), "knowledge": sc(BUILD_COST.knowledge)})
}

pub fn player_view_with(w: &World, me: CommunityId, catalog: &crate::content::Catalog) -> Value {
    let cfg = &w.config;
    let Some(c) = w.communities.get(&me) else {
        return json!({ "ok": false, "error": format!("no community with id {me}") });
    };
    let allowance = daily_allowance(cfg, c) + crate::tree::extra_turns(w, me);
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
                "blurb": catalog.region_blurb(&r.name),
                "grip": r.grip,
                "avg_grip": r.avg_grip(),
                "freed": r.avg_grip() < cfg.accord_grip_threshold,
                "to_free": (r.avg_grip() - cfg.accord_grip_threshold + 1).max(0),
                "compliance": r.compliance,
                "my_influence": r.influence_of(me),
                // An ally present here lets me work its issues too (World::present).
                "ally_here": w.allies(me).into_iter().filter(|&a| r.influence_of(a) > 0).filter_map(|a| w.communities.get(&a).map(|c| c.name.clone())).collect::<Vec<_>>(),
                // rules-6: the map — borders, position, and whether we can grow here.
                "borders": w.borders(r.id),
                "pos": cfg.map.get(r.id as usize),
                "can_recruit": w.can_recruit(me, r.id),
                // rules-14: what one commons pledge costs here (a workshop makes it cheaper).
                "pledge_cost": pledge_cost(w, r.id as usize),
                // People one RECRUIT turn brings here (RULES: 2, ×2 Organisers, × how reachable
                // the region is: low compliance and low Concord legitimacy help).
                // ×10, so the view can show one decimal (one turn often brings less than a person).
                "recruit_per_turn_x10": (if c.has(Focus::Organisers) { 4 } else { 2 })
                    * (1600 - r.compliance - w.concord.legitimacy / 2).clamp(200, 1500) / 100,
                "present": w.present(me, r.id),
                "influence": infl.iter().map(|(v, k)| json!({
                    "id": k, "name": w.communities[k].name, "value": v, "me": *k == me,
                })).collect::<Vec<_>>(),
                "respite": House::ALL.iter().filter(|h| r.respite_until[h.idx()] > w.day).map(|h| format!("{h:?}")).collect::<Vec<_>>(),
                "commons": r.commons.iter().map(|m| json!({
                    "kind": m.kind, "built": m.built, "health": m.health,
                    "pledges": m.pledges.values().sum::<i64>(), "needed": cfg.commons_pledges,
                })).collect::<Vec<_>>(),
                // rules-12: the region's issue tree (null without one).
                "tree": crate::tree::region_view(w, r.id as usize),
                "issues": r.issues.iter().zip(catalog.describe_all(r)).map(|(i, d)| {
                    let td = if i.key.is_empty() { None } else { crate::tree::describe(w, r.id as usize, &i.key) };
                    json!({
                    "key": i.key,
                    "title": td.as_ref().map(|t| t.0.clone()).or_else(|| d.as_ref().map(|d| d.title.to_string())),
                    "story": td.as_ref().map(|t| t.1.clone()).or_else(|| d.as_ref().map(|d| d.story.to_string())),
                    "chain": if td.is_some() { None } else { d.as_ref().map(|d| d.chain) },
                    "step": if td.is_some() { None } else { d.as_ref().map(|d| d.step) },
                    "steps": if td.is_some() { None } else { d.as_ref().map(|d| d.steps) },
                    "id": i.id, "tier": i.tier, "need": i.need, "progress": i.progress,
                    "required": i.required, "remaining": i.required - i.progress,
                    "grip_cut": cfg.issue_grip * i.tier * w.cut_scale_pm() / 1000, "my_focus": c.has(i.need),
                    // Progress one of my turns adds (RULES §4): 1 + people/10 (cap 200), ×2 on my focus.
                    "my_per_turn": (1 + c.res.people.min(200) / 10) * if c.has(i.need) { 2 } else { 1 },
                    "contributors": i.contributions.iter().map(|(k, v)| json!({"id": k, "name": w.communities[k].name, "value": v})).collect::<Vec<_>>(),
                })}).collect::<Vec<_>>(),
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
            // Where they are (public on every region's page): regions with their influence, strongest first.
            let mut at: Vec<(i64, &str)> = w.regions.iter().filter_map(|r| { let i = r.influence_of(o.id); (i > 0).then_some((i, r.name.as_str())) }).collect();
            at.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
            v["where"] = json!(at.iter().map(|(i, n)| json!({"region": n, "influence": i})).collect::<Vec<_>>());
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
            // Who would author it if it were ratified now (rules-6 reserves seats for players).
            "authors_now": crate::recalc::authors_now(w).iter().map(|id| json!({"id": id, "name": w.communities[id].name, "score": w.communities[id].score})).collect::<Vec<_>>(),
            "player_seats": cfg.player_author_seats,
        },
        // rules-6: the announced crackdown, and what public talk costs.
        "crackdown": w.house_crackdowns.iter().find(|c| c.day == w.day).map(|c| json!({
            "region": c.region, "name": w.regions[c.region as usize].name, "today": true, "grip": cfg.house_crackdown_grip, "house": c.house.name(),
        })).or_else(|| w.crackdown.as_ref().map(|cd| json!({
            "region": cd.region, "name": w.regions[cd.region as usize].name, "today": cd.day == w.day, "grip": cfg.crackdown_grip,
        }))),
        "crackdowns": w.house_crackdowns.iter().map(|c| json!({
            "region": c.region, "name": w.regions[c.region as usize].name, "today": c.day == w.day, "house": c.house.name(), "grip": cfg.house_crackdown_grip,
        })).collect::<Vec<_>>(),
        "talk_exposure": cfg.talk_exposure,
        "has_map": !cfg.links.is_empty(),
        "talk_exposure_cap": if cfg.talk_exposure_cap > 0 { cfg.talk_exposure_cap } else { 3 },
        "me": {
            "id": c.id, "name": c.name, "focus": c.focus, "home": c.home, "score": c.score,
            "home_name": w.regions.get(c.home as usize).map(|r| r.name.clone()).unwrap_or_default(),
            "res": c.res, "exposure": c.exposure, "morale": c.morale, "turns": c.turns,
            "allowance": allowance, "bank_cap": allowance * cfg.bank_multiplier,
            "protected_until": c.protected_until + 1, "protected": c.is_protected(w.day),
            "shattered": c.shattered, "betrayals": c.betrayals,
            "yesterday": c.yesterday, "upkeep": upkeep, "days_food": days_food,
            "yield": { "supplies": ys, "credit": yc, "knowledge": yk },
            "issue_per_turn": 1 + c.res.people.min(200) / 10,
            "campaign_per_turn": campaign_per_turn(w, c).iter().map(|(h, v)| json!({"house": h, "grip": v})).collect::<Vec<_>>(),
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

/// Plain-language advice for community `me`, given today's pending orders.
/// Most important first; at most `limit` items. Each: {"level": "warn"|"tip"|"good", "text"}.
pub fn advise(w: &World, me: CommunityId, pending: &[Order], limit: usize) -> Vec<Value> {
    let mut out: Vec<(u8, &str, String)> = Vec::new(); // (priority, level, text)
    let Some(c) = w.communities.get(&me) else {
        return Vec::new();
    };
    let cfg = &w.config;
    if w.outcome.is_some() {
        return Vec::new();
    }
    if c.shattered {
        return vec![json!({"level": "warn", "text": "Your community is SHATTERED: it has no influence left in any region, and it can't come back this age. You can still talk, advise the table and keep other players' seals."})];
    }
    // Influence is the life bar: at zero everywhere the community shatters, whatever its people.
    let best = w
        .regions
        .iter()
        .map(|r| (r.influence_of(me), r))
        .max_by_key(|(v, r)| (*v, std::cmp::Reverse(r.id)));
    if c.is_protected(w.day) {
        let left = c.protected_until.saturating_sub(w.day);
        if left <= 3 {
            out.push((0, "warn", format!(
                "Your newcomer protection ends in {left} day(s). After that other communities can CONTEST you — push your influence out of a region. If your influence reaches 0 everywhere, your community shatters. Hold at least one region strongly (RECRUIT there); spreading thin is how communities die."
            )));
        }
    } else if let Some((weak_region, n)) = among_weakest(w, me) {
        // Raiding communities go for the weakest unprotected rivals they share a region with.
        out.push((1, "warn", format!(
            "You're among the 3 weakest communities in {weak_region} ({n} others are there): that's who raiding communities push first. Strengthen your strongest region (RECRUIT), make a pact with neighbours, or pull out of thin regions."
        )));
        let _ = best;
    } else if let Some((v, r)) = best {
        if v < 100 {
            let rivals = r.influence.iter().filter(|(&k, &x)| k != me && x > v).count();
            out.push((0, "warn", format!(
                "SHATTER RISK: your strongest presence is {v} influence in {} ({rivals} communities there are stronger). If you lose it everywhere, your community shatters for the rest of the age. RECRUIT in {} now, and consider a pact with your neighbours.",
                r.name, r.name
            )));
        }
    }
    let spent: i64 = pending.iter().map(|o| o.turn_cost()).sum();
    let upkeep = (c.res.people / cfg.upkeep_divisor.max(1)).max(1);
    let produced: i64 = pending
        .iter()
        .map(|o| match *o {
            Order::Produce { turns } => turns * produce_yield(c).0,
            Order::Trade { credit } => credit * cfg.trade_rate_pct / 100,
            _ => 0,
        })
        .sum();
    let days_food = (c.res.supplies + produced) / upkeep;

    if pending.is_empty() {
        out.push((0, "tip", "No orders yet. A solid opening: RECRUIT in a second region, PRODUCE for food, then put the rest of your turns into ONE issue marked ★ your focus.".into()));
    }
    // Growth that outruns food: feeding everyone eats the turns that hold influence.
    let per_turn = produce_yield(c).0.max(1);
    let feed_turns = (upkeep + per_turn - 1) / per_turn;
    let allowance = daily_allowance(cfg, c) + crate::tree::extra_turns(w, me);
    if c.res.people >= 60 && feed_turns * 3 >= allowance {
        out.push((1, "warn", format!(
            "Your {} people eat {upkeep} supplies a day — about {feed_turns} of your {allowance} daily turns of PRODUCE just to feed them, and every recruit raises food and exposure. Grow only where you need influence; communities that outgrow their food lose the turns that keep them alive.",
            c.res.people
        )));
    }
    if days_food < 4 {
        // What the two fixes buy, so the player can pick: one PRODUCE turn, or trading credit.
        let ledger = w.regions.get(c.home as usize).is_some_and(|r| r.has_commons(CommonsKind::Ledger));
        let rate = cfg.trade_rate_pct + if ledger { cfg.trade_rate_pct / 2 } else { 0 };
        let trade = if c.res.credit > 0 {
            format!(" TRADE: your {} credit buys {} supplies (one turn).", c.res.credit, c.res.credit * rate / 100)
        } else {
            String::new()
        };
        out.push((1, "warn", format!(
            "Food lasts about {days_food} day(s) even with today's orders ({upkeep} eaten a day). One PRODUCE turn gives {per_turn} supplies.{trade} Starving members leave."
        )));
    }
    if c.morale < 400 && !pending.iter().any(|o| matches!(o, Order::Gather { .. })) {
        out.push((
            2,
            "warn",
            format!(
                "Morale is {} — under 250 members start leaving. GATHER (G) restores it.",
                c.morale
            ),
        ));
    }
    if c.morale >= 600 && pending.iter().any(|o| matches!(o, Order::Gather { .. })) {
        out.push((
            5,
            "tip",
            format!(
                "GATHER only restores morale, and yours is already {}. Those turns would do more elsewhere.",
                c.morale
            ),
        ));
    }
    if c.exposure > 500 && !pending.iter().any(|o| matches!(o, Order::LieLow { .. })) {
        out.push((
            2,
            "warn",
            format!(
                "Exposure {} — the Concord raids the visible. LIE LOW (L) for a day or two.",
                c.exposure
            ),
        ));
    }

    // No issue matching my focus in any region I'm in: say where one is.
    let present: Vec<&Region> = w.regions.iter().filter(|r| r.influence_of(me) > 0).collect();
    if !present.is_empty() && !present.iter().any(|r| r.issues.iter().any(|i| c.has(i.need))) {
        let elsewhere = w
            .regions
            .iter()
            .filter(|r| r.influence_of(me) <= 0)
            .find_map(|r| r.issues.iter().find(|i| c.has(i.need)).map(|i| (r, i)));
        out.push((3, "tip", match elsewhere {
            Some((r, i)) => format!(
                "No open issue in your regions matches your focus. #{} in {} does (×2 progress) — RECRUIT there first. Or CAMPAIGN against the house your focus counters, or pledge a commons.",
                i.id, r.name
            ),
            None => "No open issue anywhere matches your focus right now. CAMPAIGN against the house your focus counters, pledge a commons, or help others' issues (single progress).".into(),
        }));
    }
    // A freed region close to slipping back (grip recovers daily; contests raise it).
    if let Some(r) = present
        .iter()
        .filter(|r| r.avg_grip() < cfg.accord_grip_threshold && r.avg_grip() + 25 >= cfg.accord_grip_threshold)
        .min_by_key(|r| cfg.accord_grip_threshold - r.avg_grip())
    {
        out.push((2, "warn", format!(
            "{} is barely free (average grip {}, freed below {}): grip creeps back every day and every contest there raises it. A campaign or an issue there keeps it free.",
            r.name, r.avg_grip(), cfg.accord_grip_threshold
        )));
    }

    // rules-6: a crackdown is coming to a freed region today — everyone sees it, and anyone can
    // blunt it: campaigns need no presence. Say the exact order and what one turn of yours does.
    let mut today: Vec<(RegionId, Option<House>, i64)> = Vec::new();
    if let Some(cd) = w.crackdown.as_ref().filter(|cd| cd.day == w.day) {
        today.push((cd.region, None, cfg.crackdown_grip));
    }
    for c in w.house_crackdowns.iter().filter(|c| c.day == w.day) {
        today.push((c.region, Some(c.house), cfg.house_crackdown_grip));
    }
    for (region, house, size) in today {
        let r = &w.regions[region as usize];
        let who = house.map(|h| h.name().to_string()).unwrap_or_else(|| "the Concord".into());
        // One campaign turn of mine against `h`: the grip it cuts (recalc::campaigns), and for a
        // house crackdown the rules-10 multiplier ×(2 − legitimacy/1000).
        let per_turn = |h: House| -> i64 {
            let base = if c.focus.iter().any(|&f| h.countered_by(f)) { 8 } else { 4 };
            let power = base * (100 + c.res.people.min(300) / 2) / 100;
            let cut = power * cfg.campaign_grip_pct / 100 * w.cut_scale_pm() / 1000;
            if house.is_some() && cfg.crackdown_legitimacy > 0 {
                cut * (2000 - w.concord.legitimacy.clamp(0, 1000)) / 1000
            } else {
                cut
            }
        };
        let best = house.unwrap_or_else(|| {
            *House::ALL.iter().max_by_key(|&&h| (per_turn(h), std::cmp::Reverse(h.idx()))).unwrap()
        });
        let each = per_turn(best).max(1);
        let planned: i64 = pending
            .iter()
            .filter_map(|o| match *o {
                Order::Campaign { region: rr, house: hh, turns } if rr == region && house.map_or(true, |h| h == hh) => Some(turns),
                _ => None,
            })
            .sum();
        let against = house.map(|h| format!("against {}", h.name())).unwrap_or_else(|| "against any house".into());
        // Priority 0 and never cut by `limit` (below): everyone must see every crackdown (age 15:
        // players missed them when food/raid/first-orders lines filled the four slots).
        out.push((0, "crackdown", if planned > 0 {
            format!(
                "CRACKDOWN TODAY in {}: your {planned} campaign turn(s) {against} there blunt about {} of {who}'s +{size}. Every player's campaigns there add up.",
                r.name, (planned * each).min(size)
            )
        } else {
            format!(
                "CRACKDOWN TODAY in {}: {who} adds +{size} grip there unless campaigns blunt it. Anyone can help, presence or not — order CAMPAIGN in {} [{}] {against}: each of your turns blunts about {each} ({} turns would blunt it all).",
                r.name, r.name, region, (size + each - 1) / each
            )
        }));
    }

    // Issues: focus beats spreading.
    let tackled: Vec<IssueId> = pending
        .iter()
        .filter_map(|o| match *o {
            Order::TackleIssue { issue, .. } => Some(issue),
            _ => None,
        })
        .collect();
    let mut distinct = tackled.clone();
    distinct.sort();
    distinct.dedup();
    if distinct.len() > 1 {
        out.push((3, "tip", format!("You're splitting turns across {} issues. An issue only cuts the Concord's grip when it's FINISHED — put them into one and finish it sooner.", distinct.len())));
    }
    // An issue others have nearly finished may be done before your turns land: they'd be
    // redirected to another issue in the region (and your share of this one would be small).
    for o in pending {
        if let Order::TackleIssue { region, issue, .. } = *o {
            if let Some(i) = w.regions.get(region as usize).and_then(|r| r.issues.iter().find(|i| i.id == issue)) {
                let others: i64 = i.contributions.iter().filter(|(&k, _)| k != me).map(|(_, v)| v).sum();
                let mine = i.contributions.get(&me).copied().unwrap_or(0);
                let left = i.required - i.progress;
                if others > 0 && left * 4 <= i.required {
                    out.push((3, "tip", format!(
                        "Issue #{issue} is nearly done ({left} to go) and others have done most of it — it may be finished before your turns land (they'd go to another issue here), and your share of its score would be small (you {mine}, others {others})."
                    )));
                }
            }
        }
    }
    for o in pending {
        if let Order::TackleIssue { region, issue, .. } = *o {
            if let Some(i) = w
                .regions
                .get(region as usize)
                .and_then(|r| r.issues.iter().find(|i| i.id == issue))
            {
                if !c.has(i.need) {
                    let better = w
                        .regions
                        .iter()
                        .filter(|r| w.present(me, r.id))
                        .flat_map(|r| r.issues.iter().map(move |x| (r, x)))
                        .find(|(_, x)| c.has(x.need));
                    if let Some((r, x)) = better {
                        out.push((4, "tip", format!("Issue #{issue} needs {:?}, not your focus. #{} in {} needs {:?} — your turns count double there.", i.need, x.id, r.name, x.need)));
                        break;
                    }
                }
            }
        }
    }
    if tackled.is_empty() && !pending.is_empty() {
        if let Some((r, x)) = w
            .regions
            .iter()
            .filter(|r| w.present(me, r.id))
            .flat_map(|r| r.issues.iter().map(move |x| (r, x)))
            .find(|(_, x)| c.has(x.need))
        {
            out.push((4, "tip", format!("Issue #{} in {} matches your focus (×2 progress, {} to go). Solving issues is how regions get freed.", x.id, r.name, x.required - x.progress)));
        }
    }

    // Commons need more than one pledge.
    for o in pending {
        if let Order::BuildCommons { region, kind } = *o {
            if let Some(r) = w.regions.get(region as usize) {
                let pledged = r
                    .commons
                    .iter()
                    .find(|m| m.kind == kind)
                    .map(|m| m.pledges.values().sum::<i64>())
                    .unwrap_or(0);
                if pledged + 1 < cfg.commons_pledges {
                    out.push((3, "tip", format!("A {kind:?} needs {} pledges and {} has {pledged}. Yours alone won't build it — ask another community in {} to pledge too (TALK, 7).", cfg.commons_pledges, r.name, r.name)));
                }
            }
            let cost = &BUILD_COST;
            if c.res.supplies < cost.supplies + upkeep || c.res.credit < cost.credit || c.res.knowledge < cost.knowledge
            {
                out.push((
                    2,
                    "warn",
                    format!(
                        "Building costs {} supplies, {} credit, {} knowledge — that leaves you short (or hungry).",
                        cost.supplies, cost.credit, cost.knowledge
                    ),
                ));
            }
        }
    }

    if spent < c.turns && !pending.is_empty() {
        let left = c.turns - spent;
        let cap = (daily_allowance(cfg, c) + crate::tree::extra_turns(w, me)) * cfg.bank_multiplier;
        if c.turns + daily_allowance(cfg, c) + crate::tree::extra_turns(w, me) - spent > cap {
            out.push((
                3,
                "tip",
                format!(
                    "{left} turns unspent and your bank is near its cap ({cap}) — unused turns beyond it are lost."
                ),
            ));
        } else {
            out.push((6, "tip", format!("{left} turns unspent — they're banked for later.")));
        }
    }
    // rules-11: states of emergency — announced for tomorrow, or in force today. Never cut.
    if cfg.emergency_grip > 0 {
        let days = cfg.emergency_days.max(1) as u32;
        for e in &w.emergencies {
            let shield = e.kind.shield();
            let mine: Vec<&str> = w.regions.iter().filter(|r| r.influence_of(me) > 0 && !r.has_commons(shield)).map(|r| r.name.as_str()).collect();
            let home_ok = w.regions[c.home as usize].has_commons(shield);
            if e.day == w.day + 1 {
                out.push((0, "crackdown", format!(
                    "STATE OF EMERGENCY TOMORROW: {} declares {}. Every region without a standing {:?} gets +{} grip on every house{}. Yours without one: {}. Finish a {:?} today where you can.",
                    capitalise_first(e.house.name()), e.kind.name(), shield, cfg.emergency_grip,
                    match e.kind {
                        Emergency::Blackout => format!(", and issue work and campaigns there are halved for {days} days"),
                        Emergency::Devaluation => format!("; {}", if home_ok { "your home has a Ledger: your credit is safe".to_string() } else { format!("your home has no Ledger: you lose {}% of your credit (spend it today)", cfg.emergency_loss_pct) }),
                        Emergency::BankClosure => format!("; {}", if home_ok { "your home has a Vault: your supplies are safe".to_string() } else { format!("your home has no Vault: you lose {}% of your supplies (eat or give them today)", cfg.emergency_loss_pct) }),
                    },
                    if mine.is_empty() { "none".to_string() } else { mine.join(", ") }, shield
                )));
            } else if e.kind != Emergency::BankClosure && w.day >= e.day && w.day < e.day + days {
                out.push((0, "crackdown", format!(
                    "{} IN FORCE (until day {}): {}",
                    e.kind.name().to_uppercase(), e.day + days,
                    match e.kind {
                        Emergency::Blackout => format!("issue work and campaigns are halved in regions without a Mesh{}", if mine.is_empty() { String::new() } else { format!(" — yours: {}", mine.join(", ")) }),
                        _ => format!("trade is halved for communities whose home has no Ledger{}", if home_ok { " (yours has one)" } else { " — yours too" }),
                    }
                )));
            }
        }
    }
    // rules-12: solved tree issues where I'm present whose perk lapses tomorrow (or did): keep them.
    // v4: services lapse per region unless the region is tended (pooled turns from anyone).
    if let Some(tree) = cfg.issue_tree.as_ref().filter(|t| crate::tree::tending(t)) {
        for (ri, r) in w.regions.iter().enumerate().filter(|(_, r)| r.influence_of(me) > 0) {
            if let Some(d) = crate::tree::services_due(w, ri).filter(|&d| d <= 1) {
                out.push((3, "warn", format!(
                    "{}'s services (free time, food, production) {} — TEND it: {} turns in total from anyone there ({} so far). Agree who puts them in.",
                    r.name, if d == 0 { "have stopped" } else { "stop tomorrow" }, tree.rules.tend_turns, r.tend_pool
                )));
            }
        }
    }
    if let Some(tree) = cfg.issue_tree.as_ref().filter(|t| !crate::tree::tending(t)) {
        let every = tree.rules.maintain_every_days;
        if every > 0 {
            for (ri, r) in w.regions.iter().enumerate().filter(|(_, r)| r.influence_of(me) > 0) {
                for (key, sv) in &r.solved {
                    let left = (sv.kept + every).saturating_sub(w.day);
                    if left <= 1 {
                        if let Some(n) = crate::tree::nodes(tree, cfg.seed, &r.kind).into_iter().find(|n| &n.key == key && n.perk.is_some()) {
                            let _ = ri;
                            out.push((3, "warn", format!(
                                "{} in {} {} — KEEP it (1 turn) or the Concord can dismantle it.",
                                n.title, r.name, if left == 0 { "has lost its perk" } else { "loses its perk tomorrow" }
                            )));
                        }
                    }
                }
            }
        }
    }
    // The end game (owner 2026-12-10; AI tree ages reached nine free late and lost the hold): when
    // the table is within two regions of the Accord, say where turns win it — keep the freed
    // regions under the line and push the nearly free ones over it.
    {
        let thr = cfg.accord_grip_threshold;
        let need = (cfg.accord_region_share * w.regions.len() as i64 + 999) / 1000;
        let free = w.regions.iter().filter(|r| r.avg_grip() < thr).count() as i64;
        if free + 2 >= need && free > 0 {
            let mut slipping: Vec<(i64, &str)> = w.regions.iter().filter(|r| r.avg_grip() < thr && r.avg_grip() >= thr - 40).map(|r| (thr - r.avg_grip(), r.name.as_str())).collect();
            slipping.sort();
            let mut close: Vec<(i64, &str)> = w.regions.iter().filter(|r| r.avg_grip() >= thr && r.avg_grip() < thr + 80).map(|r| (r.avg_grip() - thr, r.name.as_str())).collect();
            close.sort();
            let fmt = |v: &[(i64, &str)], s: &str| v.iter().take(3).map(|(d, n)| format!("{n} ({s}{d})")).collect::<Vec<_>>().join(", ");
            let mut t = if free >= need {
                format!("The Accord is within reach: {free} of {} regions are free — held {} of {} days. Every freed region must STAY under {thr}.", w.regions.len(), w.accord_streak, cfg.accord_defence_days)
            } else {
                format!("The city is close: {free} free, {need} needed for the Accord.")
            };
            if !slipping.is_empty() {
                t += &format!(" Slipping back (campaign there today): {}.", fmt(&slipping, "only "));
            }
            if !close.is_empty() && free < need {
                t += &format!(" Nearly free (campaigns and issues there count most): {}.", fmt(&close, "+"));
            }
            t += " Tier-4/5 issues in regions that are already free don't help the Accord now.";
            out.push((1, "warn", t));
        }
    }
    // Offers to me: never cut (Public 1: day-1 offers lapsed unseen). Gone once the accept is queued.
    for p in w.pacts.iter().filter(|p| p.b == me && p.status == PactStatus::Proposed) {
        if pending.iter().any(|o| matches!(*o, Order::AcceptPact { pact } if pact == p.id)) {
            continue;
        }
        out.push((
            0,
            "offer",
            format!(
                "{} offers you a {}-day {:?} (pact #{}, bond {}). Accept it TODAY (Diplomacy [4], or the order AcceptPact #{}) or it lapses tonight.",
                w.communities[&p.a].name, p.days, p.kind, p.id, p.bond, p.id
            ),
        ));
    }
    if c.is_protected(w.day) && w.day < 3 {
        out.push((
            7,
            "good",
            format!(
                "You're protected until day {}: nobody can attack you. Grow now.",
                c.protected_until + 1
            ),
        ));
    }
    // Where the Accord is closest.
    if let Some(r) = w
        .regions
        .iter()
        .filter(|r| r.avg_grip() >= cfg.accord_grip_threshold)
        .min_by_key(|r| r.avg_grip())
    {
        if w.day >= 3 {
            out.push((8, "tip", format!("{} is the region closest to freedom (−{} grip to go). Issues and campaigns there count most for the Accord.", r.name, r.avg_grip() - cfg.accord_grip_threshold + 1)));
        }
    }
    out.sort_by_key(|(p, _, _)| *p);
    let keep = |l: &str| l == "crackdown" || l == "offer";
    let crackdowns = out.iter().filter(|(_, l, _)| keep(l)).count();
    let mut others = 0;
    out.into_iter()
        .filter(|(_, l, _)| {
            keep(l) || {
                others += 1;
                others + crackdowns <= limit.max(crackdowns + 1)
            }
        })
        .map(|(_, level, text)| json!({"level": match level { "crackdown" => "warn", "offer" => "tip", l => l }, "text": text}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_flags_spread_turns_and_lone_commons() {
        let mut w = World::new(
            Config::default(),
            vec!["A".into(), "B".into()],
            vec![CommunitySpec {
                name: "Me".into(),
                focus: vec![Focus::Growers],
                home: 0,
            }],
        );
        let issues: Vec<IssueId> = w.regions[0].issues.iter().map(|i| i.id).collect();
        let pending = vec![
            Order::TackleIssue {
                region: 0,
                issue: issues[0],
                turns: 2,
                knowledge: 0,
            },
            Order::TackleIssue {
                region: 0,
                issue: issues[1],
                turns: 2,
                knowledge: 0,
            },
            Order::BuildCommons {
                region: 0,
                kind: CommonsKind::Mesh,
            },
        ];
        let text: Vec<String> = advise(&w, 0, &pending, 10)
            .iter()
            .map(|a| a["text"].as_str().unwrap().to_string())
            .collect();
        assert!(
            text.iter().any(|t| t.contains("splitting turns across 2 issues")),
            "{text:?}"
        );
        assert!(text.iter().any(|t| t.contains("needs 2 pledges")), "{text:?}");
        w.communities.get_mut(&0).unwrap().res.supplies = 0;
        assert!(advise(&w, 0, &[], 10)[0..2]
            .iter()
            .any(|a| a["level"] == "warn" || a["text"].as_str().unwrap().contains("No orders")));
    }
}

fn capitalise_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
