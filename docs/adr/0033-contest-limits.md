# ADR-0033: Limits on Contests (no pile-ons)

- **Status:** Deferred (owner, 2026-11-28: "let's not cap it now… real life is probably like that").
  The options stay in the engine, off; reconsider after playtests with the new warnings.
- **Date:** 2026-11-28
- **Context from:** playtest age 4 (`playtests/2026-11-28-age4/SUMMARY.md`)

## Context
In age 4 (100 communities, 12 regions) 9 of 11 player communities were shattered and 1 of 90 bots.
After newcomer protection ends, raider bots each attack one of the three weakest rivals in their
regions; at ~8 per region several pick the same player. One successful push can take **all** of the
target's influence in a region (`moved = 2·(attack − defence)`, typically 60–90 against ~100), and
influence is the life bar: zero everywhere = shattered for the rest of the age.

## Options (config fields, omitted from JSON when 0 so old ages keep their ids)
- `contest_take_pct`: one successful push takes at most this % of the target's influence there.
- `contest_cap`: at most this many successful pushes against one community per day ("held firm").

## Simulation (bots, 40 runs, 60-day ages, table scaling on; activists play most like players)
| communities | now: activists shattered / Accord | take 33% + cap 1 | take 33% + cap 2 |
|---|---|---|---|
| 12 / 6 | 16% / 42% | 0% / 40% | 0% / 42% |
| 50 / 12 | 20% / 10% | 0.3% / 20% | 0.3% / 15% |
| 100 / 12 | 19% / 40% | 0.2% / 48% | 0.3% / 50% |
| 200 / 12 | 13% / 70% | 0.8% / 58% | 0.7% / 52% |

A cap alone barely helps (activists 19% → 17% at 100); a take limit alone fixes small tables
only (33%: 16% → 1% at 12, 19% → 15% at 100). Together they remove pile-on deaths at every size
with little effect on Accord rates.

## Open question for the owner
Both together make shattering by contest very rare — is losing a community supposed to be a real
threat? Middle grounds: take 50% + cap 2; or limits only on the home region ("you can't be pushed
out of home").

## Already done regardless (no rule change)
Warnings in Basecamp and the CLI: protection ending, SHATTER RISK with your strongest presence,
SHATTERED.
