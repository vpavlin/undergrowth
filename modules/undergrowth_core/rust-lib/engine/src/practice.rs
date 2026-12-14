//! A local practice world: one human community against bots, saved to disk.
//!
//! This is the offline/hotseat mode of the Basecamp app. The networked mode
//! (ADR-0018) replaces "end the day locally with bots" with "fold the day from
//! the chain", behind the same snapshot shape.

use crate::bots;
use crate::view::{advise, player_view};
use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const REGION_NAMES: [&str; 8] = [
    "Ashford",
    "Brinemouth",
    "Coldwater",
    "Dunmere",
    "Eastvale",
    "Fernhollow",
    "Greyport",
    "Harrowgate",
];
const COMMUNITY_NAMES: [&str; 11] = [
    "Saltroad Commune",
    "Hearthkeepers",
    "The Quiet Mill",
    "Northside Assembly",
    "Seedbank Circle",
    "The Tinkers' Hall",
    "Riverwatch",
    "Common Table",
    "The Night School",
    "Oak & Wire",
    "Free Kitchen",
];
const KEEP_DAYS: usize = 40;

/// The quick game's balance (ADR-0048): 14 days instead of 30–40, so districts fall sooner,
/// the Accord needs fewer of them held for less long, and the tree's tiers are cheap enough to
/// climb (25 / 55 / 105 / 175 / 265 instead of 60 / 180 / 380 / 660 / 1020). Tuned by bot sweeps
/// (`ug-sim quick-dump`); a spec's "config" overrides any of it.
pub const QUICK_RULES: &str = r#"{
    "accord_grip_threshold": 620,
    "accord_region_share": 420,
    "accord_defence_days": 2,
    "issue_cost_base": 15,
    "issue_cost_tier": 10,
    "issue_grip": 35,
    "campaign_grip_pct": 160,
    "protection_days": 4,
    "parts": true
}"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayLog {
    pub day: u32,
    pub root: String,
    pub events: Vec<String>,
    /// Private messages for the human player only.
    pub private: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub world: World,
    pub me: CommunityId,
    pub pending: Vec<Order>,
    pub log: Vec<DayLog>,
    pub raiders: i64,
}

#[derive(Default)]
pub struct Practice {
    dir: Option<PathBuf>,
    /// The save file's name (default "practice.json"); quick games keep their own.
    name: Option<&'static str>,
    session: Option<Session>,
    loaded: bool,
}

impl Practice {
    /// A practice slot saved under its own file name (e.g. "quick.json").
    pub fn named(name: &'static str) -> Self {
        Practice { name: Some(name), ..Default::default() }
    }

    pub fn set_dir(&mut self, dir: &str) {
        if !dir.is_empty() {
            self.dir = Some(PathBuf::from(dir));
            self.loaded = false;
        }
    }

    fn file(&self) -> PathBuf {
        let base = self.dir.clone().unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".undergrowth")
        });
        base.join(self.name.unwrap_or("practice.json"))
    }

    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.session = std::fs::read_to_string(self.file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
    }

    fn save(&self) -> Result<(), String> {
        let path = self.file();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        match &self.session {
            Some(s) => write_atomic(&path, &serde_json::to_vec(s).unwrap()),
            None => {
                let _ = std::fs::remove_file(&path);
                Ok(())
            }
        }
    }

    pub fn start(&mut self, spec: &str) -> Result<(), String> {
        let v: Value = if spec.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(spec).map_err(|e| format!("bad practice spec: {e}"))?
        };
        let seed = v["seed"].as_u64().unwrap_or_else(seed_from_time);
        let days = v["days"].as_u64().unwrap_or(40).clamp(10, 120) as u32;
        // "hex": R — a quick game on a hex map of radius R (19 regions for R = 2; ADR-0048).
        let hex = v["hex"].as_i64().filter(|&r| r > 0).map(|r| r.min(3));
        let n_regions = match hex {
            Some(r) => (3 * r * (r + 1) + 1) as usize,
            None => v["regions"].as_u64().unwrap_or(5).clamp(3, REGION_NAMES.len() as u64) as usize,
        };
        let n_comm = v["communities"]
            .as_u64()
            .unwrap_or(8)
            .clamp(3, COMMUNITY_NAMES.len() as u64 + 1) as usize;
        let name = v["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("The Lantern Co-op");
        let focus: Vec<Focus> = serde_json::from_value(v["focus"].clone())
            .ok()
            .filter(|f: &Vec<Focus>| !f.is_empty() && f.len() <= 2)
            .unwrap_or(vec![Focus::Weavers, Focus::Archivists]);

        // A practice world gets a map too: borders to grow along, drawn from the seed.
        let (map, links) = match hex {
            Some(r) => crate::setup::hex_map(r),
            None => crate::setup::generate_map(n_regions, seed),
        };
        let mut config = Config {
            seed,
            max_days: days,
            map,
            links,
            ..Config::default()
        };
        // The issue tree (v4, ADR-0044): quick games always; practice worlds with "issue_tree": true.
        if hex.is_some() || v["issue_tree"].as_bool().unwrap_or(false) {
            config.issue_tree = Some(crate::tree::builtin());
        }
        // A quick game is short: its own balance (QUICK_RULES), then any "config" overrides.
        let mut over = if hex.is_some() { serde_json::from_str::<Value>(QUICK_RULES).unwrap() } else { json!({}) };
        if let Some(o) = v["config"].as_object() {
            for (k, x) in o {
                over[k] = x.clone();
            }
        }
        if over.as_object().is_some_and(|o| !o.is_empty()) {
            let mut c = serde_json::to_value(&config).map_err(|e| e.to_string())?;
            for (k, x) in over.as_object().unwrap() {
                c[k] = x.clone();
            }
            config = serde_json::from_value(c).map_err(|e| format!("bad config override: {e}"))?;
        }
        let mut specs = vec![CommunitySpec {
            name: name.chars().take(32).collect(),
            focus,
            home: 0,
        }];
        for i in 1..n_comm {
            specs.push(CommunitySpec {
                name: COMMUNITY_NAMES[(i - 1) % COMMUNITY_NAMES.len()].into(),
                focus: vec![Focus::ALL[(i * 5 + 2) % 8], Focus::ALL[(i * 3 + 1) % 8]],
                // on a hex map, spread the homes over the board
                home: if hex.is_some() { (i * n_regions / n_comm) as RegionId } else { (i % n_regions) as RegionId },
            });
        }
        let regions = crate::setup::region_names(n_regions, seed);
        self.loaded = true;
        let mut world = World::new(config, regions, specs);
        if world.config.parts {
            world.players = vec![0]; // you: AI communities can't take your parts without your order
        }
        self.session = Some(Session {
            world,
            me: 0,
            pending: Vec::new(),
            log: Vec::new(),
            raiders: 150,
        });
        self.save()
    }

    pub fn set_orders(&mut self, orders: &str) -> Result<(), String> {
        self.load();
        let s = self
            .session
            .as_mut()
            .ok_or("No world yet — start a practice world first.")?;
        if s.world.outcome.is_some() {
            return Err("The age is over.".into());
        }
        let orders: Vec<Order> = serde_json::from_str(orders).map_err(|e| format!("Those orders don't parse: {e}"))?;
        let total: i64 = orders.iter().map(|o| o.turn_cost()).sum();
        let turns = s.world.communities[&s.me].turns;
        if total > turns {
            return Err(format!("These orders cost {total} turns but you have {turns}."));
        }
        s.pending = orders;
        self.save()
    }

    pub fn end_day(&mut self) -> Result<(), String> {
        self.load();
        let s = self
            .session
            .as_mut()
            .ok_or("No world yet — start a practice world first.")?;
        if s.world.outcome.is_some() {
            return Err("The age is over.".into());
        }
        let mut orders: std::collections::BTreeMap<CommunityId, Vec<Order>> = bots::all_orders(&s.world, s.raiders)
            .into_iter()
            .filter(|(id, _)| *id != s.me)
            .collect();
        orders.insert(s.me, std::mem::take(&mut s.pending));
        let rep = recalculate(&mut s.world, &orders);
        let me = s.me;
        s.log.push(DayLog {
            day: rep.day + 1,
            root: rep.root,
            events: rep.events,
            private: rep
                .private
                .into_iter()
                .filter(|(id, _)| *id == me)
                .map(|(_, m)| m)
                .collect(),
        });
        if s.log.len() > KEEP_DAYS {
            s.log.remove(0);
        }
        self.save()
    }

    /// The world and your community (tools and tests; the view uses `snapshot`).
    pub fn world(&mut self) -> Option<(&World, CommunityId)> {
        self.load();
        self.session.as_ref().map(|s| (&s.world, s.me))
    }

    pub fn abandon(&mut self) {
        self.loaded = true;
        self.session = None;
        let _ = self.save();
    }

    pub fn snapshot(&mut self) -> Value {
        self.load();
        let Some(s) = &self.session else {
            return json!({ "ok": true, "mode": "none", "engine": env!("CARGO_PKG_VERSION") });
        };
        let pending_turns: i64 = s.pending.iter().map(|o| o.turn_cost()).sum();
        let check = if s.world.outcome.is_none() {
            preview(&s.world, s.me, &s.pending)
        } else {
            Vec::new()
        };
        let mut chronicle: Vec<&DayLog> = s.log.iter().collect();
        chronicle.reverse();
        json!({
            "ok": true,
            "mode": "practice",
            "engine": env!("CARGO_PKG_VERSION"),
            "root": hash_world(&s.world),
            "view": player_view(&s.world, s.me),
            "advice": if s.world.outcome.is_none() { advise(&s.world, s.me, &s.pending, 5) } else { Vec::new() },
            "pending": s.pending,
            "pending_turns": pending_turns,
            "check": check,
            "chronicle": chronicle,
            "parts": if s.world.config.parts { crate::parts::view(&s.world, s.me) } else { Value::Null },
        })
    }
}

fn seed_from_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("cannot save: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot save: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> Practice {
        let dir = std::env::temp_dir().join(format!("ug-practice-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Practice::default();
        p.set_dir(dir.to_str().unwrap());
        p
    }

    #[test]
    fn a_practice_age_runs_and_persists() {
        let mut p = tmp("age");
        assert_eq!(p.snapshot()["mode"], "none");
        p.start(r#"{"seed": 5, "days": 12}"#).unwrap();
        p.set_orders(r#"[{"Produce": {"turns": 4}}, {"Recruit": {"region": 0, "turns": 4}}]"#)
            .unwrap();
        assert_eq!(p.snapshot()["pending_turns"], 8);
        p.end_day().unwrap();
        let snap = p.snapshot();
        assert_eq!(snap["view"]["day"], 2);
        assert_eq!(snap["pending"].as_array().unwrap().len(), 0);
        assert!(!snap["chronicle"].as_array().unwrap().is_empty());

        // A fresh instance reads the same world back.
        let mut q = Practice::default();
        q.set_dir(p.dir.as_ref().unwrap().to_str().unwrap());
        assert_eq!(q.snapshot()["root"], snap["root"]);

        while p.snapshot()["view"]["outcome"].is_null() {
            p.end_day().unwrap();
        }
        assert!(p.end_day().is_err());
        p.abandon();
        assert_eq!(p.snapshot()["mode"], "none");
    }

    #[test]
    fn a_quick_game_on_a_hex_map() {
        let dir = std::env::temp_dir().join(format!("ug-practice-{}-hex", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Practice::named("quick.json");
        p.set_dir(dir.to_str().unwrap());
        p.start(r#"{"seed": 7, "hex": 2, "days": 14, "communities": 7}"#).unwrap();
        assert!(dir.join("quick.json").exists() && !dir.join("practice.json").exists());
        let snap = p.snapshot();
        assert_eq!(snap["view"]["regions"].as_array().unwrap().len(), 19);
        let (pos, links) = crate::setup::hex_map(2);
        assert_eq!(pos.len(), 19);
        assert_eq!(links.len(), 42); // 19-hex board: 42 shared edges
        assert_eq!(pos[9], [500, 500]); // the middle hex
        p.end_day().unwrap();
        assert_eq!(p.snapshot()["view"]["day"], 2);
    }

    #[test]
    fn overspending_is_refused_up_front() {
        let mut p = tmp("spend");
        p.start(r#"{"seed": 1}"#).unwrap();
        assert!(p.set_orders(r#"[{"Produce": {"turns": 999}}]"#).is_err());
    }
}
