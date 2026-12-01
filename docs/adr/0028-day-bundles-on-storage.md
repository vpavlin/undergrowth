# ADR-0028: Day bundles on Logos Storage

- **Status:** Accepted (implemented; off by default since 2026-11-28 — UNDERGROWTH_STORAGE=1 turns it on)
- **Date:** 2026-11-27
- **Refines:** ADR-0018 §6 (storage for catch-up and the archive), ADR-0026 (bearers)

## Context
The world log lives on the test-flight file server, entry by entry. A new player, a new device, or
anyone whose server is down has no history. Logos Storage stores files by content (CID) and lets
anyone who knows the CID fetch it from whoever holds it — but its fetches are best effort (NAT,
the manifest-without-data bug, dropped events), so it must never be on the play path.

## Decision
- **One bundle per day, identical on every client.** After day *d* is folded, each client builds
  the same file: the entries from the hub log that fall in day *d*'s span (slots from the end of
  day *d−1*'s reveal window to the end of day *d*'s), sorted by (slot, signature), plus the world
  id, the day and the state root after it, serialised canonically, under a fixed file name
  `undergrowth-<world id 16 hex>-day-<d>.json`. Same bytes + same name + same chunk size ⇒ the same
  CID everywhere: every client that uploads it is a holder, with no coordination.
- **Announced, not trusted.** A client that uploaded a bundle posts a signed
  `Bundle { day, cid, root }` entry (to the hub and over Delivery) — only while fewer than three
  announcements for that day exist, so the log doesn't grow with the table. A reader uses the CID
  announced by the most distinct players, fetches it, checks every entry's signature and that the
  folded root matches the announced root. Not part of the fold (like talk).
- **Used for catch-up without the server:** when the hub can't be read and there's no local copy,
  the client fetches the day bundles it hears about and folds them. With the hub up, nothing
  changes. The archive at the age's end is the same idea for the whole log (incl. disclosures).
- **Three tiers of history.** (1) Delivery's store, walked from the age's start by our own
  `storeQuery` loop in ≤24 h windows (loam_core doesn't catch up topics joined late; the
  logos.test store keeps 3 days); (2) day bundles on Storage for anything older and for the
  archive; (3) the hub log while it lives. Each announcement lists the CIDs of all earlier days,
  so hearing one recent announcement is enough.
- **Storage is optional.** If `storage_module` isn't there or a transfer fails, the game plays on;
  uploads and fetches run in the background with timeouts and never block a click.

## Consequences
- The file server stops being the only place history lives; LEZ (ADR-0018) later replaces it as
  the clock.
- Until LEZ, slots in a bundle are only as trustworthy as the hub that stamped them and the players
  who announce the same CID.
- On Basecamp 0.3 the host owns the Storage node; we adopt it, never reconfigure it.
- 2026-11-28: off by default from 0.7.5 (`UNDERGROWTH_STORAGE=1` enables it) until catch-up is
  tested live — while the world server is up nothing reads the bundles.
