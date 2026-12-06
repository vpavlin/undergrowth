# ADR-0043: The Concord's states of emergency: blackout, devaluation, bank closure (rules-11)

- **Status:** Accepted (for test ages; balance to be confirmed)
- **Date:** 2026-12-05
- **Context from:** the owner (2026-12-05); the AI Concord in age 15 and Public 1: "a single
  crackdown announced a day ahead is a target a coordinated undergrowth can always zero out",
  "no way to hit what the undergrowth builds", "nothing to break a streak late". The commons
  (Mesh, Vault, Ledger) had small perks and little strategic weight.

## Decision

The Concord gets three **states of emergency**, each usable **once per age**:

| Emergency | What it shuts down | Shield (a standing commons in the region) |
|---|---|---|
| **Blackout** | communications | **Mesh** |
| **Devaluation** | money | **Ledger** |
| **Bank closure** | stores and savings | **Vault** |

1. A house declares one in its plan (`"emergency": "Blackout" | "Devaluation" | "BankClosure"`).
   It is **announced for the next day**, so the table gets a day to finish a commons or spend what
   it would lose. At most one is announced at a time; the first house in house order wins.
   Declaring costs **`emergency_legitimacy` (60)** legitimacy.
2. When it lands, **every house's grip rises by `emergency_grip` (60) in every region without a
   standing shield**: a region average +60, enough to tip a barely free region and to break an
   Accord streak.
3. Each also has its own effect where there's no shield:
   - **Blackout:** issue work and campaigns there are **halved** for `emergency_days` (3);
   - **Devaluation:** communities whose **home** has no Ledger **lose `emergency_loss_pct` (30%)
     of their credit**, and their trade is halved for 3 days;
   - **Bank closure:** communities whose home has no Vault **lose 30% of their supplies**.
4. Players see a **never-cut ⚠ line** the day it's announced ("STATE OF EMERGENCY TOMORROW … Yours
   without one: …") and while it's in force. The house brief lists what's still available and
   how many regions each would hit.
5. **Rules-11, only for ages that turn it on** (`"emergencies": true`, with Concord seats;
   `ug-sim tf age-new … --concord seats.json --emergencies`). Every other new age is still
   published as rules-10, so rules-10 clients (0.9.6) can play it.

6. **The hold is 5 days in ages with emergencies** (default; `--hold-days` still overrides).
   Simulation 2026-12-05 (`playtests/sim-emergencies/results/`): on the same seed, emergencies
   delayed the 9th free region from day 23 to day 28, and both emergency ages went to the Concord
   while the control's Accord won on day 29. The owner chose a 5-day hold (16% of a 30-day age)
   over a weaker hit. To be confirmed by a rerun.

## Consequences

- The commons become strategy: a table that builds Meshes, Ledgers and Vaults across its free
  regions is resilient; one that doesn't can lose a streak in a day. Players will want to know
  which regions are exposed: the brief and warnings say it.
- The Concord gets three strong, rare, telegraphed moves for the endgame, without making the
  everyday crackdown stronger.
- With ADR-0042 (issue trees), commons gate issues too, so the same build decision matters twice.
- Balance is unknown: first AI simulation ages (pi5/jimmy's players and Concord) measure how often
  emergencies break streaks, how many regions they hit, and whether tables start building shields.
  Numbers (60 grip, 30%, 3 days, 60 legitimacy) are config and can move between ages.
