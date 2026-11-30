# One identity on several devices (research, 2026-11-30)

**Question (the owner):** I play on my laptop and want the *same* Undergrowth identity on my tablet
— not a fresh one. How do I move or sync it, obviously, from the UI? Options floated: Keycard,
deriving per device, transferring keys, a Basecamp key store.

## What an identity is today
- **One 32-byte secret** (`identity.json` in the core's data dir, 0600). Everything else is derived
  from it: the Ed25519 signing key (the player id), and per world the X25519 key for private talk
  (`protocol::enc_key(identity, world_id)`). Move the secret and you have moved the player — name,
  pacts, private talk, score.
- **Per-device state** (`net.json`), small and mostly re-derivable from the log:
  - `keys`: the one-time key of each day's commit — needed to reveal. Random per seal, so **only
    the device that sealed can reveal** (unless a keeper holds a copy, or the age is rules-5:
    timelocked, anyone reveals).
  - `pending`/`sealed` (unsent and sealed orders), `read_slot` (unread marks), `invite`,
    `revealed`, bundle bookkeeping.

So "sync" is really two things: **move the secret once**, and **make two live devices not trip over
each other's seals**.

## What Basecamp offers (checked against the 0.4 modules and logos-co repos, 2026-11-30)
| Piece | What it does | Usable for a shared game identity? |
|---|---|---|
| `keycard` in 0.4.0-rc.3 | had `requestAuth(domain)` + `deriveKey(domain)` (a per-app key from the card) | **Gone upstream.** `logos-keycard-module` is now a signer behind `logos.signer/1`; keys stay on the card |
| `logos.signer/1` (keystore, Keycard, hardware wallets) | signs hashes/transactions for EVM and Bitcoin accounts (secp256k1) | Not as-is: our entries are Ed25519, signed every few seconds; a PIN per entry is unplayable |
| `logos.wallets/1` → `data_key(seed, scope)` | a 32-byte key per module per wallet, for encrypting a module's data | **Not across devices:** "the seed key is random, one per seed" (signer-manager specs) and only *wrapped* under the seed's unlock key. Same Keycard on two devices → two different data keys. Good for **encrypting our secret at rest** on one device |
| `accounts_module` | mnemonics, keystores (go-wallet-sdk) | No app-scoped derivation |

**Gap worth raising with the Basecamp team:** a deterministic, per-module **app key** derived from
the wallet seed (e.g. `HKDF(key at m/1280263247'/<app>', module ‖ scope)`, never signing-capable),
so that every device holding the same wallet — Keycard, Shell, imported phrase — gets the same app
identity. That is exactly the old `deriveKey(domain)`, behind the wallet manager's unlock and
caller identity. With it, "use my Logos wallet" *is* the sync: nothing to transfer.

## Options
### A. Move it: export / import (works today, every platform)
- **SETTINGS → THIS IDENTITY → MOVE TO ANOTHER DEVICE** shows a **backup code**: the secret
  encrypted under a passphrase the person picks (Argon2id + XChaCha20-Poly1305), as text and as
  a QR. The other device: **START → I ALREADY PLAY → paste/scan + passphrase**.
- Also the backup story: a lost laptop loses the player today.
- Risk: a leaked code + weak passphrase = stolen player. Mitigate with a strong-passphrase meter and
  the code shown only on demand.

### B. Pair two devices (the "just pair them" experience)
- New device: **I ALREADY PLAY → PAIR**. It shows a short code (e.g. `7-lumen-fern-oak`) and a QR.
- Laptop: **PAIR A DEVICE**, type the code (or scan). The two run a **PAKE** (SPAKE2) over a
  Delivery content topic derived from the code's first word; the code's secret never travels, a
  wrong code fails once and burns it, and an eavesdropper on Delivery learns nothing. The laptop
  then sends the identity secret, `net.json` and the invite, encrypted under the PAKE key; both
  show the same 4-word check ("both screens say *amber-moss-tide-kiln*?").
- Same machinery as magic-wormhole; Delivery is already in the core, so no server.
- Also usable later for **continuous sync** of `net.json` (pending orders, read marks) between
  paired devices over a private topic keyed by the identity.

### C. Keycard / Logos wallet derivation (the "nothing to move" end state)
- Not possible with today's modules (see the table). Needs the app-key feature above.
- Even then a choice for the person: a card-derived identity dies with the card's seed unless the
  seed is backed up — which a Keycard user already does.
- Signing every entry on the card stays out of reach; the card would only *derive* the secret once
  per session (one PIN), then the core signs in memory as now.

### D. Keep it in the Basecamp keystore (at rest only)
- `data_key(seed, "identity")` to encrypt `identity.json` while a wallet is unlocked: protects the
  secret on disk, doesn't sync. A nice hardening step after A/B, optional (needs a wallet).

## Two devices playing at once
Moving the secret is easy; *using* both needs three small fixes:
1. **Reveal from any device.** Derive the one-time seal key from the identity instead of at random:
   `key = HKDF(identity, "ug/seal" ‖ world ‖ day ‖ n)`, with `n` the seal's number that day. The
   other device tries `n = 0, 1, 2…` against the commit's cipher until it opens (AEAD tells it). No
   rules change; works for every age. (rules-5 ages already let anyone reveal once the round passes.)
2. **Last seal wins** — already the rule; the UI should say "sealed from your other device 4 min
   ago" when the latest commit isn't one this device made (it can open it by 1.).
3. **Pending orders** are per device until B's continuous sync exists; say so in the UI.

## ARM / the tablet
- Basecamp 0.4.0-rc.3 ships **Linux aarch64** (AppImage), macOS aarch64, Linux and Windows x86_64 —
  **no Android or iPadOS**. A tablet works if it runs Linux (or a Linux environment that can run the
  AppImage). Which tablet is it?
- Our packages are `linux-amd64` only. Needed: a **`linux-arm64` lgx variant** for `undergrowth_core`
  (Rust, cross-compile or build on the pi5, which is aarch64) and `undergrowth` (QML, no native code).
  `drand_core` and `loam_core` must also ship arm64 (drand_core does). Later: `darwin-arm64`.

## Recommendation (staged)
1. **Now:** A (backup code + passphrase, obvious buttons) + seal keys derived from the identity
   (reveal from any device) + the linux-arm64 build. Small, no protocol change, also fixes "lost
   laptop = lost player".
2. **Next:** B (pairing over Delivery with a short code) as the default way; A stays as the backup.
3. **Ask Basecamp** for the per-module app key in `logos.wallets/1`; when it exists, offer
   "use my Logos wallet" (C) and keep the secret encrypted at rest with `data_key` (D).

Sources: `logos-keycard-module` README + docs/specs.md; `logos-signer-interface` `wallets.lidl`,
docs/wallets.md, src/unlock.rs; `logos-signer-manager-module` docs/specs.md ("the seed key is
random, one per seed"); Basecamp 0.4.0-rc.3 release assets; the rc.3 `keycard.lidl`.
