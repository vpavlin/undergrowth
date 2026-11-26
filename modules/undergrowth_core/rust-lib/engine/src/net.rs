//! A networked session: you are one player in a world folded from a shared log.
//!
//! The log backend is a trait. `DirLog` (a directory with `genesis.json` and an
//! append-only `log.jsonl`, slots = Unix seconds) lets several clients on one
//! machine or a shared folder play now; the Bedrock channel backend (ADR-0022)
//! implements the same trait.

use crate::protocol::*;
use crate::view::player_view;
use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub trait WorldLog {
    fn genesis(&self) -> Result<Genesis, String>;
    fn read(&self) -> Result<Vec<Logged>, String>;
    fn append(&self, entry: &Entry) -> Result<(), String>;
    fn now_slot(&self) -> u64;
}

/// A world in a directory: `genesis.json` + `log.jsonl`. Slot = Unix time in seconds
/// (or a fixed slot, for tests).
pub struct DirLog {
    pub dir: PathBuf,
    pub fixed_slot: Option<u64>,
}

impl DirLog {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        DirLog {
            dir: dir.into(),
            fixed_slot: None,
        }
    }

    pub fn create(&self, g: &Genesis) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
        let gp = self.dir.join("genesis.json");
        if gp.exists() {
            return Err(format!("a world already exists in {}", self.dir.display()));
        }
        std::fs::write(&gp, serde_json::to_vec_pretty(g).unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join("log.jsonl"), b"").map_err(|e| e.to_string())
    }
}

impl WorldLog for DirLog {
    fn genesis(&self) -> Result<Genesis, String> {
        let s = std::fs::read_to_string(self.dir.join("genesis.json"))
            .map_err(|_| format!("no world in {}", self.dir.display()))?;
        serde_json::from_str(&s).map_err(|e| format!("genesis.json is corrupt: {e}"))
    }

    fn read(&self) -> Result<Vec<Logged>, String> {
        let s = std::fs::read_to_string(self.dir.join("log.jsonl")).unwrap_or_default();
        // A torn last line (concurrent writer) is skipped, not fatal.
        Ok(s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
    }

    fn append(&self, entry: &Entry) -> Result<(), String> {
        let line = serde_json::to_string(&Logged {
            slot: self.now_slot(),
            entry: entry.clone(),
        })
        .unwrap();
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(self.dir.join("log.jsonl"))
            .map_err(|e| format!("cannot write the world log: {e}"))?;
        writeln!(f, "{line}").map_err(|e| e.to_string())
    }

    fn now_slot(&self) -> u64 {
        self.fixed_slot.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        })
    }
}

/// This client's identity: an Ed25519 key, kept locally.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub secret: String,
}

impl Identity {
    pub fn new() -> Self {
        Identity {
            secret: hex::encode(random_secret()),
        }
    }
    pub fn secret_bytes(&self) -> [u8; 32] {
        <[u8; 32]>::try_from(hex::decode(&self.secret).unwrap_or_default().as_slice()).unwrap_or([0; 32])
    }
    pub fn public_key(&self) -> String {
        public_key_hex(&self.secret_bytes())
    }
    /// Short, human-comparable fingerprint of the public key.
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.public_key())
    }
}

impl Default for Identity {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fingerprint(public_key_hex: &str) -> String {
    let k = public_key_hex.to_uppercase();
    format!(
        "{}-{}-{}",
        &k[0..4.min(k.len())],
        &k[4..8.min(k.len())],
        &k[8..12.min(k.len())]
    )
}

/// The persisted part of a networked session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetState {
    pub log_dir: String,
    pub me: CommunityId,
    pub pending: Vec<Order>,
    /// One-time keys of my commits, by day (needed to reveal).
    pub keys: BTreeMap<u32, String>,
}

pub struct Net<L: WorldLog> {
    pub log: L,
    pub state: NetState,
    pub identity: Identity,
}

impl<L: WorldLog> Net<L> {
    /// Find this identity among the world's players.
    pub fn join(log: L, identity: Identity, log_dir: &str) -> Result<Self, String> {
        let g = log.genesis()?;
        let pk = identity.public_key();
        let me = g
            .players
            .iter()
            .position(|p| p.key == pk)
            .ok_or("Your key is not one of this world's players. Send your public key to the founder.")?;
        Ok(Net {
            log,
            state: NetState {
                log_dir: log_dir.to_string(),
                me: me as CommunityId,
                pending: Vec::new(),
                keys: BTreeMap::new(),
            },
            identity,
        })
    }

    fn sign(&self, g: &Genesis, body: Body) -> Entry {
        sign(
            &g.world_id(),
            self.state.me,
            body,
            &signing_key(&self.identity.secret_bytes()),
        )
    }

    pub fn set_orders(&mut self, orders: Vec<Order>) -> Result<(), String> {
        let g = self.log.genesis()?;
        let f = fold(&g, &self.log.read()?, self.log.now_slot());
        let turns = f.world.communities[&self.state.me].turns;
        let total: i64 = orders.iter().map(|o| o.turn_cost()).sum();
        if total > turns {
            return Err(format!("These orders cost {total} turns but you have {turns}."));
        }
        self.state.pending = orders;
        Ok(())
    }

    /// Seal today's pending orders into the log (replaces an earlier commit today).
    pub fn commit(&mut self) -> Result<u32, String> {
        let g = self.log.genesis()?;
        let Some(Phase::Orders { day }) = g.phase(self.log.now_slot()) else {
            return Err("Orders can only be sealed in the order window — wait for the reveals to finish.".into());
        };
        if day >= g.config.max_days {
            return Err("The age is over.".into());
        }
        let key = random_secret();
        let (cipher, digest) = seal_orders(&self.state.pending, &key);
        let e = self.sign(&g, Body::Commit { day, cipher, digest });
        self.log.append(&e)?;
        self.state.keys.insert(day, hex::encode(key));
        Ok(day)
    }

    /// Reveal yesterday's commit when its reveal window is open. Returns the day revealed.
    pub fn tick(&mut self) -> Result<Option<u32>, String> {
        let g = self.log.genesis()?;
        let Some(Phase::Reveal { day }) = g.phase(self.log.now_slot()) else {
            return Ok(None);
        };
        let Some(target) = day.checked_sub(1) else {
            return Ok(None);
        };
        let Some(key) = self.state.keys.get(&target).cloned() else {
            return Ok(None);
        };
        let log = self.log.read()?;
        let wid = g.world_id();
        let already = log.iter().any(|l| {
            l.entry.author == self.state.me
                && matches!(&l.entry.body, Body::Reveal { day: d, .. } if *d == target)
                && verify(&g, &wid, &l.entry)
        });
        if already {
            return Ok(None);
        }
        let e = self.sign(&g, Body::Reveal { day: target, key });
        self.log.append(&e)?;
        self.state.pending.clear();
        Ok(Some(target))
    }

    pub fn snapshot(&self) -> Value {
        let (g, log) = match (self.log.genesis(), self.log.read()) {
            (Ok(g), Ok(l)) => (g, l),
            (Err(e), _) | (_, Err(e)) => return json!({"ok": false, "error": e}),
        };
        let now = self.log.now_slot();
        let f = fold(&g, &log, now);
        let wid = g.world_id();
        let phase = g.phase(now);
        let (phase_name, phase_day) = match phase {
            None => ("waiting", 0),
            Some(Phase::Reveal { day }) => ("reveal", day),
            Some(Phase::Orders { day }) => ("orders", day),
        };
        let since = now.saturating_sub(g.start_slot);
        let into_day = if g.day_slots > 0 { since % g.day_slots } else { 0 };
        let next_change = if phase.is_none() {
            g.start_slot.saturating_sub(now)
        } else if into_day < g.reveal_slots {
            g.reveal_slots - into_day
        } else {
            g.day_slots - into_day
        };
        // Who has sealed orders for the current order day (commits are public, contents are not).
        let committed: Vec<CommunityId> = log
            .iter()
            .filter(|l| {
                matches!(&l.entry.body, Body::Commit { day, .. } if *day == phase_day)
                    && matches!(g.phase(l.slot), Some(Phase::Orders { day }) if day == phase_day)
                    && verify(&g, &wid, &l.entry)
            })
            .map(|l| l.entry.author)
            .collect();
        let mut chronicle: Vec<Value> = f
            .reports
            .iter()
            .map(|r| {
                json!({
                    "day": r.day + 1, "root": r.root, "events": r.events,
                    "private": r.private.iter().filter(|(id, _)| *id == self.state.me).map(|(_, m)| m).collect::<Vec<_>>(),
                })
            })
            .collect();
        chronicle.reverse();
        chronicle.truncate(40);
        let pending_turns: i64 = self.state.pending.iter().map(|o| o.turn_cost()).sum();
        let check = if f.world.outcome.is_none() {
            preview(&f.world, self.state.me, &self.state.pending)
        } else {
            Vec::new()
        };
        json!({
            "ok": true,
            "mode": "net",
            "engine": env!("CARGO_PKG_VERSION"),
            "root": hash_world(&f.world),
            "view": player_view(&f.world, self.state.me),
            "pending": self.state.pending,
            "pending_turns": pending_turns,
            "check": check,
            "chronicle": chronicle,
            "net": {
                "world_id": wid,
                "log_dir": self.state.log_dir,
                "me": self.state.me,
                "fingerprint": self.identity.fingerprint(),
                "phase": phase_name,
                "phase_day": phase_day + 1,
                "seconds_to_next_phase": next_change,
                "day_slots": g.day_slots,
                "reveal_slots": g.reveal_slots,
                "sealed_today": self.state.keys.contains_key(&phase_day) && phase_name == "orders",
                "players": g.players.iter().enumerate().map(|(i, p)| json!({
                    "id": i, "name": p.name, "fingerprint": fingerprint(&p.key),
                    "sealed": committed.contains(&(i as CommunityId)), "me": i as CommunityId == self.state.me,
                })).collect::<Vec<_>>(),
                "log_entries": log.len(),
                "rejected": f.rejected.len(),
            },
        })
    }
}

/// Build a genesis for a new world. `spec`:
/// `{"players":[{"name","focus":[..],"key"}], "npcs": n, "days", "seed", "day_secs", "reveal_secs", "start_in_secs", "regions": n}`
pub fn genesis_from_spec(spec: &Value, now: u64) -> Result<Genesis, String> {
    const REGIONS: [&str; 8] = [
        "Ashford",
        "Brinemouth",
        "Coldwater",
        "Dunmere",
        "Eastvale",
        "Fernhollow",
        "Greyport",
        "Harrowgate",
    ];
    const NPCS: [&str; 8] = [
        "Saltroad Commune",
        "Hearthkeepers",
        "The Quiet Mill",
        "Seedbank Circle",
        "The Tinkers' Hall",
        "Riverwatch",
        "Oak & Wire",
        "Free Kitchen",
    ];
    let players: Vec<PlayerInfo> =
        serde_json::from_value(spec["players"].clone()).map_err(|e| format!("players: {e}"))?;
    if players.is_empty() {
        return Err("A world needs at least one player.".into());
    }
    for p in &players {
        if hex::decode(&p.key).map(|k| k.len()) != Ok(32) {
            return Err(format!("{}: the public key must be 64 hex characters.", p.name));
        }
    }
    let n_npcs = spec["npcs"].as_u64().unwrap_or(3).min(NPCS.len() as u64) as usize;
    let n_regions = spec["regions"].as_u64().unwrap_or(5).clamp(3, REGIONS.len() as u64) as usize;
    let day_secs = spec["day_secs"].as_u64().unwrap_or(86_400).max(20);
    let reveal_secs = spec["reveal_secs"]
        .as_u64()
        .unwrap_or(day_secs / 6)
        .clamp(5, day_secs / 2);
    Ok(Genesis {
        config: Config {
            seed: spec["seed"].as_u64().unwrap_or(now),
            max_days: spec["days"].as_u64().unwrap_or(30).clamp(5, 120) as u32,
            ..Config::default()
        },
        regions: REGIONS[..n_regions].iter().map(|s| s.to_string()).collect(),
        players,
        npcs: (0..n_npcs)
            .map(|i| NpcInfo {
                name: NPCS[i].into(),
                focus: vec![Focus::ALL[(i * 5 + 2) % 8], Focus::ALL[(i * 3 + 1) % 8]],
            })
            .collect(),
        npc_raiders: 150,
        start_slot: now + spec["start_in_secs"].as_u64().unwrap_or(0),
        day_slots: day_secs,
        reveal_slots: reveal_secs,
    })
}

pub fn read_identity(path: &Path) -> Identity {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| {
            let id = Identity::new();
            if let Some(p) = path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let _ = std::fs::write(path, serde_json::to_vec(&id).unwrap());
            id
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// DirLog with a shared, controllable clock.
    struct TestLog {
        inner: DirLog,
        clock: Rc<Cell<u64>>,
    }
    impl WorldLog for TestLog {
        fn genesis(&self) -> Result<Genesis, String> {
            self.inner.genesis()
        }
        fn read(&self) -> Result<Vec<Logged>, String> {
            self.inner.read()
        }
        fn append(&self, e: &Entry) -> Result<(), String> {
            let d = DirLog {
                dir: self.inner.dir.clone(),
                fixed_slot: Some(self.clock.get()),
            };
            d.append(e)
        }
        fn now_slot(&self) -> u64 {
            self.clock.get()
        }
    }

    #[test]
    fn two_players_share_a_world_and_agree() {
        let dir = std::env::temp_dir().join(format!("ug-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Rc::new(Cell::new(1000));
        let (a, b) = (Identity::new(), Identity::new());
        let spec = json!({
            "players": [
                {"name": "Alpha", "focus": ["Growers"], "key": a.public_key()},
                {"name": "Beta", "focus": ["Weavers"], "key": b.public_key()},
            ],
            "npcs": 2, "days": 5, "seed": 3, "day_secs": 60, "reveal_secs": 10,
        });
        let g = genesis_from_spec(&spec, 1000).unwrap();
        DirLog::new(&dir).create(&g).unwrap();
        let mk = |id: Identity| {
            Net::join(
                TestLog {
                    inner: DirLog::new(&dir),
                    clock: clock.clone(),
                },
                id,
                dir.to_str().unwrap(),
            )
            .unwrap()
        };
        let mut pa = mk(a);
        let mut pb = mk(b);
        assert_eq!((pa.state.me, pb.state.me), (0, 1));

        // Day 1 order window.
        clock.set(1015);
        assert!(pa.commit().is_ok()); // empty orders are fine
        pb.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        pb.commit().unwrap();
        assert_eq!(pa.snapshot()["net"]["players"][1]["sealed"], true);

        // Day 2 reveal window: both reveal automatically.
        clock.set(1062);
        assert_eq!(pa.tick().unwrap(), Some(0));
        assert_eq!(pb.tick().unwrap(), Some(0));
        assert_eq!(pb.tick().unwrap(), None, "reveals once");

        // After the reveal window both fold the same day.
        clock.set(1071);
        let (sa, sb) = (pa.snapshot(), pb.snapshot());
        assert_eq!(sa["root"], sb["root"]);
        assert_eq!(sa["view"]["day"], 2);
        assert_eq!(sa["net"]["rejected"], 0);
        assert!(pb.snapshot()["view"]["me"]["res"]["supplies"].as_i64().unwrap() > 0);

        // Committing in the reveal window is refused up front.
        clock.set(1121);
        assert!(pa.commit().is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strangers_cannot_join() {
        let dir = std::env::temp_dir().join(format!("ug-net-stranger-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = Identity::new();
        let g = genesis_from_spec(
            &json!({"players": [{"name": "A", "focus": ["Growers"], "key": a.public_key()}]}),
            0,
        )
        .unwrap();
        DirLog::new(&dir).create(&g).unwrap();
        assert!(Net::join(DirLog::new(&dir), Identity::new(), "x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
