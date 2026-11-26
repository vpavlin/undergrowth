# ADR-0004: Turn economy with periodic recalculation

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
We want a persistent, asynchronous multiplayer game that fits into daily life and supports diplomacy between moves.

## Decision
- Each tick (a "day"), communities receive a number of **turns**; unspent turns can be **banked up to 3×** the daily allowance.
- Orders placed during the day are resolved together at the **recalculation**.
- **Tick length is configurable per world**: 24 h for live worlds, short ticks for testing.
- A game round is an **age**; at the end of an age the world resets and rules may be adjusted.

## Consequences
- Diplomacy has time to happen between recalculations.
- Banking lets players miss days without falling behind, and adds strategy (saving turns for wars or defence).
- Exact turn counts and costs need simulation (open question).
