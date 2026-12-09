# ADR-0046: Sponsored ages and issues; the Accord directs the fund (proposal)

- **Status:** Proposed (design only; nothing implemented)
- **Date:** 2026-12-09
- **Context from:** the owner (2026-12-09): "is there space in Undergrowth to make money — not for me,
  for the protocol — so we can pay people who build around it?"; "I like the idea of
  ages/worlds/issues being sponsored and giving the winners the ability to decide/weigh in."
- **Builds on:** ADR-0029 (the age program on LEZ), ADR-0030 (succession: the Accord's authors vote
  between ages), ADR-0042/0044 (the issue catalogue), ADR-0045 (mini-games).

## Context

Undergrowth is a co-operative game about building a parallel society against an extractive
Concord. Money that buys advantage (speed, turns, resources) or that is raised by lending players'
deposits for yield would contradict the game and break its fairness: the Accord's authors are the
top contributors, so paying for progress would buy authorship. Rejected for that reason:
paid day-skips, selling turns/resources, a prize pot for winners, staking deposits for yield, a
token.

Real costs already exist (AI Concord and AI players need model credits — a test run was voided on
2026-12-08 when the account ran dry), and we want to pay people who build for the game: issue
authors, mini-game makers, AI-player and tool builders.

## Decision (proposed)

1. **Sponsors, not players, bring the money.** Three things can be sponsored:
   - **An issue.** A project, a Logos Circle or a foundation puts a real problem into the
     catalogue: title, short description, the in-game effect (ADR-0044), and **source + link**.
     Shown as "sponsored by X" on the issue's panel. It is drawn like any other issue (a slot
     option or a regional issue); sponsorship buys presence in the catalogue, never a better effect.
     Catalogue review (the between-ages vote, ADR-0042 §1) can refuse an issue.
   - **An age.** A sponsor funds a whole age (a public season, or a private age for its community)
     and names its theme. It pays the running costs (hub, AI Concord, AI players) and the fund.
   - **The fund itself** — donations without a theme.
2. **The Accord directs the fund.** Each sponsored age has a **fund** (held by the age's LEZ
   program, ADR-0029). The age's outcome decides who directs it:
   - **Accord ratified:** its authors — the top contributors, the players who made it happen —
     propose and vote how the fund is split among **eligible recipients** (see 3), in the break
     after the age, with the same signed `Vote` entries as ADR-0030. The Accord text records why.
   - **Concord wins:** the fund rolls over to the next age's fund (the city stays as it is; nobody
     gets to direct it). A share may be set aside for running costs.
   Players are rewarded with **a say**, not with money: they never receive the fund themselves.
   That keeps it a co-operative game (and outside gambling/prize law).
3. **Who can receive.** A public list, fixed before the age starts, of:
   - the **builders of this age**: authors of issues that were drawn and solved, makers of the
     mini-games played, maintainers of the hub/AI players used (weighted by use, published);
   - **projects named by sponsors** (e.g. the real projects behind sponsored issues);
   - **running costs** for the next age (hosting, model credits).
   The list and each recipient's address are part of the age's published config (its hash is the
   world id), so nobody can add themselves later.
4. **Mechanics.** The fund lives in the age's LEZ program: deposits from sponsors during the age;
   after ratification, the program pays out per the authors' majority vote (signed votes are
   already in the log; the program checks them against the authors list the fold computes —
   needs the program to read or be told the final authors, an open question with ADR-0029).
   Before LEZ: a published multisig and a manual payout, with the vote public.
5. **Start small:** one sponsored issue set and a small fund in the next public age, paid out by
   hand per the authors' vote. Learn whether authors take the vote seriously and whether sponsors
   find it worth it, before building the program side.

## Consequences

- Money and the fiction point the same way: the undergrowth wins the right to decide where real
  resources go. The game becomes a small public-goods allocation mechanism — a reason for
  sponsors to fund it beyond advertising.
- Builders get paid from what the community directs, not from a token.
- **Risks:** a sponsor-heavy catalogue turns issues into ads (catalogue review and "no better
  effect" guard it); vote capture by a few authors (authors are 3–5 people: publish the vote,
  require written reasons in the Accord, cap any one recipient's share); collusion to ratify just
  to direct money (the Accord is hard to win; watch for it); legal/tax treatment of the fund and
  payouts per jurisdiction — needs advice before real money.
- Work: sponsored fields in the catalogue and the issue panel; recipients and fund in the age
  config; the payout vote (reusing ADR-0030); later the LEZ program's fund and payout.
- Not decided: minimum fund size worth a vote; whether non-author players get a smaller voice
  (e.g. every player who sealed ≥ 70% of days); the running-costs share.
