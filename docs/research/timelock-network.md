# A timelock network on Logos — project idea (2026-11-28)

## The problem
Many protocols need "seal now, open later, without trusting anyone to open it": commit–reveal
games (Undergrowth's daily orders), sealed-bid auctions, votes hidden until the poll closes,
MEV-resistant transaction ordering, dead-man switches, embargoed publications. Today the choices
are bad:
- **someone stays online to reveal** (Undergrowth's keepers and reveal services, ADR-0025/0031),
  and whoever holds the key can read early;
- **time-lock puzzles** (sequential work): fast machines open early, so margins are huge;
- **drand / tlock**: works, but makes every user depend on an outside network (League of Entropy).

## The idea
A **threshold beacon run by Logos nodes**, publishing one signature per round, with timelock
encryption on top — "drand, native to Logos":
- **Setup:** a committee runs a distributed key generation (DKG) for a BLS threshold key; the
  group public key is published (on LEZ).
- **Rounds:** for each round *r* (e.g. every minute, or at fixed timestamps), each member signs
  *r* with its key share; any *t* of *n* shares combine into the group signature σ_r, which is
  published — on LEZ (a program verifies σ_r against the group key and stores/emits it) and over
  Logos Delivery (fast path).
- **Timelock encryption (IBE, as tlock):** anyone encrypts to "round *r*" using only the group
  public key. Nobody — including the committee, unless *t* members collude — can decrypt before
  σ_r exists; after it, anyone can.
- **Randomness for free:** H(σ_r) is unbiasable public randomness (maps, lotteries, committee
  selection).

## Why it fits Logos
- The beacon becomes a **public good on LEZ**: programs read σ_r on chain, so contracts can
  verify "round *r* has passed" and decrypt sealed inputs themselves.
- Members can be ordinary Logos node operators — the committee can rotate (re-sharing) and be
  chosen by stake/reputation; Delivery carries partial signatures; Storage isn't needed.
- Reuses well-known cryptography (BLS12-381 threshold signatures, Boneh–Franklin IBE as in tlock,
  existing Rust crates such as `tlock`/`drand-core`-style implementations) — engineering, not research.

## For Undergrowth specifically
A seal attaches the day's one-time key timelocked to the round at the start of the reveal window.
Then **any** online client (or a dumb always-on bot) can reveal everyone's orders, and nobody can
read them early — no keepers or trusted reveal service needed (ADR-0031 "Later").

## Open questions
- Committee: who, how many, how chosen and rotated; liveness if fewer than *t* are online
  (rounds just wait — sealed data opens late, never early).
- On-chain cost of verifying a BLS pairing in a LEZ program (risc0 guest) per round — maybe
  publish only every Nth round on chain, all rounds over Delivery.
- Round schedule and clock: rounds by chain time (block timestamps) vs. wall clock.
- Incentives for members (fees from encryptors? protocol-funded?).
- Could the blockchain's own validators run it (validator threshold decryption) instead of a
  separate committee?

## A possible first step
1. A local prototype: 3-of-5 DKG + per-round BLS threshold signatures over Delivery, plus tlock
   encrypt/decrypt in Rust; Undergrowth as the first user (a rules version with timelocked seals).
2. A LEZ program that verifies and stores round signatures.
