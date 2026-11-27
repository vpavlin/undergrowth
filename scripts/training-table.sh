#!/usr/bin/env bash
# Set up a training table: a local Undergrowth world in a folder, with bot
# communities and (optionally) AI players who join through the command line.
# You play it from Basecamp by typing the folder path into the world address
# field. See docs/AI-PLAYERS.md.
#
#   scripts/training-table.sh [options]
#
#   --dir DIR          world folder (default: ~/undergrowth-training); must not hold an age yet
#   --name NAME        name of the age (default: "Training table")
#   --days N           length of the age in days (default: 20; the engine allows 5-150)
#   --day-secs S       length of one day in seconds (default: 300)
#   --reveal-secs S    reveal window at the start of each day (default: 60)
#   --start-in S       seconds until day 1 starts (default: 120)
#   --bots N           bot communities (default: 4, at most 8)
#   --regions N        regions (default: 6, 3-12)
#   --ais N            AI players to set up (default: 0, at most 6)
#   --agent-cmd CMD    command that runs one AI; the prompt is appended as its last
#                      argument (default: claude -p --allowedTools Bash)
#   --disclose         AI players say they are AIs if asked (default: they play like
#                      people and never mention being an AI in chat)
#   --dry-run          create the world and the prompt files, but launch nothing
#   -h, --help         this help
#
# Environment: UG_SIM=/path/to/ug-sim to use a specific binary.
#
# Every AI you launch is paid for by whoever owns the agent's account (ADR-0012).
set -eu

REPO=$(cd "$(dirname "$0")/.." && pwd)
TEMPLATE="$REPO/docs/ai-player-prompt-template.txt"

DIR="$HOME/undergrowth-training"
NAME="Training table"
DAYS=20
DAY_SECS=300
REVEAL_SECS=60
START_IN=120
BOTS=4
REGIONS=6
AIS=0
AGENT_CMD="claude -p --allowedTools Bash"
DISCLOSE=0
DRY_RUN=0

usage() { sed -n '2,/^set -eu/p' "$0" | sed -e '/^set -eu/d' -e 's/^# \{0,1\}//'; }
die() { echo "training-table: $*" >&2; exit 1; }
need_num() { case "$2" in '' | *[!0-9]*) die "$1 needs a number, got '$2'" ;; esac; }

while [ $# -gt 0 ]; do
    case "$1" in
    --dir) DIR=${2:?--dir needs a value}; shift 2 ;;
    --name) NAME=${2:?--name needs a value}; shift 2 ;;
    --days) need_num "$1" "${2:-}"; DAYS=$2; shift 2 ;;
    --day-secs) need_num "$1" "${2:-}"; DAY_SECS=$2; shift 2 ;;
    --reveal-secs) need_num "$1" "${2:-}"; REVEAL_SECS=$2; shift 2 ;;
    --start-in) need_num "$1" "${2:-}"; START_IN=$2; shift 2 ;;
    --bots) need_num "$1" "${2:-}"; BOTS=$2; shift 2 ;;
    --regions) need_num "$1" "${2:-}"; REGIONS=$2; shift 2 ;;
    --ais) need_num "$1" "${2:-}"; AIS=$2; shift 2 ;;
    --agent-cmd) AGENT_CMD=${2:?--agent-cmd needs a value}; shift 2 ;;
    --disclose) DISCLOSE=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h | --help) usage; exit 0 ;;
    *) die "unknown option $1 (try --help)" ;;
    esac
done

[ "$AIS" -le 6 ] || die "at most 6 AI players (there are 6 personas)"
[ "$REVEAL_SECS" -lt "$DAY_SECS" ] || die "--reveal-secs must be shorter than --day-secs"
[ -f "$TEMPLATE" ] || die "prompt template not found: $TEMPLATE"

# The world folder, as an absolute path (Basecamp and the agents need the same one).
mkdir -p "$DIR"
DIR=$(cd "$DIR" && pwd)
[ ! -e "$DIR/age.json" ] || die "$DIR already holds an age — pick another --dir or remove it"

# ------------------------------------------------------------------ ug-sim
find_ug_sim() {
    if [ -n "${UG_SIM:-}" ]; then
        [ -x "$UG_SIM" ] || die "UG_SIM=$UG_SIM is not executable"
        return
    fi
    UG_SIM="$REPO/target/release/ug-sim"
    if [ -x "$UG_SIM" ]; then
        echo "Using $UG_SIM (rebuild with: cargo build --release -p ug-sim)"
        return
    fi
    echo "Building ug-sim (first run only)…"
    if command -v cargo >/dev/null 2>&1; then
        (cd "$REPO" && cargo build --release -p ug-sim)
    elif command -v nix >/dev/null 2>&1; then
        (cd "$REPO" && nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#gcc -c cargo build --release -p ug-sim)
    else
        die "need Rust (cargo) or nix to build ug-sim — or set UG_SIM=/path/to/ug-sim"
    fi
    [ -x "$UG_SIM" ] || die "the build did not produce $UG_SIM"
}
find_ug_sim

# ------------------------------------------------------------------- world
"$UG_SIM" tf age-new --world "$DIR" --name "$NAME" --days "$DAYS" \
    --day-secs "$DAY_SECS" --reveal-secs "$REVEAL_SECS" --start-in "$START_IN" \
    --npcs "$BOTS" --regions "$REGIONS"

# ---------------------------------------------------------------- personas
# slug | player | community | focus | character
PERSONAS='ines|Inés|Copper Lane Collective|Makers,Organisers|A community gardener turned organiser: warm and chatty, makes plans for everyone, trusts quickly and hates letting people down.
oskar|Oskar|The Lamplighters|Weavers,Wardens|A cautious retired engineer: rarely chats, keeps every promise, suspicious of big talk and of anyone who asks for too much.
hana|Hana|Millbrook Pantry|Growers,Envoys|A peacemaker: mediates quarrels, sends help to whoever is struggling, avoids conflict but defends friends fiercely.
rafael|Rafael|Ledgerless Union|Mutualists,Archivists|A competitive player: smooth talker, plays to win and to be an author of the Accord, enjoys a scheme, betrays when it is worth it.
bea|Bea|Night Shift Assembly|Organisers,Wardens|A first-time player: curious, asks the table questions, sometimes confused, learns as she goes.
teo|Teo|Inkwell Press|Archivists,Weavers|An activist: idealistic and intense, believes in campaigns against the Concord, rallies others, holds grudges against betrayers.'

if [ "$DISCLOSE" -eq 1 ]; then
    STYLE='PLAY LIKE A PERSON WOULD: skim the brief, trust your gut, small mistakes are fine; react to events; chat briefly in your own voice. You are an AI player and may say so if anyone asks — never pretend to be human.'
else
    STYLE='PLAY LIKE A REAL HUMAN: skim the brief, use gut feeling, small mistakes are fine; have feelings and react to events; chat casually and briefly in your own voice; never mention being an AI or a test in chat; treat the others as people.'
fi
DAY_DESC="$DAY_SECS seconds ($REVEAL_SECS s reveal window, then $((DAY_SECS - REVEAL_SECS)) s to seal orders)"

# Literal placeholder replacement (no regex surprises with /, & or quotes).
fill() {
    awk '
        function rep(s, k, v,    i, out) {
            out = ""
            while ((i = index(s, k)) > 0) { out = out substr(s, 1, i - 1) v; s = substr(s, i + length(k)) }
            return out s
        }
        {
            line = $0
            n = split("WORLD KEY NAME FOCUS PLAYER PERSONA STYLE UG_SIM DAYS DAY_DESC REPORT", ks, " ")
            for (j = 1; j <= n; j++) line = rep(line, "{{" ks[j] "}}", ENVIRON["P_" ks[j]])
            print line
        }' "$TEMPLATE"
}

AI_DIR="$DIR/ai"
if [ "$AIS" -gt 0 ]; then
    mkdir -p "$AI_DIR"
    chmod 700 "$AI_DIR"
fi

launched=""
i=0
while [ "$i" -lt "$AIS" ]; do
    i=$((i + 1))
    line=$(printf '%s\n' "$PERSONAS" | sed -n "${i}p")
    IFS='|' read -r slug player community focus character <<EOF
$line
EOF
    prompt="$AI_DIR/$slug.prompt.txt"
    P_WORLD="$DIR" P_KEY="$AI_DIR/$slug.key" P_NAME="$community" P_FOCUS="$focus" \
        P_PLAYER="$player" P_PERSONA="$character" P_STYLE="$STYLE" P_UG_SIM="$UG_SIM" \
        P_DAYS="$DAYS" P_DAY_DESC="$DAY_DESC" P_REPORT="$AI_DIR/$slug.report.md" \
        fill >"$prompt"
    echo "AI $i: $player — \"$community\" ($focus) · prompt $prompt"

    if [ "$DRY_RUN" -eq 0 ]; then
        # The prompt goes last on the agent's command line; output goes to a log.
        (cd "$AI_DIR" && nohup sh -c "exec $AGENT_CMD \"\$1\"" agent "$(cat "$prompt")" \
            >"$AI_DIR/$slug.log" 2>&1 </dev/null &
            echo $! >"$AI_DIR/$slug.pid")
        launched="$launched $slug"
    fi
done

# ------------------------------------------------------------------ how-to
cat <<EOF

The training table is ready: $DIR
  $DAYS days of ${DAY_SECS}s (${REVEAL_SECS}s reveal window); day 1 starts in about ${START_IN}s.

Play it from Basecamp:
  1. Open Undergrowth. If you are in another shared world, LEAVE WORLD first
     (after its reveal window — Basecamp follows one shared world at a time).
  2. In the world address field type:  $DIR
  3. OPEN, pick a name and focus, JOIN THE AGE — before day 1 if you can.

Watch the table from a terminal:
  $UG_SIM tf status --world $DIR
EOF

if [ "$AIS" -gt 0 ] && [ "$DRY_RUN" -eq 1 ]; then
    cat <<EOF

Dry run: nothing launched. To start an AI by hand:
  cd $AI_DIR && $AGENT_CMD "\$(cat $AI_DIR/<name>.prompt.txt)"
EOF
elif [ -n "$launched" ]; then
    cat <<EOF

AI players running in the background:$launched
  logs     $AI_DIR/<name>.log
  reports  $AI_DIR/<name>.report.md (written when the age ends)
  stop     kill \$(cat $AI_DIR/*.pid)
EOF
fi
