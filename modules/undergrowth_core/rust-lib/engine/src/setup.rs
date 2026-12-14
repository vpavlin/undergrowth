//! Creating a new world (the start of an age).

use crate::model::*;
use crate::rng::Rng;
use crate::Config;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct CommunitySpec {
    pub name: String,
    pub focus: Vec<Focus>,
    pub home: RegionId,
}

pub const STARTING_INFLUENCE: i64 = 100;

pub fn starting_resources() -> Resources {
    Resources {
        people: 20,
        trust: 10,
        supplies: 40,
        credit: 20,
        knowledge: 10,
    }
}

/// Daily turn allowance for a community.
pub fn daily_allowance(cfg: &Config, c: &Community) -> i64 {
    let mut t = cfg.base_turns;
    if c.has(Focus::Weavers) {
        t += 2;
    }
    if c.has(Focus::Organisers) {
        t += 1;
    }
    t
}

/// A new issue. With `distinct_needs` (rules-2) its need differs from the
/// needs already open in the region (`open`).
pub fn new_issue(cfg: &Config, rng: &mut Rng, id: IssueId, tier: i64, open: &[Issue]) -> Issue {
    let need = if cfg.distinct_needs {
        let free: Vec<Focus> = Focus::ALL
            .into_iter()
            .filter(|f| !open.iter().any(|i| i.need == *f))
            .collect();
        let pool = if free.is_empty() { Focus::ALL.to_vec() } else { free };
        pool[rng.below(pool.len() as i64) as usize]
    } else {
        Focus::ALL[rng.below(Focus::ALL.len() as i64) as usize]
    };
    Issue {
        id,
        tier,
        need,
        required: cfg.issue_cost_base + cfg.issue_cost_tier * tier * tier,
        progress: 0,
        contributions: BTreeMap::new(),
        key: String::new(),
    }
}

impl World {
    pub fn new(config: Config, region_names: Vec<String>, specs: Vec<CommunitySpec>) -> World {
        assert!(!region_names.is_empty(), "a world needs at least one region");
        let mut rng = Rng::new(config.seed);
        let mut next_issue_id = 0;

        let mut regions: Vec<Region> = region_names
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let mut grip = [0; 4];
                for g in grip.iter_mut() {
                    *g = rng.range(600, 850);
                }
                let mut issues = Vec::new();
                for _ in 0..config.issues_per_region {
                    let i = new_issue(&config, &mut rng, next_issue_id, 1, &issues);
                    issues.push(i);
                    next_issue_id += 1;
                }
                Region {
                    id: i as RegionId,
                    name,
                    grip,
                    compliance: rng.range(650, 800),
                    influence: BTreeMap::new(),
                    issues,
                    commons: Vec::new(),
                    respite_until: [0; 4],
                    kind: config.issue_tree.as_ref().map(|t| crate::tree::region_type(t, config.seed, i)).unwrap_or_default(),
                    solved: BTreeMap::new(),
                    paused: BTreeMap::new(),
                    tended: 0,
                    tend_pool: 0,
                    stock: Default::default(),
                }
            })
            .collect();

        let mut communities = BTreeMap::new();
        for (i, spec) in specs.into_iter().enumerate() {
            let id = i as CommunityId;
            let home = spec.home.min(regions.len() as RegionId - 1);
            let mut c = Community {
                id,
                name: spec.name,
                focus: spec.focus,
                home,
                res: starting_resources(),
                exposure: 100,
                morale: 700,
                turns: 0,
                protected_until: config.protection_days,
                shattered: false,
                score: 0,
                yesterday: Snapshot::default(),
                betrayals: 0,
                parts: Default::default(),
            };
            c.turns = daily_allowance(&config, &c);
            regions[home as usize].influence.insert(id, STARTING_INFLUENCE);
            communities.insert(id, c);
        }

        let mut w = World {
            config,
            day: 0,
            communities,
            regions,
            concord: Concord { legitimacy: 1000 },
            accord_streak: 0,
            diaspora: 0,
            next_issue_id,
            outcome: None,
            accord_authors: Vec::new(),
            pacts: Vec::new(),
            scouts: Vec::new(),
            offers: Vec::new(),
            sealed: Vec::new(),
            players: Vec::new(),
            crackdown: None,
            house_crackdowns: Vec::new(),
            house_plans: Default::default(),
            emergencies: Vec::new(),
            dismantled: Vec::new(),
            couriers: Vec::new(),
            prev_root: String::new(),
        };
        // rules-12: a tree replaces the random issues: open what the tree opens on day 1.
        if w.config.issue_tree.is_some() {
            for r in w.regions.iter_mut() {
                r.issues.clear();
            }
            crate::tree::sync(&mut w);
        }
        w
    }
}

impl World {
    /// Add a community to a running world (open registration). It settles in
    /// the region where the parallel side is thinnest and gets the newcomer
    /// protection from today.
    pub fn add_community(&mut self, name: &str, focus: Vec<Focus>) -> CommunityId {
        let id = self.communities.keys().next_back().map(|k| k + 1).unwrap_or(0);
        let home = self
            .regions
            .iter()
            .min_by_key(|r| (r.influence.values().sum::<i64>(), r.id))
            .map(|r| r.id)
            .unwrap_or(0);
        let mut c = Community {
            id,
            name: name.chars().take(32).collect(),
            focus,
            home,
            res: starting_resources(),
            exposure: 100,
            morale: 700,
            turns: 0,
            protected_until: self.day + self.config.protection_days,
            shattered: false,
            score: 0,
            yesterday: Snapshot::default(),
            betrayals: 0,
            parts: Default::default(),
        };
        c.turns = daily_allowance(&self.config, &c);
        self.regions[home as usize].influence.insert(id, STARTING_INFLUENCE);
        self.communities.insert(id, c);
        id
    }
}

/// A hex map of the given radius (quick games, ADR-0048): one region per hex, borders between
/// neighbouring hexes. Regions are listed row by row (top to bottom, left to right); positions
/// are pointy-top hex centres in 0..1000 (integer geometry: every client draws the same map).
pub fn hex_map(radius: i64) -> (Vec<[i64; 2]>, Vec<[u32; 2]>) {
    let r_max = radius.clamp(1, 4);
    let w = 360 / r_max; // horizontal distance between neighbours
    let h = w * 866 / 1000; // vertical distance between rows (√3/2)
    let mut cells: Vec<(i64, i64)> = Vec::new();
    for r in -r_max..=r_max {
        for q in -r_max..=r_max {
            if (q + r).abs() <= r_max {
                cells.push((q, r));
            }
        }
    }
    let pos = cells.iter().map(|&(q, r)| [500 + (2 * q + r) * w / 2, 500 + r * h]).collect();
    let mut links = Vec::new();
    for (a, &(q, r)) in cells.iter().enumerate() {
        for (dq, dr) in [(1, 0), (0, 1), (-1, 1)] {
            if let Some(b) = cells.iter().position(|&c| c == (q + dq, r + dr)) {
                links.push([a as u32, b as u32]);
            }
        }
    }
    (pos, links)
}

/// rules-6: a map for `n` regions from `seed`: positions (x, y in 0..1000) and borders. Integer
/// geometry only (every client must draw the same map). The borders are the shortest spanning
/// tree (so the map is connected) plus more short borders that cross none, up to 3 each, and up
/// to 4 for a region left with one.
pub fn generate_map(n: usize, seed: u64) -> (Vec<[i64; 2]>, Vec<[u32; 2]>) {
    let mut rng = Rng::new(seed ^ 0x6d61_7073_6865_6574);
    let d2 = |a: [i64; 2], b: [i64; 2]| (a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2);
    let mut pos: Vec<[i64; 2]> = Vec::new();
    let mut min2 = 620 * 620 / n.max(1) as i64;
    while pos.len() < n {
        let mut placed = false;
        for _ in 0..400 {
            let p = [rng.range(70, 930), rng.range(90, 910)];
            if pos.iter().all(|&q| d2(p, q) >= min2) {
                pos.push(p);
                placed = true;
                break;
            }
        }
        if !placed {
            min2 = min2 * 3 / 4; // crowded: relax the spacing
        }
    }
    let mut pairs: Vec<(i64, u32, u32)> = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            pairs.push((d2(pos[a], pos[b]), a as u32, b as u32));
        }
    }
    pairs.sort();
    let orient = |a: [i64; 2], b: [i64; 2], c: [i64; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).signum();
    let crosses = |links: &[[u32; 2]], a: u32, b: u32| {
        links.iter().any(|&[c, d]| {
            if c == a || c == b || d == a || d == b {
                return false;
            }
            let (p1, p2, p3, p4) = (pos[a as usize], pos[b as usize], pos[c as usize], pos[d as usize]);
            orient(p1, p2, p3) * orient(p1, p2, p4) < 0 && orient(p3, p4, p1) * orient(p3, p4, p2) < 0
        })
    };
    // Spanning tree (Kruskal): the Euclidean minimum spanning tree never crosses itself.
    let mut group: Vec<usize> = (0..n).collect();
    fn find(g: &mut Vec<usize>, x: usize) -> usize {
        let mut r = x;
        while g[r] != r {
            r = g[r];
        }
        g[x] = r;
        r
    }
    let mut links: Vec<[u32; 2]> = Vec::new();
    let mut deg = vec![0usize; n];
    for &(_, a, b) in &pairs {
        let (ra, rb) = (find(&mut group, a as usize), find(&mut group, b as usize));
        if ra != rb {
            group[ra] = rb;
            links.push([a, b]);
            deg[a as usize] += 1;
            deg[b as usize] += 1;
        }
    }
    for cap in [3usize, 4] {
        for &(_, a, b) in &pairs {
            let (ua, ub) = (a as usize, b as usize);
            let wanted = if cap == 3 { deg[ua] < 3 && deg[ub] < 3 } else { (deg[ua] < 2 || deg[ub] < 2) && deg[ua] < 4 && deg[ub] < 4 };
            if wanted && !links.iter().any(|l| *l == [a, b]) && !crosses(&links, a, b) {
                links.push([a, b]);
                deg[ua] += 1;
                deg[ub] += 1;
            }
        }
    }
    links.sort();
    (pos, links)
}

/// Region names for new ages: drawn per age from this pool (original names).
pub const REGION_POOL: [&str; 40] = [
    "Ashford", "Brinemouth", "Coldwater", "Dunmere", "Eastvale", "Fernhollow", "Greyport", "Harrowgate",
    "Ironbridge", "Juniper Flats", "Kettlemoor", "Lowmarket", "Millbank", "Nettlecombe", "Oxbow", "Pellbury",
    "Quarry End", "Rookwood", "Saltmarsh", "Tanners Row", "Upwell", "Vetch Hill", "Wickhaven", "Yarrow Cross",
    "Alder Reach", "Bellstone", "Cinder Lane", "Driftwick", "Elmstead", "Foxglove Yard", "Gullhaven", "Hopfield",
    "Inkwell", "Lanternside", "Mossgate", "Northlock", "Orchard Rise", "Pumphouse", "Rushmere", "Stillwater",
];

/// `n` distinct names from the pool, shuffled by `seed`.
pub fn region_names(n: usize, seed: u64) -> Vec<String> {
    let mut rng = Rng::new(seed ^ 0x6e61_6d65_7300);
    let mut pool: Vec<&str> = REGION_POOL.to_vec();
    for i in (1..pool.len()).rev() {
        let j = rng.below(i as i64 + 1) as usize;
        pool.swap(i, j);
    }
    pool.into_iter().take(n.min(REGION_POOL.len())).map(String::from).collect()
}
