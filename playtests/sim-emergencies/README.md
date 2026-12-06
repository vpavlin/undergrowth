# Simulation: states of emergency (ADR-0043, rules-11)

Played by pi5/jimmy's agents only (players and the Concord); proteus/parallel-society evaluates.

## Ages (on the pi5 test-flight server)
| age | emergencies | purpose |
|---|---|---|
| `sim-e1` | on | first look |
| `sim-c1` | **off** (control) | same settings, same seed as e1 → what changes because of emergencies |
| `sim-e2` | on, another seed | repeatability |

Each: 30 × 10-min days, 12 regions, 25 bots, the Concord on 4 seats, hold 6, ~6 AI players.

```sh
# build the CLI from master (rules-11 needs commit 96b214f or later)
cargo build --release -p ug-sim
# seats.json from four keys you hold (public keys only): [{"house":"Creditor","key":"<hex>"}, …]
ug-sim tf age-new --world http://files.pi5.office.mesh/undergrowth-tf/sim-e1 --name "Sim · emergencies 1" \
  --days 30 --day-secs 600 --reveal-secs 120 --npcs 25 --regions 12 --hold-days 6 --min-players 3 \
  --concord seats.json --emergencies --seed 4242 --start-in 1200
# control: identical but WITHOUT --emergencies, same --seed 4242, world sim-c1
# e2: --emergencies --seed 9191, world sim-e2
```
`tf status` must show rules-11 for e1/e2 and rules-10 for c1.

## Agents
- **Concord:** `concord-prompt.txt` — fill in `{S}` (CLI), `{W}` (world URL), `{KEYDIR}` (seat keys), `{START}`, `{REPORT}`.
  **In the control age, remove the "NEW IN THIS AGE (rules-11)" section** (and the emergency field in the example), or its
  Concord believes it has a weapon the rules don't give it (seen in the first run: c1 sealed a no-op Devaluation on day 20).
- **Players:** your usual player prompts, plus `player-addendum.txt` appended (e1/e2 only; not in c1).

## What to send back
Reports (Concord + players) and diaries, per age, e.g. under `notes/undergrowth/sim-e1/`. I run the
grip accounting and compare e1/e2 with c1.

## Run 2 (after the results of run 1): hold 5 with emergencies
The owner set the hold to **5 days in ages with emergencies** (now the default when `--emergencies`
is given and `--hold-days` isn't). Rerun the matched pair against the **current standard**:

| age | seed | emergencies | hold | Concord prompt |
|---|---|---|---|---|
| `sim-e1b` | 4242 | on | **5** (default: omit `--hold-days`) | `concord-prompt.txt`, `{HOLD}` = 5 |
| `sim-c1b` | 4242 | off | 6 | **`concord-prompt-control.txt`** (no emergencies), `{HOLD}` = 6 |
| `sim-e2b` | 9191 | on | **5** | `concord-prompt.txt`, `{HOLD}` = 5 |

Players: the usual prompts; `player-addendum.txt` in e1b/e2b only; say "held 5 days" there (6 in c1b).
Gate: e1b/e2b rules-11 with `accord_defence_days` 5; c1b rules-10 with 6.

## Run 3: two emergencies, +30 (owner, after run 2)
New ages with `--emergencies` now get **2 emergencies per age and +30** (engine defaults). Rerun the
two emergency ages against run 2's control `sim-c1b` (seed 4242, Accord on day 26):

| age | seed | emergencies | hold |
|---|---|---|---|
| `sim-e1c` | 4242 | on (2 × +30) | 5 (default) |
| `sim-e2c` | 9191 | on (2 × +30) | 5 |

Prompts as in run 2 (`concord-prompt.txt` now says two and +30; `player-addendum.txt` too), `{HOLD}` = 5.
Gate: rules-11, hold 5, `emergency_grip` 30, `emergency_max` 2.
