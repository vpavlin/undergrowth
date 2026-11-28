# ug-hub — the public test-flight world server

Open reads, invited writes. Serves ages the way the old test-flight file server did, so clients
need nothing new except an invite code at join time (Basecamp join form: *invite code*;
CLI: `ug-sim tf join … --invite CODE`). Stopgap until the world log moves to LEZ (ADR-0029).

## What it accepts
- `GET`/`HEAD` anything (the `Date` header is the game clock; `?json` lists a folder).
- `PUT <age>/entries/<key12>-<sha256-16>.json` only: a game entry signed for that age's world id,
  ≤ 16 KB, not already there, from an invited key — or with an unused code in
  `X-Undergrowth-Invite`, which then binds to that key for good. 30 writes per key per minute.
- Nothing else: no overwrites, deletes or new ages over HTTP.

## Run
```
ug-hub invites new 20 --state /srv/ug/invites.json --note "public test week 1"
ug-hub invites list   --state /srv/ug/invites.json
ug-sim tf age-new --world /srv/ug/ages/age-1 --name "…" --days 30 --day-secs 3600 --reveal-secs 600
ug-hub serve --root /srv/ug/ages --state /srv/ug/invites.json --listen 127.0.0.1:8090
```
TLS in front, e.g. Caddy: `undergrowth.example.org { reverse_proxy 127.0.0.1:8090 }`.
Players then use `https://undergrowth.example.org/age-1` as the world address.

The server's clock still decides the windows — the one trusted part, as before.
