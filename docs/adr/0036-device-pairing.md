# ADR-0036: One identity on several devices — pairing over Delivery

- **Status:** Accepted
- **Date:** 2026-11-30
- **Context from:** the owner wants to play from a tablet as the same player as on the laptop;
  research in docs/research/identity-across-devices.md

## Context
A player is one 32-byte secret kept by the core. Basecamp offers no way to share an app key across
devices today: the Keycard module no longer derives per-app keys, and the wallet manager's
`data_key` is random per device. Players are assumed to have an RLN membership, so Logos Delivery
works for them.

## Decision
- **Pair two devices over Delivery.** The device that plays shows a code (`4821-amber-moss-kiln`:
  a meeting number and three of 256 words); the new device types it. They meet on
  `/undergrowth/1/pair-<hash of the number>/json` and run **SPAKE2** keyed by the code. Then the
  giver sends the identity secret, the open world's session and saved sessions, sealed
  (ChaCha20-Poly1305) under the agreed key. Protocol: `engine/src/pair.rs`.
- A wrong code gets nothing and is told; three wrong codes end the session; a code lasts 10
  minutes. A listener on the topic learns nothing it could test guesses against.
- The new device's previous key and sessions are moved aside (`*-before-pairing-<time>`), never
  deleted.
- UI: **⇄ DEVICES** in the side bar (both sides) and **⇄ PLAY AS YOU DO THERE** on the start page.

## Consequences
- Both devices hold the key. Each keeps its own seal keys: a seal made on one device after pairing
  is revealed by that device (or by anyone, in timelocked ages). Next step: sync seal keys, read
  marks and pending orders between paired devices on a private topic keyed by the identity.
- Later, if Basecamp's wallet manager offers a per-module key derived from the seed, "use my Logos
  wallet" can replace pairing for Keycard/seed users.
