# ADR-0018: No central points — chain-clocked days, client-side folding, commit–reveal on LEZ

- **Status:** Accepted in part (every client folds the log, no recalculator; the chain clock waits for ADR-0029)
- **Date:** 2026-11-26
- **Supersedes:** ADR-0017 (single recalculator). Refines ADR-0006, ADR-0007.

## Context
The point of building on Logos is that **nobody owns the game**. If one node goes down, runs out of RLN membership or misbehaves, the world must go on. Hubs are welcome (storage, message caching) but must be **permissionless**: anyone can run one, the game never depends on a particular one.

The engine is a deterministic fold (ADR-0005): given the same inputs, every client computes the same next state. So nobody needs to "run" the day — every player can. What players need to **agree** on is (1) when a day ends and (2) exactly which orders belong to it. That is consensus, and the Logos blockchain already provides it.

## Decision

### 1. One world, a LEZ program as its notice board
A small LEZ program per world holds: the world config (seed, start height, day length in blocks), the **player registry** (each player's signing key and encryption key), and accepts **commit** and **reveal** transactions for each day. It does **not** run the game (too heavy for a transaction); it only checks the sender is registered and the transaction is inside the right window, and keeps the data.

### 2. The clock is the chain
Day *d* spans blocks `[start + d·L, start + (d+1)·L)`. Each day has two windows:
- **Reveal window** (first part of day *d*): players reveal their day *d−1* orders.
- **Order window** (rest of day *d*): players commit their day *d* orders.
No wall clocks, no coordinator; every client sees the same blocks.

### 3. Orders: commit on chain, reveal on chain
- **Commit:** `{day, ciphertext of the order bundle, H(bundle‖salt)}`. Orders are small (hundreds of bytes), so the ciphertext goes **on chain** — the chain then guarantees data availability; no one can claim "I never got your orders".
- **Reveal:** the 32-byte key/salt. Anyone holding the chain can now decrypt and verify the bundle against its hash.
- **Not revealed in time → orders void** plus a public penalty (a "silent" mark, morale loss) so withholding to dodge a bad outcome doesn't pay.
- Cost: **2 small transactions per player per day.** The game's essential traffic needs **no Delivery and no RLN** — if messaging is down, the game still runs (only chat suffers).

### 4. Everyone folds
After the reveal window closes, every client runs the engine on: previous state + all revealed bundles + randomness from the hash of the block that closed the order window (unknown when orders were committed). All honest clients reach the **same state root**.
- Anyone may post `{day, state_root, snapshot_cid}` attestations on chain; disagreement is visible and resolvable by replay (it can only come from a bug or a cheat).
- Later: anyone may post a **ZK proof** of the fold (RISC Zero, same engine) so light clients need not replay.

### 5. Messaging is for speed and conversation, not truth
Logos Delivery, one content topic per world. Everyone listens, everyone caches, anyone can re-serve. Carried:
- **Diplomacy and chat**, end-to-end encrypted **per recipient** (each player's encryption key from the registry). Group conversations (alliances) use a group key sealed to each member. Recipients are not visible on the wire (everyone trial-decrypts; fine at our scale).
- **Early propagation** of commits/reveals before they land on chain (UX only).
- **Pact negotiation**; the binding pact orders themselves go through commit–reveal.
Each player's own node needs its own RLN membership to send; losing it only mutes that player's chat.

### 6. Storage is for catch-up and the archive
Logos Storage holds daily state snapshots (CID attested on chain) so a new or returning player fetches one snapshot and replays only the tail, plus the opened archive at age end. Any player's node can pin and serve; a permissionless always-on storage/caching node is welcome but optional — the chain alone is always enough to rebuild the world from genesis.

### 7. What stays hidden, and how (see ADR-0020)
- **Within a day:** everyone's orders (commit–reveal).
- **Always:** private conversations (per-recipient encryption).
- **Until the age ends:** who performed covert acts (anonymous actions).
- **Not hidden:** the resulting state. In a world nobody runs, **facts are public; intentions and identities are private.**

## Consequences
- No single point of failure: chain + any reachable peer or storage node is enough. No operator, no RLN dependency for gameplay.
- Every player needs a registered key pair and a funded LEZ account (onboarding cost — to be measured on testnet).
- Each client runs the full engine (already a Rust crate; it becomes the Basecamp core module).
- Fog of war can no longer be enforced cryptographically on state; ADR-0020 reworks the intelligence mechanics accordingly.
- To verify against current releases: LEZ transaction size limits and fees for ~1 KB payloads, block time (day length in blocks), whether a program can read a recent block hash for randomness, and how a Basecamp core module reads chain data (lez_core).
