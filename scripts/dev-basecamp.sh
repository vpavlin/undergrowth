#!/bin/sh
# Run the Undergrowth app in a standalone Basecamp on its own Xvfb display,
# with hot reload of the view from source. Screenshots: scripts/shot.sh NAME.
#   BASECAMP=/path/to/bin/LogosBasecamp scripts/dev-basecamp.sh
# Build the install roots first (dev variant, matching a dev Basecamp build):
#   (cd modules/undergrowth_core && nix build .#install -o /tmp/ugbc/core-install)
#   (cd modules/undergrowth      && nix build .#install -o /tmp/ugbc/view-install)
set -e
REPO=$(cd "$(dirname "$0")/.." && pwd)
W=${UG_DEV_DIR:-/tmp/ugbc}
D=${UG_DISPLAY:-:91}
: "${BASECAMP:?set BASECAMP to a LogosBasecamp binary}"
mkdir -p "$W"
Xvfb $D -screen 0 1600x1000x24 >"$W/xvfb.log" 2>&1 &
echo $! > "$W/xvfb.pid"
sleep 1
DISPLAY=$D LANG=C.UTF-8 LC_ALL=C.UTF-8 setsid "$BASECAMP" --user-dir "$W/user" --width 1600 --height 1000 \
  --module "$W/view-install" --modules-dir "$W/core-install/modules" \
  --qml-source undergrowth="$REPO/modules/undergrowth" >"$W/bc.log" 2>&1 &
echo $! > "$W/bc.pid"
echo "Basecamp on $D (logs: $W/bc.log). Stop: kill \$(cat $W/bc.pid) \$(cat $W/xvfb.pid)"
