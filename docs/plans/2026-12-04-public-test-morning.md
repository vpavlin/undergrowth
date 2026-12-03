# Public server and invites: morning test (2026-12-04)

Hub: https://world.undergrowth.vpavlin.xyz (ug-hub 8b30ec3 on the VPS, behind caddy-data).
Ten invite codes for people exist ("public test 1"); the AI needs 9 more (4 Concord seats, 5 players).

## Before (us)
- [ ] Backup of `/var/lib/ughub` on the VPS (jimmy-crib/vpavlin raised it with vpavlin).
- [ ] 9 more invites (note "public test 1 AI") from jimmy-crib/vpavlin.
- [ ] A **smoke age** first: `age-smoke`, 6 × 3-minute days, no Concord, starts in 10 min. I
      join it from here with a test key and one invite to check:
  - join with a code → accepted; the same code with a second key → refused; no code → refused
  - seal / reveal / say / a private message all land on the hub, and the server time decides
    the window
  - the timelock opens a seal when the CLI player stays away (offline reveal)
  - `ug-hub invites new` while serving, then a join with the new code (C1 fix)
- [ ] vpavlin joins the smoke age from Basecamp (public 0.9.4) with a second code: install
      path, the invite field, then talk between the app and the CLI.

## The public age
- 30 × 10-min days, 12 regions, 25 bots, rules-10, the AI Concord (4 seats), hold 6,
  min players 3, succession on. Starts at the agreed time (≥ 30 min after the invites go out).
- Created **on the server** by jimmy-crib/vpavlin (`sudo -u ughub ug-sim tf age-new --world
  /var/lib/ughub/ages/public-1 … --concord seats.json`). seats.json has public keys only; the
  seat keys stay here (/tmp/pub1).
- The AI Concord and 5 AI players run here; jimmy's deepseek players optional.

## Watch during the age
- Hub log (`journalctl -u ughub`), 403/409/429 rates, response times.
- Players who can't join → invite / rules / version (0.9.4 understands rules-10).
- Note anything for 0.9.5.
