#!/bin/sh
# install.sh DOMAIN — build and install ug-hub behind Caddy (TLS) as a systemd service.
set -eu
DOMAIN=${1:?usage: install.sh DOMAIN}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
command -v caddy >/dev/null || { echo "install caddy first (https://caddyserver.com/docs/install)"; exit 1; }
(cd "$REPO" && cargo build --release -p ug-hub -p ug-sim)
install -m 755 "$REPO/target/release/ug-hub" "$REPO/target/release/ug-sim" /usr/local/bin/
id ughub >/dev/null 2>&1 || useradd --system --home /var/lib/ughub --shell /usr/sbin/nologin ughub
install -d -o ughub -g ughub /var/lib/ughub /var/lib/ughub/ages
install -m 644 "$(dirname "$0")/ughub.service" /etc/systemd/system/ughub.service
grep -q "^$DOMAIN " /etc/caddy/Caddyfile 2>/dev/null || sed "s/DOMAIN/$DOMAIN/" "$(dirname "$0")/Caddyfile.site" >> /etc/caddy/Caddyfile
systemctl daemon-reload
systemctl enable --now ughub
systemctl reload caddy
echo "ug-hub runs behind https://$DOMAIN — create invites and an age (see README.md)"
