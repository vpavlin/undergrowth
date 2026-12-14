//! World state. All quantities are integers (no floats — see ADR-0005).
//! Values described as "permille" range 0..=1000.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type CommunityId = u32;
pub type RegionId = u32;
pub type IssueId = u32;

/// The four houses of the Concord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum House {
    Creditor,
    Watch,
    Patronage,
    Ministry,
}

impl House {
    pub const ALL: [House; 4] = [House::Creditor, House::Watch, House::Patronage, House::Ministry];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            House::Creditor => "Creditor House",
            House::Watch => "the Watch",
            House::Patronage => "the Patronage",
            House::Ministry => "the Ministry of Continuity",
        }
    }

    /// Focus best suited to campaign against this house.
    pub fn countered_by(self, f: Focus) -> bool {
        matches!(
            (self, f),
            (House::Creditor, Focus::Mutualists)
                | (House::Watch, Focus::Weavers)
                | (House::Patronage, Focus::Archivists)
                | (House::Ministry, Focus::Makers)
                | (House::Ministry, Focus::Growers)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Focus {
    Weavers,
    Archivists,
    Growers,
    Makers,
    Mutualists,
    Organisers,
    Wardens,
    Envoys,
}

impl Focus {
    pub const ALL: [Focus; 8] = [
        Focus::Weavers,
        Focus::Archivists,
        Focus::Growers,
        Focus::Makers,
        Focus::Mutualists,
        Focus::Organisers,
        Focus::Wardens,
        Focus::Envoys,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CommonsKind {
    /// Lowers Exposure; halves the Watch's reach.
    Mesh,
    /// Protects Knowledge from the Ministry.
    Vault,
    /// Credit here can't be frozen by the Creditor House.
    Ledger,
}

impl CommonsKind {
    pub const ALL: [CommonsKind; 3] = [CommonsKind::Mesh, CommonsKind::Vault, CommonsKind::Ledger];
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resources {
    pub people: i64,
    pub trust: i64,
    pub supplies: i64,
    pub credit: i64,
    pub knowledge: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Community {
    pub id: CommunityId,
    pub name: String,
    pub focus: Vec<Focus>,
    pub home: RegionId,
    pub res: Resources,
    /// permille — how visible the community is to the Concord.
    pub exposure: i64,
    /// permille — member satisfaction.
    pub morale: i64,
    pub turns: i64,
    /// Cannot attack or be attacked before this day (ADR-0010).
    pub protected_until: u32,
    pub shattered: bool,
    /// Contribution to the parallel cause; decides who authors the Accord.
    #[serde(default)]
    pub score: i64,
    /// Values at the start of the last resolved day, for trends.
    #[serde(default)]
    pub yesterday: Snapshot,
    /// Pacts this community has broken — public and permanent.
    #[serde(default)]
    pub betrayals: u32,
    /// Parts held (quick games, parts.rs). Omitted when none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<crate::parts::Part, i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub people: i64,
    pub supplies: i64,
    pub morale: i64,
    pub exposure: i64,
}

impl Community {
    pub fn has(&self, f: Focus) -> bool {
        self.focus.contains(&f)
    }

    pub fn is_protected(&self, day: u32) -> bool {
        day < self.protected_until
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub id: IssueId,
    pub tier: i64,
    pub need: Focus,
    pub required: i64,
    pub progress: i64,
    /// Contribution per community, used to split rewards.
    pub contributions: BTreeMap<CommunityId, i64>,
    /// rules-12: the issue tree node this is (slot name for common ones). Omitted when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commons {
    pub kind: CommonsKind,
    /// Pledges collected so far; built once `pledges >= required`.
    pub pledges: BTreeMap<CommunityId, i64>,
    pub built: bool,
    /// permille; decays daily, restored by maintenance. Collapses at 0.
    pub health: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub name: String,
    /// permille per house, indexed by `House::idx`.
    pub grip: [i64; 4],
    /// permille — everyday cooperation the Concord gets here.
    pub compliance: i64,
    pub influence: BTreeMap<CommunityId, i64>,
    pub issues: Vec<Issue>,
    pub commons: Vec<Commons>,
    /// Per house: grip does not recover here before this day (campaign effect).
    #[serde(default)]
    pub respite_until: [u32; 4],
    /// rules-12: the region's type in the age's issue tree (e.g. "port"). Omitted when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// rules-12: solved tree issues by key. Omitted when none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub solved: BTreeMap<String, crate::tree::Solved>,
    /// rules-12: progress of tree issues whose requirements broke. Omitted when none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paused: BTreeMap<String, crate::tree::Paused>,
    /// Tree v4 (ADR-0044 §6): the last day the region's services were tended, and the turns put
    /// into tending since. Omitted when zero.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub tended: u32,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub tend_pool: i64,
    /// Parts delivered here for its building sites (quick games). Omitted when none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stock: BTreeMap<crate::parts::Part, i64>,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}

/// rules-9: a house's crackdown announced for `day`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseCrackdown {
    pub house: House,
    pub region: RegionId,
    pub day: u32,
}

/// rules-9: what a seat decided for its house today.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HousePlan {
    pub watch: Vec<CommunityId>,
    pub crackdown: Option<RegionId>,
    /// rules-11: a state of emergency this house proposes (each kind once per age).
    pub emergency: Option<Emergency>,
    /// rules-12: a solved tree issue this house tries to dismantle.
    pub dismantle: Option<crate::tree::DismantleTarget>,
}

/// rules-11: the Concord's three states of emergency, once each per age (ADR-0043). Each hits the
/// regions without the matching commons: a Mesh keeps the lines open, a Ledger keeps the books, a
/// Vault keeps the stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Emergency {
    /// Communications shut down: work in regions without a Mesh is halved for a few days.
    Blackout,
    /// The money is devalued: credit loses value for communities whose home has no Ledger; trade
    /// is halved in regions without one.
    Devaluation,
    /// The banks and stores are closed: supplies are seized from communities whose home has no Vault.
    BankClosure,
}

impl Emergency {
    pub const ALL: [Emergency; 3] = [Emergency::Blackout, Emergency::Devaluation, Emergency::BankClosure];
    /// The commons that shields a region from it.
    pub fn shield(self) -> CommonsKind {
        match self {
            Emergency::Blackout => CommonsKind::Mesh,
            Emergency::Devaluation => CommonsKind::Ledger,
            Emergency::BankClosure => CommonsKind::Vault,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Emergency::Blackout => "the blackout",
            Emergency::Devaluation => "the devaluation",
            Emergency::BankClosure => "the bank closure",
        }
    }
}

/// rules-11: a state of emergency, announced the day before it lands on `day`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencyRec {
    pub kind: Emergency,
    pub house: House,
    pub day: u32,
}

/// A crackdown announced for `day` against one freed region (rules-6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crackdown {
    pub region: RegionId,
    pub day: u32,
}

impl World {
    /// The active pact between two communities, if any.
    pub fn pact_between(&self, x: CommunityId, y: CommunityId) -> Option<&Pact> {
        self.pacts.iter().find(|p| p.binds(x, y))
    }

    /// Active allies of a community.
    pub fn allies(&self, c: CommunityId) -> Vec<CommunityId> {
        self.pacts
            .iter()
            .filter(|p| p.status == PactStatus::Active && p.kind == PactKind::Alliance && p.involves(c))
            .map(|p| p.other(c))
            .collect()
    }

    /// Whether `viewer` sees `target`'s internals exactly (fog of war):
    /// itself, its allies, and communities it has an active scout in.
    pub fn sees(&self, viewer: CommunityId, target: CommunityId) -> bool {
        viewer == target
            || self.allies(viewer).contains(&target)
            || self.scouts.iter().any(|s| s.owner == viewer && s.target == target)
    }

    /// Present in a region directly or through an ally.
    pub fn present(&self, c: CommunityId, region: RegionId) -> bool {
        let r = &self.regions[region as usize];
        r.influence_of(c) > 0 || self.allies(c).iter().any(|&a| r.influence_of(a) > 0)
    }

    /// The regions bordering `region` on the map (rules-6; none without a map).
    pub fn borders(&self, region: RegionId) -> Vec<RegionId> {
        self.config
            .links
            .iter()
            .filter_map(|&[a, b]| if a == region { Some(b) } else if b == region { Some(a) } else { None })
            .collect()
    }

    /// rules-6: may `c` RECRUIT in `region`? Without a map, anywhere. With one: at home, where it
    /// (or an ally) is present, or next to such a region.
    pub fn can_recruit(&self, c: CommunityId, region: RegionId) -> bool {
        if self.config.links.is_empty() || (region as usize) >= self.regions.len() {
            return true;
        }
        if self.communities.get(&c).is_some_and(|x| x.home == region) || self.present(c, region) {
            return true;
        }
        self.borders(region).into_iter().any(|r| self.present(c, r))
    }
}

impl Region {
    pub fn avg_grip(&self) -> i64 {
        self.grip.iter().sum::<i64>() / 4
    }

    pub fn has_commons(&self, kind: CommonsKind) -> bool {
        self.commons.iter().any(|c| c.kind == kind && c.built)
    }

    pub fn influence_of(&self, c: CommunityId) -> i64 {
        self.influence.get(&c).copied().unwrap_or(0)
    }
}

/// An observer planted by `owner` inside `target`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoutPost {
    pub owner: CommunityId,
    pub target: CommunityId,
    /// Last day (inclusive) the post reports.
    pub until_day: u32,
}

/// A secret offer from the Patronage: inform on `target` and be paid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcordOffer {
    pub to: CommunityId,
    pub target: CommunityId,
    pub credit: i64,
    /// Day the offer was made; it can be taken up on the following day.
    pub day: u32,
}

pub type PactId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PactKind {
    /// No hostile actions between the parties.
    Truce,
    /// Truce + shared presence (act in each other's regions) + mutual defence.
    Alliance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PactStatus {
    /// Waiting for the other side to accept (lapses after one day).
    Proposed,
    Active,
    /// Ran its full term; bonds were returned.
    Kept,
    Broken {
        by: CommunityId,
        day: u32,
    },
    /// Never accepted; the proposer's bond was returned.
    Lapsed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pact {
    pub id: PactId,
    pub kind: PactKind,
    /// Proposer.
    pub a: CommunityId,
    pub b: CommunityId,
    /// Credit each side locks while the pact runs.
    pub bond: i64,
    /// Length in days once accepted.
    pub days: u32,
    pub proposed_day: u32,
    /// Last day covered (inclusive), set on acceptance.
    pub until_day: u32,
    pub status: PactStatus,
}

impl Pact {
    pub fn involves(&self, c: CommunityId) -> bool {
        self.a == c || self.b == c
    }

    pub fn other(&self, c: CommunityId) -> CommunityId {
        if self.a == c {
            self.b
        } else {
            self.a
        }
    }

    pub fn binds(&self, x: CommunityId, y: CommunityId) -> bool {
        self.status == PactStatus::Active && self.involves(x) && self.involves(y) && x != y
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concord {
    /// permille
    pub legitimacy: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// The parallel side ratified and defended the Accord.
    Accord { day: u32 },
    /// The age ran out with the Concord still in power.
    ConcordHolds { day: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub config: crate::Config,
    pub day: u32,
    pub communities: BTreeMap<CommunityId, Community>,
    pub regions: Vec<Region>,
    pub concord: Concord,
    /// Consecutive days the Accord condition has held.
    pub accord_streak: u32,
    /// Members of shattered communities, free to be recruited.
    pub diaspora: i64,
    pub next_issue_id: IssueId,
    pub outcome: Option<Outcome>,
    /// Top contributors when the Accord was ratified; they shape the next age.
    #[serde(default)]
    pub accord_authors: Vec<CommunityId>,
    #[serde(default)]
    pub pacts: Vec<Pact>,
    /// Observers planted in rival communities.
    #[serde(default)]
    pub scouts: Vec<ScoutPost>,
    /// The Patronage's secret bribe offers.
    #[serde(default)]
    pub offers: Vec<ConcordOffer>,
    /// SHA-256 commitment to each day's secret log. The plaintext is kept
    /// off the public record until the age ends (the archive opens).
    #[serde(default)]
    pub sealed: Vec<String>,
    /// rules-6: the player communities (set by the fold; for author seats). Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<CommunityId>,
    /// rules-6: the crackdown the Concord has announced. Omitted when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crackdown: Option<Crackdown>,
    /// rules-9: crackdowns the houses announced (one per house per day at most).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub house_crackdowns: Vec<HouseCrackdown>,
    /// rules-9: today's house plans, set by the fold from the seats' revealed orders just before
    /// the day resolves. Transient: never part of the state.
    #[serde(skip)]
    pub house_plans: BTreeMap<House, HousePlan>,
    /// rules-11: states of emergency announced or used this age (each kind once). Omitted when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emergencies: Vec<EmergencyRec>,
    /// rules-12: tree issues the Concord dismantled. Omitted when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dismantled: Vec<crate::tree::Dismantled>,
    /// Couriers carrying parts (quick games). Omitted when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub couriers: Vec<crate::parts::Courier>,
    /// State root of the parent state (empty at genesis). The current root
    /// is always `hash_world(self)`, so roots form a hash chain (ADR-0006).
    pub prev_root: String,
}

impl World {
    /// Multiplier (permille) for grip cuts under table scaling (ADR-0032; `Config::table_density_pm`,
    /// `table_days`), calibrated with bots for a ~40% Accord rate at every table size:
    /// `max(0.85, 1.18 · r^1.25 · √(reference days ÷ days))`, r = reference ÷ actual standing communities
    /// per region. A sparse or short table cuts deeper; a crowded one slightly shallower whatever
    /// its length (more players mostly crowd the same few open issues). 1000 when off.
    pub fn cut_scale_pm(&self) -> i64 {
        let cfg = &self.config;
        if cfg.table_density_pm <= 0 {
            return 1000;
        }
        let standing = self.communities.values().filter(|c| !c.shattered).count().max(1) as i64;
        let density_pm = (standing * 1000 / self.regions.len().max(1) as i64).max(1);
        let r = (cfg.table_density_pm * 1000 / density_pm).min(16_000);
        let sparse = 1180 * r / 1000 * isqrt(isqrt(r * 1000) * 1000) / 1000;
        let length = if cfg.table_days > 0 {
            isqrt(cfg.table_days * 1_000_000 / (cfg.max_days.max(1) as i64))
        } else {
            1000
        };
        (sparse * length / 1000).clamp(850, 6000)
    }
}

fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = (n as f64).sqrt() as i64;
    while x * x > n {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}
