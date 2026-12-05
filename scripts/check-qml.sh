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
done
[ $fail = 0 ] && echo "QML parses: ok"
exit $fail
