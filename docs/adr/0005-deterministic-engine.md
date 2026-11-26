# ADR-0005: Deterministic, replayable game engine

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
Without a trusted server, every participant must be able to check that each day was computed correctly. That rules out hidden server logic and non-deterministic components (including LLMs) in the core rules.

## Decision
- All rules — including the base Concord (overlord) behaviour — live in a **deterministic Rust engine**.
- Given the previous state, the revealed orders and the day's randomness seed, the engine produces exactly one next state.
- The same engine code runs in every client and wherever the recalculation is performed.
- Randomness comes from verifiable on-chain data, never from local RNG.

## Consequences
- Anyone can replay any day from the archive.
- The engine can be developed and balanced as a standalone CLI with bot players before any UI or chain work.
- Opens the path to proving recalculations in the zkVM (stretch goal).
- Floating-point and iteration-order pitfalls must be avoided (fixed-point maths, ordered collections).
