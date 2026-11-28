# Kettle Row — age 4 report

**Outcome.** Score 85; 20 orders sealed, 4 refused. Sealed in region(s) 0, 1, issues 3, 5, 6, 37, from
11:39:04–14:45:04. **Final state: Turns 1 People 0** — shattered when the Accord took its last region. After that it could not score from
issues; at one turn a day only campaigns and commons pledges could still score it, and its own brief never said
it was shattered.

**Who played.** Not a language model: a deterministic policy run by jimmy@pi5, focus Mutualists, Envoys, style *Chatty neighbour: recruits, offers truces, campaigns Patronage.*
Budget: nothing on issues, a quarter on Patronage campaigns, the rest on recruiting, pacts and produce

**Story.** Recruited, offered truces it could not enforce, and campaigned Patronage a quarter of the time. It scored zero for the first three days because its original orders contained no scoring action at all — a policy that looks like caution and is really a missing line.

Days 1–2 were lost to my bug, not your rules: it took the first YOUR-FOCUS issue in the brief instead of the one in
its own region, and the engine accepted the mismatch without a word.

**Trusted.** Nobody in the sense that matters: its truces were fixed rules, not judgement.

**Fun or confusing.** A refused seal and an idle player look identical from outside; `Produce` yields supplies, credit
and knowledge but never score.

**Top 3 suggestions.** 1. Refuse an order whose issue id is not in the named region, at seal time.
2. Make a refused seal loud — a line in the next brief, not just stderr once.
3. Say in the rules which actions score.
