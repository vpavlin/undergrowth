# ADR-0029: The age program on LEZ — the chain as clock and ordered log

- **Status:** Proposed (program deployed and tested on a local v0.4 chain: windows enforced; event reads pending)
- **Date:** 2026-11-27
- **Refines:** ADR-0018 §1–3, ADR-0023 (test flights on a file server), ADR-0026 (bearers)

## Context
Every client already folds the same signed log into the same world; the one thing a central
party still provides is the **clock**: the test-flight file server's timestamps decide whether a
seal was in its order window and a reveal in its reveal window. LEZ v0.4 (actor model) lets a
program attach a validity window to a transaction, which the sequencer enforces. (Assessment from
the SPEL agent: `docs/research/lez-game-log.md`.)

## Decision
- **A tiny program, `undergrowth_age` (`lez/`), not a game engine on chain.** One account per
  age, derived from the world id, holds the age's timing (start, day length, reveal window, days),
  written once. `Publish{world, kind, day, entry}` — sent to the publisher's own actor (authorized
  by their signature) and forwarded to the age account — makes the age account set the
  transaction's timestamp window for that kind and day and emit the entry as an event:
  - `Commit` (a seal): only in day *d*'s order window;
  - `Reveal` (a reveal, a keeper's reveal, an unopenable): only in the reveal window after day *d*;
  - `Any` (join, talk, bundle announcement, disclosure): until the age ends.
- **Entries stay what they are**: the game's own signed JSON entries (ADR-0007, 0025, 0026).
  The chain adds ordering and time; clients still verify signatures and fold. The program does not
  read entries, so the game's rules can evolve without redeploying it.
- **Reading**: the indexer's `getEvents` (program + entry selector, block ranges), each event's
  block timestamp as the entry's slot. Events exist only for finalized blocks.
- **Writing**: Basecamp's core through `lez_core` (`send_generic_public_transaction`); the CLI
  through `spel send` at first.
- **The age config** (the full JSON whose hash is the world id) is published as the first `Any`
  entry by its creator; clients check its hash against the world id and the age account's timing.
- **Fees**: every publishing account needs native tokens — one seal and one reveal per player per
  day is accepted (owner's decision); funding via the owner's faucet idea, or a relayer that pays
  for players' signed entries.

## Consequences
- No file server: the chain is the clock and the archive of the age; Delivery stays the fast path
  for talk; Storage keeps day bundles for catch-up.
- Until LEZ reads are proven, RPC reads trust a single sequencer/indexer (no proof).
- A refused transaction is still included with no reason given — clients must check that their
  own entry appears in the events before trusting a seal (show "sealing… / sealed ✓" from the
  event, not from the submit).
- In v0.4 a signature authorizes the signer's account for every program a transaction reaches:
  clients only sign transactions rooted at the age program.
