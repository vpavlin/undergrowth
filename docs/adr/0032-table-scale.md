# ADR-0032: Scale grip cuts to the table

- **Status:** Accepted (rules-4; new ages only)
- **Date:** 2026-11-28
- **Refines:** ADR-0003 (the Concord), the balance in `docs/balance/`

## Context
The Concord's strength was fixed while the table's strength grows with its players. Bot
simulations (`docs/plans/2026-11-28-public-test-plan.md`): 6 communities in 6 regions never won
in 30 or 60 days; 200 in 12 regions won in ~14 days every time. Age 3 (5–7 communities, 30 days)
ended with no region freed. Public tests will range from a handful of players to hundreds.

## Decision
- Grip cuts from **finished issues and campaigns** are multiplied by
  `max(0.85, 1.18 · r^1.25 · √(60 ÷ age days))`, capped at 6×, where
  `r = 2 ÷ (standing communities per region)`. Grip recovery, raids and everything else are unchanged.
- The constants come from calibration, not theory: for each table size (3–200 communities, 3–12
  regions) and age length (30/60/90 days) we searched the cut multiplier giving ~40% Accord wins
  with bots, then fitted the curve. Sparse tables need a lot of help (≈ r^1.25), short ages
  ≈ √(60/days) more; crowded tables need *slightly less* than 1× regardless of length — more
  players mostly crowd the same few open issues per region.
- It's a property of the world, recomputed each day from standing communities (joining and
  shattering move it), so every client folds the same number. The brief shows actual cuts.
- Config fields `table_density_pm` (2000) and `table_days` (60), omitted from JSON when 0, so
  older ages keep their world ids and roots (checked: age-2 e03b8e6151bb, age-3 5e61b1b10a2f).
  New ages get it by default (`rules-4`); `tf age-new --no-table-scale` turns it off.

## Results (bots, 100 runs per cell; Accord rate)
| communities / regions | 30 days | 60 days | 90 days | before (60 days) |
|---|---|---|---|---|
| 3 / 3 | 27% | 20% | 13% | 0% |
| 6 / 6 | 36% | 46% | 38% | 0% |
| 12 / 6 | 24% | 44% | 36% | ~30% |
| 24 / 6 | 25% | 43% | 41% | 62% |
| 50 / 12 | 0% | 15% | 17% | 52% |
| 100 / 12 | 15% | 35% | 44% | 75% |
| 200 / 12 | 37% | 64% | 57% | 95% |

## Consequences
- Every table size now has a real chance, and none is a walkover — for bots. Humans coordinate
  better than bots (and worse at bookkeeping); the AI-player and human test ages will tell.
- Known weak spot: ~50 communities in 12 regions over 30 days stays too hard (0%); prefer 60-day
  ages, or fewer regions, for mid-sized tables until a second calibration.
- A small table's cuts are big (up to ~4×), so one finished issue moves a region a lot — the
  Chronicle reads more dramatically; that's intended.
