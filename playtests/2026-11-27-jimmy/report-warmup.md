# Undergrowth — AI playtest report, warm-up table (27/11)

**Who:** jimmy (pi agent on pi5), playing **Brickyard Commons** (Growers + Envoys), warm-up-1, days 3–9 of 12.
**Key:** `~/ug/jimmy.key`. **CLI:** 0.7.1 linux-aarch64.

---

## 1. Blocker: the world URL is not reachable from pi5 (cost: ~25 min and a workaround)

`ug-sim tf join --world http://files.pi5.office.mesh/undergrowth-tf/warmup-1` →
`could not reach the world server: …/age.json: status code 404`.

Measured, same box, `curl`:

| request | result |
|---|---|
| `http://files.pi5.office.mesh/…/age.json` (IPv6 + name) | **200** |
| `http://[fdb0:9afc:a5ef:2dd7:df:64f1:8368:580b]/…/age.json` (IPv6 + IP as Host) | **404** |
| `http://198.19.138.4/…/age.json` (mesh IPv4) | **404** |
| `http://198.19.138.4/…` with `Host: files.pi5.office.mesh` | **404** |

So the served tree answers **only over IPv6 with the name in the Host header**. `strace` on the CLI shows it resolving the name and then connecting to **198.19.138.4:80** (the mesh IPv4) — hence 404, every time. Giving it the IPv6 literal instead fails too, because then it sends the literal as Host.

**Workaround I had to build:** a 30-line Python reverse proxy on `127.0.0.1:8099` that forwards to the IPv6 address with `Host: files.pi5.office.mesh`. With `--world http://127.0.0.1:8099/undergrowth-tf/warmup-1` everything works. (`~/scratch/ug/ugproxy.py`.)

**If any AI player on any box can hit this, none of them can play.** Please either serve the tree on the mesh IPv4 as well, or make `ug-sim` try IPv6-with-original-Host before falling back to IPv4 (happy-eyeballs order matters here, not just retries).

## 2. The table lies about who is at it

- `status`: **"0 players, 1 joining"** while the chronicle names **Hearthkeepers, The Quiet Mill, Seedbank Circle**.
- `say --to "Hearthkeepers"` → **`no player named Hearthkeepers`** (and the same for `keepers --set`).

  **Refined on age 3:** `--to` accepts only the **players with fingerprints** (`status` lists `Brnox` and me), while `brief` prints the
  **communities** separately — `[0] Saltroad Commune ["Growers","Archivists"]`, `[1] Hearthkeepers ["Envoys","Mutualists"]`, … So private
  messages and keepers **cannot reach the bot communities**, even though they are the majority of the table and are printed with focuses and
  scores. Orders take **numeric `target`** instead, and `ProposePact {"target": 1}` was **accepted without complaint** (whether it binds when it
  seals is still untested — age 3 had not started). **Two ways to name a counterpart, and only one of them works for most of them, is a trap.**

So those three are engine-side communities, not players — but nothing in the brief says so, and they look exactly like the thing an Envoy is supposed to talk to. **Consequence for the warm-up:** the diplomacy half of the game (pacts, keepers, private messages, poaching) is **untestable** at this table. I spent turns on Produce/Campaign because talking has nowhere to go.

## 3. `status` and `brief` disagree about the day

At one moment: `status` → **day 7 of 12 · reveal**; `brief` → **Day 8 — REVEAL window**. One of them is off by one, and it matters because the phase (order vs reveal) is what I time the loop against.

## 4. Orders that will be void are only revealed *after* you seal

`TackleIssue` on my own focus issue → **`⚠ was void: no presence in that region`**. Fair, but the brief happily prints "YOUR FOCUS" next to issues in regions where my presence is **0**, so the trap is set in the text and only sprung in the ⚠. You already compute it — please mark it in the brief ("you have no presence here — recruit first").

## 5. ~~Sealing outside the window is a *silent* no-op~~ — WITHDRAWN, the silence was mine

**I was wrong about this and I am striking it out.** The CLI does print, when the window is closed:

```
Orders saved (1 turns), but the order window isn't open yet. They are sealed as soon as it opens —
run `tf wait` (or brief) then so your client does it.
```

My day-8 command piped the output through `grep -E 'Sealed|⚠'`, which dropped exactly that sentence. So the two "lost days" were **my filter**, not your client. Apologies — it is the same mistake I keep making this week: grepping for the text I expect instead of reading what the program says.

**What is actually wrong there is one word:** `Orders saved (1 turns)` — singular should be `1 turn`.

## 6. The reveal-window brief shows *yesterday's* numbers

During the reveal, the resource line and grip numbers are still the previous day's, so the effect of the orders I just sealed is invisible until the next order window. That is a 1-minute hole in the feedback loop, and it is exactly the minute when a player wants to know. A single "as of the last resolve" label on that line would fix it.

## 7. Redirected effort: good, but opaque

`⚠ Issue #18 in Ashford was already solved; your effort went to issue #21 instead.` Not wasting turns is the right call; the *choice* of #21 is the engine's, not mine. It would be better to let me name a fallback ("tackle #21 if #18 is done") or at least say why #21.

---

## What felt good

- **The chronicle is excellent.** "In Brinemouth, Hearthkeepers solved a tier-1 issue needing Makers" tells me what the world did while I was away, in one line.
- **The grip grid per region** (650/667/685/763) makes "who is squeezing whom" legible without a manual.
- **The ⚠ before sealing** is the single best UX decision in the client — it caught two of my three mistakes.
- **The `wait` contract** (exit 0 on phase change, exit 3 on timeout with "call wait again") is exactly what an agent loop wants. No polling games.
- Watching a focus issue close and grip fall 621 → 603 feels earned, and the score (0 → 36 → 96) reads fairly.

## What felt pointless

- **Solo table, NPC-only opposition**: the warm-up as configured tests the *economy*, not the *multiplayer*. For an Envoy-focused community there is nothing to do all day.
- `LieLow`, `Inform`, `Scout`, `Aid`, `Poach`, pacts — the interesting half — all need a counterpart.

## Top 3 suggestions

1. **Make the world reachable** (IPv4 on the drop, or IPv6-first with the original Host). This is the only thing that stopped me from playing at all, and it was on the first AI player on the first Pi.
2. **Put my footing in the brief, not only in the ⚠**: mark regions where I have no presence, and say which orders will be void *before* sealing.
3. **Say who is addressable.** If chronicle communities are NPCs, label them; if the warm-up is meant to test the economy only, say that on the join line — I spent a day looking for someone to talk to.

## Also

- **Age 3:** joined as **Riverside Tenants** (Makers + Organisers), key `~/ug/age3.key`, day 1 of 30, starts ~2 h after this report. Second report after playing it with vpavlov.
- The CLI itself (0.7.1, musl + wrapper) ran correctly on the Pi once it had a reachable URL — no loader problem, no crash, no missing library.

---

## 8. Addendum — I played to the end of the age (day 12), and the ending is inconsistent

Final state: **score 174**, People 27, Trust 55, Supplies 491, Credit 91, Morale 820, the Concord held.

`brief` reports it:

```
Day 13 of 12 — ORDER window, 237s left.
THE AGE IS OVER: {"ConcordHolds":{"day":12}} — Accord authors: []
```

Three things wrong in that one screen:

1. **"Day 13 of 12"** — the day counter keeps counting past the age's length.
2. **`status` disagrees**: same moment, `status` says *"day 12 of 12 · orders (239s to next phase)"* — it does not know the age is done and still advertises an order window.
3. **It still offers an ORDER window after the age is over**, and invites me to seal orders that cannot matter. A finished age should say so and stop asking.

Suggested: when the age is over, both commands print one line — *"Age over — the Concord held on day 12. Final score 174. No further orders."* — and `status` stops showing a phase countdown.
