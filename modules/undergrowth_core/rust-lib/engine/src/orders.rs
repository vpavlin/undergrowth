//! Orders players submit during a day. In the live game they are committed
//! as hashes and revealed at recalculation (ADR-0007); the engine only sees
//! revealed orders.

use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    /// rules-9 (ADR-0040): a Concord seat's daily plan for its house — which communities it
    /// watches (raids come only from these) and where it cracks down tomorrow. Only a seat may
    /// issue it; communities can't.
    HousePlan {
        house: House,
        watch: Vec<CommunityId>,
        crackdown: Option<RegionId>,
        /// rules-11: propose a state of emergency for tomorrow (each kind once per age). Omitted when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        emergency: Option<Emergency>,
        /// rules-12: dismantle a solved tree issue nobody kept. Omitted when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dismantle: Option<crate::tree::DismantleTarget>,
    },
    /// rules-12: keep a solved tree issue in a region (its perk lapses without upkeep; a kept
    /// issue can't be dismantled for a few days). Costs `turns` (the tree's maintain_turns).
    Keep { region: RegionId, key: String, turns: i64 },
    /// Gather supplies, credit and knowledge.
    Produce { turns: i64 },
    /// Quick games (parts.rs): make parts of your focus's kind (2 turns each).
    Craft { part: crate::parts::Part, turns: i64 },
    /// Quick games: send parts by courier to a district's building sites (1 turn).
    Send { part: crate::parts::Part, count: i64, region: RegionId },
    /// Quick games: swap one part for one of another community's (1 turn).
    Swap { with: CommunityId, give: crate::parts::Part, get: crate::parts::Part },
    /// Grow membership and influence in a region. Raises Exposure.
    Recruit { region: RegionId, turns: i64 },
    /// Work on a local issue. Several communities can contribute.
    /// Knowledge can be spent to add progress.
    TackleIssue {
        region: RegionId,
        issue: IssueId,
        turns: i64,
        #[serde(default)]
        knowledge: i64,
    },
    /// Pledge resources toward a shared commons in a region.
    BuildCommons { region: RegionId, kind: CommonsKind },
    /// Keep a built commons running.
    Maintain {
        region: RegionId,
        kind: CommonsKind,
        turns: i64,
    },
    /// Direct action against one house's Grip in a region.
    Campaign { region: RegionId, house: House, turns: i64 },
    /// Push a rival's influence out of a region.
    Contest {
        region: RegionId,
        target: CommunityId,
        turns: i64,
    },
    /// Lure unhappy members away from a rival.
    Poach { target: CommunityId, turns: i64 },
    /// Reduce Exposure.
    LieLow { turns: i64 },
    /// Buy supplies with credit (1 turn).
    Trade { credit: i64 },
    /// Give resources to another community (1 turn). Private: only the two
    /// parties learn of it.
    Aid {
        target: CommunityId,
        #[serde(default)]
        supplies: i64,
        #[serde(default)]
        credit: i64,
        #[serde(default)]
        knowledge: i64,
    },
    /// Spend supplies to restore morale (meals, festivals, assemblies).
    Gather { turns: i64 },
    /// Offer a pact (1 turn). Your bond is locked now and returned if the
    /// offer lapses unanswered.
    ProposePact {
        target: CommunityId,
        kind: PactKind,
        bond: i64,
        days: u32,
    },
    /// Accept a pact offered to you (1 turn); locks your bond.
    AcceptPact { pact: PactId },
    /// Openly break a pact (1 turn). Your bond goes to the partner.
    BreakPact { pact: PactId },
    /// Plant an observer in a rival: see its exact state and orders for a
    /// few days. More turns → better odds. Getting caught is a public scandal.
    Scout { target: CommunityId, turns: i64 },
    /// Secretly sell a rival's details to the Concord for credit (1 turn).
    /// Their exposure jumps. If caught, it is a public betrayal.
    Inform { target: CommunityId },
}

pub const BUILD_TURNS: i64 = 3;
pub const BUILD_COST: Resources = Resources {
    people: 0,
    trust: 0,
    supplies: 20,
    credit: 10,
    knowledge: 10,
};

impl Order {
    pub fn turn_cost(&self) -> i64 {
        match *self {
            Order::BuildCommons { .. } => BUILD_TURNS,
            Order::HousePlan { .. } => 0,
            Order::Send { .. } | Order::Swap { .. } => 1,
            Order::Craft { turns, .. } => turns,
            Order::Trade { .. }
            | Order::Aid { .. }
            | Order::ProposePact { .. }
            | Order::AcceptPact { .. }
            | Order::BreakPact { .. }
            | Order::Inform { .. } => 1,
            Order::Produce { turns }
            | Order::Recruit { turns, .. }
            | Order::TackleIssue { turns, .. }
            | Order::Maintain { turns, .. }
            | Order::Keep { turns, .. }
            | Order::Campaign { turns, .. }
            | Order::Contest { turns, .. }
            | Order::Poach { turns, .. }
            | Order::LieLow { turns }
            | Order::Gather { turns }
            | Order::Scout { turns, .. } => turns,
        }
    }

    /// True for orders that act against another community.
    pub fn is_hostile(&self) -> bool {
        matches!(self, Order::Contest { .. } | Order::Poach { .. })
    }
}
