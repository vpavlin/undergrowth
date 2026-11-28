# ADR-0030: Succession of ages — nobody starts the next age; catalogues on Logos Storage

- **Status:** Proposed
- **Date:** 2026-11-28
- **Refines:** ADR-0023 (one world per age), ADR-0024 (issues as content), ADR-0009

## Context
Publishing an age's config is the one privileged act (ADR-0023), and so far the developer does it.
The design says the Accord's authors shape the next age, but not how — nor what happens when the
Concord wins. A permissionless game needs ages to follow each other without anyone in charge.

## Decision
- **A succession rule, set in the first age.** When an age ends, every client computes the next
  age's config deterministically from the final world:
  - start = the end of this age + a fixed break (one day: the archive opens, votes are cast);
  - seed = the final state root (nobody picks the map);
  - everything else carried over unless amended.
  The next world id is the hash of that config, so every client finds the same next world. On LEZ
  anyone may create its age account (its address binds world and timing, ADR-0029), so the first
  caller only pays.
- **Who amends:**
  - **Accord ratified:** its authors vote during the break (signed `Vote` entries; majority) on a
    fixed menu of amendments — regions, day length, Concord strength, the issue catalogue, listed
    reveal services, and the succession rule itself.
  - **Concord holds:** human Concord players (ADR-0008), if any, vote on the same menu. Without
    them the game adjusts itself by a fixed rule (a lost age eases the next slightly, a won age
    tightens it), keeping ages near a fair chance (balance data: `docs/plans/2026-11-28-…`).
- **Issue catalogues on Logos Storage:** the config carries `catalog_cid` + its sha256 instead of
  the inline catalogue; clients fetch it from Storage (or any player who has it) and check the
  hash. Anyone can author and propose a catalogue; amending the issues = voting for a new CID.
- **Quiet tables:** if nobody votes, the carry-over applies; if nobody plays, the next age still
  starts on schedule.
- **Forks are just other worlds:** a client follows the chain from its built-in first age; a
  competing "age 4" published by someone else is simply a different world id.
