# Deploying ug-hub (the world-log server for public ages)

ug-hub stores and serves the world log, decides the time (each entry's slot is its arrival
time) and accepts writes only from invited players. It can't forge entries; it can delay or
drop them. One small binary and a folder. See docs/ARCHITECTURE.md.

## What you need
- A Linux host with a public IP (x86_64 or arm64), ports 80/443 open.
- A DNS record, e.g. `world.undergrowth.example` → the host.
- Rust to build (or copy a built `ug-hub` and `ug-sim` binary).

## Install
```sh
sudo ./install.sh world.undergrowth.example      # builds, creates the `ughub` user, /var/lib/ughub,
                                                  # the systemd unit and the Caddy site (TLS automatic)
```

## Run an age
```sh
# invites (each code works once and binds to the key that uses it; safe while the server runs)
sudo -u ughub ug-hub invites new 20 --state /var/lib/ughub/invites.json --note "first public test"
# publish an age (on the server: written straight into the served folder)
sudo -u ughub ug-sim tf age-new --world /var/lib/ughub/ages/age-1 --name "Undergrowth · Public 1" \
  --days 30 --day-secs 86400 --reveal-secs 7200 --npcs 25 --regions 12 --hold-days 8 \
  --succession 86400 --min-players 3 --start-in 86400 [--concord seats.json]
```
Players open `https://world.undergrowth.example/age-1` in Undergrowth and join with an invite code.

## Behind an existing proxy
If ports 80/443 already belong to another Caddy (e.g. in a container), skip install.sh's Caddy
steps: run ug-hub with `--listen` on an address that proxy can reach, and add the site block from
`Caddyfile.site` (with that address) to its Caddyfile. Keep the body buffering and limits: the hub
itself has no read timeouts.

## Operate
- Logs: `journalctl -u ughub -f`. Backup: `/var/lib/ughub` (the log is the game).
- The server's clock decides windows: keep NTP on.
