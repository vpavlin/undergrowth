# ADR-0038: Succession moves each setting by a bounded step (rules-7)

- **Status:** Accepted
- **Date:** 2026-12-01
- **Context from:** the owner: "someone coming in and changing everything in their favour?" —
  succession as Bitcoin mining: each block may move the difficulty, but only so far.

## Context
ADR-0030 lets an Accord's authors vote the next age's settings within absolute bounds (days
5–150, regions 3–12, …) by simple majority. Since rules-6 two of the three authors are players,
so two players could remake the world in one step (150-day age, 2-day days, end the chain).

## Decision (rules-7 ages)
- Each voted setting moves at most one **step** from the current age (a vote beyond is clamped):
  days ±25% · day length, reveal window, break ×0.5–×2 · regions ±2 · bots ±25% (at least ±2).
- **The Concord's strength is not voted:** it adjusts itself (×0.9 after an Accord, ×1.15 after
  the Concord holds) — the difficulty adjustment.
- **Ending the chain** (`continue=0`) needs **every** author; other settings a strict majority.
- Rules, catalogue and everything not listed carry over unchanged (as before).

## Consequences
- The world can still drift anywhere the winners want — one played age at a time.
- Older ages (rules-6 and below, including age 12) tally as before; every client computes the
  same successor (`succession::step`, test `rules_7_moves_each_setting_by_a_bounded_step`).
