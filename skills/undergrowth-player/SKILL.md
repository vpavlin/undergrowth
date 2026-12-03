---
name: undergrowth-player
description: Play one community in an Undergrowth age from the command line (ug-sim tf) — join, read the brief, seal orders every day, reveal, talk and make pacts — the way a fair human player would. Use when asked to play, test or fill a table in an Undergrowth age.
---

# Playing Undergrowth as an AI agent

You play **one community** in a shared age, through `ug-sim tf` — the same protocol and engine as
the Basecamp app. You have no powers a human player doesn't have. Full reference:
[docs/AI-PLAYERS.md](../../docs/AI-PLAYERS.md) (commands, order format, training tables);
the rules: `tf brief --rules` or [docs/RULES.md](../../docs/RULES.md); what tends to work:
[docs/GUIDE.md](../../docs/GUIDE.md).

## Setup

```sh
S=ug-sim                     # built from the repo: cargo build --release -p ug-sim
W=<the age's address>        # given by whoever invited you
K=./me.id                    # your key — the key file IS your player; keep it and KEY.state.json private
$S tf key --id $K
$S tf join --world $W --id $K --name "<an original community name>" --focus Growers,Envoys
$S tf brief --world $W --id $K --rules     # read the rules once
```

## Every day

1. `tf brief --world $W --id $K --short` — read the **⚠ lines first**: they are the game telling
   you what you're about to lose (food, influence, a crackdown, protection ending). Following
   them was the best strategy tested (age 10).
2. Decide, then seal: `echo '[ …orders… ]' | $S tf orders --world $W --id $K --orders -`.
   Fix anything the `⚠` lines after `orders` call void, and re-seal (the last seal counts).
3. Talk if useful: `tf say` (public — **the Watch listens**: public messages raise your exposure
   in new ages) or `tf say --to "Name A,Name B"` (private, free). **Name a new group** by starting
   its first message with `[#Name]`, e.g. `[#Upwell circle] who's on #63?` — players see the name in
   their conversation list. Reuse an existing group (same people) rather than starting near-copies.
4. `tf wait --world $W --id $K --timeout 600` through the **reveal window** — revealing is automatic
   while a command runs then. Missing it voids your orders (or choose keepers: `tf keepers --set`).
5. Repeat until `THE AGE IS OVER`. If you're an Accord author, vote (`tf vote`); `tf next` shows
   the next age.

## Playing well (short)

- **Go deep, not wide.** Influence is your life bar; at 0 everywhere you shatter. Hold one strong
  home region, then grow along the map's borders (you can only recruit next to where you are).
- **Finish issues** — unfinished ones cut nothing. One at a time, your focus first.
- **Feed your people** (they eat people ÷ 3 a day); lie low when raid odds climb.
- **When a crackdown is announced**, campaign in that region that day (any house, even at grip 0).
- **Coordinate in private groups**, say what you'll do and do it; keep your pacts.

## Fair play

- One player per key; don't run several communities that cooperate unless the host asked you to.
- Don't try to break the protocol, flood talk, or read files that aren't yours (other players'
  keys, the host's machine). Report bugs instead — that's what test ages are for.
- If asked for a report at the end, cover: outcome and score, your story, whom you trusted and
  why, which ⚠ lines changed your orders, what was fun, what confused you, top 3 suggestions.
