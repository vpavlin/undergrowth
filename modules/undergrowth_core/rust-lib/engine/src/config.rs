//! Tunable rules for a world. Everything balance-related lives here so the
//! simulator can sweep it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub seed: u64,
    /// Length of the age in days; the Concord wins if it survives this long.
    pub max_days: u32,
    /// Turns granted per day before focus bonuses.
    pub base_turns: i64,
    /// Turns can be banked up to this multiple of the daily allowance.
    pub bank_multiplier: i64,
    /// Newcomer protection (ADR-0010).
    pub protection_days: u32,
    /// A region counts as freed when its average Grip is below this.
    pub accord_grip_threshold: i64,
    /// Share of regions (permille) that must be freed to ratify the Accord.
    pub accord_region_share: i64,
    /// Consecutive days the condition must hold (the final defence).
    pub accord_defence_days: u32,
    /// Daily Grip recovery per house per region.
    pub grip_drift: i64,
    /// Grip added to a region for each conflict between communities.
    pub divide_and_rule: i64,
    /// Parallel strength needed per extra Concord action per house.
    pub attention_per_strength: i64,
    /// Issues kept open per region.
    pub issues_per_region: usize,
    /// rules-2: a region never has two open issues needing the same focus.
    /// Omitted from JSON when false, so older ages keep their ids and roots.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub distinct_needs: bool,
    /// Pledges (build orders) needed to complete a commons.
    pub commons_pledges: i64,
    /// Issue difficulty: required = issue_cost_base + issue_cost_tier * tier².
    pub issue_cost_base: i64,
    pub issue_cost_tier: i64,
    /// Grip and Compliance removed per tier when an issue is solved.
    pub issue_grip: i64,
    pub issue_compliance: i64,
    /// Percentage of campaign power that becomes Grip reduction.
    pub campaign_grip_pct: i64,
    /// Trust earned per 10 campaign turns (public standing).
    pub campaign_trust_per_10: i64,
    /// Scales all raid losses (percent).
    pub raid_severity_pct: i64,
    /// Legitimacy lost per successful raid, and recovered per day.
    pub raid_legitimacy_cost: i64,
    pub legitimacy_recovery: i64,
    /// Members eat people / upkeep_divisor supplies per day.
    pub upkeep_divisor: i64,
    /// Supplies bought per 100 credit (Ledger in home region adds 50%).
    pub trade_rate_pct: i64,
    /// Morale restored and supplies consumed per Gather turn.
    pub gather_morale: i64,
    pub gather_supplies: i64,
    /// Days a campaign stops that house's grip from recovering in the region.
    pub campaign_respite_days: u32,
    /// Percentage of campaign power that also lowers compliance.
    pub campaign_compliance_pct: i64,
    /// Issue progress per knowledge point spent.
    pub knowledge_progress: i64,
    /// Exposure gained per campaign turn (halved for Wardens).
    pub campaign_exposure: i64,
    /// Successful raids a community can suffer per day (doubled during ratification).
    pub raids_per_community: i64,
    /// Contribution score per commons pledge.
    pub commons_score: i64,
    /// Days a planted scout reports.
    pub scout_days: u32,
    /// Daily % chance a scout is caught (+20 vs Wardens, +10 if a Mesh runs in the target's home).
    pub scout_catch_pct: i64,
    /// Exposure added to the target of an informer.
    pub inform_exposure: i64,
    /// Credit the Concord pays an informer (bribe offers pay more).
    pub inform_reward: i64,
    pub bribe_reward: i64,
    /// % chance an informer is caught (+20 vs Wardens; certain if the target has a scout in the informer).
    pub inform_catch_pct: i64,
    /// Poach only works below this morale.
    pub poach_threshold: i64,
    /// Above this exposure, fear erodes morale daily.
    pub fear_threshold: i64,
    /// Scale grip cuts to the table (rules-4): the reference number of communities per region,
    /// in permille (2000 = 2 per region). Cuts are multiplied by reference ÷ actual density, so a
    /// small table cuts deeper per issue and a crowded one shallower. 0 = off (older ages).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub table_density_pm: i64,
    /// With `table_density_pm`: the reference age length in days; cuts are also multiplied by
    /// reference ÷ `max_days`, so a short age needs as many issues per day as a long one. 0 = off.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub table_days: i64,
    /// Most successful Contests (pushes) against one community per day; later ones that day are
    /// fended off. 0 = no cap (older ages).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub contest_cap: i64,
    /// Most of the target's influence in the region one successful Contest can take (percent).
    /// 0 = no limit (older ages): one push can take everything.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub contest_take_pct: i64,
    /// rules-6 (the balance package): once enough regions are free, the Concord announces a
    /// crackdown on one freed region for the next day, raising every house's grip there by this
    /// much — less what campaigns there that day cut. 0 = no crackdowns (older ages).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crackdown_grip: i64,
    /// Share of regions (permille) that must be free before crackdowns begin. 0 = from the first.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crackdown_from_pm: i64,
    /// rules-6, "the Watch listens": exposure a player gains per public message in the log. 0 = off.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub talk_exposure: i64,
    /// Public messages per day that count (0 = 3).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub talk_exposure_cap: i64,
    /// rules-6: Accord author seats kept for player communities (the best-scoring players take
    /// them first; bots fill the rest). 0 = by score alone (older ages).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub player_author_seats: i64,
    /// rules-6: the map's borders (pairs of region ids). RECRUIT needs presence (yours or an
    /// ally's) in the region or in one bordering it. Empty = no borders (older ages).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<[u32; 2]>,
    /// Where each region sits on the map (x, y in 0..1000), to draw it. Empty with no borders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map: Vec<[i64; 2]>,
    /// rules-9: Concord houses played by seats (ADR-0040). When > 0, crackdowns are the houses'
    /// choices (no automatic ones), each raising that house's grip by `house_crackdown_grip`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub house_seats: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub house_crackdown_grip: i64,
    /// rules-10: the Concord's crackdowns per day in total (shared by the houses). 0 = one per
    /// house (age 13).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub concord_crackdowns_per_day: i64,
    /// rules-10: crackdowns only where the region's average grip is below this (free or nearly
    /// free). 0 = anywhere.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crackdown_below: i64,
    /// rules-10: legitimacy each crackdown costs the Concord; low legitimacy makes blunting
    /// stronger (campaigns count ×(2 − legitimacy/1000)). 0 = free (age 13).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crackdown_legitimacy: i64,
    /// rules-11 (ADR-0043): the Concord's states of emergency. When one lands, every house's grip
    /// rises by this much in each region without the matching commons. 0 = no emergencies.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emergency_grip: i64,
    /// rules-11: days a blackout or devaluation lasts (work or trade halved without the commons).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emergency_days: i64,
    /// rules-11: what declaring an emergency costs the Concord in legitimacy.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emergency_legitimacy: i64,
    /// rules-11: % of credit (devaluation) or supplies (bank closure) a community loses when its
    /// home region lacks the matching commons.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emergency_loss_pct: i64,
    /// rules-11: how many emergencies the Concord may declare per age (of the three kinds).
    /// 0 = all three (the first rules-11 ages); new ages: 2 (owner, after the simulations).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emergency_max: i64,
    /// rules-13: a join made before a day's ORDER window opens (also during the reveal window
    /// that starts each period) enters that day, not the next. Omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join_until_orders: bool,
    /// Quick games: parts and projects (parts.rs). Omitted when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parts: bool,
    /// rules-12 (ADR-0042): the age's issue tree. Omitted when none (the old random refill).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue_tree: Option<crate::tree::IssueTree>,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

impl Default for Config {
    fn default() -> Self {
        Config {
            seed: 0,
            max_days: 90,
            base_turns: 16,
            bank_multiplier: 3,
            protection_days: 10,
            accord_grip_threshold: 350,
            accord_region_share: 667,
            accord_defence_days: 5,
            grip_drift: 3,
            divide_and_rule: 10,
            attention_per_strength: 600,
            issues_per_region: 3,
            distinct_needs: false,
            commons_pledges: 2,
            issue_cost_base: 20,
            issue_cost_tier: 40,
            issue_grip: 16,
            issue_compliance: 15,
            campaign_grip_pct: 50,
            campaign_trust_per_10: 10,
            raid_severity_pct: 100,
            raid_legitimacy_cost: 4,
            legitimacy_recovery: 6,
            upkeep_divisor: 3,
            trade_rate_pct: 200,
            gather_morale: 40,
            gather_supplies: 3,
            campaign_respite_days: 3,
            campaign_compliance_pct: 25,
            knowledge_progress: 1,
            campaign_exposure: 6,
            raids_per_community: 1,
            commons_score: 30,
            scout_days: 5,
            scout_catch_pct: 10,
            inform_exposure: 250,
            inform_reward: 30,
            bribe_reward: 80,
            inform_catch_pct: 20,
            poach_threshold: 550,
            fear_threshold: 400,
            table_density_pm: 0,
            table_days: 0,
            contest_cap: 0,
            contest_take_pct: 0,
            crackdown_grip: 0,
            crackdown_from_pm: 0,
            talk_exposure: 0,
            talk_exposure_cap: 0,
            player_author_seats: 0,
            links: Vec::new(),
            map: Vec::new(),
            house_seats: 0,
            house_crackdown_grip: 0,
            concord_crackdowns_per_day: 0,
            crackdown_below: 0,
            crackdown_legitimacy: 0,
            emergency_grip: 0,
            emergency_days: 0,
            emergency_legitimacy: 0,
            emergency_loss_pct: 0,
            emergency_max: 0,
            join_until_orders: false,
            issue_tree: None,
            parts: false,
        }
    }
}
