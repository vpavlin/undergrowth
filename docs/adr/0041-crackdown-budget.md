# ADR-0041: The Concord's crackdown budget; the Concord votes when it wins (rules-10)

- **Status:** Accepted
- **Date:** 2026-12-02
- **Context from:** age 13 (first AI Concord): four houses × +400 a day added ~1,500 grip a day
  against the undergrowth's ~1,150; 0/12 regions free all age (playtests/2026-12-02-age13).
  Balance target: ~−800 grip a day net → room for ~400 a day of crackdown in total.

## Decision (rules-10 ages with seats)
- **One crackdown a day for the whole Concord** (`concord_crackdowns_per_day` = 1): each house may
  propose; the most-proposed region wins (ties: the first proposing house in house order).
- **Only where the Concord is losing**: the region's average grip must be below
  `crackdown_below` (450 — free or nearly free).
- **Each crackdown costs legitimacy** (`crackdown_legitimacy` = 15); campaigns blunt crackdowns
  ×(2 − legitimacy/1000), so a spent regime meets stiffer resistance.
- Bots present in the region defend against the house that cracks down.
- **When the Concord holds, its seats vote on the next age** (ADR-0030's reserved case).
- Also: a TackleIssue naming the wrong region is pointed at the issue's region (it no longer
  voids the whole seal); `tf talk` reads the table's talk.

## Consequences
- Expected net ~−800 a day → an Accord around day 20–25 if the table coordinates; the AI
  Concord still decides where and when. Re-run and compare with age 13's accounting.
- Age 13 folds exactly as before (its root checked).
