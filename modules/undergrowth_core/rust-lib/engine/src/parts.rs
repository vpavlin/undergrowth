//! Parts and projects (quick games; `Config::parts`; docs/research/freedom-mechanics.md).
//!
//! Specialists who need each other: every focus makes one kind of part; a commons is built only
//! when the parts it needs have been carried to its district. Parts travel by courier, one border
//! a night, and the Concord can stop a courier crossing a district it holds tightly.
//!
//! Off unless `config.parts` (omitted when false), so ages without it fold exactly as before.
use crate::model::*;
use crate::orders::Order;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Part {
    /// hardware, repairs, tools — Makers and Growers
    Tools,
    /// radios, links, protocols — Weavers and Envoys
    Signal,
    /// plans, records, know-how — Archivists and Organisers
    Plans,
    /// pooled money, guarantees — Mutualists and Wardens
    Funds,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Tools, Part::Signal, Part::Plans, Part::Funds];
    pub fn of(f: Focus) -> Part {
        match f {
            Focus::Makers | Focus::Growers => Part::Tools,
            Focus::Weavers | Focus::Envoys => Part::Signal,
            Focus::Archivists | Focus::Organisers => Part::Plans,
            Focus::Mutualists | Focus::Wardens => Part::Funds,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Part::Tools => "tools",
            Part::Signal => "signal",
            Part::Plans => "plans",
            Part::Funds => "funds",
        }
    }
}

/// Turns of crafting per part of your own kind (your focus's); any other kind takes twice as long.
pub const CRAFT_TURNS: i64 = 2;

/// Turns one part of `part` takes `c` to make.
pub fn craft_cost(c: &Community, part: Part) -> i64 {
    if crafts(c).contains(&part) {
        CRAFT_TURNS
    } else {
        2 * CRAFT_TURNS
    }
}

/// What each commons needs delivered to its district.
pub fn recipe(kind: CommonsKind) -> [(Part, i64); 2] {
    match kind {
        CommonsKind::Mesh => [(Part::Signal, 2), (Part::Tools, 1)],
        CommonsKind::Ledger => [(Part::Funds, 2), (Part::Plans, 1)],
        CommonsKind::Vault => [(Part::Plans, 2), (Part::Tools, 1)],
    }
}

/// The parts a community can make (from its focuses).
pub fn crafts(c: &Community) -> Vec<Part> {
    let mut v: Vec<Part> = c.focus.iter().map(|&f| Part::of(f)).collect();
    v.sort();
    v.dedup();
    v
}

/// A courier on its way: `path[at]` is where it is; it arrives at the last region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Courier {
    pub owner: CommunityId,
    pub part: Part,
    pub count: i64,
    pub path: Vec<RegionId>,
    pub at: usize,
}

/// Shortest route along borders (breadth-first, lowest region id first: the same on every client).
pub fn route(w: &World, from: RegionId, to: RegionId) -> Vec<RegionId> {
    if from == to {
        return vec![from];
    }
    let n = w.regions.len();
    let mut prev: Vec<Option<RegionId>> = vec![None; n];
    let mut seen = vec![false; n];
    let mut q = VecDeque::new();
    seen[from as usize] = true;
    q.push_back(from);
    while let Some(r) = q.pop_front() {
        let mut nb = w.borders(r);
        nb.sort();
        for b in nb {
            if !seen[b as usize] {
                seen[b as usize] = true;
                prev[b as usize] = Some(r);
                if b == to {
                    let mut path = vec![to];
                    let mut cur = to;
                    while let Some(p) = prev[cur as usize] {
                        path.push(p);
                        cur = p;
                    }
                    path.reverse();
                    return path;
                }
                q.push_back(b);
            }
        }
    }
    vec![from, to]
}

/// The odds (percent) that a courier crossing `r` is stopped: none where the district is free or
/// has a Mesh; otherwise rising with the grip above the free line, at most 35 %.
pub fn intercept_pct(w: &World, r: &Region) -> i64 {
    let line = w.config.accord_grip_threshold;
    if r.avg_grip() < line || r.has_commons(CommonsKind::Mesh) {
        return 0;
    }
    ((r.avg_grip() - line) / 8).clamp(0, 35)
}

/// Why an order can't be carried out (None = fine).
pub fn check(w: &World, cid: CommunityId, o: &Order) -> Option<String> {
    let me = &w.communities[&cid];
    match *o {
        Order::Craft { part, turns } => {
            let cost = craft_cost(me, part);
            if turns < cost {
                return Some(format!("one {} takes you {cost} turns", part.name()));
            }
            None
        }
        Order::Send { part, count, region } => {
            if (region as usize) >= w.regions.len() {
                return Some("no such district".into());
            }
            if count <= 0 || me.parts.get(&part).copied().unwrap_or(0) < count {
                return Some(format!("you don't have {count} {}", part.name()));
            }
            None
        }
        Order::Swap { with, give, get } => {
            let Some(t) = w.communities.get(&with).filter(|t| !t.shattered && with != cid) else {
                return Some("no such community to swap with".into());
            };
            if me.parts.get(&give).copied().unwrap_or(0) < 1 {
                return Some(format!("you have no {} to give", give.name()));
            }
            if t.parts.get(&get).copied().unwrap_or(0) < 1 {
                return Some(format!("{} has no {} to spare", t.name, get.name()));
            }
            None
        }
        _ => None,
    }
}

/// The night's parts work: crafting, swaps, couriers moving (new ones set off at once), deliveries.
pub fn resolve(w: &mut World, orders: &BTreeMap<CommunityId, Vec<Order>>, rng: &mut Rng, ev: &mut Vec<String>, private: &mut Vec<(CommunityId, String)>) {
    if !w.config.parts {
        return;
    }
    // crafting
    for (&cid, list) in orders {
        for o in list {
            if let Order::Craft { part, turns } = *o {
                let n = w.communities.get(&cid).map_or(0, |c| turns / craft_cost(c, part));
                if let Some(c) = w.communities.get_mut(&cid) {
                    *c.parts.entry(part).or_insert(0) += n;
                    private.push((cid, format!("You made {n} {}.", part.name())));
                }
            }
        }
    }
    // swaps: one for one, if both still have them. With a player both must order it (the mirror
    // swap); AI communities agree to any swap they can make.
    let agreed = |cid: CommunityId, with: CommunityId, give: Part, get: Part| {
        !w.players.contains(&with)
            || orders.get(&with).is_some_and(|l| l.iter().any(|o| matches!(*o, Order::Swap { with: b, give: g, get: t } if b == cid && g == get && t == give)))
    };
    let mut done: Vec<(CommunityId, CommunityId)> = Vec::new();
    let mut swaps = Vec::new();
    for (&cid, list) in orders {
        for o in list {
            if let Order::Swap { with, give, get } = *o {
                if done.contains(&(with, cid)) {
                    continue; // the mirror order of a swap already made
                }
                if !agreed(cid, with, give, get) {
                    private.push((cid, format!("{} didn't agree to swap {} for {} (they must order the same swap).", w.communities.get(&with).map(|c| c.name.as_str()).unwrap_or("?"), get.name(), give.name())));
                    continue;
                }
                done.push((cid, with));
                swaps.push((cid, with, give, get));
            }
        }
    }
    for (cid, with, give, get) in swaps {
        {
            {
                let ok = w.communities.get(&cid).is_some_and(|c| c.parts.get(&give).copied().unwrap_or(0) >= 1)
                    && w.communities.get(&with).is_some_and(|t| t.parts.get(&get).copied().unwrap_or(0) >= 1);
                if !ok {
                    private.push((cid, format!("The swap of {} for {} didn't happen: one side had nothing left.", give.name(), get.name())));
                    continue;
                }
                for (who, out, inn) in [(cid, give, get), (with, get, give)] {
                    let c = w.communities.get_mut(&who).unwrap();
                    *c.parts.entry(out).or_insert(0) -= 1;
                    *c.parts.entry(inn).or_insert(0) += 1;
                    c.parts.retain(|_, v| *v > 0);
                }
                let (a, b) = (w.communities[&cid].name.clone(), w.communities[&with].name.clone());
                ev.push(format!("{a} swapped {} with {b} for {}.", give.name(), get.name()));
            }
        }
    }
    // new couriers set off from home
    for (&cid, list) in orders {
        for o in list {
            if let Order::Send { part, count, region } = *o {
                let Some(c) = w.communities.get_mut(&cid) else { continue };
                let have = c.parts.get(&part).copied().unwrap_or(0);
                let n = count.min(have);
                if n <= 0 {
                    continue;
                }
                *c.parts.entry(part).or_insert(0) -= n;
                c.parts.retain(|_, v| *v > 0);
                let home = c.home;
                let path = route(w, home, region);
                w.couriers.push(Courier { owner: cid, part, count: n, path, at: 0 });
            }
        }
    }
    // every courier moves one border (one that set off at home delivers at once if home is the goal)
    let mut keep = Vec::new();
    for mut k in std::mem::take(&mut w.couriers) {
        if k.at + 1 < k.path.len() {
            k.at += 1;
            let r = &w.regions[k.path[k.at] as usize];
            let pct = intercept_pct(w, r);
            if pct > 0 && rng.below(100) < pct {
                let who = w.communities.get(&k.owner).map(|c| c.name.clone()).unwrap_or_default();
                ev.push(format!("The Concord stopped a courier of {who} in {} and took {} {}.", r.name, k.count, k.part.name()));
                continue;
            }
        }
        if k.at + 1 >= k.path.len() {
            let dest = *k.path.last().unwrap() as usize;
            *w.regions[dest].stock.entry(k.part).or_insert(0) += k.count;
            let who = w.communities.get(&k.owner).map(|c| c.name.clone()).unwrap_or_default();
            ev.push(format!("{who} delivered {} {} to {}.", k.count, k.part.name(), w.regions[dest].name));
            if let Some(c) = w.communities.get_mut(&k.owner) {
                c.score += 5 * k.count;
            }
        } else {
            keep.push(k);
        }
    }
    w.couriers = keep;
}

/// A site (opened by a pledge) becomes a working commons the night its parts are all in.
pub fn build_sites(w: &mut World, ev: &mut Vec<String>) {
    if !w.config.parts {
        return;
    }
    for r in w.regions.iter_mut() {
        for m in r.commons.iter_mut().filter(|m| !m.built && !m.pledges.is_empty()) {
            let need = recipe(m.kind);
            if need.iter().all(|&(p, n)| r.stock.get(&p).copied().unwrap_or(0) >= n) {
                for (p, n) in need {
                    *r.stock.get_mut(&p).unwrap() -= n;
                }
                r.stock.retain(|_, v| *v > 0);
                m.built = true;
                m.health = 1000;
                ev.push(format!("A {:?} now runs in {}: the parts came together.", m.kind, r.name));
            }
        }
    }
}

/// Parts still missing at a site: recipe − delivered − on the way.
pub fn missing(w: &World, r: &Region, kind: CommonsKind) -> Vec<(Part, i64)> {
    recipe(kind)
        .iter()
        .map(|&(p, n)| {
            let coming: i64 = w.couriers.iter().filter(|k| k.part == p && k.path.last() == Some(&r.id)).map(|k| k.count).sum();
            (p, n - r.stock.get(&p).copied().unwrap_or(0) - coming)
        })
        .filter(|&(_, n)| n > 0)
        .collect()
}

/// Open sites (pledged, not built) with what they still miss.
pub fn sites(w: &World) -> Vec<(RegionId, CommonsKind, Vec<(Part, i64)>)> {
    let mut out = Vec::new();
    for r in &w.regions {
        for m in r.commons.iter().filter(|m| !m.built && !m.pledges.is_empty()) {
            let miss = missing(w, r, m.kind);
            if !miss.is_empty() {
                out.push((r.id, m.kind, miss));
            }
        }
    }
    out
}

/// How a community (an AI one, or the player bot in sweeps) works with parts: deliver what a site
/// where it's present (or next door) needs; make the kind it can; swap for what's missing.
/// Deterministic: the same on every client. At most 4 turns.
pub fn bot_orders(w: &World, c: &Community) -> Vec<Order> {
    let mut out = Vec::new();
    if !w.config.parts || c.shattered {
        return out;
    }
    let mut have = c.parts.clone();
    let mine = crafts(c);
    let near = |rid: RegionId| w.present(c.id, rid) || w.borders(rid).iter().any(|&b| w.present(c.id, b));
    let mut budget = 4.min(c.turns);
    for (rid, _kind, miss) in sites(w).into_iter().filter(|s| near(s.0)) {
        for (p, n) in miss {
            let h = have.get(&p).copied().unwrap_or(0);
            if h > 0 && budget >= 1 {
                let k = h.min(n);
                out.push(Order::Send { part: p, count: k, region: rid });
                *have.get_mut(&p).unwrap() -= k;
                budget -= 1;
            } else if mine.contains(&p) && budget >= CRAFT_TURNS && !out.iter().any(|o| matches!(o, Order::Craft { .. })) {
                out.push(Order::Craft { part: p, turns: CRAFT_TURNS });
                budget -= CRAFT_TURNS;
            } else if budget >= 1 {
                // swap something we hold for it, with the first community that has one to spare
                let give = have.iter().find(|&(&q, &v)| q != p && v > 0).map(|(&q, _)| q);
                let partner = w.communities.values().find(|o| o.id != c.id && !o.shattered && !w.players.contains(&o.id) && o.parts.get(&p).copied().unwrap_or(0) > 0);
                if let (Some(g), Some(t)) = (give, partner) {
                    if !out.iter().any(|o| matches!(o, Order::Swap { .. })) {
                        out.push(Order::Swap { with: t.id, give: g, get: p });
                        *have.get_mut(&g).unwrap() -= 1;
                        budget -= 1;
                    }
                }
            }
        }
    }
    // keep a couple of your own parts in hand for the next site
    let held: i64 = have.values().sum();
    if held < 2 && budget >= CRAFT_TURNS && !out.iter().any(|o| matches!(o, Order::Craft { .. })) {
        if let Some(&p) = mine.get((w.day as usize + c.id as usize) % mine.len().max(1)) {
            out.push(Order::Craft { part: p, turns: CRAFT_TURNS });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practice::Practice;

    fn quick(name: &str) -> Practice {
        let dir = std::env::temp_dir().join(format!("ug-parts-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Practice::named("quick.json");
        p.set_dir(dir.to_str().unwrap());
        p.start(r#"{"seed": 3, "hex": 2, "days": 14, "communities": 3, "focus": ["Weavers", "Makers"]}"#).unwrap();
        p
    }

    #[test]
    fn craft_send_and_build_a_mesh() {
        let mut p = quick("mesh");
        let (w, me) = p.world().unwrap();
        assert!(w.config.parts);
        assert_eq!(crafts(&w.communities[&me]), vec![Part::Tools, Part::Signal]);
        let home = w.communities[&me].home;
        // day 1: make 2 signal + 1 tools, open a Mesh site at home
        p.set_orders(r#"[{"Craft": {"part": "Signal", "turns": 4}}, {"Craft": {"part": "Tools", "turns": 2}}]"#).unwrap();
        p.end_day().unwrap();
        let (w, me) = p.world().unwrap();
        assert_eq!(w.communities[&me].parts.get(&Part::Signal), Some(&2));
        // other kinds take twice as long
        assert!(check(w, me, &Order::Craft { part: Part::Funds, turns: 2 }).is_some());
        assert!(check(w, me, &Order::Craft { part: Part::Funds, turns: 4 }).is_none());
        // day 2: pledge (opens the site) and send the parts home: delivered at once, the Mesh stands
        let orders = format!(
            r#"[{{"BuildCommons": {{"region": {home}, "kind": "Mesh"}}}}, {{"Send": {{"part": "Signal", "count": 2, "region": {home}}}}}, {{"Send": {{"part": "Tools", "count": 1, "region": {home}}}}}]"#
        );
        p.set_orders(&orders).unwrap();
        p.end_day().unwrap();
        let snap = p.snapshot();
        let (w, _) = p.world().unwrap();
        let r = &w.regions[home as usize];
        assert!(r.has_commons(CommonsKind::Mesh), "the Mesh is built from the parts: {:?} stock {:?} log {}", r.commons, r.stock, snap["chronicle"]);
        assert!(r.stock.is_empty());
    }

    #[test]
    fn a_route_follows_borders() {
        let p = &mut quick("route");
        let (w, _) = p.world().unwrap();
        let path = route(w, 0, 18);
        assert_eq!(path.first(), Some(&0));
        assert_eq!(path.last(), Some(&18));
        for pair in path.windows(2) {
            assert!(w.borders(pair[0]).contains(&pair[1]));
        }
        assert_eq!(path.len(), 5); // corner to corner of a radius-2 board: 4 steps
    }

    fn world_with(name: &str) -> World {
        let mut p = quick(name);
        p.world().unwrap().0.clone()
    }
    fn run(w: &mut World, orders: Vec<(CommunityId, Vec<Order>)>) {
        let o: BTreeMap<CommunityId, Vec<Order>> = orders.into_iter().collect();
        crate::recalc::recalculate(w, &o);
    }

    #[test]
    fn a_player_swaps_only_by_ordering_it_too() {
        let mut w = world_with("swap");
        w.players = vec![0, 1];
        w.communities.get_mut(&0).unwrap().parts.insert(Part::Signal, 1);
        w.communities.get_mut(&1).unwrap().parts.insert(Part::Funds, 1);
        run(&mut w, vec![(0, vec![Order::Swap { with: 1, give: Part::Signal, get: Part::Funds }])]);
        assert_eq!(w.communities[&0].parts.get(&Part::Signal), Some(&1), "no swap without the other player's order");
        run(&mut w, vec![
            (0, vec![Order::Swap { with: 1, give: Part::Signal, get: Part::Funds }]),
            (1, vec![Order::Swap { with: 0, give: Part::Funds, get: Part::Signal }]),
        ]);
        assert_eq!(w.communities[&0].parts.get(&Part::Funds), Some(&1));
        assert_eq!(w.communities[&1].parts.get(&Part::Signal), Some(&1));
        assert!(w.communities[&0].parts.get(&Part::Signal).is_none(), "one swap, not two");
    }

    #[test]
    fn you_cant_send_what_you_dont_have_and_couriers_take_the_road() {
        let mut w = world_with("send");
        let me = 0;
        w.communities.get_mut(&me).unwrap().parts.insert(Part::Tools, 1);
        assert!(check(&w, me, &Order::Send { part: Part::Tools, count: 2, region: 18 }).is_some());
        assert!(check(&w, me, &Order::Send { part: Part::Plans, count: 1, region: 18 }).is_some());
        let home = w.communities[&me].home;
        let path = route(&w, home, 18);
        for &r in &path {
            w.regions[r as usize].grip = [0; 4]; // a safe road (only the road: no early Accord)
        }
        run(&mut w, vec![(me, vec![Order::Send { part: Part::Tools, count: 1, region: 18 }])]);
        let mut nights = 1;
        while w.regions[18].stock.get(&Part::Tools).is_none() && nights < 10 {
            assert_eq!(w.couriers.len(), 1);
            run(&mut w, vec![]);
            nights += 1;
        }
        assert_eq!(nights, path.len() - 1, "one border a night");
        assert!(w.couriers.is_empty());
    }
}

/// What the quick game's screen needs about parts (null-free; only when `config.parts`).
pub fn view(w: &World, me: CommunityId) -> serde_json::Value {
    use serde_json::json;
    let name = |id: CommunityId| w.communities.get(&id).map(|c| c.name.clone()).unwrap_or_default();
    let c = &w.communities[&me];
    let recipes: BTreeMap<String, BTreeMap<String, i64>> = [CommonsKind::Mesh, CommonsKind::Ledger, CommonsKind::Vault]
        .iter()
        .map(|&k| (format!("{k:?}"), recipe(k).iter().map(|&(p, n)| (p.name().to_string(), n)).collect()))
        .collect();
    let kinds = |m: &BTreeMap<Part, i64>| Part::ALL.iter().map(|p| (p.name().to_string(), m.get(p).copied().unwrap_or(0))).collect::<BTreeMap<_, _>>();
    json!({
        "kinds": Part::ALL.iter().map(|p| p.name()).collect::<Vec<_>>(),
        "craft_turns": CRAFT_TURNS,
        "craft_cost": Part::ALL.iter().map(|&p| (p.name().to_string(), craft_cost(c, p))).collect::<BTreeMap<_, _>>(),
        "held": kinds(&c.parts),
        "crafts": crafts(c).iter().map(|p| p.name()).collect::<Vec<_>>(),
        "recipes": recipes,
        "regions": w.regions.iter().map(|r| json!({
            "id": r.id,
            "stock": kinds(&r.stock),
            "risk": intercept_pct(w, r),
            "sites": r.commons.iter().filter(|m| !m.built && !m.pledges.is_empty()).map(|m| json!({
                "kind": format!("{:?}", m.kind),
                "missing": missing(w, r, m.kind).iter().map(|&(p, n)| (p.name().to_string(), n)).collect::<BTreeMap<_, _>>(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "couriers": w.couriers.iter().map(|k| json!({
            "me": k.owner == me, "owner": name(k.owner), "part": k.part.name(), "count": k.count,
            "path": k.path, "at": k.at,
            "risk": k.path.iter().skip(k.at + 1).map(|&r| intercept_pct(w, &w.regions[r as usize])).max().unwrap_or(0),
        })).collect::<Vec<_>>(),
        "others": w.communities.values().filter(|o| o.id != me && !o.shattered).map(|o| json!({
            "id": o.id, "name": o.name, "player": w.players.contains(&o.id), "held": kinds(&o.parts),
            "crafts": crafts(o).iter().map(|p| p.name()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}
