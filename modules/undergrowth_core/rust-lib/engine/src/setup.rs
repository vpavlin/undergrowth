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
            };
            c.turns = daily_allowance(&config, &c);
            regions[home as usize].influence.insert(id, STARTING_INFLUENCE);
            communities.insert(id, c);
        }

        World {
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
            prev_root: String::new(),
        }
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
        };
        c.turns = daily_allowance(&self.config, &c);
        self.regions[home as usize].influence.insert(id, STARTING_INFLUENCE);
        self.communities.insert(id, c);
        id
    }
}
