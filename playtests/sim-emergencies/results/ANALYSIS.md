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
