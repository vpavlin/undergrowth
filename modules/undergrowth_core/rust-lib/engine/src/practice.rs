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
    session: Option<Session>,
    loaded: bool,
}

impl Practice {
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
        base.join("practice.json")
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
        let n_regions = v["regions"].as_u64().unwrap_or(5).clamp(3, REGION_NAMES.len() as u64) as usize;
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
        let (map, links) = crate::setup::generate_map(n_regions, seed);
        let config = Config {
            seed,
            max_days: days,
            map,
            links,
            ..Config::default()
        };
        let mut specs = vec![CommunitySpec {
            name: name.chars().take(32).collect(),
            focus,
            home: 0,
        }];
        for i in 1..n_comm {
            specs.push(CommunitySpec {
                name: COMMUNITY_NAMES[(i - 1) % COMMUNITY_NAMES.len()].into(),
                focus: vec![Focus::ALL[(i * 5 + 2) % 8], Focus::ALL[(i * 3 + 1) % 8]],
                home: (i % n_regions) as RegionId,
            });
        }
        let regions = crate::setup::region_names(n_regions, seed);
        self.loaded = true;
        self.session = Some(Session {
            world: World::new(config, regions, specs),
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
    fn overspending_is_refused_up_front() {
        let mut p = tmp("spend");
        p.start(r#"{"seed": 1}"#).unwrap();
        assert!(p.set_orders(r#"[{"Produce": {"turns": 999}}]"#).is_err());
    }
}
