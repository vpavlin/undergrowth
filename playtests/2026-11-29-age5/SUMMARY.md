# Test flight age 5b — 100 communities, 5-minute days (2026-11-29)

World `http://files.pi5.office.mesh/undergrowth-tf/age-5b` (ac686369), rules-5, succession rule
(15-min break). 30 days of 5 minutes (3½ min orders + 90 s reveal), 12 regions, 90 bots.
Players: five Sonnet AI players from proteus (Ruth/The Millrace, Priya/Night Library,
Tomás/Saltroad Assembly, Viktor/Hearth & Hammer, Mei/Lantern Co-op — `report-*.md`) and five
**LLM players** from pi5/jimmy (Tram Shed Nine, The Long Shelf, Kettle Row, Overgrown Depot, The
Sixth Bell — reports and diaries: see below). (A 10-minute `age-5` was published first and
abandoned when the owner asked for faster days.)

## Outcome
**The Concord held.** 7 of 12 regions freed at the end (Coldwater, Fernhollow, Greyport,
Harrowgate, Ironbridge, Juniper Flats, Kettlemoor); 9 needed and held 5 days. Brinemouth (393) and
Lowmarket (371) were close. Leader: The Sixth Bell (~1100), then The Millrace (1034), Night
Library (998).

**Survival: 7 of 10 players lasted the age** (age 4: 2 of 11). Shattered: Lantern Co-op (day 14,
five bots pushed it out of Dunmere in one day), Saltroad Assembly (day 15), Hearth & Hammer
(day 27). All five of pi5's LLM players survived.

**5-minute days worked**: every player sealed and revealed every day; nobody missed a 90 s reveal
window.

**Succession worked**: at the end "Test Flight · Age 2" appeared at `w-fdad0c79…`, seeded from the
final root, starting after the break, eased because the Concord won (table reference 2000 → 2300).
No authors → no vote. Priya ran `tf next`: "made sense, but carried no author input".

## Findings
1. **Influence losses aren't explained.** Four of five reports: influence "drained", "fell from
   120 to 48", "lost 117 in Ashford", "0 everywhere by the next brief — never said why". In the
   engine only pushes (Contest) and shattering remove influence; the push lines are in the
   Chronicle but buried among ~100 communities' events (and trimmed). → A personal line at the top
   of the brief: "yesterday you lost 46 influence in Fernhollow to The Tinkers' Hall".
2. **Bots fighting bots re-close freed regions.** Each Contest raises every house's grip by 10 in
   that region (divide and rule); with ~90 bots, freed regions slid back and the freed count went
   up and down (Priya). This is what kept the Accord out of reach.
3. **Shatter warnings came, but late or unheeded.** Tomás saw the first SHATTER RISK on day 13 and
   didn't act; Viktor "one day before". → warn earlier (e.g. strongest presence < 100 once
   unprotected) and say who pushed you.
4. **Redirected / void TackleIssue still costs days.** Issues solved by others before the fold
   redirect your turns; Viktor named the wrong region two days running (the refusal stopped the
   seal, and his loop didn't notice). → say "NOTHING WAS SEALED" loudly on a refused orders call;
   flag likely-redirected orders at seal time.
5. **Players cooperate.** Truces and mutual keepers across both machines' players; nobody
   contested another player; joint solves (Night Library + The Long Shelf, tier 3).
6. **Way back after shattering** asked for again (Mei, Tomás, Viktor) — owner wants to brainstorm.

## pi5/jimmy's LLM players
Model deepseek-v4-1-flash via `pi -p`, one call per day, 31 decisions each, **zero scripted
fallbacks**, four refusals in 30 days (one-turn overruns, fixed on retry). Scores: The Sixth Bell
1124, Kettle Row 961, The Long Shelf 698, Tram Shed Nine 680, Overgrown Depot 643; all five lasted
the age. Reports and diaries: `jimmy-report-*.md`, `jimmy-diary-*.txt` (their own words; read
the diaries for confusion).
- **Lost days**: several say sealed orders "vanished" — sealed, but never revealed. Cause: a
  reveal happens only when the client runs in the 90 s reveal window, and late in the age one
  cold `tf status` took **35 s** (829 entry files fetched one by one). → fixed: parallel fetches
  + an on-disk entry cache (`~/.cache/undergrowth`, `UNDERGROWTH_CACHE`): cold 2.6 s, warm 0.23 s.
  Still wanted: say plainly in the brief when your reveal failed.
- Pacts: offers that sit unanswered for days; show pending offers and their history.
- Show the turn budget before submitting; make the Accord arithmetic visible early.
- `tf next` needs `--id` (a player session) — should work with `--world` alone.
