//! Undergrowth core module.
//!
//! The trait below is the module's API (the builder derives the LIDL contract
//! from it). Every method is stateless JSON in / JSON out over the engine:
//! each client folds the world itself (ADR-0018), so the core never needs a
//! server — it needs the previous state and the day's revealed orders.

use std::collections::BTreeMap;
use ug_engine::*;

pub trait UndergrowthCoreModule: Send + 'static {
    /// Engine version and the state-root scheme, for compatibility checks between peers.
    fn engine_info(&mut self) -> String;

    /// Create a world. `spec` = {"config": {...partial Config...}, "regions": [names], "communities": [{"name","focus":[..],"home"}]}.
    /// Returns {"ok", "world", "root"} or {"ok": false, "error"}.
    fn new_world(&mut self, spec: String) -> String;

    /// Resolve one day: previous world JSON + {"<community id>": [orders]}.
    /// Returns {"ok", "world", "root", "events", "private", "secrets"}.
    fn recalculate(&mut self, world: String, orders: String) -> String;

    /// Check a community's orders without resolving the day. Returns {"ok", "messages": [...]}.
    fn preview(&mut self, world: String, community: i64, orders: String) -> String;

    /// State root of a world JSON (to compare with peers' attestations).
    fn state_root(&mut self, world: String) -> String;

    /// Everything the view needs, as one JSON document (poll this; ADR read-state rule).
    fn snapshot(&mut self) -> String;

    /// Like `snapshot`, but if nothing changed since the snapshot whose `hash` the caller
    /// holds, returns only {"ok", "same": true, "net": {clock fields}} — big worlds poll cheaply.
    fn snapshot_since(&mut self, hash: String) -> String;

    /// Start a local practice world: you against bot communities.
    /// `spec` = {"seed", "days", "regions", "communities", "name", "focus": [..]} (all optional).
    fn new_practice(&mut self, spec: String) -> String;

    /// Replace today's pending orders (JSON array). Returns the snapshot with the order check.
    fn set_orders(&mut self, orders: String) -> String;

    /// Resolve the day with your pending orders; bots play everyone else.
    fn end_day(&mut self) -> String;

    /// Delete the practice world (or leave the networked world).
    fn abandon(&mut self) -> String;

    /// This client's player identity: {"public_key", "fingerprint"}. Created on first use.
    fn identity(&mut self) -> String;

    /// Open a networked world (an age): an http(s) URL of a test-flight server, or a folder.
    /// You start as a visitor; `net_join` registers your community.
    fn net_open(&mut self, source: String) -> String;

    /// Register your community in the open world: `spec` = {"name", "focus": [..], "invite"?}.
    /// You enter at the next day boundary (or at the start).
    fn net_join(&mut self, spec: String) -> String;

    /// Say something at the table: `spec` = {"to": public key or null, "text"}. Public in test flights.
    fn net_say(&mut self, spec: String) -> String;

    /// Seal today's pending orders into the world log (networked mode).
    fn seal_orders(&mut self) -> String;

    /// Mark all table talk and private messages as read.
    fn net_read(&mut self) -> String;

    /// Choose keepers (rules-2): `keys` = JSON array of player public keys. Applies from the next seal.
    fn set_keepers(&mut self, keys: String) -> String;

    /// Vote on the next age (ADR-0030; Accord authors, in the break): `spec` = {"days": 30, …}.
    fn net_vote(&mut self, spec: String) -> String;

    /// Go to the next age (ADR-0030): publish it if nobody has yet, then open it.
    fn net_next(&mut self) -> String;

    /// Name a conversation for yourself: `spec` = {"conv", "name"} (empty name forgets it). Local only.
    fn net_name_conv(&mut self, spec: String) -> String;

    /// Pair a new device (docs/research/identity-across-devices.md): show a code; the device
    /// that types it gets this identity and its sessions. Returns {"ok", "code", "seconds"}.
    fn pair_offer(&mut self) -> String;

    /// On the new device: pair with the device showing `code`. Progress is `snapshot().pairing`;
    /// when it's done this device plays as the other one's identity (its old key is kept aside).
    fn pair_accept(&mut self, code: String) -> String;

    /// Stop pairing.
    fn pair_cancel(&mut self) -> String;

    /// Quick game (ADR-0048): a short solo game on a hex map, kept apart from the practice world.
    /// `spec` as for `new_practice`, plus "hex": radius. Returns the quick snapshot.
    fn quick_new(&mut self, spec: String) -> String;

    /// The quick game's snapshot ({"mode": "none"} when there is none).
    fn quick_snapshot(&mut self) -> String;

    /// Replace the quick game's pending orders (JSON array). Returns the quick snapshot.
    fn quick_orders(&mut self, orders: String) -> String;

    /// End the quick game's day (solo: the day opens when you seal). Returns the quick snapshot.
    fn quick_end(&mut self) -> String;

    /// Delete the quick game.
    fn quick_abandon(&mut self) -> String;

    fn on_context_ready(&mut self, _ctx: &RustModuleContext) {}
}

/// Typed events: the view subscribes to `stateChanged` and re-renders.
pub trait UndergrowthCoreModuleEvents {
    fn state_changed(&self, snapshot: String);
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

mod drand;
mod loam;
mod pair;
mod storage;

use ug_engine::practice;

#[derive(Default)]
struct Core {
    practice: practice::Practice,
    /// The quick game's own slot (quick.json), created on first use.
    quick: Option<practice::Practice>,
    dir: String,
    net: Option<Net<Box<dyn WorldLog + Send>>>,
    net_loaded: bool,
    /// The outcome of applying a received pairing: the new fingerprint, or why it failed.
    paired: Option<Result<String, String>>,
}

use ug_engine::net::{open_source, read_identity, Identity, Net, NetState, WorldLog};

impl Core {
    fn quick(&mut self) -> &mut practice::Practice {
        let dir = self.dir.clone();
        self.quick.get_or_insert_with(|| {
            let mut p = practice::Practice::named("quick.json");
            p.set_dir(&dir);
            p
        })
    }
    fn quick_result(&mut self, r: Result<(), String>) -> String {
        match r {
            Ok(()) => self.quick().snapshot().to_string(),
            Err(e) => err(e),
        }
    }
    fn base(&self) -> std::path::PathBuf {
        if self.dir.is_empty() {
            std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".undergrowth")
        } else {
            std::path::PathBuf::from(&self.dir)
        }
    }
    fn identity_obj(&self) -> Identity {
        read_identity(&self.base().join("identity.json"))
    }
    fn load_net(&mut self) {
        if self.net_loaded {
            return;
        }
        self.net_loaded = true;
        let saved: Option<NetState> = std::fs::read_to_string(self.base().join("net.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
        if let Some(st) = saved {
            let cached: Option<ug_engine::protocol::AgeConfig> =
                std::fs::read_to_string(self.base().join("age-cache.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok());
            // A cache written by an older client can lack newer fields (e.g. rules-9's Concord
            // seats): its world id would differ and every signature would look invalid. Use it
            // only if this client's rules level wrote it.
            let fresh = std::fs::read_to_string(self.base().join("age-cache.rules")).ok().and_then(|s| s.trim().parse::<u32>().ok())
                == Some(ug_engine::protocol::SUPPORTED_RULES);
            let cached = cached.filter(|_| st.source == self.cached_source() && fresh);
            if let Ok(mut n) = Net::open_cached(open_source(&st.source), self.identity_obj(), &st.source, cached) {
                n.state = st;
                let invite = n.state.invite.clone();
                n.set_invite(invite);
                self.attach(&mut n);
                self.net = Some(n);
            }
        }
    }
    fn cached_source(&self) -> String {
        std::fs::read_to_string(self.base().join("age-cache.source")).unwrap_or_default()
    }
    /// Remember the age config (it never changes) and add the Delivery bearer.
    fn attach(&self, n: &mut Net<Box<dyn WorldLog + Send>>) {
        if let Ok(age) = n.log.age() {
            let _ = std::fs::create_dir_all(self.base());
            let _ = std::fs::write(
                self.base().join("age-cache.json"),
                serde_json::to_vec(&age).unwrap_or_default(),
            );
            if self.cached_source() != n.state.source {
                let _ = std::fs::remove_file(self.base().join("log-cache.json"));
            }
            let _ = std::fs::write(self.base().join("age-cache.source"), &n.state.source);
            let _ = std::fs::write(self.base().join("age-cache.rules"), ug_engine::protocol::SUPPORTED_RULES.to_string());
            n.log.set_cache_file(self.base().join("log-cache.json"));
            if std::env::var("UNDERGROWTH_NO_DELIVERY").is_err() {
                n.log.gossip = Some(Box::new(loam::LoamGossip::new(
                    &age.world_id(),
                    age.start_slot.saturating_sub(3600),
                )));
            }
            // rules-5: timelocked seals through drand_core (ADR-0034); harmless for older ages.
            n.timelock = drand::timelock();
            // Day bundles on Storage (ADR-0028) are a backup nobody reads while the world server
            // is up, and cost an upload a day: off unless UNDERGROWTH_STORAGE=1 (owner, 2026-11-28).
            if std::env::var("UNDERGROWTH_STORAGE").is_ok_and(|v| v == "1") {
                n.log.shelf = Some(Box::new(storage::StorageShelf::new(self.base().join("bundles"))));
            }
        }
    }
    /// Per-world session file, kept when you leave a world so you can come back.
    fn world_file(&self, n: &Net<Box<dyn WorldLog + Send>>) -> Option<std::path::PathBuf> {
        let wid = n.log.age().ok()?.world_id();
        Some(self.base().join("worlds").join(format!("{}.json", &wid[..16])))
    }
    fn world_state(&self, n: &Net<Box<dyn WorldLog + Send>>) -> Option<NetState> {
        let s = std::fs::read_to_string(self.world_file(n)?).ok()?;
        serde_json::from_str(&s).ok()
    }
    fn save_net(&self) {
        let path = self.base().join("net.json");
        match &self.net {
            Some(n) => {
                let _ = std::fs::create_dir_all(self.base().join("worlds"));
                let bytes = serde_json::to_vec(&n.state).unwrap();
                if let Some(wf) = self.world_file(n) {
                    ug_engine::net::write_private(&wf, &bytes);
                }
                ug_engine::net::write_private(&path, &bytes);
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    /// What a paired device receives: the identity secret, the open world's session and the
    /// saved sessions of other worlds (the most recent first, kept small for one message).
    fn pair_payload(&self) -> Vec<u8> {
        let base = self.base();
        let mut files: Vec<(std::time::SystemTime, String, String)> = std::fs::read_dir(base.join("worlds"))
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        let when = e.metadata().and_then(|m| m.modified()).ok()?;
                        let text = std::fs::read_to_string(e.path()).ok()?;
                        safe_file_name(&name).then_some((when, name, text))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        let mut worlds = serde_json::Map::new();
        let mut size = 0;
        for (_, name, text) in files {
            size += text.len();
            if size > 40_000 {
                break;
            }
            worlds.insert(name, serde_json::json!(text));
        }
        serde_json::json!({
            "v": 1,
            "identity": self.identity_obj().secret,
            "net": std::fs::read_to_string(base.join("net.json")).ok(),
            "worlds": worlds,
        })
        .to_string()
        .into_bytes()
    }

    /// Become the identity another device gave us. This device's own key and sessions are moved
    /// aside (`*-before-pairing-<time>`), never deleted. Returns the new fingerprint.
    fn apply_pairing(&mut self, bytes: &[u8]) -> Result<String, String> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("pairing data: {e}"))?;
        let secret = v["identity"].as_str().unwrap_or("");
        if secret.len() != 64 || hex_decode(secret).is_none() {
            return Err("The other device sent no usable key.".into());
        }
        let base = self.base();
        let _ = std::fs::create_dir_all(&base);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let current = self.identity_obj();
        if current.secret != secret {
            let aside = |name: &str| {
                let from = base.join(name);
                if from.exists() {
                    let to = base.join(format!("{}-before-pairing-{stamp}", name.trim_end_matches(".json")));
                    let _ = std::fs::rename(&from, &to);
                }
            };
            aside("identity.json");
            aside("net.json");
            aside("worlds");
        }
        let id = Identity { secret: secret.to_string() };
        ug_engine::net::write_private(&base.join("identity.json"), &serde_json::to_vec(&id).unwrap());
        if let Some(net) = v["net"].as_str() {
            ug_engine::net::write_private(&base.join("net.json"), net.as_bytes());
        }
        if let Some(worlds) = v["worlds"].as_object() {
            let _ = std::fs::create_dir_all(base.join("worlds"));
            for (name, text) in worlds {
                if let (true, Some(text)) = (safe_file_name(name), text.as_str()) {
                    ug_engine::net::write_private(&base.join("worlds").join(name), text.as_bytes());
                }
            }
        }
        // Open the world again, as the new identity.
        self.net = None;
        self.net_loaded = false;
        Ok(id.fingerprint())
    }

    fn snap(&mut self) -> serde_json::Value {
        self.load_net();
        if let Some(n) = self.net.as_mut() {
            // Reveal yesterday's orders as soon as the reveal window opens.
            // Orders are for one day: a new day clears unsealed/old ones (repeatable in one click).
            let _ = n.expire_pending();
            let revealed = n.tick();
            let sealed = n.auto_seal();
            // Day bundles on Logos Storage: background, never blocks (ADR-0028).
            let _ = n.bundle_work();
            let mut v = n.snapshot();
            if let Err(e) = revealed.and(sealed) {
                v["net"]["tick_error"] = serde_json::json!(e);
            }
            self.save_net();
            v
        } else {
            self.practice.snapshot()
        }
    }
    fn publish(&mut self) -> String {
        let snap = self.snap().to_string();
        emit_state_changed(&snap);
        snap
    }
}

/// A plain file name (no path parts) — what a paired device may write into `worlds/`.
fn safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 120
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn err(e: impl std::fmt::Display) -> String {
    serde_json::json!({ "ok": false, "error": e.to_string() }).to_string()
}

fn parse_world(s: &str) -> Result<World, String> {
    serde_json::from_str(s).map_err(|e| format!("bad world: {e}"))
}

impl UndergrowthCoreModule for Core {
    fn engine_info(&mut self) -> String {
        serde_json::json!({
            "ok": true,
            "engine": "ug-engine",
            "version": env!("CARGO_PKG_VERSION"),
            "state_root": "sha256(json(world))",
        })
        .to_string()
    }

    fn new_world(&mut self, spec: String) -> String {
        let run = || -> Result<String, String> {
            let v: serde_json::Value = serde_json::from_str(&spec).map_err(|e| e.to_string())?;
            let mut cfg = serde_json::to_value(Config::default()).unwrap();
            if let Some(over) = v.get("config").and_then(|c| c.as_object()) {
                // Keys left out of the defaults (zero-omitted, newer rules) are accepted too;
                // an unknown key fails when the config is read back.
                let obj = cfg.as_object_mut().unwrap();
                for (k, val) in over {
                    obj.insert(k.clone(), val.clone());
                }
            }
            let config: Config = serde_json::from_value(cfg).map_err(|e| e.to_string())?;
            let regions: Vec<String> = serde_json::from_value(v.get("regions").cloned().ok_or("missing regions")?)
                .map_err(|e| e.to_string())?;
            let specs = v
                .get("communities")
                .and_then(|c| c.as_array())
                .ok_or("missing communities")?
                .iter()
                .map(|c| -> Result<CommunitySpec, String> {
                    Ok(CommunitySpec {
                        name: c["name"].as_str().ok_or("community name")?.to_string(),
                        focus: serde_json::from_value(c["focus"].clone()).map_err(|e| e.to_string())?,
                        home: c["home"].as_u64().unwrap_or(0) as RegionId,
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            if regions.is_empty() {
                return Err("a world needs at least one region".into());
            }
            let w = World::new(config, regions, specs);
            Ok(serde_json::json!({ "ok": true, "root": hash_world(&w), "world": w }).to_string())
        };
        run().unwrap_or_else(err)
    }

    fn recalculate(&mut self, world: String, orders: String) -> String {
        let run = || -> Result<String, String> {
            let mut w = parse_world(&world)?;
            if w.outcome.is_some() {
                return Err("the age is over".into());
            }
            let raw: BTreeMap<String, Vec<Order>> =
                serde_json::from_str(&orders).map_err(|e| format!("bad orders: {e}"))?;
            let orders: BTreeMap<CommunityId, Vec<Order>> = raw
                .into_iter()
                .map(|(k, v)| k.parse::<CommunityId>().map(|id| (id, v)).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?;
            let rep = recalculate(&mut w, &orders);
            Ok(serde_json::json!({
                "ok": true,
                "day": rep.day,
                "root": rep.root,
                "events": rep.events,
                "private": rep.private,
                "secrets": rep.secrets,
                "world": w,
            })
            .to_string())
        };
        run().unwrap_or_else(err)
    }

    fn preview(&mut self, world: String, community: i64, orders: String) -> String {
        let run = || -> Result<String, String> {
            let w = parse_world(&world)?;
            let orders: Vec<Order> = serde_json::from_str(&orders).map_err(|e| format!("bad orders: {e}"))?;
            let msgs = preview(&w, community as CommunityId, &orders);
            Ok(serde_json::json!({ "ok": true, "messages": msgs }).to_string())
        };
        run().unwrap_or_else(err)
    }

    fn state_root(&mut self, world: String) -> String {
        match parse_world(&world) {
            Ok(w) => serde_json::json!({ "ok": true, "root": hash_world(&w) }).to_string(),
            Err(e) => err(e),
        }
    }

    fn snapshot_since(&mut self, hash: String) -> String {
        let full = self.snapshot();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&full) else {
            return full;
        };
        if !hash.is_empty() && v["hash"].as_str() == Some(hash.as_str()) {
            return serde_json::json!({
                "ok": true, "same": true, "hash": hash,
                "net": {
                    "seconds_to_next_phase": v["net"]["seconds_to_next_phase"],
                    "starts_in": v["net"]["starts_in"],
                },
            })
            .to_string();
        }
        full
    }

    fn snapshot(&mut self) -> String {
        // The poll is what reads the network (every few seconds); clicks only use
        // what we already know, so they never wait for the server.
        if let Some(p) = pair::take_received() {
            self.paired = Some(self.apply_pairing(&p));
        }
        self.load_net();
        if let Some(n) = self.net.as_ref() {
            let _ = n.refresh(std::time::Duration::from_secs(4));
        }
        let mut v = self.snap();
        let mut pairing = pair::status();
        match &self.paired {
            Some(Ok(fp)) => pairing["applied"] = serde_json::json!(fp),
            Some(Err(e)) => pairing["apply_error"] = serde_json::json!(e),
            None => {}
        }
        v["pairing"] = pairing;
        v["identity"] = serde_json::json!({
            "public_key": self.identity_obj().public_key(),
            "fingerprint": self.identity_obj().fingerprint(),
        });
        // Content hash without the ticking clock fields, for snapshot_since.
        let mut stable = v.clone();
        if let Some(n) = stable.get_mut("net").and_then(|n| n.as_object_mut()) {
            n.remove("seconds_to_next_phase");
            n.remove("starts_in");
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        stable.to_string().hash(&mut h);
        v["hash"] = serde_json::json!(format!("{:016x}", h.finish()));
        v.to_string()
    }

    fn net_name_conv(&mut self, spec: String) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("Open a world first.");
        };
        let v: serde_json::Value = serde_json::from_str(&spec).unwrap_or_default();
        n.name_conv(v["conv"].as_str().unwrap_or(""), v["name"].as_str().unwrap_or(""));
        self.save_net();
        self.publish()
    }

    fn pair_offer(&mut self) -> String {
        if std::env::var("UNDERGROWTH_NO_DELIVERY").is_ok() {
            return err("Pairing goes over Logos Delivery, which is off here.");
        }
        self.paired = None;
        let code = pair::offer(self.pair_payload());
        serde_json::json!({ "ok": true, "code": code, "seconds": pair::CODE_LIFETIME.as_secs() }).to_string()
    }

    fn pair_accept(&mut self, code: String) -> String {
        if std::env::var("UNDERGROWTH_NO_DELIVERY").is_ok() {
            return err("Pairing goes over Logos Delivery, which is off here.");
        }
        self.paired = None;
        match pair::accept(&code) {
            Ok(()) => serde_json::json!({ "ok": true }).to_string(),
            Err(e) => err(e),
        }
    }

    fn pair_cancel(&mut self) -> String {
        pair::cancel();
        self.paired = None;
        serde_json::json!({ "ok": true }).to_string()
    }

    fn identity(&mut self) -> String {
        let id = self.identity_obj();
        serde_json::json!({ "ok": true, "public_key": id.public_key(), "fingerprint": id.fingerprint() }).to_string()
    }

    fn net_open(&mut self, source: String) -> String {
        let source = source.trim().to_string();
        if source.is_empty() {
            return err("Enter the world's address.");
        }
        // lez:<CID>: fetch the world file from Logos Storage (storage_module) into the cache the
        // engine reads it from — up to 30 s here, then the player can press OPEN again.
        if let Some(cid) = source.strip_prefix("lez:").filter(|c| ug_engine::lez::is_cid(c)) {
            if let Some(f) = ug_engine::lez::world_file_cache(cid).filter(|f| !f.exists()) {
                use ug_engine::net::Shelf;
                let shelf = storage::StorageShelf::new(self.base().join("bundles"));
                let mut got = None;
                for _ in 0..30 {
                    if let Some(b) = shelf.get(cid, "lez-world.json") {
                        got = Some(b);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                match got {
                    Some(b) => {
                        let _ = std::fs::create_dir_all(f.parent().unwrap());
                        let _ = std::fs::write(&f, b);
                    }
                    None => return err(format!("Fetching this world from Logos Storage ({}) — press OPEN again in a moment.", shelf.status())),
                }
            }
        }
        match Net::open(open_source(&source), self.identity_obj(), &source) {
            Ok(mut n) => {
                // Coming back to a world: restore its session (keys of unrevealed seals, keepers, …).
                if let Some(saved) = self.world_state(&n) {
                    n.state = NetState {
                        source: source.clone(),
                        ..saved
                    };
                    let invite = n.state.invite.clone();
                    n.set_invite(invite);
                }
                self.attach(&mut n);
                self.net = Some(n);
                self.net_loaded = true;
                self.save_net();
                self.publish()
            }
            Err(e) => err(e),
        }
    }

    fn net_join(&mut self, spec: String) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("Open a world first.");
        };
        let run = |n: &mut Net<Box<dyn WorldLog + Send>>| -> Result<(), String> {
            let v: serde_json::Value = serde_json::from_str(&spec).map_err(|e| format!("bad join spec: {e}"))?;
            let focus: Vec<Focus> = serde_json::from_value(v["focus"].clone()).map_err(|e| format!("focus: {e}"))?;
            // An invite code, for hubs that only accept invited players.
            if let Some(code) = v["invite"].as_str().filter(|c| !c.trim().is_empty()) {
                n.set_invite(Some(code.to_string()));
            }
            n.join(v["name"].as_str().unwrap_or(""), focus)
        };
        match run(n) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn net_say(&mut self, spec: String) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("Open a world first.");
        };
        let v: serde_json::Value = serde_json::from_str(&spec).unwrap_or_default();
        // "to": null (everyone), one key, or a list of keys (a group).
        let to: Vec<String> = match &v["to"] {
            serde_json::Value::String(k) => vec![k.clone()],
            serde_json::Value::Array(ks) => ks.iter().filter_map(|k| k.as_str().map(String::from)).collect(),
            _ => Vec::new(),
        };
        // "group": a lasting group's id; "region": a region's channel (ADR: chat that matches the game).
        let region = v["region"].as_u64().map(|r| r as u32);
        match n.say_in(to, v["group"].as_str(), region, v["text"].as_str().unwrap_or("")) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn seal_orders(&mut self) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("You are not in a networked world.");
        };
        match n.request_seal() {
            Ok(day) => {
                self.save_net();
                let mut v: serde_json::Value = serde_json::from_str(&self.publish()).unwrap_or_default();
                v["notice"] = serde_json::json!(match day {
                    Some(d) => format!(
                        "Orders sealed for day {}. You can change and re-seal until the window closes.",
                        d + 1
                    ),
                    None => "Queued: your orders will be sealed as soon as the order window opens.".to_string(),
                });
                v.to_string()
            }
            Err(e) => err(e),
        }
    }

    fn net_read(&mut self) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("You are not in a networked world.");
        };
        match n.mark_read() {
            Ok(()) => {
                self.save_net();
                self.publish()
            }
            Err(e) => err(e),
        }
    }

    fn net_vote(&mut self, spec: String) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("You are not in a networked world.");
        };
        let amend: std::collections::BTreeMap<String, i64> = match serde_json::from_str(&spec) {
            Ok(a) => a,
            Err(e) => return err(format!("bad vote: {e}")),
        };
        match n.vote(amend) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn net_next(&mut self) -> String {
        self.load_net();
        let Some(n) = self.net.as_ref() else {
            return err("You are not in a networked world.");
        };
        match n.publish_next() {
            Ok(addr) => self.net_open(addr),
            Err(e) => err(e),
        }
    }

    fn set_keepers(&mut self, keys: String) -> String {
        self.load_net();
        let Some(n) = self.net.as_mut() else {
            return err("You are not in a networked world.");
        };
        let keys: Vec<String> = serde_json::from_str(&keys).unwrap_or_default();
        let resealed = n.state.sealed.is_some();
        match n.set_keepers(keys) {
            Ok(()) => {
                // Re-seal today so the new keepers get copies of today's key.
                if resealed {
                    let _ = n.reseal_if_sealed();
                }
                self.save_net();
                self.publish()
            }
            Err(e) => err(e),
        }
    }

    fn new_practice(&mut self, spec: String) -> String {
        match self.practice.start(&spec) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn set_orders(&mut self, orders: String) -> String {
        self.load_net();
        if let Some(n) = self.net.as_mut() {
            let parsed: Result<Vec<Order>, _> = serde_json::from_str(&orders);
            return match parsed
                .map_err(|e| format!("Those orders don't parse: {e}"))
                .and_then(|o| n.set_orders(o))
            {
                Ok(()) => {
                    self.save_net();
                    self.publish()
                }
                Err(e) => err(e),
            };
        }
        match self.practice.set_orders(&orders) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn end_day(&mut self) -> String {
        self.load_net();
        if self.net.is_some() {
            return err("In a networked world the day ends by the clock — seal your orders instead.");
        }
        match self.practice.end_day() {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn abandon(&mut self) -> String {
        self.load_net();
        if self.net.is_some() {
            self.net = None;
            self.save_net();
        } else {
            self.practice.abandon();
        }
        self.publish()
    }

    fn quick_new(&mut self, spec: String) -> String {
        let r = self.quick().start(&spec);
        self.quick_result(r)
    }

    fn quick_snapshot(&mut self) -> String {
        self.quick().snapshot().to_string()
    }

    fn quick_orders(&mut self, orders: String) -> String {
        let r = self.quick().set_orders(&orders);
        self.quick_result(r)
    }

    fn quick_end(&mut self) -> String {
        let r = self.quick().end_day();
        self.quick_result(r)
    }

    fn quick_abandon(&mut self) -> String {
        self.quick().abandon();
        self.quick().snapshot().to_string()
    }

    fn on_context_ready(&mut self, ctx: &RustModuleContext) {
        self.dir = ctx.instance_persistence_path.clone();
        self.quick = None;
        self.net_loaded = false;
        self.practice.set_dir(&ctx.instance_persistence_path);
    }
}

#[no_mangle]
pub extern "Rust" fn logos_module_install() {
    install::<Core>();
}
