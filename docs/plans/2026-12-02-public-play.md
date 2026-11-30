# Playing with other people — what's needed by Wednesday 2026-12-02

Goal (the owner, 2026-11-30): a proper release and a first age with people outside our machines,
partially centralized if it has to be. Checked today, not yet acted on.

## Blocker found 2026-11-30 afternoon: Delivery has no peers
Testing pairing between two Basecamps on proteus: both Delivery nodes end with
`totalConnections=0/150, notConnectedPeers=12` — they know the fleet nodes, connect to none. Basecamp
0.4.0-rc.3 shows the same (and its RLN module crashed, signal 4). The fleet's :30303 ports accept
TCP, so the network isn't down; the node log says `Cluster id was provided alongside a network
conf: used=2 discarded=3` (logos.dev preset, cluster forced to 2) — likely a cluster/preset mismatch
between loam_core's start config and today's fleet. Earlier "Delivery: connected" in our UI only
meant "node started". Until this is fixed: no talk/seal gossip, no pairing, no drand relay (seals
still work via the hub; timelocked reveals need the relay) — **a hub-only Wednesday is possible;
pairing and timelock are not.** Needs whoever owns loam_core / knows the current fleet.

## Where we stand
| Piece | Today | For public play |
|---|---|---|
| Rules, engine, view | 0.7.7 (rules-5); 0.7.8 ready to build (timelock fix, map, talk search, pairing) | release **0.8.0** |
| World log | `files.pi5.office.mesh` / ug-hub on the mesh | **ug-hub on a public host** with TLS — the one central piece |
| Talk, seals between peers | Delivery via loam_core, logos.test fleet | fleet answers again (all 3 regions' :30303 open today) — confirm end to end from outside |
| Timelocked seals | drand relay on Delivery, verified on the dev rig today | works where Delivery works; keepers are the fallback |
| Distribution | lan03 catalog (mesh only, self-signed TLS) | **our own public catalog repo** on GitHub releases |
| Platforms | undergrowth_core linux-amd64 only | + **linux-arm64**, **darwin-arm64** (loam_core and drand_core already ship all three) |
| Signing | unsigned ("not signed" warning in 0.4) | publisher DID — waiting on the owner's choice |
| Identity | one per device | pairing (ADR-0036), also the backup story |
| Basecamp | tested on 0.4.0-rc.3 (Linux x86_64, AppImage) | players use the public 0.4 release |

## The central piece, and how central
- **ug-hub** keeps the log and its clock (it decides the windows). It can't forge or alter entries
  (everything is signed and folded by every client); it can refuse or delay writes and it can go
  down. Delivery carries the same entries, so talk and seals keep flowing while it's down; the
  archive is always public.
- **Host:** the owner's VPS (careful — it runs a delivery node; ug-hub is one small binary + a
  folder, behind Caddy for TLS) or a fresh small VM. **DNS:** `undergrowth.vpavlin.xyz` doesn't
  resolve yet — needs a record (and a cert, Caddy does it).
- **Later (not Wednesday):** Storage bundles (ADR-0028, off by default) and the LEZ log remove it.

## Distribution: our own catalog
A Basecamp repository is two JSON files: a descriptor (`name`, `indexUrl`, `trustedSigners`) and an
`index.json` of packages (url, size, sha256, manifest), as logos-modules-release does with GitHub
release assets. Ours: in `vpavlin/undergrowth` (public, no releases yet):
- release assets: `undergrowth`, `undergrowth_core`, `loam_core`, `drand_core` lgx files;
- `index.json` as a release asset, `logos-repo.json` in the repo;
- players: Basecamp → add repository → URL → install **Undergrowth** (dependencies come with it).
- Ask jimmy-crib/publisher whether their publishing tool writes this format to GitHub (it does it
  for lan03) — otherwise a small script generates `index.json` from the lgx files.

## Platforms
- **linux-arm64:** build undergrowth_core on the pi5 (aarch64) or cross-compile. The QML module has
  no native code.
- **darwin-arm64** (most people we'd invite are on Macs): needs a Mac builder — whoever builds
  loam_core/drand_core for darwin already has one. Without it, Wednesday is Linux-only.
- Windows: Basecamp ships it; none of our dependency modules do. Not for Wednesday.

## The first public age
- Invite-gated (ug-hub invites; the owner hands out codes), ~10–20 people + bots, rules-5.
- Day length: 1 h days over an evening, or 24 h days over a week+ (the real thing). Proposal:
  a short evening age first (30 × 10 min? too fast for newcomers — 12 × 30 min), then a 24 h age.
- Hold days 8, table scale on; succession on (the winners vote the next age).
- In-game docs (CODEX → QUICK/GUIDE/RULES) are the onboarding; a one-page "how to join" on the
  repo README / website.

## Checklist
**Owner**
- [ ] host for ug-hub (VPS or new VM) and a DNS record for `undergrowth.vpavlin.xyz`
- [ ] signing identity (one publisher DID for vpavlin) → `trustedSigners`
- [ ] who builds darwin-arm64 (ask whoever builds loam_core for Mac)
- [ ] the invite list; age length

**Me (Tuesday)**
- [ ] 0.8.0: pairing tested between two Basecamps, timelock fix, version bump, embed-docs,
      lgx-portable for both modules; linux-arm64 build
- [ ] catalog: `logos-repo.json` + `index.json` generator; dry run against a local folder
- [ ] ug-hub deploy: systemd unit + Caddy config + invite commands (a script the owner runs, or I run
      with permission)
- [ ] smoke test from **outside the mesh**: fresh Basecamp 0.4 AppImage, add repo, install, pair,
      join a test age on the public hub, seal, reveal by timelock
- [ ] "how to join" page

**Wednesday**
- [ ] create the age on the hub, invites out, play

## Risks
- Delivery fleet stability (it was down for days); without it seals still go via the hub, talk
  only via the hub's log — everything still works, slower.
- Mac build availability.
- An unsigned or newly signed package warning scaring people off — signing helps.
- The hub's clock and availability: one VM; keep the log folder backed up.
