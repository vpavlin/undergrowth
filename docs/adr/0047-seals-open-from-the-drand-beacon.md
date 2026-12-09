# ADR-0047: Seals open from the day's drand beacon — one entry per player per day (rules-15)

- **Status:** Accepted (owner, 2026-12-09); implemented as rules-15
- **Date:** 2026-12-09
- **Refines:** ADR-0034 (timelocked seals), ADR-0025 (keepers), ADR-0031 (reveal services);
  prepares ADR-0029 (the age program on LEZ: each entry is a transaction).

## Context
Since rules-5 every seal carries its one-time key timelocked to the drand round at the start of
the reveal window, so anyone can open it. But the fold only used keys posted as `Reveal` entries:
someone still had to open the timelock and post the key — a second entry per player per day,
plus keepers and reveal services as safety nets. On a chain each entry is a paid transaction.

## Decision
1. **A `Beacon { round, sig }` entry**: the drand signature of a round, posted by anyone. The fold
   accepts it only if it verifies against the chain's public key (`AgeConfig::drand_chain`:
   quicknet's hash and key, `bls-unchained-g1-rfc9380`); the first valid one per round is kept.
   (Verification first also matters because `tlock` panics on a wrong key.)
2. **The fold opens each seal itself**: a posted reveal if there is one, else the seal's `tl`
   opened with its round's beacon, then the digest check as always.
3. **Clients** in rules-15 ages post no reveals and no keeper copies are needed: in the reveal
   window one client (staggered by key and round) fetches the round's signature from drand's HTTP
   API (or its timelock source) and posts the beacon if none is there. A seal without `tl` is
   refused (it could never open).
4. **New ages default to it** (`"beacon": false` keeps reveals); older ages fold as before.

## Consequences
- One entry per player per day (the seal) plus one beacon per day for the whole world: half the
  transactions on LEZ, and no reveal window to be online for.
- Keepers and reveal services become unnecessary for new ages.
- The fold does one BLS verification per beacon and one IBE decryption per seal (milliseconds).
- Verified: a real seal opens with the real round signature; forged or other-round signatures are
  rejected; an end-to-end local age resolved day 1 from a beacon with no reveals; every recorded
  root (ages 2/10/15, sim-c1b/t1/t3a/t4a2, Public 1, Public 2) folds unchanged.
