# ADR-0006: Snapshot every day on-chain for provable archival

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
A world's history (pacts, betrayals, wars, the Accord) is the heart of the game and of player reputation. It must be permanent and provable.

## Decision
- After each recalculation, the **full world state** (and the day's revealed orders) is stored in **Logos Storage** under a content ID (CID).
- The **state root and CID** are anchored in a **LEZ program**, forming a hash-linked chain of days.
- Pacts, bonds, charters and other trust-critical objects live directly in LEZ program state.

## Consequences
- Any day can be fetched, replayed (ADR-0005) and checked against the anchored root.
- Reputation and the hall of fame are permanent across ages.
- Open: who submits the snapshot and pays fees; what happens if a snapshot is missing or disputed.
- Stretch: replace "anchored result" with "proven result" by running the recalculation in the zkVM.
