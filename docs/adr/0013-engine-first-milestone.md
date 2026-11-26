# ADR-0013: Engine first — standalone simulator with bot players

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
Turn counts, costs and the strength of the Concord can only be balanced by playing many games. Doing that through Basecamp and the chain would be slow.

## Decision
- Milestone 1 is a Rust workspace with two crates:
  - `ug-engine` — the deterministic engine (ADR-0005), with no dependency on Logos or UI.
  - `ug-sim` — a CLI that plays worlds with rule-based bots (`run` prints the Daily Chronicle, `batch` prints balance statistics).
- The engine uses integers only (values in permille where relevant), ordered collections, and SplitMix64 seeded from the parent state root.
- **State root = SHA-256 of the world's JSON encoding.** The world stores its parent's root, so `hash_world(world)` is always the current root and roots form a hash chain.
- Balance parameters live in `Config` so the simulator can sweep them.

## Consequences
- Rules can be tuned quickly before UI and chain work start.
- The same engine crate will later be linked into the Basecamp module and the recalculation, and potentially compiled into the zkVM.
- JSON as canonical encoding is simple but tied to serde_json's output; we may switch to a stricter canonical binary format before mainnet worlds (new ADR if so).
- Bots are naive; they test the rules, not good play.
