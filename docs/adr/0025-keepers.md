# ADR-0025: Keepers — allies who reveal for you, and the broken seal

- **Status:** Accepted
- **Date:** 2026-11-27
- **Applies from:** rules-2 (age 3 onward)

## Context
Commit–reveal needs the one-time key published after the deadline, so something holding it must be online in the reveal window. Being online every day makes the game hard to play. Trustless timed reveal exists but has costs: time-lock puzzles (sequential work; fast machines unlock early, so large margins), threshold timelock networks (an external dependency), validator threshold decryption (not available on Logos today). Players already form alliances; letting allies reveal for you is natural.

## Decision
- **Encryption keys.** Each player gets an X25519 key, derived from their identity secret, registered in their `Join` (`enc`).
- **Keepers.** A player chooses keepers (other players). When sealing, the client attaches, for each keeper, the day's one-time key encrypted to that keeper (static X25519 DH; the copy key is derived from the shared secret and the commit's ciphertext, so every copy is unique even if the same orders are sealed twice). The commit lists the keepers publicly.
- **Anyone may reveal.** A `Reveal` may name an `owner`; it counts if the key opens the owner's commit and matches its digest. Keepers' clients reveal automatically for their wards. One online keeper is enough.
- **Unopenable.** If a keeper's copy cannot be opened, their client posts `Unopenable{owner, day}` in the window — public blame shifts to the owner; no penalty for the keeper.
- **Broken seal (provable).** At the fold of day *d*, for a commit that was never revealed: every keeper who was **active in that reveal window** (posted any valid entry in it) and did not post `Unopenable` for it **broke the seal**: public Chronicle entry, −25% trust, a betrayal mark, and any active pact with the ward is broken (bond forfeited). Keepers who were absent are not penalised ("nobody kept X's seal").
- **Not provable:** a keeper decrypting early. Choose keepers you trust; the damage is one day of insight.
- **Compatibility.** New fields are omitted when empty so existing entries keep their signatures; the new rules only apply to ages with `rules >= rules-2`.

## Consequences
- One online friend keeps your day alive; betrayal by neglect becomes a visible, punishable act — and a story.
- Framing by attaching a junk copy is defended in practice by `Unopenable`, not cryptographically (verifiable encryption would close it; later).
- Also in rules-2: a region never has two open issues needing the same focus.
