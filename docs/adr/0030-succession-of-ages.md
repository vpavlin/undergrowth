# ADR-0030: Succession of ages — nobody starts the next age; catalogues on Logos Storage

- **Status:** Accepted (implemented 2026-11-28, except catalogues on Storage and human Concord votes)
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

## Implementation (2026-11-28)
- `AgeConfig.succession = {number, name, break_secs}` (omitted when absent; old ages unchanged).
  `tf age-new --succession BREAK_SECS` (600 s … 7 days; spec key `succession`).
- The age ends at the fold of its last day (the Accord can end it early). Votes are `Vote{amend}`
  entries in the ended age's log, from the Accord's authors who are players (bots don't vote),
  in the **first half of the break**; each voter's latest vote counts; a value wins if more than
  half of the voters chose it. Menu (`succession::AMENDMENTS`): days, day_secs, reveal_secs,
  regions, npcs, concord_pm (the table-scale reference — how hard the Concord is), break_secs,
  continue (0 ends the chain).
- Without a winning `concord_pm` vote: an Accord tightens the next age (×0.9), a Concord win eases
  it (×1.15), clamped 500–8000 — only for ages with table scaling.
- Next config: a copy of this one with seed = first 8 bytes of the final state root, start =
  end + break, name "<chain> · Age n+1", amendments applied. It lives next to this age in
  `w-<first 16 hex of its world id>`; `ug-hub` accepts a PUT of that age.json from anyone, but only
  if it equals the successor it computes itself from the previous age's log, after votes close.
- Clients: `tf vote --set days=30,regions=6`, `tf next` (publishes if needed, prints the address);
  Basecamp shows a NEXT panel at the end of an age (vote fields for authors, GO TO THE NEXT AGE).
- Not yet: issue catalogues by Storage CID; votes by human Concord players (ADR-0008).
