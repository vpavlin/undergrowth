# Simulation: issue trees (ADR-0042, rules-12)

Played by pi5/jimmy's agents only; proteus/parallel-society evaluates. Control: run 2's `sim-c1b`
(seed 4242, no tree, no emergencies, hold 6, clean prompt — Accord on day 26).

| age | seed | tree | emergencies | hold | Concord prompt | players |
|---|---|---|---|---|---|---|
| `sim-t1` | 4242 | **on** | off | 6 | `../sim-emergencies/concord-prompt-control.txt` + `concord-addendum-tree.txt` | usual + `player-addendum-tree.txt` |
| `sim-t2` | 9191 | **on** | off | 6 | same | same |

```sh
cargo build --release -p ug-sim     # master f87327b or later (rules-12)
ug-sim tf age-new --world http://files.pi5.office.mesh/undergrowth-tf/sim-t1 --name "Sim · issue tree 1" \
  --days 30 --day-secs 600 --reveal-secs 120 --npcs 25 --regions 12 --hold-days 6 --min-players 3 \
  --concord seats.json --issue-tree --seed 4242 --start-in 1200
```
Gate: `rules-12`, `accord_defence_days` 6, `config.issue_tree` present, no `emergency_grip`.
