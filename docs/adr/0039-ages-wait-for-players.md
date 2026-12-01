# ADR-0039: Ages wait for players; votes count among those who vote (rules-8)

- **Status:** Accepted
- **Date:** 2026-12-01
- **Context from:** the owner was the only player of age 12's successor (it started on its own
  with just bots), and his vote didn't count because the other author didn't vote.

## Decision (rules-8 ages)
- **`min_players`** in the age definition (0 = start on time; public ages 3, tests 1). If fewer
  players have joined (valid, distinct Joins) when the age should start, the start moves on one
  day at a time to the first day boundary that has enough. Every client works this out from the
  log (`AgeConfig::settle`), so they agree; the delay is not part of the age's definition, so the
  world id and every signed entry stay valid. The lobby says "waiting for players (k of N)".
- `min_players` is a succession setting: authors may move it by ±2 per age.
- **Votes count among the authors who voted**; a silent author no longer blocks. Ending the chain
  still needs every author (rules-7).

## Consequences
- An age nobody joins doesn't run on with bots alone; succession chains pause instead of playing
  empty ages.
- Older ages unchanged (roots and age 12's successor id checked).
