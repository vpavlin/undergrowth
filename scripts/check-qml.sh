#!/bin/sh
# check-qml.sh — fail if any view's QML doesn't parse (0.9.5 shipped a view that didn't load).
# Uses qmlformat from Qt 6 (nix: qt6.qtdeclarative); run before every release.
set -eu
Q=$(command -v qmlformat || ls /nix/store/*-qtdeclarative-6*/bin/qmlformat 2>/dev/null | head -1)
[ -n "$Q" ] || { echo "qmlformat not found (nix shell nixpkgs#qt6.qtdeclarative)"; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
fail=0
for f in "$root"/modules/*/Main.qml "$root"/modules/*/*.qml; do
  [ -f "$f" ] || continue
  if ! "$Q" "$f" >/dev/null 2>/tmp/check-qml.err; then echo "✗ $f"; cat /tmp/check-qml.err; fail=1; fi
  # qmlformat accepts names the QML engine refuses at load time (0.9.9 dev: `var short` blanked the view).
  if grep -nE '\b(var|let|const|function)[[:space:]]+(short|int|long|float|double|char|byte|boolean|final|native|goto|abstract|synchronized|throws|transient|volatile|enum|class|package|private|protected|public|interface|implements|static)\b' "$f"; then
    echo "✗ $f: reserved word used as a name (above)"; fail=1
  fi
done
[ $fail = 0 ] && echo "QML parses: ok"
exit $fail
