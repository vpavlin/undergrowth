//! Simple rule-based bot players for balancing. They are deliberately
//! naive: the goal is to exercise the rules, not to play well.

use crate::orders::{BUILD_COST, BUILD_TURNS};
use crate::rng::Rng;
use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Issues, recruitment, commons.
    Builder,
    /// Campaigns against the house its focus counters.
    Activist,
    /// Expands at rivals' expense.
    Raider,
}

pub fn style_for(focus: &[Focus]) -> Style {
    match focus.first() {
        Some(Focus::Archivists | Focus::Mutualists | Focus::Weavers) => Style::Activist,
        Some(Focus::Wardens) => Style::Raider,
        _ => Style::Builder,
    }
}

/// Temperament is fixed per community for the whole age.
pub fn style_of(world: &World, c: &Community, raider_share: i64) -> Style {
    let mut temperament = Rng::new(world.config.seed ^ ((c.id as u64) << 32) ^ 0xA6E);
    let style = style_for(&c.focus);
    if style != Style::Raider && temperament.chance(raider_share) {
        Style::Raider
    } else {
        style
    }
}

pub fn all_orders(world: &World, raider_share: i64) -> BTreeMap<CommunityId, Vec<Order>> {
    world
        .communities
        .values()
        .filter(|c| !c.shattered)
        .map(|c| {
            let style = style_of(world, c, raider_share);
            let mut rng = Rng::new(world.config.seed ^ ((c.id as u64) << 32) ^ world.day as u64);
            // quick games: parts first (deliveries, crafting, swaps), the rest with what's left
            let parts = crate::parts::bot_orders(world, c);
            if parts.is_empty() {
                return (c.id, orders_for(world, c, style, &mut rng, raider_share));
            }
            let mut rest = c.clone();
            rest.turns -= parts.iter().map(|o| o.turn_cost()).sum::<i64>();
            let mut all = parts;
            all.extend(orders_for(world, &rest, style, &mut rng, raider_share));
            (c.id, all)
        })
        .collect()
}

fn presence(world: &World, c: &Community) -> Vec<RegionId> {
    world
        .regions
        .iter()
        .filter(|r| r.influence_of(c.id) > 0)
        .map(|r| r.id)
        .collect()
}

fn diplomacy(world: &World, c: &Community, style: Style, rng: &mut Rng, raider_share: i64) -> Vec<Order> {
    let mut out = Vec::new();
    let mut credit = c.res.credit;
    // Accept offers from communities without a betrayal record.
    for p in world
        .pacts
        .iter()
        .filter(|p| p.b == c.id && p.status == PactStatus::Proposed)
    {
        let clean = world.communities[&p.a].betrayals == 0;
        if (clean || style == Style::Raider) && credit >= p.bond + 20 {
            credit -= p.bond;
            out.push(Order::AcceptPact { pact: p.id });
        }
    }
    // A Patronage bribe from yesterday: raiders usually take it, desperate
    // communities sometimes do.
    if let Some(f) = world.offers.iter().find(|f| f.to == c.id && f.day + 1 == world.day) {
        let take = if style == Style::Raider {
            700
        } else if c.morale < 300 {
            400
        } else {
            50
        };
        if rng.chance(take) {
            out.push(Order::Inform { target: f.target });
        }
    }
    // Raiders like to know what their prey is doing.
    if style == Style::Raider && !c.is_protected(world.day) && rng.chance(200) {
        let prey = world
            .communities
            .values()
            .filter(|o| o.id != c.id && !o.shattered && !world.sees(c.id, o.id))
            .min_by_key(|o| (o.res.people, o.id));
        if let Some(o) = prey {
            out.push(Order::Scout { target: o.id, turns: 3 });
        }
    }
    // Now and then, offer a pact to a neighbour we have nothing with.
    if style != Style::Raider && credit >= 40 && rng.chance(200) {
        let neighbours: Vec<CommunityId> = world
            .regions
            .iter()
            .filter(|r| r.influence_of(c.id) > 0)
            .flat_map(|r| r.influence.keys().copied())
            .filter(|&o| o != c.id && !world.communities[&o].shattered)
            .filter(|&o| {
                !world.pacts.iter().any(|p| {
                    p.involves(o) && p.involves(c.id) && matches!(p.status, PactStatus::Active | PactStatus::Proposed)
                })
            })
            .collect();
        if !neighbours.is_empty() {
            let o = neighbours[rng.below(neighbours.len() as i64) as usize];
            let peaceful = style_of(world, &world.communities[&o], raider_share) != Style::Raider;
            out.push(Order::ProposePact {
                target: o,
                kind: if peaceful { PactKind::Alliance } else { PactKind::Truce },
                bond: 15,
                days: 12,
            });
        }
    }
    out
}

fn orders_for(world: &World, c: &Community, style: Style, rng: &mut Rng, raider_share: i64) -> Vec<Order> {
    let mut t = c.turns;
    let mut out = Vec::new();
    let spend = |o: Order, t: &mut i64, out: &mut Vec<Order>| {
        let cost = o.turn_cost();
        if cost > 0 && cost <= *t {
            *t -= cost;
            out.push(o);
        }
    };

    // Survival first: two days of food, bought with credit if possible.
    let food_need = c.res.people / world.config.upkeep_divisor.max(1) * 2;
    if c.res.supplies < food_need && c.res.credit > 20 {
        spend(
            Order::Trade {
                credit: c.res.credit - 20,
            },
            &mut t,
            &mut out,
        );
    }
    if c.res.supplies + (c.res.credit - 20).max(0) * 2 < food_need {
        let turns = ((food_need - c.res.supplies) / 3 + 1).min(t / 2).max(1);
        spend(Order::Produce { turns }, &mut t, &mut out);
    }
    if c.morale < 350 && c.res.supplies > food_need {
        let turns = ((c.res.supplies - food_need) / world.config.gather_supplies.max(1)).min(4);
        spend(Order::Gather { turns }, &mut t, &mut out);
    }
    // Envoys share surplus with the hungriest neighbour.
    if c.has(Focus::Envoys) && c.res.supplies > food_need * 3 {
        let needy = world
            .communities
            .values()
            .filter(|o| o.id != c.id && !o.shattered && o.res.supplies < o.res.people / 3)
            .min_by_key(|o| (o.res.supplies, o.id));
        if let Some(o) = needy {
            spend(
                Order::Aid {
                    target: o.id,
                    supplies: (c.res.supplies - food_need * 2) / 2,
                    credit: 0,
                    knowledge: 0,
                },
                &mut t,
                &mut out,
            );
        }
    }
    if c.exposure > 550 {
        spend(Order::LieLow { turns: (t / 3).max(1) }, &mut t, &mut out);
    }

    for o in diplomacy(world, c, style, rng, raider_share) {
        spend(o, &mut t, &mut out);
    }

    let here = presence(world, c);
    if here.is_empty() {
        spend(
            Order::Recruit {
                region: c.home,
                turns: t,
            },
            &mut t,
            &mut out,
        );
        return out;
    }

    // rules-9: defend against a house's crackdown where we're present (campaign against that house).
    // Only when the age limits crackdowns (rules-10), so age 13's bots stay as they were.
    if world.config.concord_crackdowns_per_day > 0 && style != Style::Raider {
        if let Some(cd) = world.house_crackdowns.iter().find(|c| c.day == world.day && here.contains(&c.region)) {
            spend(Order::Campaign { region: cd.region, house: cd.house, turns: (t / 3).max(1) }, &mut t, &mut out);
        }
    }
    // rules-6: defend a freed region the Concord has announced a crackdown on, if we're there.
    if let Some(cd) = &world.crackdown {
        if cd.day == world.day && here.contains(&cd.region) && style != Style::Raider {
            let r = &world.regions[cd.region as usize];
            let house = *House::ALL.iter().max_by_key(|h| (r.grip[h.idx()], h.idx())).unwrap();
            spend(
                Order::Campaign {
                    region: cd.region,
                    house,
                    turns: (t / 3).max(1),
                },
                &mut t,
                &mut out,
            );
        }
    }

    // Keep commons we depend on alive.
    for &rid in &here {
        for m in world.regions[rid as usize]
            .commons
            .iter()
            .filter(|m| m.built && m.health < 400)
        {
            spend(
                Order::Maintain {
                    region: rid,
                    kind: m.kind,
                    turns: 2,
                },
                &mut t,
                &mut out,
            );
        }
    }

    match style {
        Style::Builder => {
            // Pledge to a commons now and then.
            let rich = c.res.supplies >= BUILD_COST.supplies + food_need
                && c.res.credit >= BUILD_COST.credit
                && c.res.knowledge >= BUILD_COST.knowledge;
            if rich && t > BUILD_TURNS && rng.chance(300) {
                let rid = here[rng.below(here.len() as i64) as usize];
                let r = &world.regions[rid as usize];
                if let Some(kind) = CommonsKind::ALL.into_iter().find(|&k| !r.has_commons(k)) {
                    spend(Order::BuildCommons { region: rid, kind }, &mut t, &mut out);
                }
            }
            if let Some((rid, iid)) = best_issue(world, c, &here) {
                spend(
                    Order::TackleIssue {
                        region: rid,
                        issue: iid,
                        turns: t * 2 / 3,
                        knowledge: (c.res.knowledge - 40).max(0) / 2,
                    },
                    &mut t,
                    &mut out,
                );
            }
            spend(
                Order::Recruit {
                    region: expand_target(world, c, rng),
                    turns: t / 2,
                },
                &mut t,
                &mut out,
            );
            spend(Order::Produce { turns: t }, &mut t, &mut out);
        }
        Style::Activist => {
            let house = House::ALL
                .into_iter()
                .find(|h| c.focus.iter().any(|&f| h.countered_by(f)))
                .unwrap_or(House::ALL[rng.below(4) as usize]);
            let rid = *here
                .iter()
                .max_by_key(|&&r| (world.regions[r as usize].grip[house.idx()], r))
                .unwrap();
            spend(
                Order::Campaign {
                    region: rid,
                    house,
                    turns: t / 2,
                },
                &mut t,
                &mut out,
            );
            if let Some((rid, iid)) = best_issue(world, c, &here) {
                spend(
                    Order::TackleIssue {
                        region: rid,
                        issue: iid,
                        turns: t / 2,
                        knowledge: (c.res.knowledge - 40).max(0) / 2,
                    },
                    &mut t,
                    &mut out,
                );
            }
            spend(
                Order::Recruit {
                    region: c.home,
                    turns: t / 2,
                },
                &mut t,
                &mut out,
            );
            spend(Order::Produce { turns: t }, &mut t, &mut out);
        }
        Style::Raider => {
            if !c.is_protected(world.day) {
                // Hunt the weakest unprotected rival we share a region with,
                // and hit it where its presence is strongest.
                let total = |id: CommunityId| -> i64 { world.regions.iter().map(|r| r.influence_of(id)).sum() };
                let mut rivals: Vec<(i64, CommunityId)> = here
                    .iter()
                    .flat_map(|&rid| world.regions[rid as usize].influence.keys().copied())
                    .filter(|&o| o != c.id && !world.communities[&o].is_protected(world.day))
                    // Pact partners are spared — unless betrayal looks worth it.
                    .filter(|&o| world.pact_between(c.id, o).is_none() || rng.chance(250))
                    .map(|o| (total(o), o))
                    .collect();
                rivals.sort();
                rivals.dedup();
                let prey = if rivals.is_empty() {
                    None
                } else {
                    let pick = rng.below(rivals.len().min(3) as i64) as usize;
                    Some(rivals[pick].1)
                };
                if let Some(o) = prey {
                    let rid = here
                        .iter()
                        .copied()
                        .filter(|&r| world.regions[r as usize].influence_of(o) > 0)
                        .max_by_key(|&r| (world.regions[r as usize].influence_of(o), r))
                        .unwrap();
                    spend(
                        Order::Contest {
                            region: rid,
                            target: o,
                            turns: t * 2 / 3,
                        },
                        &mut t,
                        &mut out,
                    );
                    if world.communities[&o].morale < 450 {
                        spend(Order::Poach { target: o, turns: 3 }, &mut t, &mut out);
                    }
                }
            }
            spend(
                Order::Recruit {
                    region: expand_target(world, c, rng),
                    turns: t / 2,
                },
                &mut t,
                &mut out,
            );
            spend(Order::Produce { turns: t }, &mut t, &mut out);
        }
    }
    out
}

fn best_issue(world: &World, c: &Community, here: &[RegionId]) -> Option<(RegionId, IssueId)> {
    here.iter()
        .flat_map(|&rid| world.regions[rid as usize].issues.iter().map(move |i| (rid, i)))
        .max_by_key(|(rid, i)| {
            let fit = if c.has(i.need) { 2 } else { 1 };
            // Prefer matching, nearly done, cheap issues.
            (fit, i.progress * 100 / i.required.max(1), -i.required, *rid, i.id)
        })
        .map(|(rid, i)| (rid, i.id))
}

fn expand_target(world: &World, c: &Community, rng: &mut Rng) -> RegionId {
    if rng.chance(250) {
        let r = rng.below(world.regions.len() as i64) as RegionId;
        // rules-6: with a map, grow only along borders (the same draw, so older ages are unchanged).
        if world.can_recruit(c.id, r) {
            r
        } else {
            c.home
        }
    } else {
        c.home
    }
}
