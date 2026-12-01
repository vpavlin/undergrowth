# ADR-0031: Reveal services — a trusted keeper for players who can't stay online

- **Status:** Accepted (implemented; released in 0.7.5)
- **Date:** 2026-11-28
- **Refines:** ADR-0025 (keepers)

## Context
Commit–reveal needs each seal revealed in the next reveal window. Keepers (ADR-0025) let allies
reveal for you, but a solo player — or one with an hour of internet a day — has nobody. Timelock
encryption to a public beacon (drand) would remove trust entirely, but makes every player depend
on an outside network; a beacon of our own on LEZ is a project of its own.

## Decision
- An age may list **reveal services** (`AgeConfig.reveal_services: [{name, key, enc}]`).
  A service is an always-on client with its own identity; `enc` is a fixed X25519 key
  (`service_enc_key(identity)`), not per age, because the age config can't contain a key derived
  from its own hash.
- A player who opts in adds the service as a **keeper**: their client attaches a copy of the day's
  one-time key encrypted to the service. The service reveals it in the reveal window (anyone may
  reveal, ADR-0025). `ug-sim tf reveal-service --world W --id KEY` runs one; `tf service-key` prints
  the entry for an age config.
- **Trust is explicit:** the service could read a player's orders before the deadline. The UI says
  so and the service is off by default. It is not a player, so no broken-seal penalties apply; if
  it fails to reveal, the Chronicle names it ("The reveal service X did not reveal Y's seal").
- **Permissionless to run, chosen per age:** anyone can run a service; the age's publisher (later:
  the succession rule, ADR-0030) decides which ones an age lists.

## Later
- Timelocked copies (to drand, or to a beacon run by Logos nodes on LEZ) so that a service — or
  any online player — can reveal without being able to read early.
- On LEZ the service pays the reveal's fee; a seal could prepay its reveal.
