# ADR-0044: Every issue moves a number (issue tree v3: free time, food, production, progress)

- **Status:** Accepted by the owner (2026-12-08); implemented as rules-14 (tree v4); bot-tested, AI ages pending
- **Date:** 2026-12-08
- **Context from:** the owner (2026-12-08): "turns are the time you're allowed to spend… as you
  progress you should be able to keep progressing"; "issues that actually lower people
  consumption or improve produce would be great… ideally every issue has a real impact on some
  number in the game; sometimes just a stepping stone, but the progress should be real".
  Public 2 (players squeezed between producing food and solving issues); the tree simulation
  (ADR-0042: the tree slowed the undergrowth by ~5 days; the Concord never dismantled).

## Context

Turns are time. Every community gets the same 16 a day for the whole age (a default from the
first engine commit, never tuned against anything else). Growing is the strongest move (each
turn on an issue is worth `1 + people/10`), but people eat: 3 food per 10 people a day, so a
bigger community spends more of the same 16 turns on PRODUCE. Nothing you build gives time back,
so the curve is flat: the middle of the age has no arc. In the v2 tree only 14 of 38 issues had
any effect; the whole common layer (what everyone solves first) changed nothing but grip.

## Decision

1. **Every issue in the tree has an effect.** Each common option and every regional issue and
   keystone carries a perk (tree v3, `content/issue-tree.json`). Stepping stones get small ones.
2. **New effects** (tree v3 only):
   - `turns` — **free time**: +N turns a day. `top`: for the issue's top contributors; `region`:
     for every community whose home is there. At most `rules.max_extra_turns` (4) per community.
   - `produce_*` on `region` — **home production**: +N per PRODUCE turn for everyone living there
     (before: only personal `top`).
   - `upkeep_pct` (region, already in v2) — **food**: what people living there eat.
   - `progress_pct` — **momentum**: issue progress in the region, % (a phone tree makes every
     later job there faster).
   - `build_cost_pct` (listed in v2, never applied) — **cheaper pledges** in the region. Applied
     only for v3 trees; the view shows each region's pledge price.
3. **The v3 catalogue** (perks of the drawn option add to the slot's):

   | slot / type | issue | effect |
   |---|---|---|
   | money (T1) | rent pot · savings jar · payday table | +1 turn (top) · +1 credit/PRODUCE (top) · trade +20% (top) |
   | food (T1) | seed swap · rain barrels · street kitchen | +1 supplies/PRODUCE (home) · food −10% (home) · food −10% (home) |
   | network (T1) | phone tree · quiet messages · door-knocking | progress +10% · raids −10% · recruiting +20% |
   | welcome (T1) | tea next street · new arrivals · walk home | progress +10% · recruiting +20% · raids −10% |
   | making (T2) | repair café · leaking roofs · well pump | +1 turn (top) · food −10% (home) · +1 supplies/PRODUCE (home) |
   | safety (T2, slot: raids −10%) | know your rights · map checkpoints · hidden storerooms | grip recovery −10% · progress +10% · food −5% |
   | finance (T3, slot: trade +20% top) | lending circle · sick fund | +1 turn (top) · food −10% (home) |
   | port | night meals | food −15% (home) |
   | Ministry quarter | the clerk who listens · write down the raids | grip recovery −15% · raids −15% |
   | mill town | tool library | +1 turn (top), pledges −15% |
   | keystone | the pact between quarters | +1 turn (home), progress +10% (was: "allies count as present", never applied) |

   All other regional issues and keystones keep their v2 perks.
4. **Holding it:** see 5 (tree v4).
5. **Only services need tending, per region, shared** (owner, 2026-12-08; tree v4). Issues
   whose perk gives free time, food or production are **services** (`perk.service`; 19 of 40
   perks). They keep working while their **region is tended**: `rules.tend_turns` (2) turns in
   total from anyone present, every `maintain_every_days` (4) days. KEEP orders in a region pool
   (the issue key doesn't matter); when the pool is full every service there is renewed. Every
   other perk works for good once solved. A region tended in the last 2 days can't be dismantled;
   a neglected one can. The view and the brief show "services run N more days · tended k/2" and a
   TEND +1 button. Why: in v3 every perk needed its own KEEP every 4 days; the player bots spent so
   many turns on it that they grew to 145 people instead of 203 (bot sweeps, cc9237e). With v4
   (300 bot ages per arm): 4242 17% Accord / 8.0 free regions (control 17% / 8.2), 9191 9% / 8.0
   (control 11% / 7.9), and the players grow to ~230 people: the compounding without a change to
   base turns.
6. **Rules level:** rules-14. An age carries its tree in its config, so older ages keep the tree
   they were published with; the new fields are left out when zero, so their world ids don't
   change. New effects act only in trees with `version ≥ 3`; tending only where `tend_turns > 0` (v4). Verified: every recorded root
   (ages 2, 10, 11, 15, sim-e1, sim-c1b, Public 1) and the two rules-12 tree ages (sim-t1,
   sim-t2) fold to the same root as before.

## Consequences

- Progress compounds: solving the common layer gives time, food and speed for the next layer.
  The tier gates now pay off ("this tier gives me more time").
- Snowball risk: leaders get faster. Limits: the +4 turn cap, regional (shared) perks for food and
  production, KEEP upkeep, dismantle. Late joiners may need a catch-up (not in this ADR).
- Balance: the undergrowth gets stronger as the age goes on; the tree's ~5-day slowdown may turn
  into a speed-up. Needs AI test ages (≥ 3 per arm, ADR-0043's lesson): v3 tree vs no tree on
  seed 4242. If the Accord comes too easily, raise issue sizes or the Concord's pressure late.
- Not in Public 2 (rules-10). The hub must run this version before a rules-14 age is published.

## Amendment (owner, 2026-12-10)
After the valid v4 AI rerun (sim-t4a2/b2/c2: 10/10/10 regions free, but nine arrived on days 25–29
against 22–25 in the controls; 0/3 Accord vs 3/3): **tree ages hold 5 days** (new ages' default),
every player gets **end-game advice** when the table is within two regions of the Accord (keep the
freed regions under the line, push the nearly free ones), and **dismantle is off in tree v4** (no
`dismantle` section = off; unused in six AI ages). Tier gates and keystones stay.

