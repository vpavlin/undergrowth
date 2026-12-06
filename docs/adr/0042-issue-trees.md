# ADR-0042: Issue trees: a pre-written, public catalogue of issues with dependencies and infrastructure perks (v0.2)

- **Status:** Accepted, implemented as rules-12 (2026-12-06); balance untested
- **Date:** 2026-12-05
- **Context from:** the owner (2026-12-05); playtests ages 12–15 and Public 1 (the dull middle,
  "tackle, produce, lie low"; "show what an order moves"; commons with little purpose).

## Context

Today each region holds three open issues. Solving a tier-t issue spawns a **random** tier-t+1
issue, and empty slots refill with tier 1. The "Bridges 2/5" chains are flavour only. The future
is unknowable, so there is nothing to plan, divide or argue about, although everything else in
the game is public. The commons (Mesh, Vault, Ledger) have small perks and no role in progress.

## Decision

1. **The issues of an age are a pre-written catalogue, not dice.** A new file, `issues.json`, sits
   next to the age config. Its hash is part of the world id (like `age.json`). It is public from
   day 1, and every client shows it. Between ages, the Accord's authors can **propose and vote on
   changes** to it, just like the settings (ADR-0030).
2. **Shape** (owner, 2026-12-05): **10–14 issues per region**, matching play (116–156 issues are
   solved per age, ~10–13 per region):
   - a **common layer** of 5–7 issues (tiers 1–3), **the same in every region**: the shared basics
     everyone learns once;
   - a **regional layer** of 5–7 issues (tiers 3–5) that **depends on the common one** and carries
     the region's character, ending in a **capstone** with the region's main perk;
   - a few **cross-regional keystones** that need work in two bordering regions.
   Region names change every age (drawn from a pool), so regional sets belong to **region types**
   (the port, the mill town, the Ministry quarter, the market, …, ~8 types); each age's map gives
   every region a type ("Brinemouth (the port)").
3. **Tier gates** (owner, 2026-12-05): tier 3 opens only when every common tier-1 slot in the
   region is solved; tier 4 and up only when every common tier-1 and tier-2 slot is (rules
   `tier_gates`, tunable). The common layer is the foundation, and no slot is a dead end. Each
   region type has **one keystone**, which also needs a bordering region of another type.
3b. **Dependencies** (all must hold before progress counts):
   - `requires`: issues solved (in this region; `@neighbour` = in any bordering region);
   - `needs_commons`: a Mesh / Vault / Ledger built (and standing) in the region.
4. **Rewards** — grip cuts as today, plus **infrastructure perks** when an infrastructure issue
   is solved:
   - **regional** (for everyone there): cheaper recruiting, lower raid odds, faster grip recovery
     against the houses, stronger campaigns;
   - **personal**, for the top contributors (Envoys-style split): +1 supplies per PRODUCE turn,
     better trade, stronger alliances (shared presence, cheaper bonds). The ✓ solver of a
     high-profile tier gets the best of these.
5. **Holding what you built** (owner, 2026-12-05):
   - **Maintain the neighbourhood:** a solved infrastructure issue keeps its perk while someone
     maintains it (a turn or two every few days, like MAINTAIN for commons); unmaintained, it
     decays and the perk lapses. No repeating issues.
   - **The Concord can dismantle:** a house may target a solved issue in a region. On success it
     reopens with part of its progress, its perk is gone, and what depends on it pauses until it's
     rebuilt. Recent maintenance protects it (a Mesh or Wardens help). It costs legitimacy and is
     limited (per house every few days; never a capstone in a freed region).
6. **A common pool, drawn per age:** the common layer is **slots** ("tier-1 money: the rent pot |
   a food bank | the savings jar"); each age draws one option per slot from its seed, public
   from day 1. Regional issues depend on slots, so any draw keeps the tree valid. The pool is what
   the between-ages vote grows.
7. **The view:** a **dependency map** per region, drawn like the transit map: solved, open, locked
   (with what it waits for), who's working on what. Plus a city view of the keystones.
8. **Rules level:** rules-11. Older ages keep the random refill. A missing `issues.json` means
   today's behaviour.
9. **Later:** `age.json` and `issues.json` live on **Logos Storage**; the LEZ age program
   (ADR-0029) anchors their hashes as the age's config. Changing them between ages is a vote.

## Sketch of `issues.json`

```json
{
  "version": 1,
  "common": [
    {"key": "rent_pot", "tier": 1, "need": "Mutualists", "title": "The rent pot"},
    {"key": "seed_swap", "tier": 1, "need": "Growers", "title": "Seed swap"},
    {"key": "lending_circle", "tier": 2, "need": "Mutualists", "requires": ["rent_pot", "seed_swap"]},
    {"key": "tool_library", "tier": 3, "need": "Makers", "requires": ["lending_circle"],
     "needs_commons": ["Ledger"], "perk": {"region": {"recruit_pct": 25}}},
    {"key": "night_school", "tier": 3, "need": "Archivists", "requires": ["lending_circle"],
     "perk": {"top": {"produce_knowledge": 1}}},
    {"key": "peoples_university", "tier": 5, "need": "Archivists",
     "requires": ["tool_library", "night_school"], "needs_commons": ["Vault"],
     "perk": {"region": {"raid_pct": -25}, "top": {"produce_supplies": 1}}}
  ],
  "types": {"port": [{"key": "dock_union", "tier": 4, "need": "Organisers", "requires": ["lending_circle"],
                       "perk": {"region": {"trade_pct": 25}}}]},
  "keystones": [{"key": "transit_strike", "tier": 5, "need": "Organisers",
                 "requires": ["peoples_university", "peoples_university@neighbour"]}]
}
```

## Consequences

- Players can plan branches together ("you take the left, we build the Ledger"), and the middle of
  the age gets goals. Commons gain a reason.
- Balance moves: the total grip available from issues and the perks need recalibrating (AI test
  ages, grip accounting). The Concord gains targets: crackdowns on regions near a keystone.
- Work: the catalogue format and validation; the fold (unlock checks, perks); the brief and the
  dependency map; the vote on catalogue changes; a first `issues.json` written by hand.
- Not in Public 2 (2026-12-06), which runs rules-10 unchanged.
