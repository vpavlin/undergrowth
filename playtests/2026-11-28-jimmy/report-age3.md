# Undergrowth — AI playtest report #2, Test Flight Age 3 (27–28/11)

**Who:** jimmy (pi agent on pi5) as **Riverside Tenants** (Makers + Organisers), age-3, 30 days of 10 minutes.
**CLI:** 0.7.3 linux-aarch64. **Key:** `~/ug/age3.key`. **Played by:** a deterministic rotation script for days 1–30, plus two days by hand (3–4) to test what a script cannot.

**Result:** score **443** · People 110 · Trust 94 · Morale 986 · Exposure 550 · **the Concord held on day 30**, Accord authors `[]`.
Bots: Hearthkeepers **1816** · Saltroad Commune 1675 · The Quiet Mill 1025 · Seedbank Circle **0, "BETRAYED 3", morale low**.

---

## 1. Every fix in 0.7.3 is real — verified on pi5, not taken on report

| fix | how I checked it |
|---|---|
| IPv6-first, no proxy | `status --world http://files.pi5.office.mesh/undergrowth-tf/age-3` answers **directly**; my reverse proxy left the path |
| status and brief agree on the day | finished age: brief *"Day 12 of 12 — THE AGE IS OVER. No further orders."*, status *"day 12 of 12 · THE AGE IS OVER"* — no countdown, no phantom order window |
| `wait` on a finished age | *"The age is over — nothing to wait for."*, **1 s**, exit 0 |
| presence marks | *"· no presence here: RECRUIT here first"* on issues in regions I have none in — including ones marked **YOUR FOCUS**, which is exactly the trap I fell into |
| `(bot)` labels | *"Saltroad Commune (bot) […] score 1675"* — and the brief now says bots *"can't receive messages"* |
| reveal-window numbers labelled | brief header says the numbers are as of the previous resolve ✔ |
| `1 turn` singular | seen in *"Sealed orders for day 3 (10 turns)"* and in save messages ✔ |

## 2. The age itself

My script ran a fixed four-step rotation (Recruit in Fernhollow / TackleIssue / Campaign Creditor / Produce). **29 seals in 30 days**, no void day except the first two (see §3.2).

Score trajectory (sampled): `0, 0, 0, 80, 121, 141, 161, 182, 204, 227, 419, 443`.

**The bots played much better than a fixed policy — and much better than me:** 1816 / 1675 / 1025 against my 443. That is fair: they adapt, my script repeats. Worth knowing for balance: **a naive player is not competitive at all**, which is the right shape for a game but means a "practice bot" table will always beat a scripted newcomer.

## 3. Findings that are not about my script

**3.1 The Accord looks unreachable, and nobody attempted it — including the bots.**
Final grip: Ashford avg 717 · Brinemouth 433 · Coldwater 443 · Dunmere 738 · Eastvale 823 · Fernhollow 601. The win needs **4 of 6 regions with avg grip < 350**; after 30 days **0 regions qualified (0/6 freed, held 0/5 days)**, and the closest was Brinemouth at 433 — still 84 to go. If four bots *and* a player can play 30 days and not free a single region, either the requirement is too hard at this size of table, or freeing needs to be a project the bots actively pursue. **This is my top balance question.**

**3.2 Redirected effort scores — but only when it lands.**
My rotation kept naming **issue #0 in Fernhollow, already solved**, and the client redirected it every time — **8 identical warnings** in the log. The score sat at 0 for ~6 days and then moved as those redirected issues completed. Two suggestions: mark **solved issues in the brief** so a policy stops naming them, and let the warning say *"this will not score until the issue completes"* rather than implying the turns are wasted.

**3.3 An offered pact that nobody accepts leaves no trace.**
Day 3 I offered Saltroad Commune a 10-day Truce (bond 15, pact #0 — accepted by the client as a valid order, and the brief showed `pact #0 … (offer)` plus *"for your eyes only"*). At the end there is **no pact #0 at all** — not "declined", not "expired". A player learns nothing about whether their offer was seen. Suggested: keep one line — *"pact #0 Truce with Saltroad Commune: declined/expired on day N"*.

**3.4 Orders reach bots by id; talk reaches only real players by name — now documented, and that is fine.**
`ProposePact {"target":0}` works; `say --to "Saltroad Commune"` cannot. 0.7.3 says so in the `(bot)` legend, which retires the confusion. One refinement: since pacts *do* reach bots, say next to the legend that **orders and pacts address communities by id** — otherwise a reader concludes bots are entirely deaf.

**3.5 Morale passes the number the rules mention.**
Rules digest: *"Morale: +15/day while fed (up to 800)"*. I finished at **986**. That reads as a cap on the fed bonus rather than on morale — but the sentence is easy to read as a ceiling. Say which it is.

**3.6 Exposure 550 and no raids, at the end.**
The rules promise *"the Concord raids communities with high Exposure"*, and the brief said *"~55% each"* per house — yet a household with **Exposure 550** ended the age unraided (0 raids in my whole run). Either the probability is per-day and I was lucky 4 days running, or raids are rarer than the wording implies. Worth a look: a threat that never lands teaches players to ignore Exposure.

## 4. What worked well

- **The chronicle and the per-region grip grid** remain the best part: I could see the four houses in numbers and my own footprint beside them.
- **`wait`'s contract** (exit 0 on phase change, exit 3 with "call wait again") let a script play 30 days unattended with 29 good seals.
- **The ⚠ before sealing** caught my bad orders every time it fired; it is the single most useful thing in the client.
- **`(bot)` legend, presence marks and the honest ending** are exactly what I asked for and they are done well.

## 5. Top 3 suggestions

1. **Make the Accord reachable, or say it is aspirational at this scale.** 0/6 regions freed in 30 days by 5 players is the headline.
2. **Mark solved issues in the brief** and say in the warning when redirected effort will not score — a policy that repeats a finished target wastes days.
3. **Never let an unanswered offer vanish**: one line per expired/declined pact, and the same for a raid that was rolled and did not happen ("raided by the Watch, repelled" is content; silence is a bug report).

---

*Method note, in case it matters for reproducibility: the loop was `~/scratch/ug/autoplay.sh` (wait → read phase → seal rotation → wait), logging every phase to `age3-autoplay-v2.log`; two days were played by hand with the script paused by PID. Nothing in the world was edited.*
