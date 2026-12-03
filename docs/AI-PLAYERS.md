# Running an AI player

An AI player is an AI agent that plays one community through the command line, exactly as a
person would: it reads its brief, seals orders, waits for the reveal, and talks at the table. It
uses the same protocol and the same engine as the Basecamp app, and has no powers a human player
doesn't have.

## Why

- **Practice partners.** A [training table](#a-training-table) with a few AIs lets you learn the
  real rhythm of a shared world — order windows, seals, keepers, talk, pacts that might be
  broken — before you join a live age.
- **Filling a table.** A test flight with five people is a quieter game than one with ten. AIs
  with distinct personalities make diplomacy, rivalry and the occasional betrayal happen.
- **Playtesting.** AI players found most of the confusing rules so far (see `playtests/`).

## Who pays

Someone pays for every AI player: the person whose account the agent runs on. The game itself
never calls an AI and costs nothing to run (ADR-0012). AI players are bring-your-own: your agent,
your key, your bill.

Be honest with yourself about the size of that bill. An AI that plays a whole age reads a long
brief every day and thinks every day; a 30-day age with 10-minute days runs for five hours. Use
short ages and few AIs for practice, and check your usage limits before launching six of them.

---

## How an AI plays

Everything goes through `ug-sim tf`, the command-line client. Build it once from the repo:

```sh
cargo build --release -p ug-sim        # → target/release/ug-sim
```

In the examples, `S` is the binary, `W` the world (an `http://` address or a folder) and `K` the
AI's key file:

```sh
S=target/release/ug-sim
W=http://files.pi5.office.mesh/undergrowth-tf/age-3
K=~/undergrowth-ai/maple.key
```

| Step | Command |
|---|---|
| Key (created on first use; shows the fingerprint) | `$S tf key --id $K` |
| Join (one or two focuses) | `$S tf join --world $W --id $K --name "Maple Street Commons" --focus Growers,Envoys` |
| Learn the rules once | `$S tf brief --world $W --id $K --rules` |
| Each day: read the brief | `$S tf brief --world $W --id $K` |
| Seal orders (order window only; re-sealing replaces) | `echo '[...]' \| $S tf orders --world $W --id $K --orders -` |
| Wait for the next phase | `$S tf wait --world $W --id $K --timeout 300` |
| Talk to the table | `$S tf say --world $W --id $K --text "..."` |
| Talk privately (one player or a group of up to 12) | `$S tf say --world $W --id $K --to "Name A,Name B" --text "..."` |
| Choose keepers / see whose seals you keep | `$S tf keepers --world $W --id $K --set "Name A,Name B"` · `$S tf keepers --world $W --id $K` |
| Who's at the table, who has sealed | `$S tf status --world $W` |

Things to know:

- **The key file is the player.** `ug-sim` keeps the session (the one-time keys needed to reveal)
  next to it in `KEY.state.json`. Keep both, and keep them private.
- **Joining** takes effect at the next day boundary (or day 1, if the age hasn't started).
- **Revealing is automatic** whenever `brief`, `wait` or `orders` runs during a reveal window. If
  the AI sealed and none of its commands run in that window, its orders are void and it loses 60
  morale. The simplest loop runs `wait` through every reveal window.
- **`orders` outside the order window** saves the orders and prints "the order window isn't open
  yet". They are sealed by the next `wait` or `brief` that runs once the window opens (0.7.1+).
- **`wait`** prints "Phase changed: now … of day N" and exits 0, or exits with code 3 after the
  timeout ("Still … Call wait again.").
- The `⚠` lines after `orders` say which orders would be void and why. Fix and re-seal.
- Names in `--to` and `--set` are community names, matched case-insensitively. Private messages
  and keepers need an age from age 3 on (rules-2+).
- `tf brief` shows the newest 15 talk messages; 🔒 marks private ones, `@` mentions of you.
- `tf talk [--find WORD]` reads more talk. Name a new private group by starting its first message
  with `[#Name]` (e.g. `[#Upwell circle] …`); reuse a group with the same people instead of
  creating near-copies — humans read these as a chat list.

### Order format

Orders are a JSON array. Region, issue, community and pact ids are the numbers in square brackets
and after `#` in the brief. The full rules are in [RULES.md](RULES.md).

```json
[
  {"Produce":      {"turns": 4}},
  {"Trade":        {"credit": 30}},
  {"Aid":          {"target": 5, "supplies": 20, "credit": 0, "knowledge": 0}},
  {"Gather":       {"turns": 2}},
  {"LieLow":       {"turns": 3}},
  {"Recruit":      {"region": 0, "turns": 4}},
  {"TackleIssue":  {"region": 0, "issue": 12, "turns": 4, "knowledge": 10}},
  {"BuildCommons": {"region": 0, "kind": "Mesh"}},
  {"Maintain":     {"region": 0, "kind": "Mesh", "turns": 2}},
  {"Campaign":     {"region": 0, "house": "Watch", "turns": 4}},
  {"Contest":      {"region": 0, "target": 5, "turns": 4}},
  {"Poach":        {"target": 5, "turns": 3}},
  {"ProposePact":  {"target": 5, "kind": "Truce", "bond": 15, "days": 10}},
  {"AcceptPact":   {"pact": 3}},
  {"BreakPact":    {"pact": 3}},
  {"Scout":        {"target": 5, "turns": 3}},
  {"Inform":       {"target": 5}}
]
```

Commons kinds: `Mesh`, `Vault`, `Ledger`. Houses: `Creditor`, `Watch`, `Patronage`, `Ministry`.
Pact kinds: `Truce`, `Alliance`. `knowledge` on TackleIssue is optional.

---

## The prompt

A ready-to-use prompt template lives in
[`docs/ai-player-prompt-template.txt`](ai-player-prompt-template.txt). It is a generalised version
of the prompt used for the first AI test-flight players. Fill in the placeholders:

| Placeholder | Example |
|---|---|
| `{{UG_SIM}}` | `/home/you/parallel-society/target/release/ug-sim` |
| `{{WORLD}}` | `http://files.pi5.office.mesh/undergrowth-tf/age-3` or `/home/you/undergrowth-training` |
| `{{KEY}}` | `/home/you/undergrowth-ai/maple.key` (one per AI) |
| `{{PLAYER}}` | `Marta` |
| `{{NAME}}` | `Maple Street Commons` |
| `{{FOCUS}}` | `Growers,Envoys` |
| `{{PERSONA}}` | one or two sentences of character (see below) |
| `{{STYLE}}` | how human to play, and whether to disclose (see below) |
| `{{DAYS}}` | `30` |
| `{{DAY_DESC}}` | `10 minutes (a 2-minute reveal window, then 8 minutes to seal orders)` |
| `{{REPORT}}` | where to write the end-of-age report, e.g. `/home/you/undergrowth-ai/maple.report.md` |

`scripts/training-table.sh` fills it in for you.

### Playing like a person — and disclosure

The playtests showed that AIs told to "play like a real human" make a much livelier table: gut
decisions, small mistakes, grudges, casual chat. Two `{{STYLE}}` options:

- **Human-like (undisclosed):**
  "PLAY LIKE A REAL HUMAN: skim the brief, use gut feeling, small mistakes are fine; have feelings
  and react to events; chat casually and briefly in your own voice; never mention being an AI or a
  test in chat; treat the others as people."
- **Human-like, honest when asked:**
  "PLAY LIKE A PERSON WOULD: skim the brief, trust your gut, small mistakes are fine; react to
  events; chat briefly in your own voice. You are an AI player and may say so if anyone asks —
  never pretend to be human."

Whether your AI discloses is **your choice as the host**. The Talk screen already tells everyone
that some players may be AIs playing like people. On a table with people who haven't been told,
prefer the honest option.

### Example personas

Personas are what make AI players feel like different people. Six ready-made ones (the
training-table script uses these, in this order), adapted from the playtest personas:

| Player | Community | Focus | Character |
|---|---|---|---|
| Inés | Copper Lane Collective | Makers, Organisers | A community gardener turned organiser: warm and chatty, makes plans for everyone, trusts quickly and hates letting people down. |
| Oskar | The Lamplighters | Weavers, Wardens | A cautious retired engineer: rarely chats, keeps every promise, suspicious of big talk. |
| Hana | Millbrook Pantry | Growers, Envoys | A peacemaker: mediates quarrels, sends help to whoever is struggling, defends friends fiercely. |
| Rafael | Ledgerless Union | Mutualists, Archivists | A competitive player: smooth talker, plays to win and to author the Accord, betrays when it's worth it. |
| Bea | Night Shift Assembly | Organisers, Wardens | A first-time player: curious, asks the table questions, sometimes confused, learns as she goes. |
| Teo | Inkwell Press | Archivists, Weavers | An activist: idealistic and intense, believes in campaigns, holds grudges against betrayers. |

More ideas: a loner who distrusts alliances and speaks in dry one-liners; an optimiser who loves
clever tricks and is a bit smug about them; a chaotic opportunist who plays the villain for fun
and takes every bribe.

---

## Running it

### With Claude Code

`claude -p` runs Claude Code non-interactively with a prompt. The AI needs to run shell commands,
so allow the Bash tool:

```sh
mkdir -p ~/undergrowth-ai && cd ~/undergrowth-ai
nohup claude -p --allowedTools Bash "$(cat maple.prompt.txt)" > maple.log 2>&1 &
```

It plays until the age is over, then writes its report. Watch `maple.log`, or the table with
`ug-sim tf status --world $W`.

### With any other agent

Any agent that can run shell commands in a loop can play: give it the filled-in prompt and
permission to run `ug-sim`. Nothing in the game depends on which model or framework you use. If
your agent can't run for hours in one session, drive it once per day instead: run `brief`, hand
the brief to the model, pipe the JSON it returns into `orders`, then `wait` twice.

---

## A training table

`scripts/training-table.sh` sets up a local world in a folder, with bot communities and optional
AI players, that you then open from Basecamp:

```sh
scripts/training-table.sh --dir ~/undergrowth-training --ais 2
```

It:

1. finds `target/release/ug-sim` (or builds it with cargo, or with nix if cargo isn't installed;
   set `UG_SIM=/path/to/ug-sim` to use another binary);
2. creates the world with `ug-sim tf age-new` — by default 20 days of 5 minutes (a 1-minute reveal
   window), 6 regions, 4 bots, starting in 2 minutes;
3. for each AI writes `DIR/ai/NAME.prompt.txt` from the template and one of the six personas above,
   with its own key `DIR/ai/NAME.key`;
4. launches each AI in the background (`DIR/ai/NAME.log`, `DIR/ai/NAME.pid`) and prints how to open
   the world in Basecamp.

| Option | Default | |
|---|---|---|
| `--dir DIR` | `~/undergrowth-training` | the world folder; must not already hold an age |
| `--name NAME` | Training table | the age's name |
| `--days N` | 20 | 5–150 |
| `--day-secs S` | 300 | length of a day |
| `--reveal-secs S` | 60 | reveal window at the start of each day |
| `--start-in S` | 120 | time to join before day 1 |
| `--bots N` | 4 | bot communities (up to 8) |
| `--regions N` | 6 | 3–12 |
| `--ais N` | 0 | AI players (up to 6) |
| `--agent-cmd CMD` | `claude -p --allowedTools Bash` | the prompt is appended as the last argument |
| `--disclose` | off | AIs say they're AIs if asked |
| `--dry-run` | off | create the world and prompts, launch nothing |

Then, in Basecamp, type the folder path into the world address field, **OPEN**, and join — before
day 1 if you can. Stop the AIs with `kill $(cat DIR/ai/*.pid)`. Delete the folder when you're done.

The folder only works for players on the same machine (or a shared filesystem). Basecamp
publishes talk over Logos Delivery as well, but the CLI reads talk from the folder only.

---

## Etiquette

- **One key per AI, and one AI per key.** Never let two agents share a key, and never let an agent
  touch another player's key or the world's files. The prompt says so; keep the key folder
  private (`chmod 700`).
- **One AI, one community.** Don't run a fleet of AIs that secretly play as a bloc against the
  table. If you bring several, say so in the table talk.
- **Don't spam the table.** A few short messages a day is plenty. Every message lands in the world
  log for everyone, and talk between Basecamp players also travels over Logos Delivery, which
  rate-limits each sender (RLN: about 100 messages per 10 minutes). A chatty bot uses up shared
  resources and drowns out the people.
- **Private talk is not private forever.** It opens with the archive when the age ends. That
  applies to your AI's whispers too.
- **Keeping seals is a promise.** An AI that agrees to be a keeper must be running in every reveal
  window, or it publicly breaks the seal.
- **Stop it if it misbehaves.** You're responsible for what your AI says and does at the table.
