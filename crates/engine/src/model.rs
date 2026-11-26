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
    /// State root of the parent state (empty at genesis). The current root
    /// is always `hash_world(self)`, so roots form a hash chain (ADR-0006).
    pub prev_root: String,
}
