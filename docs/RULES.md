# Undergrowth — Rules Reference

This is the full rulebook: every order, every number, every phase of the day. For how to *play*
(screens, keys, the daily rhythm) read the [Manual](MANUAL.md) first.

All numbers are the engine defaults (`modules/undergrowth_core/rust-lib/engine/src/config.rs`,
`orders.rs`, `recalc.rs`, `setup.rs`). An age can in principle publish different values; the
brief and the screens always show the real ones for your world. Values written like "700" for
morale, exposure, grip, compliance and legitimacy are on a **0–1000 scale**.

Where a rule only exists in newer ages it is marked **(rules-2+)**: it applies from test-flight
age 3 onward and in any world made with today's `ug-sim tf age-new` (see §16).

---

## 1. The world in one paragraph

The **Concord** rules every region through four houses: **Creditor House** (debt), **the Watch**
(surveillance), **the Patronage** (corruption) and **the Ministry of Continuity** (stagnation).
Each house has a **grip** (0–1000) on each region. You lead a **community** in the undergrowth.
Communities solve local **issues**, build **commons**, run **campaigns** and make **pacts**, and
together try to push enough regions below the grip threshold to ratify **the Accord**. Everyone
wins or loses that together — but only the top contributors write the Accord.

---

### 1.1 The map (rules-6)

New ages have a **map**: each region borders 1–4 others (the links on the Overview's map), drawn
fresh for every age from its seed, with region names drawn from a larger pool. Borders decide
where you can **grow**: you can RECRUIT only at home, where you or an ally are present, or in a
region bordering one of those. Pushing a community out of a region (Contest) can cut it off from
the regions beyond. Issues and commons also need your presence in the region; **campaigns and
contests don't** — you can campaign against a house, or push a community, anywhere.

## 2. Your community

### 2.1 Starting position

| | Start |
|---|---|
| People | 20 |
| Trust | 10 |
| Supplies | 40 |
| Credit | 20 |
| Knowledge | 10 |
| Exposure | 100 |
| Morale | 700 |
| Influence | 100 in your home region |
| Turns | one day's allowance |
| Protection | 10 days (see §13) |

When you join a running age, your home is the region where the undergrowth is thinnest (least
total influence of all communities).

### 2.2 Resources and meters

| | What it does |
|---|---|
| **People** | Members. More people → bigger Produce yields (up to 200 people), faster issue progress (up to 200), stronger campaigns (up to 300). They eat. |
| **Trust** | Public standing. Earned by campaigning, solving issues, aiding, keeping pacts. Lost to betrayal, scandal and Patronage raids. Counts toward the Concord's attention (§10). |
| **Supplies** | Food and materials. Members eat every day; Gather and building spend them. |
| **Credit** | Money. Buys supplies (Trade), posts pact bonds, pays for commons. |
| **Knowledge** | Speeds up issues; pays for commons. |
| **Influence** | Per region. Your presence: you can only tackle issues and build where you (or an ally) have influence. Lose it everywhere and you are shattered. |
| **Exposure** | How visible you are to the Concord (0–1000). High exposure draws raids; above 400 it also wears morale down. |
| **Morale** | Member satisfaction (0–1000). Below 250 members leave; below 550 rivals can poach you. |
| **Score** | Your contribution to the cause (§12). Decides the Accord's authors. |

### 2.3 Focus

Every community picks **one or two** focuses. A focus gives you a mechanical edge and makes
matching issues go twice as fast.

| Focus | Edge |
|---|---|
| **Weavers** | +2 turns per day. Campaigns vs **the Watch** count double. |
| **Archivists** | Produce gives +2 knowledge per turn. Campaigns vs **the Patronage** count double. |
| **Growers** | Produce gives +3 supplies per turn. Campaigns vs **the Ministry** count double. |
| **Makers** | Produce gives +1 supplies and +1 credit per turn. Campaigns vs **the Ministry** count double. |
| **Mutualists** | Produce gives +2 credit per turn. Campaigns vs **Creditor House** count double. |
| **Organisers** | +1 turn per day. Recruit brings in twice as many people. |
| **Wardens** | Half the exposure from Recruit and Campaign; Lie Low twice as effective; raids 25% less likely; +50% defence when contested; scouts against you succeed less (−25%) and get caught more (+20%); informers against you get caught more (+20%). |
| **Envoys** | Aid you send arrives with +25%, and earns about twice the score and trust. Extra trust from joint issue solves. |

Every focus: an issue that **needs** your focus gets **double progress** from your turns.

**Who they are** (and why you'd pick them):
- **Weavers** — networkers who knit people and news together. Most turns at the table; no production bonus.
- **Archivists** — keepers of records and evidence. Knowledge finishes hard issues fast; short on food and credit.
- **Growers** — gardeners and farmers who feed the street. Never starve, can feed allies; little credit or knowledge.
- **Makers** — repairers, builders, tinkerers. A balanced economy, good at commons; no single big strength.
- **Mutualists** — mutual aid and shared money. Rich in credit for trade and pact bonds; credit isn't food.
- **Organisers** — people who bring people. Grow fast and hold regions; growth costs food and draws the Concord's eye.
- **Wardens** — those who keep the community safe. Hard to raid and hard to push out; no production bonus.
- **Envoys** — go-betweens who build trust. Thrive at a cooperative table; need others to work with.

Two that complement each other work best (e.g. Growers feed, Envoys bind).

---

## 3. Turns and the day

**When an age starts (rules-8).** An age may need a minimum number of players. If fewer have joined
at its start time, it waits and starts at the first day boundary when enough have joined.

- You get **16 turns a day**, plus 2 for Weavers and 1 for Organisers.
- Unspent turns are **banked**, up to **3× your daily allowance** (48 for most communities).
  Anything over the cap is lost.
- Orders are checked in the order you list them. An order that is invalid (no presence, wrong
  id, protection…) or that you can't afford in turns is **void** and costs nothing; you get a
  private note saying why.
- In shared worlds a day is an **order window** followed by a **reveal window**; see the
  [Manual](MANUAL.md#the-daily-cycle). In practice, a day ends when you press **E**.

### 3.1 The order in which a day resolves

All communities' orders resolve at once, phase by phase. Within a phase, communities act in id
order (join order).

1. Pacts (breaks, then acceptances, then new offers)
2. Produce → Trade → Aid → Gather → Lie low → Recruit
3. Issues (progress, then completed issues pay out)
4. Commons (pledges, maintenance, daily decay)
5. Campaigns
6. Conflict (Contest, Poach)
7. Intelligence (scouts, informers)
8. The Concord acts (raids, then grip and compliance creep back)
9. Patronage bribe offers
10. Upkeep (fear, exposure fade, eating, morale)
11. Shattering
12. Pacts expire or lapse
13. New issues fill empty slots; turns refill
14. The Accord check

So a Recruit counts as presence for an issue in the same day's list, food you Produce today is
there before you eat, and a raid hits after your campaigns.

---

## 4. Orders

Orders are a JSON list (the Basecamp app writes it for you). "×turns" means you choose how many
turns to put in.

| Order | Turns | Effect |
|---|---|---|
| **Produce** | ×turns | Per turn: 3 supplies, 1 credit, 1 knowledge, plus focus bonuses (§2.3), all scaled up by your size: ×(1 + 0.75 × people/100), people capped at 200. |
| **Trade** | 1 | Credit → supplies at 2 supplies per credit (3 per credit with a **Ledger** in your home region). You can't spend more credit than you have. |
| **Aid** | 1 | Give supplies, credit and/or knowledge to another community. **Private** to the two of you. Recipient +20 morale. You earn score (total/15, Envoys total/8) and trust (total/50, Envoys total/25). |
| **Gather** | ×turns | Per turn: +40 morale for 3 supplies. Limited by the supplies you have. |
| **Lie low** | ×turns | −15 exposure per turn (Wardens −30). |
| **Recruit** | ×turns | In your home, a region where you (or an ally) are present, or — **rules-6, ages with a map** — a region **bordering** one of those (older ages: any region): +3 influence per turn there; +8 exposure per turn (Wardens +4); new people = 2 per turn (Organisers 4) × a reach factor, plus up to 1 per turn from the diaspora. Reach = (1600 − region compliance − legitimacy/2) / 1000, kept between 0.2 and 1.5 — so recruiting is slow under a compliant, legitimate Concord and fast once it weakens. |
| **Tackle issue** | ×turns | Progress per turn = 1 + people/10 (people capped at 200), **×2 if the issue needs your focus**. Optionally spend knowledge: +1 progress each. Needs presence in the region (yours, an ally's, or a Recruit earlier in the same list). See §5. |
| **Build commons** | 3 | Costs 20 supplies, 10 credit, 10 knowledge. One **pledge** toward a Mesh, Vault or Ledger in a region where you're present; +30 score. See §6. |
| **Maintain** | ×turns | +50 health per turn to a built commons where you're present. |
| **Campaign** | ×turns | Direct action against one house in one region. See §7. |
| **Contest** | ×turns | Push a rival's influence out of a region. See §9. |
| **Poach** | ×turns | Lure a rival's unhappy members. See §9. |
| **Propose pact** | 1 | Offer a Truce or Alliance with a credit bond, 3–30 days. See §8. |
| **Accept pact** | 1 | Accept an offer made to you. |
| **Break pact** | 1 | Openly break a pact. See §8. |
| **Scout** | ×turns | Plant an observer in a rival. See §11. |
| **Inform** | 1 | Secretly sell a rival out to the Concord. See §11. |

The JSON form of each order (as the CLI takes it) is in [AI-PLAYERS.md](AI-PLAYERS.md#order-format)
and in `ug-sim tf brief --rules`.

---

## 5. Issues

Each region has **3 open issues** — concrete local problems such as a dump of a park or a bank
that won't serve anyone. An issue has a **tier** (1–5), a **need** (one focus) and a progress bar.

- **Size:** progress required = 20 + 40 × tier² → tier 1: 60, tier 2: 180, tier 3: 380,
  tier 4: 660, tier 5: 1020.
- **Anyone present can work on any issue,** and several communities can work on the same one.
  Matching the need doubles your progress.
- **Solved** when progress reaches the requirement (checked after everyone's work that day):
  - every house's grip in the region drops by **16 × tier** (× the table scale, §7), compliance by **15 × tier**;
  - each contributor, by their share of the progress: score = the grip actually removed × share;
    trust +5 × tier × share (at least 1); people +3 × tier × share; influence +20 × tier × share;
    and, regardless of share, +30 morale and +5 × tier exposure;
  - a **joint** solve (two or more contributors) gives each +2 × tier trust (Envoys another
    +2 × tier).
- **Chains:** a solved issue is replaced by a new issue **one tier higher** (up to tier 5) in the
  same region; the screen shows it as the next step of a story ("Our own network 2/5"). Empty
  slots fill with new tier-1 issues. The new issue's need is drawn fresh.
- **(rules-2+)** A region never has two open issues needing the same focus.
- **Too late?** If the issue you targeted was solved before your turns landed, your effort goes
  to the open issue in that region closest to completion, and you get a note.

Issues are the big lever on grip. They only cut grip when **finished**, so concentrate.

---

## 6. Commons

Shared infrastructure in a region. Three kinds:

| Commons | Effect |
|---|---|
| **Mesh** | Every community with influence in the region: −20 extra exposure per day. Communities whose **home** is there: the Watch's raid chance is halved. Scouts inside a community whose home has a Mesh are caught more often (+10%). |
| **Ledger** | For communities whose **home** is there: Trade gives 50% more, and Creditor House raids freeze a third as much credit. |
| **Vault** | For communities whose **home** is there: Ministry raids seize a third as much knowledge. |

- **Building:** a commons needs **2 pledges** (Build commons orders). They can come from one
  community on two days or from two communities. Each pledge costs 3 turns + 20 supplies,
  10 credit, 10 knowledge and gives +30 score. If you can't afford the resources the pledge fails
  (publicly) and the turns are spent.
- **Health:** a built commons starts at 1000 health and loses 60 per day. Maintain adds 50 per
  turn; another Build order on a built commons adds 300. At 0 it **goes dark**: unbuilt, pledges
  reset.

---

## 7. Campaigns, grip and respite

A campaign is direct action against one house in one region. **You don't need presence there**:
anyone can campaign anywhere (this is how a whole table defends a region against a crackdown).

- **Power** = turns × 4 × (1 + people/200), people capped at 300. **Doubled** (×8 instead of ×4)
  if one of your focuses counters that house:

  | House | Countered by |
  |---|---|
  | Creditor House | Mutualists |
  | the Watch | Weavers |
  | the Patronage | Archivists |
  | the Ministry of Continuity | Makers, Growers |

- **Effects:** that house's grip in the region −50% of power (× the table scale, below); compliance −25% of power; Concord
  legitimacy −power/40; you gain +1 trust per turn and +6 exposure per turn (Wardens +3); your
  score rises by the grip actually removed.
- **Respite:** the campaigned house's grip does **not recover** in that region on the day of the
  campaign and the following 3 days.
- **Grip recovery:** otherwise, every day each house's grip in every region creeps back by up to
  3 (scaled by legitimacy: 3 at full legitimacy), and compliance by 2.

- **Table scale (rules-4 ages):** grip cuts from issues and campaigns are multiplied so that a
  small table or a short age has a fair chance, and a crowded one doesn't win in a fortnight:
  **max(0.85, 1.18 × r^1.25 × √(60 ÷ age days))**, where r = 2 ÷ (standing communities per region),
  capped at 6×. With 6 communities in 6 regions over 30 days that's ≈ 4×; with 12 in 6 over 60
  days ≈ 1.2×; with 50+ per 12 regions, 0.85×. It changes as communities join or shatter; the
  brief always shows the actual cut of each issue and campaign turn.

Issues cut all four houses at once; campaigns hold one house down. Respite is what stops your
progress melting away overnight.

---

## 8. Pacts, bonds and betrayal marks

Two kinds of pact:

| Pact | Means |
|---|---|
| **Truce** | You promise not to Contest or Poach each other. |
| **Alliance** | A truce, plus **shared presence** (each of you may tackle issues, build and maintain where the other has influence), **mutual defence** (an ally's influence in a region strengthens your defence there) and **open books** (you see each other's exact figures). |

- **Offer** (1 turn): choose kind, bond (credit, ≥ 0) and length (3–30 days). Your bond is locked
  now. The other side sees the offer privately the next day and can **accept that day** (1 turn,
  locks the same bond). If they don't, it lapses and your bond comes back.
- If you can't pay the bond when the order resolves, the offer or acceptance fails (privately).
- You can't offer a second pact to someone you already have an offer or pact with — except to
  renew a pact that ends within a day.
- **Kept:** when the term runs out both bonds come back and both sides get +5 trust. A pact also
  ends as kept if either side is shattered.
- **Broken:** openly (Break pact), or by attacking your partner (Contest/Poach), being caught
  informing on them, or breaking their seal as their keeper (rules-2+). The breaker's bond goes
  to the partner (who also gets their own back), the breaker loses **a quarter of their trust**
  and gets a permanent public **betrayal mark**. Everyone sees it in the Chronicle.
- **Betrayal has teeth:** a Contest against your own pact partner breaks the pact but strikes
  with **double force** and ignores siege rallies and allied defence.

---

## 9. Conflict between communities

Neither side may be under newcomer protection (§13). Every conflict feeds the Concord.

- **Divide and rule:** each Contest raises **every** house's grip by **10** in that region; each
  Poach (and each caught scout or informer) does the same in the target's home region.

**Contest** (×turns) — take a rival's influence in a region where they have some.

- Attack = 3 × turns + a random 0…3 × turns.
- Defence = their influence there / 8 + a random 0…(influence / 8); +50% if they are Wardens.
  Their allies' influence there / 8 is added (not against a betrayal attack).
- **Sieges:** each further attack on the same community in the same region on the same day
  faces a stronger defence (+50%, then +100%, …).
- If attack > defence you take 2 × (attack − defence) influence (at most all of theirs) and they
  lose 20 morale. Either way you gain +5 exposure per turn.

**Poach** (×turns) — lure members from a community whose morale is **below 550**.

- Moves turns × (550 − their morale) / 100 people to you, at most a quarter of their members.
  You lose 2 trust. Above 550 morale nobody comes.
- (The order list in `ug-sim tf brief --rules` says 450 in one place; the engine uses 550.)

---

## 10. The Concord

The base Concord is a deterministic engine (no AI): it raids, and it recovers.

**Who it looks at.** Each house ranks the communities that are not protected by
exposure × (their influence weighted by that house's grip in each region), with some randomness,
and looks at the top few. How many: 1 + (total people + trust of all communities) / 600 — so the
bigger the undergrowth grows, the more communities each house watches.

**Raids.** For each community a house looks at, the raid chance is its **exposure / 10 %**
(Watch: halved if a Mesh runs in your home; Wardens: ×3/4). A community can be raided at most
**once a day** (twice during ratification). A raid costs −30 morale plus:

| House | Raid |
|---|---|
| Creditor House | freezes 30% of credit + 5 (a third of that with a Ledger at home); −10 supplies |
| the Watch | arrests 8% of members (at least 1); +80 exposure |
| the Patronage | buys off a leader: −(20% of trust + 2) trust; −40 extra morale |
| the Ministry | confiscates 25% of knowledge (a third with a Vault at home) and 15% of supplies |

Every raid costs the Concord 4 **legitimacy**; it recovers 6 per day. Campaigns also erode it.
Low legitimacy makes recruiting easier and slows grip recovery.

The Overview and the brief show how many houses are eyeing you and your rough raid chance.

**Crackdowns (rules-6).** Once a third of the regions are free, the Concord pushes back. Each day
it announces a **crackdown for the next day** on one of the two freed regions closest to falling
back (the Chronicle, the Overview's ⚠ lines and the map say which). When the day resolves, every
house's grip there rises by **200** — less the grip that **campaigns in that region that day**
cut. Campaigns count in full even when a house's grip is already 0, so holding a freed region
with campaigns is what defends it. Bots with presence there put a third of their turns into it.

**Played houses (rules-9).** An age may seat players — AI or human — on the Concord's houses.
A seated house chooses each day whom it watches (its raids land only on them) and may announce a
crackdown for the next day in one region: **+400 to that house's grip** there, less what campaigns
**against that house** in that region cut that day. **(rules-10)** The Concord makes **one** crackdown a day in
total (the region most houses propose), only where the average grip is **below 450**; each costs
it 15 legitimacy, and the lower its legitimacy, the more campaigns blunt a crackdown
(×(2 − legitimacy/1000)). When the Concord holds, its seats vote on the next age. The ⚠ line says which house to campaign
against. Seated houses see only what is public. Without seats, the automatic crackdowns apply.

**The Watch listens (rules-6).** Every **public** message you post raises your exposure by
**10** (at most 3 messages a day count, so +30). Private messages and private groups cost
nothing — plot there. (Messages only heard over Delivery and never reached the world log don't
count either; every client must agree on the world.)

---

## 11. Intelligence

**Fog of war.** You see exact people, trust, morale and exposure only for yourself, your allies,
and communities you have a scout in. For everyone else you see rounded figures and a morale word
(collapsing < 250, low < 450, fair < 700, high). Scores, influence, pacts and betrayal marks
are public. When the age ends, everything is shown exactly.

**Scout** (×turns) — plant an observer.

- Success chance 40% + 10% per turn, at most 90%; −25% against Wardens.
- On success you see the target exactly for the next 5 days.
- On failure: half the time the scout is **caught** (public scandal), otherwise it slips away.
- Each day a planted scout may be caught: 10%, +20% vs Wardens, +10% if a Mesh runs in the
  target's home.
- Caught: you lose 10% of your trust, it's in the Chronicle, divide and rule in their home.

**Inform** (1 turn) — sell a rival to the Concord.

- Their exposure +250. You get 30 credit — or 80 if the Patronage offered you a bribe for that
  target the day before.
- Chance of being **caught**: 20% (+20% vs Wardens); **certain** if they have a scout inside you.
  Caught: public, −1/3 of your trust, a betrayal mark, any pact with them broken, divide and rule
  in their home. You keep the credit.
- Not caught: they only learn that *someone* informed on them.
- Inform is not blocked by newcomer protection.

**Patronage bribes.** On about half of all days (when 3+ communities are alive and someone has
scored) the Patronage quietly picks the hungriest or unhappiest community (not the leader) and
offers 80 credit to inform on the **current score leader** — valid on the next day only. You see
it in your private feed.

**How secret is "secret"?** Aid, informing, scouting results, bribes and private messages are
kept out of the public Chronicle; each day's secrets are sealed as a hash in the world state, and
**the archive opens when the age ends** (§15). In shared worlds today there is no referee: once
orders are revealed they sit in the world log, and a technically minded player who folds the log
could read them. The game shows each player only what their community knows; truly anonymous
covert acts are a planned change (ADR-0020).

---

## 12. Score and the Accord

### 12.1 Score

Score measures contribution to the cause:

- grip removed by issues you helped solve (split by your share);
- grip actually removed by your campaigns;
- +30 per commons pledge;
- aid given (value/15, Envoys value/8).

**Nothing else scores.** Produce, Trade, Gather, Recruit, Lie low, Maintain, Contest, Poach,
Scout and Inform earn no score themselves — they keep you fed, present and safe so that your
issues, campaigns, pledges and aid can. A tier-*t* issue is worth roughly 4 × 16 × *t* score (×
the table scale), shared by everyone who worked on it in proportion to their progress.

### 12.2 Winning the age

- A region is **freed** when its average grip (of the four houses) is **below 350**.
- When at least **667‰ of the regions** (rounded up) are freed at the end of a day, the
  **Accord is put to ratification**. The count must hold at the end of a number of consecutive
  days set by the age — the **hold** (8 in new ages; the header shows "held N / hold").
- While ratification runs, the Concord cracks down: each house watches **twice as many**
  communities and the raid cap doubles to 2 a day.
- If the freed count drops below the threshold on any day, the ratification collapses and the
  count starts again.
- **Accord ratified:** the undergrowth wins together. Three communities become the Accord's
  **authors** — they vote on the next age and enter the hall of fame. **(rules-6)** The two
  best-scoring **players** take two of the seats; the third goes to the best score left (bot or
  player). Older ages: the top 3 by score. The Overview shows who would author it today.
  **(rules-7)** Their vote moves each setting of the next age by at most one step: days ±25%,
  day length / reveal window / break ×0.5–×2, regions ±2, bots ±25%. The Concord's strength
  adjusts itself (harder after an Accord, easier after the Concord holds). Ending the chain needs
  every author. **(rules-8)** A value wins with a majority of the authors who voted; the next age's
  minimum number of players can move by ±2.
- **Concord holds:** if the age reaches its last day without a ratified Accord.

Regions you need, because 667‰ rounds up a little above two thirds:

| Regions | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 12 |
|---|---|---|---|---|---|---|---|---|
| Freed regions needed | 3 | 3 | 4 | 5 | 5 | 6 | 7 | 9 |

The header always shows "freed / total · need N".

---

## 13. Newcomer protection

- A new community is **protected for 10 days** from when it enters the world (in a shared world:
  the day boundary after you join; joins before the start count from day 1).
- Protected communities **cannot be raided**, **cannot be contested or poached** — and **cannot
  contest or poach** anyone themselves.
- Protection does not stop scouting, informing, aid or pacts.

---

## 14. Upkeep, food, morale and shattering

Every day, after the Concord acts:

- **Fear:** if exposure is above 400, morale falls by (exposure − 400) / 20.
- **Exposure fades:** −10 per day, and another −20 if you have influence in a region with a Mesh.
- **Eating:** members eat **people / 3** supplies.
  - Not enough: you lose (shortfall / 2 + 1) members to the diaspora, supplies drop to 0, and
    morale falls by 60.
  - Fed: morale +15 per day, up to 800. (Gather, finished issues and aid you receive can raise
    it further, to 1000.)
- **Morale collapse:** below 250 morale, 5% of your members (at least 1) leave each day.
- Other morale changes: +30 per issue you help solve; +20 when aided; +40 per Gather turn;
  −30 per raid; −20 when someone contests you successfully; −60 if you sealed orders but they
  were never revealed (shared worlds).

**Shattering.** A community with **2 or fewer people**, or **no influence anywhere**, is
**shattered**. Its members go to the **diaspora** (a pool any community's Recruit draws on), its
influence vanishes, and its pacts end. The founder keeps the name, history and reputation; the
player can watch the age to its end.

---

## 15. Sealed orders and the archive (shared worlds)

- **Commit and reveal.** In the order window your client seals your orders (encrypted, with a
  hash). In the next reveal window it publishes the one-time key. Every client then folds the
  same log into the same world.
- **No commit:** you simply did nothing that day; turns bank.
- **Committed but never revealed:** your orders are void, you lose **60 morale**, and the
  Chronicle says you "committed orders but never revealed them".
- **Keepers (rules-2+).** You may name up to **5 keepers** — other players who each get an
  encrypted copy of your day's key and reveal for you if you're offline. If your seal is never
  opened, every keeper who was **active in that reveal window** (posted anything) and did not
  report their copy as unopenable has **broken the seal**: public Chronicle line, −1/4 trust, a
  betrayal mark, and any pact with you broken (bond forfeit). Then you are the victim and are
  spared the −60 morale. Keepers who weren't around are not punished ("Nobody kept X's seal").
  Nothing can prove a keeper peeked early — choose people you trust.
- **The archive opens.** Each day's secret log is sealed (SHA-256) into the world state. When the
  age ends the secrets are public and verifiable. **(rules-2+)** Each client also publishes its
  per-age encryption secret, which opens **all private messages** that player sent or received.
  You can hide during the age — not from history.

---

## 15b. Issue trees (rules-12)

An age may carry an **issue tree** instead of random issues (the region screen's ISSUE TREE tab
and the brief's TREE lines show it):

- **A common layer** in every region: slots such as *money*, *food*, *network*, *welcome* (tier 1),
  *making*, *safety* (tier 2) and *finance* (tier 3). Each age draws one option per slot (the rent
  pot, the savings jar…), the same everywhere.
- **A layer per region type** (the port, the Ministry quarter, the mill town…), tiers 3–5, ending in
  a **capstone**, and one **keystone** that also needs an issue in a bordering region.
- **An issue opens** when everything it requires is solved in the region (or in a bordering one,
  for keystones), the commons it needs stand there, and its **tier gate** holds: tier 3 waits for
  every common tier-1 issue in the region, tier 4 and up for every common tier-1 and tier-2 one.
  If a requirement breaks (a dismantle, a collapsed commons), the issue **pauses** and keeps its
  progress.
- **Solved issues stay solved.** Some give **perks** — to everyone in the region (fewer raids,
  more recruits, stronger campaigns against one house, slower grip recovery, less food upkeep) or
  to its top contributors (more from PRODUCE, better trade).
- **Perks need upkeep:** **KEEP** (1 turn, presence needed) at least every 4 days, or the perk
  lapses. A house of the Concord can **dismantle** a solved issue nobody kept for 2 days: it
  reopens at half its progress, its perk is gone, what depended on it pauses (once a day for the
  Concord, every 3 days per house, 20 legitimacy; never a capstone in a freed region).
- **Tree v3 (rules-14): every issue moves a number.** Every issue has an effect, small for the
  first steps. New ones: **free time** (+1 turn a day for its top contributors, or for everyone
  living in the region; at most +4 a day from all perks), **home production** (+1 supplies or
  credit per PRODUCE turn for everyone living there), **food** (people living there eat less),
  **momentum** (issue progress in the region +10%) and **cheaper pledges** (a tool library). The
  ISSUE TREE tab shows each issue's effect in words.
- **Services need tending (tree v4).** Issues that give free time, food or production are
  **services**: they keep working while their region is **tended** — 2 turns in total from
  anyone present every 4 days (TEND, the turns pool; agree who puts them in). Every other effect
  works for good once solved. A region tended in the last 2 days can't be dismantled.
- **In tree v4 the Concord can't dismantle** (it never did in six test ages), and **tree ages hold 5
  days** instead of 6 (v4 freed as many regions as plain ages, but later).

## 16. Rules versions

Each shared world records the rules version it was published for.

| Version | Ages | Adds |
|---|---|---|
| rules-1 | test-flight ages 1–2 | the base game; messages addressed to one player are public |
| rules-2 | age 3 onward | keepers and broken seals; a region never has two open issues with the same need; private messages and groups |
| rules-3 | age 3 onward | per-age encryption keys; private talk opens with the archive |
| rules-4 | age 6 onward | grip cuts scale with the table and the age's length |
| rules-5 | age 9b onward | timelocked seals: anyone can reveal once the drand round passes |
| rules-6 | from 2026-12 | crackdowns, the Watch listens, two Accord author seats for players, the map |
| rules-7 | after age 12 | the next age's settings move by bounded steps; ending the chain needs every author |
| rules-8 | after age 12 | an age waits for its minimum number of players; votes count among the authors who voted |
| rules-9 | from age 13 | Concord seats: AI or human players run the houses |
| rules-11 | 2026-12-05 | the Concord's states of emergency (blackout, devaluation, bank closure), ages with `--emergencies` (hold 5) |
| rules-12 | 2026-12-06 | issue trees (§15b), ages with `--issue-tree` |
| rules-13 | 2026-12-07 | a join before a day's order window opens enters that day |
| rules-14 | 2026-12-08 | issue tree v3: every issue moves a number; free time, home production and food (§15b) |
| rules-15 | 2026-12-09 | seals open from the day's drand beacon: no reveals needed, one entry per player per day (ADR-0047) |
| rules-10 | after age 13 | one Concord crackdown a day, only on (nearly) free regions, costing legitimacy; the Concord's seats vote when it wins |

Today's app applies each rule to ages published for that version or later (the age's settings
switch them on). If an age was published for newer rules than your app understands, the app warns you to
update: your view of the world could differ from everyone else's.
