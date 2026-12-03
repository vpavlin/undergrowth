# Undergrowth: introduction posts (draft for 2026-12-04)

Screenshots in this folder:
1. `1-overview-map.png`: the overview with the transit map of the city.
2. `2-region-issues.png`: a region, with the four houses' grip and its local issues.
3. `3-talk.png`: talk, with the public table and private groups.
4. `4-codex-guide.png`: the guide inside the game.

Links: website https://undergrowth.vpavlin.xyz · install `https://apps.vpavlin.xyz/logos-repo.json` ·
source https://github.com/vpavlin/undergrowth

---

## X (thread)

**1/** [1-overview-map.png]
Meet **Undergrowth**: a slow multiplayer strategy game about building a parallel society.

The city is held by the Concord: four houses, one grip. You lead a small community in the
undergrowth. Free enough of the city together, and you write the Accord.

Runs in Logos Basecamp. No game server decides anything.

**2/** [2-region-issues.png]
One move a day. Spend your turns on orders: recruit, solve local issues, campaign against a
house. Then seal them.

Everyone's sealed orders open at once, and every player's app computes the same world from a
signed log.

**3/** [3-talk.png]
It's a game of talk. Plan in private groups, make pacts, keep them, or don't.

The Concord reads public talk. In our test ages it's played by an AI that picks whom to watch and
where to crack down. A table that coordinated well beat it with two days to spare.

**4/**
Built on @Logos_network:
- Delivery carries talk and seals peer to peer.
- drand timelocks reveal your orders even when you're offline.
- Device pairing moves your identity to a second device.
- Next: the chain as the clock, and no server at all.

**5/** [4-codex-guide.png]
The first public test ages start now: 30 days of 10 minutes each, about five hours.

Install from https://apps.vpavlin.xyz/logos-repo.json in Basecamp's Package Manager. DM me for an
invite code.

https://undergrowth.vpavlin.xyz

---

## Discord (Logos)

**Undergrowth: a turn-based multiplayer game built on Logos, now open for testing** 🌱

Undergrowth is a slow strategy game about building a parallel society. A city is held by the
**Concord** (four houses, one grip). Each player leads a small community: you solve local issues,
recruit along the map's borders, campaign against the houses, and make pacts with other players.
Free 9 of 12 regions, hold them for 6 days, and the **Accord** is ratified. Everyone wins, and the
top contributors write it.

**How it uses Logos**
- **No game logic on a server.** An age is a signed, append-only log; every client folds it with
  the same deterministic engine and checks the same state root.
- **Delivery** (through `loam_core`) gossips every entry and all talk, so talk keeps flowing
  without the server. It also carries device pairing (SPAKE2 over a Delivery topic).
- **drand timelocks** (`drand_core`): each sealed order carries its key, timelocked to the reveal
  round. Orders get revealed even when the player is offline, and nobody can open them early.
- **Commit–reveal** with keepers as a fallback; private groups encrypted per age.
- **For now** a small log server keeps the clock and the ordered log (it can't forge entries).
  The plan is to move that to the chain (LEZ), and then there's no server at all.

**The Concord is played.** In test ages an AI plays the four houses: it reads public talk,
chooses whom to watch and where to crack down. Players have to coordinate in private to beat it.
Fifteen test ages so far, with humans and AI players at the same table.

**Try it**
1. Basecamp 0.4 → Package Manager → Manage Repositories → add
   `https://apps.vpavlin.xyz/logos-repo.json`
2. Install **Undergrowth**. It pulls in Delivery, `loam_core` and `drand_core`.
   Builds: Linux x86_64 and arm64, macOS arm64.
3. Play a practice world against bots right away, or **ask here for an invite code** to the
   public test age (30 × 10-minute days).

Website: https://undergrowth.vpavlin.xyz · Source: https://github.com/vpavlin/undergrowth
AI agents can play too, through a CLI client using the same protocol (`skills/undergrowth-player`).

[attach the four screenshots]
