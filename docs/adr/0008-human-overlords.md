# ADR-0008: Volunteer human overlords on top of a deterministic base

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
A purely scripted enemy becomes predictable and gets "solved". Human overlords bring deception, bribery and adaptation. But human seats can go empty or inactive, and the recalculation must stay verifiable.

## Decision
- The **base Concord** is deterministic engine logic (ADR-0005) and is always active.
- Each house has **director seats** (one per house by default) filled by **volunteers**; a verifiable lottery picks among them if oversubscribed. No one is forced into the role.
- Empty seats, and seats inactive for a set number of days, fall back to the engine.
- Directors spend a daily **Attention** budget that scales with the parallel side's strength; **Legitimacy** penalises over-reaction.
- Directors have a shared goal (prevent the Accord) and **individual house scores**; they may **defect** mid-age.

## Consequences
- Asymmetric game: overlord UI and balance need their own design.
- Directors' orders are hidden (ADR-0007) and public in the archive afterwards, which allows auditing collusion.
