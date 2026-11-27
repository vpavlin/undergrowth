# ADR-0026: Bearers — the hub becomes one of several; Delivery carries talk, whispers and gossip

- **Status:** Accepted
- **Date:** 2026-11-27
- **Refines:** ADR-0018 (no central points), ADR-0023 (test flights on a file server)

## Context
Test flights run on one HTTP file server: it stores the log and its file times are the clock.
If it is down, nobody can talk, seal or reveal. The agreed path away from it is Delivery for
communication, then Storage for snapshots, then LEZ for seal/reveal (the clock). Until LEZ,
something must still decide *when* an entry was made — sender clocks are claims, and the
commit/reveal windows are what keep the game fair.

## Decision
- **An entry is the same signed object on every bearer.** A client publishes each entry it
  writes to every bearer it has and merges what it receives from all of them, deduplicated by
  signature. Bearers today: the hub log (HTTP, which also timestamps) and Logos Delivery.
- **Delivery** (through the shared `loam_core` transport on Basecamp, plain relay): one public
  content topic per world, `/undergrowth/1/w-<first 16 hex of world id>/json`. Each message is one
  signed entry as JSON.
- **What Delivery is authoritative for:** entries that are not part of the fold — table talk
  (`Say`) and private messages (`Whisper`). They work with the hub down. Their time is the
  receiver's first-seen time (display only).
- **What it is not (yet):** fold entries (Join, Commit, Reveal, Unopenable) still count only once
  they are in the timestamped log. A client that hears one over Delivery that the log lacks
  **relays it to the log** (signatures make that safe), so a player who can reach peers but not
  the hub still gets their seal in. LEZ replaces the timestamping log later (ADR-0018 §1–3).
- **Private messages and groups (rules-2):** `Whisper{to: [keys], cipher, wraps}` — the text is
  encrypted once under a fresh key, which is wrapped for each recipient and for the sender
  (static X25519 DH, bound to the ciphertext). Up to 12 recipients, so a group is just a
  message to several players; conversations are the sets of people in them. Recipients are
  visible; contents are not. In rules-1 ages addressed messages stay public as before.
- **Encryption keys are per age:** derived from the identity secret *and the world id*, so a
  player's key for one age says nothing about another.
- **Private talk opens with the archive:** when the age ends each client publishes its enc
  secret for that age (`Disclose{enc}`, checked against the player's Join), and anyone can read
  every private message that player was in — in keeping with the open archive (ADR-0016).
  The Talk page says so up front: for anything that must never be public, use another channel.
- **Notifications:** unread talk, `@Name` mentions (any 3+ letter word of a community's name)
  and private messages show as badges on TALK and a SPORE notice; pact offers to you badge
  DIPLOMACY.
- **Budget:** a player sends a handful of messages per game day (seal, reveal, talk), far under
  RLN's 100 per 10 minutes; no catch-up is broadcast — late joiners read the hub log (and, later,
  Storage snapshots).

## Consequences
- With the hub down, the table can still talk and plan; days stop advancing until it returns
  (or until LEZ). With Delivery down, the game runs on the hub alone, as today.
- CLI players (no Delivery) still see talk and whispers because clients post them to the hub too.
- A new entry type in rules-2 ages only; age-2 is unaffected.
