# ADR-0045: Mini-games — five-minute puzzles that earn a little, tied to what you built (proposal)

- **Status:** Proposed (exploration; nothing implemented)
- **Date:** 2026-12-09
- **Context from:** the owner (2026-12-09): "is there space for some kind of a mini game that gives you
  something… people want to come back and want some instant gratification… e.g. once the mesh is
  built in a region you connect the nodes, find the route from A to B… if you win you get extra
  turns for two days… it should be hard, you have to deserve it… visual, not just text"; Public 2
  feedback ("too complicated", players check in rarely, nothing to *do* between seals).

## Context

Undergrowth is slow on purpose: you seal a day and wait hours. A check-in is a few clicks and
text. Players who are not deep into the strategy have nothing to do, see, or get better at
between seals. We don't want to give up the slow game, but a short, visual, skill-based activity
can give a reason to come back that **earns** something small in the slow game.

**We already have the machinery: [vpavlin/gamekit](https://github.com/vpavlin/gamekit)** — the
Logos game SDK behind the Arcade (Grassroots, Skyway, Bubble). A gamekit game is a Basecamp core
(C++, deterministic integer rules) + a QML view; it seeds each game from public randomness,
**records every input and replays it** to check a result, builds its rules to a **WebAssembly
verifier** so anyone can check a game without trusting the player, and posts **leaderboards**
over Logos Delivery that every copy re-verifies by replay.

**The hard constraint:** there is no game server. Every client folds the same signed log. A
"I won" claim from a client can't be trusted. So a mini-game must produce a **result every client
can check** from public data. gamekit's record-and-replay gives exactly that, for **real-time
games too** (a racer, a falling-block game), not only puzzles: the record is the proof.

## Decision (proposed)

1. **Daily puzzles, unlocked by what's built.** Each commons and some issues unlock a puzzle in
   their region, themed on what it is:

   | unlocked by | puzzle | what you do | check |
   |---|---|---|---|
   | **Mesh** | *Route the mesh* | rotate link tiles so every node reaches the gateway, no loops (the pipe idea: a peer-to-peer network) | connected, acyclic |
   | **Ledger** | *Reconcile the books* | fill a grid of entries so every row and column matches its total; one forged entry must be found | sums, the forgery |
   | **Vault** | *Stack the storeroom* | crates fall into the cellar; pack them tight before it fills (the falling-block classic, in our own look) | replay |
   | Wardens' issues (safe routes) | *The courier's night* | plan a path across the district avoiding patrols that move in fixed patterns, turn by turn | replay the path against the patrols |
   | Growers' issues (gardens) | *The allotment* | place plants so no two of a kind touch and each row/column has its quota | adjacency, quotas |
   | Organisers' issues (door-knocking) | *Who's home* | a deduction grid from neighbours' clues (nonogram-like) | matches the clues |

   One puzzle **per region per day**, **the same for everyone** (seeded by the age, the day and the
   region). That makes it social: the region channel can compare notes and help each other.
2. **Hard, short, deserved.** 3–5 minutes for a good player; three difficulty steps (the reward
   grows with the step). Puzzles are generated with a known unique solution and a minimum depth.
3. **Rewards, small and capped:** at most **one reward per player per day**, chosen from:
   - **+1 turn for the next 2 days** (time is what the game is about), or
   - supplies / credit / knowledge (about one turn's worth), or
   - **for the region**: progress on an open issue there, or a day of tending for its services.
   The co-operative option is the one that fits the game best: your puzzle helps your neighbours.
   Rewards never stack past +2 turns a day.
4. **Mechanics, on gamekit:** each mini-game is a **gamekit game** (its own small core + view,
   usable on its own in the Arcade too — players who find it there find Undergrowth). Undergrowth
   passes it the day's seed as params (`sha256(age seed, day, region, kind)`, the same for everyone
   in the region) and opens it via a Basecamp intent. A win yields gamekit's record; the player
   puts it in a new order `Played { region, game, record }` (no turns). The **fold checks it by
   running the game's WASM verifier** (a pure-Rust interpreter such as `wasmi` keeps it
   deterministic) and grants the capped reward. New rules level for new ages. Open questions:
   record size in the log (gamekit's `claimBytes`; maybe a separate log entry), and gamekit's
   proof-of-work chunks (built for RLN claims — likely set to zero here).
5. **Start small:** one gamekit game (*Route the mesh* or *Stack the storeroom*) in the Arcade and
   in Undergrowth **practice worlds**, no rules change, to see whether people play it and come back
   for it. Only then the order, the WASM check in the fold, the reward and a public age.

## Consequences

- A reason to open the game daily that isn't reading; a visual, learnable skill; region channels
  get something to talk about.
- **Complexity:** each puzzle explains itself in one line and is optional, so it adds play, not
  rules to learn. The reward is the only thing that touches the main game.
- **Cheating:** a checkable puzzle can also be solved by a program. Rewards are capped and modest,
  and the game is co-operative, so a cheat mostly costs the cheater the fun. AI test players would
  solve them every day — balance tests must model the cap.
- **Work:** per game a gamekit game (Skyway is the template: rules, host, view, bot, verifier,
  `sdk/check-game.sh`); once: the intent hand-off, the `Played` order, a WASM verifier in the fold,
  the reward. Design of puzzle art should follow the tree icons (one visual language).
- Not decided: the reward mix; whether bots ever solve puzzles; a weekly harder puzzle with a
  bigger, shared reward for the region.
