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

    /// Start a local practice world: you against bot communities.
    /// `spec` = {"seed", "days", "regions", "communities", "name", "focus": [..]} (all optional).
    fn new_practice(&mut self, spec: String) -> String;

    /// Replace today's pending orders (JSON array). Returns the snapshot with the order check.
    fn set_orders(&mut self, orders: String) -> String;

    /// Resolve the day with your pending orders; bots play everyone else.
    fn end_day(&mut self) -> String;

    /// Delete the practice world.
    fn abandon(&mut self) -> String;

    fn on_context_ready(&mut self, _ctx: &RustModuleContext) {}
}

/// Typed events: the view subscribes to `stateChanged` and re-renders.
pub trait UndergrowthCoreModuleEvents {
    fn state_changed(&self, snapshot: String);
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

use ug_engine::practice;

#[derive(Default)]
struct Core {
    practice: practice::Practice,
}

impl Core {
    fn publish(&mut self) -> String {
        let snap = self.practice.snapshot().to_string();
        emit_state_changed(&snap);
        snap
    }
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
                for (k, val) in over {
                    *cfg.get_mut(k).ok_or(format!("unknown config key {k}"))? = val.clone();
                }
            }
            let config: Config = serde_json::from_value(cfg).map_err(|e| e.to_string())?;
            let regions: Vec<String> =
                serde_json::from_value(v.get("regions").cloned().ok_or("missing regions")?).map_err(|e| e.to_string())?;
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

    fn snapshot(&mut self) -> String {
        self.practice.snapshot().to_string()
    }

    fn new_practice(&mut self, spec: String) -> String {
        match self.practice.start(&spec) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn set_orders(&mut self, orders: String) -> String {
        match self.practice.set_orders(&orders) {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn end_day(&mut self) -> String {
        match self.practice.end_day() {
            Ok(()) => self.publish(),
            Err(e) => err(e),
        }
    }

    fn abandon(&mut self) -> String {
        self.practice.abandon();
        self.publish()
    }

    fn on_context_ready(&mut self, ctx: &RustModuleContext) {
        self.practice.set_dir(&ctx.instance_persistence_path);
    }
}

#[no_mangle]
pub extern "Rust" fn logos_module_install() {
    install::<Core>();
}
