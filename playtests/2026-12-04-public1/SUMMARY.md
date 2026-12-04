# Public 1 — the first age on the public server (2026-12-04)

World `https://world.undergrowth.vpavlin.xyz/public-1` (ug-hub on the VPS, invite-only). 30 ×
10-min days, 12 regions, 25 bots, rules-10, the AI Concord on four seats, hold 6. Players: the
owner (Brnox, from Basecamp 0.9.4) and five Claude players (CLI); no other people joined.

**The Accord won on day 25**: 9 regions free from day 19/20, held 6 days. Legitimacy 1000 → 525.
Scores: Ink & Ledger 1953, Copper Kettle 1544, Commune 22 (bot) 1485, Brnox 1473, Thistle Ring
1396, Night Shift Union 1322, Seedline 1244. Authors: Ink & Ledger, Copper Kettle, Commune 22.

## The server
- Invite gate checked on the real server: no code → refused; wrong code → refused; valid code →
  joined (owner + 5 AI + 4 Concord seats); a used code on another key → refused.
- Seals, reveals, talk, private groups and Concord plans all went through the hub for 30 days;
  no errors seen by any player. Backup taken before the start.

## What we learned
1. **Easier than age 15** (won 5 days earlier with 6 players instead of 11): one private group of
   all six players, every crackdown answered. Fewer, tighter players coordinate better.
2. **The crackdown is a rallying call, not a threat** (the Concord: "this backfired every time").
   Announced a day ahead, blunted by anyone anywhere, and +400 on one house is only +100 on the
   region's average — by day 23 every free region was below 250, so no crackdown could matter.
   Players found that cutting the *other* houses (or solving an issue) defends as well as
   blunting the named one at "about 2 per turn". Concord asks: secret or preventive action in
   450–600 regions; limit blunting to those in/next to the region or cap it per community;
   raids that stop a community campaigning; a costly all-houses crackdown. → design discussion.
3. **Bug: pact offers made on day 1 vanished** (every AI player). To investigate in the log.
4. Asks: the crackdown line should say the region's average if unblunted and whether it stays
   free; the blunt rate for every house; warn before a push on your home region; how far each
   order moves the region average; score credit for blunting.
5. A bot took the third author seat (rule: two seats reserved for players) — working as designed.
