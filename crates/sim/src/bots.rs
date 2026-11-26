//! Simple rule-based bot players for balancing. They are deliberately
//! naive: the goal is to exercise the rules, not to play well.

use std::collections::BTreeMap;
use ug_engine::orders::{BUILD_COST, BUILD_TURNS};
use ug_engine::rng::Rng;
use ug_engine::*;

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

pub fn all_orders(world: &World, raider_share: i64) -> BTreeMap<CommunityId, Vec<Order>> {
    world
        .communities
        .values()
        .filter(|c| !c.shattered)
        .map(|c| {
            // Temperament is fixed per community for the whole age.
            let mut temperament = Rng::new(world.config.seed ^ ((c.id as u64) << 32) ^ 0xA6E);
            let mut style = style_for(&c.focus);
            if style != Style::Raider && temperament.chance(raider_share) {
                style = Style::Raider;
            }
            let mut rng = Rng::new(world.config.seed ^ ((c.id as u64) << 32) ^ world.day as u64);
            (c.id, orders_for(world, c, style, &mut rng))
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

pub fn orders_for(world: &World, c: &Community, style: Style, rng: &mut Rng) -> Vec<Order> {
    let mut t = c.turns;
    let mut out = Vec::new();
    let spend = |o: Order, t: &mut i64, out: &mut Vec<Order>| {
        let cost = o.turn_cost();
        if cost > 0 && cost <= *t {
            *t -= cost;
            out.push(o);
        }
    };

    // Survival first.
    let food_need = c.res.people / 2 * 2;
    if c.res.supplies < food_need {
        let turns = ((food_need - c.res.supplies) / 3 + 1).min(t / 2).max(1);
        spend(Order::Produce { turns }, &mut t, &mut out);
    }
    if c.exposure > 550 {
        spend(Order::LieLow { turns: (t / 3).max(1) }, &mut t, &mut out);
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
                let prey = here
                    .iter()
                    .flat_map(|&rid| world.regions[rid as usize].influence.keys().copied())
                    .filter(|&o| o != c.id && !world.communities[&o].is_protected(world.day))
                    .min_by_key(|&o| (total(o), o));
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
        rng.below(world.regions.len() as i64) as RegionId
    } else {
        c.home
    }
}
