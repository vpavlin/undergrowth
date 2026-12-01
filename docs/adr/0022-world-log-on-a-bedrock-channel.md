# ADR-0022: The world log is a Bedrock channel; every client folds it

- **Status:** Superseded by ADR-0029 (a LEZ program instead of a Bedrock channel); its protocol — signed entries, slot windows, client fold — is what the test flight runs
- **Date:** 2026-11-26
- **Refines:** ADR-0018 (replaces "a LEZ program per world" with a Bedrock channel)

## Context
ADR-0018 needs, without any central party, (1) a shared clock, (2) agreement on exactly which orders count for each day, (3) data availability. Peer-witnessing over Delivery always needs agreement on the witnesses themselves; only a chain closes that loop. A custom LEZ program would work but LEZ is in flux (two incompatible `lez_core` lines, a recent testnet reset) and requires zkVM builds. Bedrock L1 already has **channels**: ordered, append-only logs of inscriptions written by a set of accredited keys taking round-robin turns (built for rollup sequencers) — see `docs/research/logos-apis-for-networked-play.md`.

## Decision
- **One world = one Bedrock channel.** The founding `ChannelConfigOp` accredits every founding player's Ed25519 key. New players join by a reconfiguration signed by `configuration_threshold` existing players.
- **Every entry is signed by its author** (player key) inside the inscription. Whoever holds the posting turn may inscribe anyone's entries (relay); authenticity comes from the author's signature, ordering from the chain. A turn-holder who censors is skipped when the round-robin moves on (`posting_timeout`).
- **Days are slot windows:** day *d* = `[start + d·L, start + (d+1)·L)`; its first `R` slots are the reveal window for day *d−1*, the rest the order window for day *d*. The slot of the block that included an entry decides its window.
- **Entries:** `Commit{day, ciphertext, digest}` and `Reveal{day, key}` (later: anonymous acts, state-root attestations, archive openings). Orders are encrypted with a one-time key; the reveal is that key.
- **Fold:** every client reads the channel, verifies signatures and windows, decrypts revealed bundles and runs the engine. NPC communities (bots) are allowed: their orders are computed deterministically from state, identically on every client.
- **Randomness:** the hash of the last block of the order window (unknown when orders were committed).
- **Delivery** stays for chat and early propagation; **Storage** for snapshots and the archive. Neither is needed for correctness.
- The protocol is implemented against an abstract ordered log, so it is testable with a local log now; the Bedrock channel is one backend.

## Consequences
- No custom on-chain program, no zkVM requirement, no dependency on LEZ versions.
- Every player runs a Bedrock node (via `blockchain_module`) and needs funds for inscription fees — to be measured.
- Open questions in the research note (slot duration, inscription size, fees, building txs from our Rust core).
