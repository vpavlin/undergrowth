# ADR-0023: One world per age, open registration, no founder; test flights on a file server

- **Status:** Accepted (test-flight backend); chain backend still open
- **Date:** 2026-11-27
- **Revises:** ADR-0022 (a Bedrock channel's writers are a permissioned key set — a poor fit for open registration; LEZ is the candidate for permissionless writes)

## Context
The owner wants a single global game for all players, as in the classic web strategy games (one world, one age at a time, ages back to back, join at any time with newcomer protection, ~100 days + an endgame in the original). Earlier prototypes needed a "founder" who listed every player's key — incompatible with a permissionless game. A Bedrock channel only accepts inscriptions from its accredited keys (round-robin), adding a key needs a threshold of existing ones.

## Decision
- **One world per age.** An age is defined by a published `AgeConfig` (rules, regions, NPC communities, start slot, day length, reveal window, max players). Its hash is the world id. Publishing it is the only privileged act, like deploying a program; afterwards nobody controls the age.
- **Open registration.** A `Join` entry signed by a new key registers a community at any time; it enters at the next day boundary with newcomer protection. Players are identified by key; community ids follow join order.
- **Entries:** `Join`, `Commit`, `Reveal`, `Say` (public table talk in test flights). Every client folds the log; NPC communities play deterministic orders.
- **Test-flight backend:** an HTTP file server (dufs on the mesh): `age.json` + one file per entry in `entries/`; the server's file time is the slot and its `Date` header is "now", so player clocks don't matter. It is a hub that could drop, reorder or delete files — acceptable for test flights only.
- **Chain backend:** to be explored on LEZ (permissionless writes to a program that checks windows and signatures; players don't need a full node). Bedrock may still provide the clock and randomness.
- **Clients:** the Basecamp app (open → lobby → join → play) and `ug-sim tf` for command-line players and AI agents — same protocol, same engine.

## Consequences
- No founder, no key exchange: anyone opens the world address and joins.
- Late joiners need catch-up help (protection exists; consider a catch-up bonus).
- Message privacy (pact offers, private talk) needs per-recipient encryption before real use; in test flights talk is public.
