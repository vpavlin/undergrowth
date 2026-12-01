# ADR-0034: Timelocked seals through drand (rules-5)

- **Status:** Accepted (implemented; Basecamp only — the CLI doesn't attach timelocks; seals no longer block on drand since 0.8.0; needs a working Delivery for rounds)
- **Date:** 2026-11-28
- **Refines:** ADR-0025 (keepers), ADR-0031 (reveal services)

## Context
A seal must be revealed in the next reveal window. Keepers and reveal services can do it for an
absent player, but each could read the orders early. A timelock opens at a time instead of for a
person. The owner chose drand quicknet as the first source, relayed over Logos Delivery by
jimmy-crib/vpavlin's relay and verified by their `drand_core` module (BLS, quicknet key); missed
rounds are fetched over HTTP and verified the same way (`docs/research/timelock-network.md`).

## Decision
- **rules-5:** a `Commit` may carry `tl`: the day's one-time key timelocked (standard drand tlock)
  to the first relayed round (N % 3 == 0) at or after the start of the reveal window.
- **Anyone may reveal** (ADR-0025): from a third of the way into the reveal window, plus a stagger
  derived from (revealer, owner), any client that can open a still-unrevealed `tl` posts an
  ordinary `Reveal{owner}`. Owners and keepers act first; few duplicates.
- **The fold never touches drand.** It only checks that the revealed key opens the commit, as
  before. drand is a liveness route like keepers and services: if it stalls, those still work.
- Basecamp: `drand_core` (github.com/vpavlin/drand-relay v0.2.1 (portable blst; v0.2.0 crashed on pre-Broadwell CPUs)) is a module dependency; the core
  calls `seal`/`open` from one background thread with timeouts; the round is computed locally from
  quicknet's schedule. `UNDERGROWTH_NO_DRAND=1` disables it.

## Consequences
- Players can seal and close Basecamp; nobody — not the relay, not a service — can read orders
  before the reveal window (unless drand's threshold of operators colludes).
- A dependency on drand (League of Entropy) for this convenience only; the planned own beacon on
  Logos could replace the source without changing the rules (the field is a standard tlock).
- New field ⇒ new rules version: older clients would drop it when checking the signature.
- The CLI can attach timelocks later with the `tlock` crate (same format).
