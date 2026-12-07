# States of emergency (ADR-0043): simulation results (2026-12-05/06)

Three AI-only ages run by pi5/jimmy (6 players + the Concord each, all deepseek), same settings: 30 ×
10-min days, 12 regions, 25 bots, hold 6. Reports, diaries and grip accounting in this folder.

| | sim-c1 (control, no emergencies) | **sim-e1** (emergencies, same seed) | **sim-e2** (emergencies, other seed) |
|---|---|---|---|
| outcome | **Accord on day 29** | Concord holds (9–10 free, held 3/6) | Concord holds (6 free, held 0) |
| 9+ regions free from | day 23 | **day 28** | never |
| emergencies (declared → landed, regions hit) | — (3 no-op attempts, see caveat) | Devaluation d13→14 **7**; BankClosure d14→15 **3**; Blackout d18→19 **2** | Devaluation d8→9 **10**; Blackout d14→15 **5**; BankClosure d19→20 **8** |
| legitimacy at the end | 19 | **6** | 38 |

## Findings
1. **It decides the matched pair.** With the same seed, the control freed 9 regions on day 23 and won
   on day 29; with emergencies the 9th region came on day 28, too late for a 6-day hold. The 12
   region-hits in e1 added ~+2,900 grip (12 × 60 × 4 houses) over days 14–19: the five-day delay.
2. **It makes the commons matter. That's the design goal, and it worked.** Shield coverage grew
   under the threat: in e1, regions without a Ledger fell from 12 (day 7) to 7 by day 14, and the
   later emergencies hit only 3 and 2 regions. Several Vaults were finished in the one warning day.
   All 12 players in e1/e2 discuss shields in their reports (4 of 6 in the control). Typical: "the
   Vault went up on day 3, the Mesh and Ledger before the warnings — neither cost me a turn" vs "I
   moved my table there before I built the shield".
3. **Used mid-age as a delay, not to break streaks.** Both Concords spent all three between days 8
   and 19, while few regions were free. That worked better for them than holding them for the end.
4. **The warning works and reads as fair.** Players quote the ⚠ line and react (finish a shield,
   spend credit, move work). Nobody calls it arbitrary; the cost of not preparing is visible.
5. **It drains the Concord.** e1 ended at legitimacy 6 (blunting maxed at ×2.0, last crackdowns
   0–78 of 400). The Concord asks for a legitimacy recovery path, a blunting cap, and a counter to
   shields (choose the regions, or a shield-breaker).

## Caveats
- One age per arm: indicative, not proven. The control's Concord was told about emergencies (my brief)
  and wasted three decisions on no-ops, which slightly favours the mechanic in the comparison.
- All agents were one model (deepseek) with one style; human tables may build shields later.

## Recommendation
Keep the mechanic: it does what it was meant to (commons become strategy, the endgame tightens).
But **two wins for the Concord against one narrow control win** says it tips the balance: with
emergencies on, also **shorten the hold to 5**, *or* lower the hit to **+40**, then rerun the pair.
Leave legitimacy and blunting as they are until that rerun shows whether the drain is still a problem.

# Run 2 (2026-12-06): hold 5 with emergencies, clean control

| | sim-c1b (control, hold 6, clean prompt) | **sim-e1b** (emergencies, hold 5) | **sim-e2b** (emergencies, hold 5) |
|---|---|---|---|
| outcome | **Accord on day 26** | Concord holds (9/12 free, held 1/5) | Concord holds (6/12, held 0/5) |
| 9+ regions free from | **day 21** | **day 29** | never |
| emergencies | — (0 attempts) | Blackout d3, Devaluation d4, BankClosure d5 | Devaluation d23 (one) |
| commons built (sealed) | **0 / 0 / 0** | Mesh 9, Ledger 3, Vault 5 | Mesh 13, Ledger 2, Vault 9 |
| legitimacy at the end | — | 6 | 6 |

## What run 2 says
1. **Hold 5 did not restore the contest.** Across both runs the score is 4 of 4 to the Concord
   with emergencies, 2 of 2 to the Accord without. In the matched pair the 9th region came 8 days
   later (day 29 vs 21), more than any hold change can buy back.
2. **It's not only the +60.** e2b used a single emergency (day 23) and still never got past 6
   free regions: the threat alone changed how the table played. Both emergency tables poured turns
   into commons (Mesh 13, Vault 9 in e2b) that the control spent freeing regions; the control
   built no commons at all and won by day 26.
3. **Front-loading works for the Concord:** e1b spent all three on days 3–5 when few shields stood.
   The warning day still let players cut the Blackout from 10 regions to 6.
4. **The Concord was broke in both** (legitimacy 6), yet won: emergencies plus the cost of shields
   did the job, not crackdowns.

## Recommendation (for the owner)
The mechanic does what it was meant to (commons matter, the endgame tightens) but it is
**too strong at any hold we tried**. Change two things, then rerun the pair:
- **halve the hit: +30** instead of +60 (it's what decides tipping regions), and
- **make the shield cheaper or the threat smaller:** e.g. emergencies only from day 10, so tables
  aren't forced into commons in the first days, *or* two emergencies per age instead of three.
Keep hold 5 for now.

# Run 3 (2026-12-06): two emergencies at +30, hold 5

| | control sim-c1b (seed 4242) | **sim-e1c** (4242) | **sim-e2c** (9191) |
|---|---|---|---|
| outcome | Accord, day 26 | **Accord, day 26** | Concord holds (6 free) |
| 9+ free from | day 21 | **day 21** | never |
| emergencies (announced; cap 2) | — | days 11, 17 (+2 over the cap, ignored) | days 14, 19 (+2 over the cap) |
| commons built (M/L/V) | 0/0/0 | 12/8/9 | 6/3/7 |

- **On the matched seed the mechanic is now neutral:** same 9-free day, same Accord day as the
  control, while the table still built commons (the behaviour we wanted). Both Concords held their
  emergencies for days 11–22 instead of the opening.
- **Seed 9191 has lost every time** (e2, e2b, e2c, and the tree age t2), and it has **no control**:
  it may simply be a harder map. A 9191 control is needed before reading anything from it.
- The Concords kept proposing past the cap; the house brief now says when the budget is spent.

**Recommendation:** keep 2 × +30 with hold 5. Run a seed-9191 control to settle the map question.

# The seed-9191 control (sim-c2, 2026-12-07)

| seed 9191 | free regions at the end | held | 9+ free from |
|---|---|---|---|
| **c2 — control, no mechanics** | **9/12** | 4/6 (Concord holds, on the clock) | day 26 |
| e2b — emergencies 3 × +60, hold 5 | 6/12 | 0/5 | never |
| e2c — emergencies 2 × +30, hold 5 | 6/12 | 0/5 | never |
| t2 — issue tree, hold 6 | 6/12 | 0/6 | never |

- 9191 is a harder map (even the control just missed), **and** on it every new mechanic cost the
  undergrowth three regions, although those tables built more commons than the control.
- On 4242, 2 × +30 matched its control exactly. So the emergencies' cost **depends on the map**:
  neutral on one, decisive on the other. One age per cell: run-to-run noise is still unmeasured
  (4242's two controls ratified on days 29 and 26).

**Updated recommendation:** keep emergencies and trees **out of public ages** for now. Before
deciding their numbers, measure the noise: repeat one cell (e.g. c2 and e2c on 9191) twice more.
If the 9 → 6 gap holds, weaken emergencies further (+20, from day 10) and lighten the tree gates.

# Replicates on seed 9191 (2026-12-07): how big is the noise?

Two more runs of each arm on the same world (same day-1 root: d1aab75e2c6b for the controls,
726db83b8ed5 for the emergency ages). Data in pi5's notes/undergrowth/sim-c2r1|c2r2|e2cr1|e2cr2.

| seed 9191 | run 1 | run 2 | run 3 | mean |
|---|---|---|---|---|
| **control** (free / held) | c2 9 / 4 | c2r1 6 / 0 | c2r2 6 / 0 | **7.0** free |
| **emergencies 2 × +30, hold 5** | e2c 6 / 0 | e2cr1 5 / 0 | e2cr2 7 / 0 | **6.0** free |

Commons built (M/L/V): controls 4/1/0, 0/0/0, 6/1/1; emergency ages 6/3/7, 11/0/3, 3/1/3.

- **The noise is as large as the effect.** Three controls on one world gave 9, 6, 6 free regions; the
  "9 → 6" gap I read from single runs was mostly c2 being the best of three. The mean gap is one
  region, inside the spread. No Accord in any of the six.
- **9191 is a high-variance map, not just a hard one.** The emergency ages were tighter (5–7) than
  the controls (6–9).
- **Commons still matter more with emergencies** (every emergency age built shields), which is the
  behaviour the mechanic was meant to cause.
- Harness notes: one control's Concord (c2r2) sealed a BankClosure in a rules-10 age; it was a no-op.
  Three Concord end reports were regenerated from their diaries after a supervisor bug (marked in
  the files).

**Recommendation (replaces the one above):** 2 × +30 with hold 5 shows **no measurable cost** on
either seed: identical on 4242, within noise on 9191. It is fit for a public age's settings as far
as AI play can tell. One age per arm is not enough to judge a mechanic; any future balance claim
needs at least three runs per arm.
