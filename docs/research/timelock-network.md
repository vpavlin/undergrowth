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

## Update 2026-11-28: first source is a drand relay over Delivery
Per jimmy-crib/vpavlin (owner's choice): Undergrowth's first timelock source is a **drand quicknet
relay** on Logos Delivery, live on the VPS; the own-committee beacon comes later, if at all.
- Topic `/drand/1/quicknet/json` (plain relay, logos.test, autosharded). Payload in the **loam
  wire format** (as loam_core / loam-transport): the message bytes are the base64 *text* of
  `{"v":1,"chain":"52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971","round":N,"sig":"<hex>"}`.
  Through loam_core: base64-decode `received`'s `payloadB64` once → JSON. Raw delivery_module:
  `messageReceived`'s `{"_bytes"}` is URL-safe base64 — decode it, then base64-decode the result
  again. (Corrected 2026-11-28; verified end to end on round 34350021.)
- **Only rounds with N % 3 == 0** are relayed (9 s step, RLN budget) — seal only to those.
  Round time = 1692803367 + (N−1)·3.
- The relay is untrusted: verify `sig` against quicknet's key (scheme bls-unchained-g1-rfc9380,
  pk `83cf0f2896adee7eb8b5f01fcad3912212c437e0073e911fb90022d3e760183c8c4b450b6a0a6c3ac6a5776a2d1064510d1fec758c921cc22b0e17e63aaf4bcb5ed66304de9cf809bd274ca73bab4af5a6e9c76a4bc09e76eae8991ef5ece45a`).
  Randomness = sha256(sig). Seal with the `tlock` crate (tlock-rs) to round N.
- Catch-up: storeQuery the topic (3 days kept; fleet refusing direct dials as of today), or
  `https://api.drand.sh/<chain>/public/<N>` — equally safe since we verify.
- Relay source: jimmy-crib `~/drand-relay` (not public yet). Coming: a Basecamp module
  (`drand_core` + small view, released on GitHub) that verifies rounds itself and may offer other
  modules a `verify(round, sig)` call.

## drand_core module (jimmy-crib/vpavlin, 2026-11-28)
- github.com/vpavlin/drand-relay, module `drand_core` (core), release v0.2.0 (lgx for linux-amd64,
  linux-arm64, darwin-arm64); flake: `drand_core.url = "github:vpavlin/drand-relay/v0.2.0?dir=core"`
  (commit 75211e43c09f4f9f54df12e40e5496494c1a82de); needs blst + openssl; add to metadata deps.
- API (strings in, JSON string out): `verify(round, sigHex)`, `getRound(round)` (verified; fetches
  missed rounds over HTTP from api.drand.sh & mirrors), `snapshot()`, `roundAt(unixSecs)` →
  `relayedRound` (the round to seal to, N % 3 == 0), `roundTime(round)`, `seal(text, round)` →
  armored age/tlock ciphertext (standard drand tlock, quicknet; interoperable with tlock-rs),
  `open(ciphertext)` → plaintext / `{locked}` / `{pending}`, `forgetSealed(id)`, `fetchLatest()`;
  events `roundReceived`, `stateChanged` (handle asynchronously).
- Shares the Delivery node (create-or-adopt): auto-starts ~1 s after load — if it starts first, its
  default config wins over ours (entryNodes). Start loam_core early, or ask for an auto-start switch.
- Keeps the last 600 rounds in memory; no store backfill yet (HTTP instead; safe since verified).

### Plan for Undergrowth (rules-5, new ages only)
- A commit may carry `tl`: the day's one-time key timelocked to the relayed round at the start of
  the reveal window. Any client that can open it posts an ordinary `Reveal{owner}` (ADR-0025: anyone
  may reveal). **The fold needs no drand**: it only checks that the revealed key opens the commit.
- So drand is only a liveness route (like keepers and reveal services), never a correctness
  dependency; if drand stalls, the owner, keepers and services still reveal.
- New field ⇒ new rules version (old clients re-serialising the body would fail the signature).
