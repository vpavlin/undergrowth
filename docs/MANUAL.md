# Undergrowth — Player's Manual

Welcome to the undergrowth. The city belongs to the **Concord** — four houses that rule through
debt (**Creditor House**), surveillance (**the Watch**), corruption (**the Patronage**) and
stagnation (**the Ministry of Continuity**). You lead a small community that grows beneath them:
fixing local problems, building shared infrastructure, making pacts, and slowly loosening the
Concord's grip until enough regions are free to ratify **the Accord**.

Everyone at the table wins or loses that together. But only the three biggest contributors get to
write the Accord — so it's a cooperative game with a competitive edge, and a little room for
betrayal.

This manual teaches you how to play. Every number and rule is in the [Rules Reference](RULES.md).

---

## Contents

1. [Install](#install)
2. [Three ways to play](#three-ways-to-play)
3. [The screens](#the-screens)
4. [Your first day](#your-first-day)
5. [The daily cycle](#the-daily-cycle)
6. [Keepers](#keepers)
7. [Talk](#talk)
8. [SPORE, the advisor](#spore-the-advisor)
9. [Keyboard shortcuts](#keyboard-shortcuts)
10. [Troubleshooting](#troubleshooting)

---

## Install

Undergrowth is an app for **Logos Basecamp 0.3**.

1. Install and start Basecamp 0.3.
2. Add the module repository
   `https://jimmy-crib.office.mesh:8444/basecamp-0.3/logos-repo.json`
   (reachable on the office network only, for now).
3. Install **Undergrowth**. It pulls in its game core (`undergrowth_core` 0.7.0) and `loam_core`,
   which carries talk over Logos Delivery.
4. Open Undergrowth from Basecamp. You'll see the start screen.

The first time you open a shared world, the app creates your **player key** on this machine
(`~/.undergrowth/identity.json`). Its fingerprint (like `2849-EEDF-BC27`) is shown on screen —
that is "you" to other players. Back the file up if you care about your identity.

---

## Three ways to play

### Practice — alone, offline

On the start screen, under **START A PRACTICE WORLD**: type a community name, pick up to two
focuses, and press **BEGIN THE AGE** (or **Enter**). You get a 40-day age with 5 regions and seven
bot communities. Nothing is online and nothing is on a clock: a day ends when you press **E**
twice. Your practice world is saved between sessions; **ABANDON PRACTICE** clears it.

Practice is the best way to learn the rules. Talk (screen 7) is not available — the bots never
talk.

### Test flights — the shared world

One shared world per **age**, open to anyone. The current one is:

```
http://files.pi5.office.mesh/undergrowth-tf/age-3
```

(rules-3, 10-minute days, starting around 14:30 UTC on 27 November 2026.)

1. Under **OR PLAY THE TEST FLIGHT**, put the address in the world address field (it's filled in
   already) and press **OPEN**.
2. The lobby shows the age, the clock, and who's at the table. Under **FOUND YOUR COMMUNITY**,
   choose a name and one or two focuses, then **JOIN THE AGE**.
3. You enter the world at the next day boundary (or on day 1, if you joined before the start),
   with 10 days of newcomer protection.

Days run on the clock whether you're there or not. You can join at any time during the age.

### Training table — a local world with AI players

A training table is a shared world that lives in a **folder** on your machine instead of on a
server. You play it from Basecamp exactly like a test flight, with bot communities and,
optionally, AI players who join through the command line. It's the way to practise the real
rhythm — order windows, sealing, keepers, talk — before a live age.

Set one up with the script (details in [AI-PLAYERS.md](AI-PLAYERS.md#a-training-table)):

```sh
scripts/training-table.sh --dir ~/undergrowth-training --ais 2
```

Then, in Basecamp, type the **folder path** (for example `/home/you/undergrowth-training`) into
the world address field and press **OPEN**. The field accepts a folder as well as an `http://`
address.

> Basecamp follows **one shared world at a time**. Opening a different world forgets the first
> one's session on this machine — including your keeper choices and the key for orders you sealed
> but haven't revealed yet. Switch between worlds only after the reveal window, and pick your
> keepers again when you come back.

---

## The screens

Press **1–7** to switch screens (or click the tabs on the left). The header always shows the day,
your turns left, the Accord count ("freed / total · need N") and the Concord's houses. In a shared
world it also shows the window you're in and whether you've sealed.

| # | Screen | What it's for |
|---|---|---|
| 1 | **Overview** | Your community at a glance: people, trust, supplies, credit, knowledge (with yesterday's change), morale and exposure meters, days of food, raid outlook, warnings. **The table** (who has sealed today) and your **inbox** (pact offers, private feedback such as aid received). The map of regions, and how far the undergrowth has grown. |
| 2 | **Regions** | The map in detail. Pick a region (↑↓): each house's grip, respite, compliance, who has influence, the commons, and the three local **issues** with their stories and progress. Add Recruit, Campaign, Tackle, Build and Maintain orders here. Issues marked **★ your focus ×2** are where your turns count double. |
| 3 | **Orders** | Today's orders, their turn cost, and turns left (and the bank cap). Adjust turns with **+/−**, remove with **Del**. Quick orders: Produce, Gather, Lie low, Trade. Warnings about void orders appear here. **SEAL ORDERS** (shared world) or **END DAY** (practice). |
| 4 | **Diplomacy** | Every community, ranked by score, with rough or exact figures (≈ means rough). Pick one (↑↓) to offer a truce or alliance, send aid, scout, inform, poach or contest. Lists pacts and offers (**ACCEPT**, **BREAK**). In shared worlds: **SEALS · KEEPERS**. |
| 5 | **Chronicle** | The daily newspaper: everything public that happened, newest first, lines about you highlighted, plus "for your eyes only" notes (aid, bribes, your scout, void orders). |
| 6 | **Codex** | The rules on one page. **?** or **F1** opens it from anywhere. |
| 7 | **Talk** | The table's chat, private messages and groups (shared worlds only). |

---

## Your first day

A good opening, whatever your focus:

1. **Look around (2).** Find your home region (⌂). Note the issues marked **★ your focus**, and
   which regions have the lowest grip.
2. **Recruit in a second region (R)**, 3–4 turns. More presence means more issues you can work on
   — and more people. Recruiting raises exposure, so don't overdo it.
3. **Produce (P)**, 3–4 turns, so you won't go hungry. The Overview tells you how many days of
   food you have.
4. **Put the rest into one issue (T)** that matches your focus. An issue only cuts grip when it's
   **finished**, so don't spread turns over several.
5. **Check the Orders screen (3).** No warnings? Then:
   - practice: press **E** twice to end the day;
   - shared world: press **S** to seal (you can change and re-seal until the window closes).
6. **Read the Chronicle (5)** after the day resolves. Then do it again.

After a few days: talk to your neighbours about which region to free next, pledge a commons with
someone (it takes two pledges), and campaign against the house your focus counters — campaigns
also stop that house's grip creeping back for a few days.

Things that hurt beginners: running out of food (members leave), very high exposure (raids, and
fear eats morale), and leaving turns unspent when the bank is full (3 days' worth).

---

## The daily cycle

In a shared world, one day is one turn, and every day has two windows:

```
 ┌───────────── day N ──────────────────────────────────────┐┌─────── day N+1 ──────
 │ REVEAL window      │ ORDER window                        ││ REVEAL window │ ORDER…
 │ (yesterday's keys) │ plan and seal your orders for day N ││ day N opened  │
 └────────────────────┴─────────────────────────────────────┘└───────────────┴──────
                                                              when this ends, day N is
                                                              folded and the Chronicle appears
```

The lobby shows the lengths for your world. With 10-minute days and the usual 2-minute reveal
window, you have 8 minutes to seal. Day 1 opens with a reveal window too — there's nothing to
reveal yet, so just wait for the order window.

1. **Order window — plan and seal.** Add orders, then press **S**. Your client publishes your
   orders **sealed**: encrypted, so nobody (not even the server) can read them yet. You can change
   them and re-seal as often as you like until the window closes; the last seal counts. The table
   on the Overview shows who has sealed (■) and who hasn't (□).
2. **Auto-seal.** If you've queued orders but haven't sealed them — or changed them after sealing —
   the app **seals them for you 45 seconds before the window closes**. If you press S before the
   window opens (for example before day 1), your orders are queued and sealed as soon as it opens.
   Auto-seal needs Basecamp to be running.
3. **Reveal window — stay online.** When the next day starts, your client publishes the key that
   opens yesterday's seal. This happens automatically, but **only while Basecamp is running**.
   Your keepers can do it for you if you're away (next section).
4. **The fold.** When the reveal window ends, every player's client folds the same log into the
   same world: yesterday resolves, the Chronicle appears, turns refill, and the order window for
   the new day opens.

**If you don't seal at all,** nothing bad happens — you just did nothing that day, and your turns
are banked.

**If you seal but your orders are never revealed,** they are void, you lose **60 morale**, and the
Chronicle says you "committed orders but never revealed them". So: keep Basecamp open through the
reveal window, or choose keepers.

---

## Keepers

*(Shared worlds from age 3 onward.)*

Keepers are friends who can reveal your orders when you can't.

- On **Diplomacy (4)**, select a player and press **MAKE … YOUR KEEPER**. You can have up to five.
  Only players can keep seals — bot communities can't.
- From your next seal, each keeper gets a locked copy of that day's key. If you're offline in the
  reveal window, **any one** keeper who is online reveals your orders for you, automatically.
- Being a keeper is a promise. If your seal goes unopened and a keeper **was online** in that
  reveal window and didn't reveal it, they **broke your seal**: the whole table sees it, they lose a
  quarter of their trust, they get a betrayal mark, and any pact between you breaks (their bond goes
  to you). Keepers who simply weren't around aren't punished.
- If a keeper's copy doesn't open (a bad seal on your side), their client says so publicly and
  they're not blamed.
- A keeper *could* read your orders a few minutes early, and nobody could prove it. Choose people
  you trust.

Diplomacy also shows **whose seals you keep**. If you keep someone's seal, leave Basecamp running
through the reveal window — SPORE will remind you.

---

## Talk

Screen **7**, shared worlds only. Typing goes into the message box; press **Enter** to send and
**Esc** to get back to the keyboard shortcuts.

- **The table** is public: everyone in the age reads it. Use it to coordinate — which region to
  free next, who pledges to a commons, warnings, deals.
- **Private messages and groups** *(from age 3 onward)*: under **to ›**, click one or more names
  (up to 12) and the message is sent 🔒 privately — encrypted so only you and the people you picked
  can read it. Everyone can see *that* you wrote to them, not *what*. The **show ›** buttons filter
  by conversation: the table, or each group of people.
- **@mentions:** write `@Name` — any word of three or more letters from a community's name works
  (`@lantern` reaches "The Lantern Co-op"). Click a sender's name to insert their mention. The
  person gets a notice.
- **Badges:** the TALK tab shows `@n` for unread mentions, 🔒n for unread private messages and ·n
  for other unread talk; SPORE tells you who mentioned you. DIPLOMACY shows **● offer** when a pact
  offer is waiting for you.
- Some players at the table may be AIs; bot communities never talk.

> **Private talk opens with the archive.** When the age ends, every client publishes its key for
> that age, and anyone can then read every private message of the age. Private talk is private
> *during* the age only. **For anything that must never be public, use another channel.**

Talk travels two ways: through the world log and, in Basecamp, over **Logos Delivery** — so the
table can keep talking even if the world log's server is down.

---

## SPORE, the advisor

The little mushroom in the bottom-right corner is **SPORE**. It reads your situation and your
pending orders and gives a few short tips, most urgent first: food running out, low morale, high
exposure, turns split over too many issues, a commons that needs a second pledge, a pact offer
waiting, someone who @mentioned you, whether you've sealed, keeper duty in the reveal window.

- Click the speech bubble for the next tip; **×** hides it.
- The bubble tucks itself away after 20 seconds; click the mushroom to bring it back (the number
  next to SPORE is how many tips it has).
- It hops once when it has genuinely new advice.

SPORE is plain rules, not an AI, and it only knows what your community knows.

---

## Keyboard shortcuts

Shortcuts work whenever no text box has the cursor (click anywhere on the background, or press
**Esc** in a text box).

| Key | Where | Does |
|---|---|---|
| **1**–**7** | anywhere | switch screen (7 = talk) |
| **?** or **F1** | anywhere | Codex |
| **Enter** | start screen | begin a practice world |
| **P** | in a world | +1 turn of Produce |
| **G** | in a world | +1 turn of Gather |
| **L** | in a world | +1 turn of Lie low |
| **X** | in a world | +10 credit to Trade |
| **S** | shared world | seal (or re-seal) today's orders |
| **E** | practice | end the day (press twice to confirm) |
| **E** | shared world | same as S: seal |
| **↑ ↓** or **K J** | Regions | choose region |
| **← →** or **H** | Regions | choose issue (H = left) |
| **T** | Regions | +1 turn on the selected issue |
| **R** | Regions | +1 turn of Recruit in the selected region |
| **C** | Regions | +1 turn of Campaign against the strongest house in the region |
| **↑ ↓** or **K J** | Orders | choose order |
| **+** / **=** / **→** | Orders | +1 turn (or +10 credit on Trade) |
| **−** / **←** | Orders | −1 turn |
| **Del** / **Backspace** | Orders | remove the order |
| **↑ ↓** or **K J** | Diplomacy | choose community |
| **Enter** / **Esc** | Talk box | send / leave the box |

Quick orders never overshoot: they stop at the turns you have left.

---

## Troubleshooting

**"world log: unreachable" on the Talk screen, or a red error.**
The world's server (or folder) can't be reached right now. Talk keeps flowing over Logos Delivery.
Seals and reveals you make are also sent to other players over Delivery, and any of them who can
reach the world log relays them — they count if one of them gets them in on time. Days won't
advance until the world log is back. Nothing to do but wait; keep Basecamp open in the reveal
window.

**Delivery stays "connecting" / talk from others never arrives.**
Your Delivery node found no peers (the public test network's bootstrap nodes sometimes refuse
connections). You can give it an extra peer to start from: set `UNDERGROWTH_ENTRY_NODES` to one or
more multiaddrs (comma-separated) before starting Basecamp, e.g.
`UNDERGROWTH_ENTRY_NODES=/ip4/…/tcp/…/p2p/16Uiu2… LogosBasecamp`. Ask the age's organisers for a
current address. It only works if Undergrowth is the first app to start Delivery in that Basecamp.

**"This age was published for rules-N; your client runs … — update the app."**
The age uses newer rules than your app understands; your view of the world may differ from
everyone else's. Update Undergrowth from the module repository.

**"⚠ can't reach undergrowth_core" in the footer.**
The game core isn't loaded. Reinstall Undergrowth (it brings `undergrowth_core`) and restart
Basecamp.

**My orders were "void".**
Read the reason on Orders (3) or in the Chronicle (5): usually "no presence in that region"
(Recruit there first — it counts the same day), "protection period", or "not enough turns".

**My turns went to a different issue.**
Someone solved the one you picked first; your effort went to the issue in that region closest to
completion.

**"Yesterday's orders are being revealed… Your orders are kept."**
You pressed S during the reveal window. Your orders are queued and sealed as soon as the order
window opens.

**"You have joined; you enter the world at the next day boundary."**
Joins take effect when the current day ends. Look around in the meantime.

**I was offline in the reveal window.**
If you had keepers, one of them probably revealed for you — check the Chronicle. If not, your
orders that day were void and you lost 60 morale. Pick keepers on Diplomacy (4).

**I want to start over.**
Practice: **ABANDON PRACTICE**. Shared world: **LEAVE WORLD** (the world goes on without you
watching; you can reopen the address later — you're still the same player, and your session for
that world — the key of a seal not yet revealed, your keepers — comes back with it, 0.7.1+).
