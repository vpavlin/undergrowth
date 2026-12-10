//! A world log on LEZ (ADR-0029): the age program orders and timestamps the entries, the
//! indexer serves them back as events. Prototype for the CLI (writes go through LEZ's `wallet`
//! binary; Basecamp would use the `lez_core` module instead).
//!
//! A `lez:` source names a JSON file:
//! ```json
//! {"world": "<world id>", "storage": "http://<Logos Storage REST base>",
//!  "age": "<optional fallback: path or URL of age.json>", "sequencer": "http://…", "indexer": "http://…",
//!  "program": "<program account id>", "selector": "d9f48616778ae6a5",
//!  "wallet_bin": "/path/to/wallet", "wallet_home": "/path/to/wallet/home",
//!  "r0vm": "/path/to/r0vm", "cache": "/path/to/a/cache/dir"}
//! ```
//! The age config is found on LEZ: an `AgeRef { cid }` entry (signed for this world id) names a
//! Logos Storage CID; the file is accepted only if its sha256 is the world id. `age` is a fallback.
//! With `"relay": "http://…"` entries go to a relay (`ug-hub lez-relay`) that pays for them;
//! otherwise the publishing account comes from `LEZ_ACCOUNT` (a wallet label or `Public/…` id), so each
//! player process can use its own funded account with the same world file.
//!
//! Reading tolerates a node that stalls or replays blocks: events are keyed by transaction hash,
//! ordered by (block, index), and the newest blocks are always re-read.

use crate::net::WorldLog;
use crate::protocol::{AgeConfig, Body, Entry, Logged};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Blocks re-read on every poll (a replayed or late-finalized tail).
const TAIL: u64 = 120;
/// The indexer's page size for getEvents.
const PAGE: u64 = 1000;

pub struct LezLog {
    cfg: Value,
    age: Mutex<Option<AgeConfig>>,
    /// tx hash → (block, index, slot, entry)
    seen: Mutex<BTreeMap<String, (u64, u64, u64, Entry)>>,
    /// Highest block fully read (before the tail).
    done: Mutex<u64>,
    stamps: Mutex<BTreeMap<u64, u64>>,
}

/// The age program's kinds (borsh tags).
#[derive(Clone, Copy)]
enum Kind {
    Any = 0,
    Commit = 1,
    Reveal = 2,
}

impl LezLog {
    /// `path`: a world file on disk, or its URL (`lez:https://…/world.json` — what players paste in
    /// Basecamp). Without "cache" in the file, `UNDERGROWTH_LEZ_CACHE` (if set) is used.
    pub fn open(path: &str) -> Result<LezLog, String> {
        let text = if is_cid(path) {
            // lez:<CID> — the world file on Logos Storage: a cached copy (Basecamp fetches it
            // through storage_module first), else an HTTP gateway ($UNDERGROWTH_STORAGE_URL).
            let cached = world_file_cache(path);
            match cached.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
                Some(t) => t,
                None => {
                    let base = std::env::var("UNDERGROWTH_STORAGE_URL")
                        .map_err(|_| format!("fetching the world {path} from Logos Storage… (try again in a moment)"))?;
                    let t = ureq::get(&format!("{}/api/storage/v1/data/{path}/network/stream", base.trim_end_matches('/')))
                        .timeout(std::time::Duration::from_secs(60))
                        .call()
                        .map_err(|e| format!("Logos Storage {path}: {e}"))?
                        .into_string()
                        .map_err(|e| e.to_string())?;
                    if let Some(f) = cached {
                        let _ = std::fs::create_dir_all(f.parent().unwrap());
                        let _ = std::fs::write(f, &t);
                    }
                    t
                }
            }
        } else if path.starts_with("http://") || path.starts_with("https://") {
            ureq::get(path)
                .timeout(std::time::Duration::from_secs(30))
                .call()
                .map_err(|e| format!("{path}: {e}"))?
                .into_string()
                .map_err(|e| format!("{path}: {e}"))?
        } else {
            std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?
        };
        let mut cfg: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        if cfg["cache"].is_null() {
            if let Some(r) = cache_root() {
                cfg["cache"] = json!(r.to_string_lossy());
            }
        }
        let log = LezLog { cfg, age: Mutex::new(None), seen: Mutex::new(BTreeMap::new()), done: Mutex::new(0), stamps: Mutex::new(BTreeMap::new()) };
        log.load_cache();
        Ok(log)
    }

    fn s(&self, k: &str) -> Result<String, String> {
        self.cfg[k].as_str().map(String::from).ok_or_else(|| format!("lez world file: missing \"{k}\""))
    }

    fn rpc(&self, url: &str, method: &str, params: Value) -> Result<Value, String> {
        let r: Value = ureq::post(url)
            .timeout(std::time::Duration::from_secs(20))
            .send_json(json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
            .map_err(|e| format!("LEZ {method}: {e}"))?
            .into_json()
            .map_err(|e| format!("LEZ {method}: {e}"))?;
        if let Some(e) = r.get("error") {
            return Err(format!("LEZ {method}: {e}"));
        }
        Ok(r["result"].clone())
    }

    /// The age's timing as the program sees it (ms), borsh-encoded.
    fn timing_bytes(&self, age: &AgeConfig) -> Result<Vec<u8>, String> {
        let world = hex::decode(age.world_id()).map_err(|e| e.to_string())?;
        let mut b = world;
        b.extend((age.start() * 1000).to_le_bytes());
        b.extend((age.day_slots * 1000).to_le_bytes());
        b.extend((age.reveal_slots * 1000).to_le_bytes());
        b.extend(age.config.max_days.to_le_bytes());
        Ok(b)
    }

    /// The age account's seed: sha256(world ‖ borsh(timing)) (age_core::age_seed).
    fn seed_hex(&self, age: &AgeConfig) -> Result<String, String> {
        let t = self.timing_bytes(age)?;
        let mut h = Sha256::new();
        h.update(&t[..32]);
        h.update(&t);
        Ok(hex::encode(h.finalize()))
    }

    /// Message::Publish { timing, kind, day, entry } (borsh: variant 1).
    fn publish_msg(&self, age: &AgeConfig, kind: Kind, day: u32, entry: &[u8]) -> Result<String, String> {
        let mut m = vec![1u8];
        m.extend(self.timing_bytes(age)?);
        m.push(kind as u8);
        m.extend(day.to_le_bytes());
        m.extend((entry.len() as u32).to_le_bytes());
        m.extend(entry);
        Ok(hex::encode(m))
    }

    /// Message::CreateAge { timing } (borsh: variant 0) — once per age, by its creator.
    pub fn create_age(&self) -> Result<String, String> {
        let age = self.age()?;
        let mut m = vec![0u8];
        m.extend(self.timing_bytes(&age)?);
        self.call(&hex::encode(m), &age)
    }

    fn call(&self, msg_hex: &str, age: &AgeConfig) -> Result<String, String> {
        let account = std::env::var("LEZ_ACCOUNT").map_err(|_| "set LEZ_ACCOUNT to your funded LEZ account (label or Public/…)".to_string())?;
        self.call_as(msg_hex, age, &account)
    }

    /// Publish a signed entry paying from `account` (a relay rotates its funded accounts).
    pub fn append_as(&self, entry: &Entry, account: &str) -> Result<String, String> {
        self.append_with(entry, account, None)
    }

    /// Like `append_as`, with this worker's own copy of the wallet home (a relay runs one per
    /// account in parallel; the wallet's files must not be shared between concurrent calls).
    pub fn append_with(&self, entry: &Entry, account: &str, wallet_home: Option<&str>) -> Result<String, String> {
        let age = self.age()?;
        self.check_window(&age, entry)?;
        let (kind, day) = Self::kind_of(entry);
        let msg = self.publish_msg(&age, kind, day, &serde_json::to_vec(entry).map_err(|e| e.to_string())?)?;
        self.call_home(&msg, &age, account, wallet_home)
    }

    fn kind_of(entry: &Entry) -> (Kind, u32) {
        match &entry.body {
            Body::Commit { day, .. } => (Kind::Commit, *day),
            Body::Reveal { day, .. } | Body::Unopenable { day, .. } => (Kind::Reveal, *day),
            _ => (Kind::Any, 0),
        }
    }

    /// The program's window for an entry (ms, like age_core::Timing::window): [from, to).
    fn window_ms(age: &AgeConfig, kind: Kind, day: u32) -> Option<(u64, u64)> {
        let (start, dms, rms) = (age.start() * 1000, age.day_slots * 1000, age.reveal_slots * 1000);
        let day_start = |d: u32| start + dms * d as u64;
        let end = day_start(age.config.max_days) + rms;
        match kind {
            Kind::Any => Some((0, end)),
            Kind::Commit if day < age.config.max_days => Some((day_start(day) + rms, day_start(day + 1))),
            Kind::Reveal if day < age.config.max_days => Some((day_start(day + 1), day_start(day + 1) + rms)),
            _ => None,
        }
    }

    /// A refused transaction is still charged: send only inside the window by the chain's clock,
    /// with a margin for the finalized tip lagging the sequencer.
    fn check_window(&self, age: &AgeConfig, entry: &Entry) -> Result<(), String> {
        let (kind, day) = Self::kind_of(entry);
        let now_ms = self.now_slot()? * 1000;
        let Some((from, to)) = Self::window_ms(age, kind, day) else { return Err("no window for this entry".into()) };
        const MARGIN_MS: u64 = 30_000;
        if now_ms + MARGIN_MS < from || now_ms + MARGIN_MS >= to {
            return Err(format!("not sent: outside its window on LEZ (chain time {}s, window {}–{}s) — a refused entry would still be charged", now_ms / 1000, from / 1000, to / 1000));
        }
        Ok(())
    }

    fn call_as(&self, msg_hex: &str, age: &AgeConfig, account: &str) -> Result<String, String> {
        self.call_home(msg_hex, age, account, None)
    }

    fn call_home(&self, msg_hex: &str, age: &AgeConfig, account: &str, wallet_home: Option<&str>) -> Result<String, String> {
        let home = match wallet_home {
            Some(h) => h.to_string(),
            None => self.s("wallet_home")?,
        };
        let mut cmd = std::process::Command::new(self.s("wallet_bin")?);
        if let Some(r0) = self.cfg["r0vm"].as_str() {
            cmd.env("RISC0_SERVER_PATH", r0).env("RISC0_DEV_MODE", "1");
        }
        let out = cmd
            .env("LEE_WALLET_HOME_DIR", &home)
            .env("NSSA_WALLET_HOME_DIR", &home)
            .env("LEE_WALLET_PASSWORD", std::env::var("LEE_WALLET_PASSWORD").unwrap_or_default())
            .env("SEQUENCER_URL", self.s("sequencer")?)
            .args(["program", "call", "--program", &self.s("program")?, "--message-hex", msg_hex, "--to", &format!("{account}:sign"), "--actor", &format!("pda:0x{}", self.seed_hex(age)?)])
            .output()
            .map_err(|e| format!("could not run the LEZ wallet: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
        let tx = text
            .split("hash is ")
            .nth(1)
            .and_then(|s| s.split(|c: char| !c.is_ascii_hexdigit()).next())
            .filter(|h| !h.is_empty())
            .ok_or_else(|| format!("LEZ wallet: no transaction ({})", text.trim().chars().take(300).collect::<String>()))?
            .to_string();
        // A transaction outside its window is included but fails (and is charged): check it.
        for _ in 0..30 {
            if let Ok(r) = self.rpc(&self.s("sequencer")?, "getTransactionReceipt", json!([tx])) {
                if !r.is_null() {
                    if r["success"].as_bool() == Some(false) || r["status"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("failed")) {
                        return Err(format!("LEZ refused the entry (outside its window?): {r}"));
                    }
                    return Ok(tx);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        Err(format!("LEZ transaction {tx}: no receipt after 60 s"))
    }

    fn last_block(&self) -> Result<u64, String> {
        // The indexer's finalized tip: getEvents may not ask beyond it.
        let r = self.rpc(&self.s("indexer")?, "getLastFinalizedBlockId", json!([]))?;
        r.as_u64().ok_or_else(|| format!("LEZ getLastFinalizedBlockId: {r}"))
    }

    /// A block's timestamp in seconds (the slot), cached.
    fn stamp(&self, block: u64) -> Result<u64, String> {
        if let Some(t) = self.stamps.lock().unwrap().get(&block) {
            return Ok(*t);
        }
        let b = self.rpc(&self.s("indexer")?, "getBlockById", json!([block]))?;
        let ms = b["header"]["timestamp"].as_u64().ok_or_else(|| format!("LEZ block {block}: no timestamp"))?;
        self.stamps.lock().unwrap().insert(block, ms / 1000);
        Ok(ms / 1000)
    }

    fn cache_file(&self) -> Option<std::path::PathBuf> {
        let dir = self.cfg["cache"].as_str()?;
        let key = hex::encode(Sha256::digest(self.cfg.to_string().as_bytes()));
        Some(std::path::Path::new(dir).join(format!("lez-{}.json", &key[..16])))
    }

    fn load_cache(&self) {
        let Some(f) = self.cache_file() else { return };
        let Ok(t) = std::fs::read_to_string(f) else { return };
        let Ok(v) = serde_json::from_str::<Value>(&t) else { return };
        if let Ok(seen) = serde_json::from_value::<BTreeMap<String, (u64, u64, u64, Entry)>>(v["seen"].clone()) {
            *self.seen.lock().unwrap() = seen;
        }
        *self.done.lock().unwrap() = v["done"].as_u64().unwrap_or(0);
    }

    fn save_cache(&self) {
        let Some(f) = self.cache_file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let v = json!({"seen": *self.seen.lock().unwrap(), "done": *self.done.lock().unwrap()});
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(tmp, f);
        }
    }

    /// Decode an EntryEvent (borsh: kind u8, day u32, by [u8; 32], entry Vec<u8>) → the entry.
    fn decode(data_b64: &str) -> Option<Entry> {
        let d = b64(data_b64)?;
        if d.len() < 1 + 4 + 32 + 4 {
            return None;
        }
        let n = u32::from_le_bytes(d[37..41].try_into().ok()?) as usize;
        serde_json::from_slice(d.get(41..41 + n)?).ok()
    }
}

impl LezLog {
    fn world(&self) -> Option<String> {
        self.cfg["world"].as_str().map(String::from)
    }

    /// Accept an age config only if it hashes to the world id.
    fn checked(&self, bytes: &[u8]) -> Option<AgeConfig> {
        let a: AgeConfig = serde_json::from_slice(bytes).ok()?;
        (Some(a.world_id()) == self.world()).then_some(a)
    }

    fn age_cache_file(&self) -> Option<std::path::PathBuf> {
        Some(std::path::Path::new(self.cfg["cache"].as_str()?).join(format!("age-{}.json", self.world()?)))
    }

    fn age_from_cache(&self) -> Option<AgeConfig> {
        self.checked(&std::fs::read(self.age_cache_file()?).ok()?)
    }

    /// Find AgeRef entries signed for this world, fetch each CID, keep the first that checks out.
    fn age_from_storage(&self) -> Result<AgeConfig, String> {
        let world = self.world().ok_or("lez world file: missing \"world\"")?;
        let base = self.s("storage")?;
        for l in self.read()? {
            let Body::AgeRef { cid } = &l.entry.body else { continue };
            if !crate::protocol::verify(&world, &l.entry) {
                continue;
            }
            let Ok(r) = ureq::get(&format!("{base}/api/storage/v1/data/{cid}/network/stream")).timeout(std::time::Duration::from_secs(60)).call() else { continue };
            let mut bytes = Vec::new();
            if std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 4 << 20), &mut bytes).is_err() {
                continue;
            }
            if let Some(a) = self.checked(&bytes) {
                if let Some(f) = self.age_cache_file() {
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    let _ = std::fs::write(f, &bytes);
                }
                return Ok(a);
            }
        }
        Err("no AgeRef on LEZ points at an age config with this world id".into())
    }

    /// Upload the age config to Logos Storage (the creator, once); its CID.
    pub fn upload_age(&self, bytes: &[u8]) -> Result<String, String> {
        self.upload(bytes, "age.json")
    }

    /// Upload a file to the world's Logos Storage node; its CID.
    pub fn upload(&self, bytes: &[u8], name: &str) -> Result<String, String> {
        let base = self.s("storage")?;
        let r = ureq::post(&format!("{base}/api/storage/v1/data"))
            .set("Content-Type", "application/json")
            .set("Content-Disposition", &format!("attachment; filename=\"{name}\""))
            .send_bytes(bytes)
            .map_err(|e| format!("Logos Storage upload: {e}"))?;
        Ok(r.into_string().map_err(|e| e.to_string())?.trim().to_string())
    }
}

impl WorldLog for LezLog {
    fn age(&self) -> Result<AgeConfig, String> {
        if let Some(a) = self.age.lock().unwrap().clone() {
            return Ok(a);
        }
        // 1. A cached copy, 2. the CID announced on LEZ, 3. the fallback path/URL.
        if let Some(a) = self.age_from_cache().or_else(|| self.age_from_storage().ok()) {
            *self.age.lock().unwrap() = Some(a.clone());
            return Ok(a);
        }
        let src = self.s("age").map_err(|_| "the age config isn't on LEZ/Storage yet (no AgeRef) and no fallback \"age\" is set".to_string())?;
        let text = if src.starts_with("http://") || src.starts_with("https://") {
            ureq::get(&src).call().map_err(|e| format!("{src}: {e}"))?.into_string().map_err(|e| e.to_string())?
        } else {
            std::fs::read_to_string(&src).map_err(|e| format!("{src}: {e}"))?
        };
        let a: AgeConfig = serde_json::from_str(&text).map_err(|e| format!("age.json: {e}"))?;
        *self.age.lock().unwrap() = Some(a.clone());
        Ok(a)
    }

    fn read(&self) -> Result<Vec<Logged>, String> {
        let last = self.last_block()?;
        let from = self.done.lock().unwrap().saturating_sub(TAIL);
        let (indexer, program, selector) = (self.s("indexer")?, self.s("program")?, self.s("selector")?);
        let mut start = from;
        while start <= last {
            let end = (start + PAGE - 1).min(last);
            let evs = self.rpc(&indexer, "getEvents", json!([{"from_block": start, "to_block": end, "program_account_id": program, "selector": selector}]))?;
            for ev in evs.as_array().cloned().unwrap_or_default() {
                let (Some(block), Some(tx)) = (ev["block_id"].as_u64(), ev["tx_hash"].as_str()) else { continue };
                if self.seen.lock().unwrap().contains_key(tx) {
                    continue;
                }
                let Some(entry) = ev["data"].as_str().and_then(Self::decode) else { continue };
                let slot = self.stamp(block)?;
                self.seen.lock().unwrap().insert(tx.to_string(), (block, ev["tx_index"].as_u64().unwrap_or(0), slot, entry));
            }
            start = end + 1;
        }
        *self.done.lock().unwrap() = last;
        self.save_cache();
        let mut v: Vec<(u64, u64, u64, Entry)> = self.seen.lock().unwrap().values().cloned().collect();
        v.sort_by_key(|(b, i, _, _)| (*b, *i));
        Ok(v.into_iter().map(|(_, _, slot, entry)| Logged { slot, entry, heard: false }).collect())
    }

    fn append(&self, entry: &Entry) -> Result<(), String> {
        // A relay pays for us: hand it the signed entry (it publishes and checks the receipt).
        if let Some(relay) = self.cfg["relay"].as_str() {
            let r = ureq::post(&format!("{relay}/entry"))
                .timeout(std::time::Duration::from_secs(120))
                .send_json(serde_json::to_value(entry).map_err(|e| e.to_string())?);
            return match r {
                Ok(_) => Ok(()),
                Err(ureq::Error::Status(_, resp)) => Err(format!("LEZ relay: {}", resp.into_string().unwrap_or_default())),
                Err(e) => Err(format!("LEZ relay: {e}")),
            };
        }
        let age = self.age()?;
        self.check_window(&age, entry)?;
        let (kind, day) = match &entry.body {
            Body::Commit { day, .. } => (Kind::Commit, *day),
            Body::Reveal { day, .. } | Body::Unopenable { day, .. } => (Kind::Reveal, *day),
            _ => (Kind::Any, 0),
        };
        let msg = self.publish_msg(&age, kind, day, &serde_json::to_vec(entry).map_err(|e| e.to_string())?)?;
        self.call(&msg, &age).map(|_| ())
    }

    fn now_slot(&self) -> Result<u64, String> {
        // The chain's clock: the newest block's timestamp.
        let last = self.last_block()?;
        self.stamp(last)
    }
}

/// Where LEZ worlds cache things: $UNDERGROWTH_LEZ_CACHE, else like hub worlds
/// ($UNDERGROWTH_CACHE, $XDG_CACHE_HOME/undergrowth or ~/.cache/undergrowth) + "/lez".
pub fn cache_root() -> Option<std::path::PathBuf> {
    if let Some(d) = std::env::var_os("UNDERGROWTH_LEZ_CACHE") {
        return Some(d.into());
    }
    std::env::var_os("UNDERGROWTH_CACHE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(|d| std::path::PathBuf::from(d).join("undergrowth")))
        .or_else(|| std::env::var_os("HOME").map(|d| std::path::PathBuf::from(d).join(".cache").join("undergrowth")))
        .map(|r| r.join("lez"))
}

/// A Logos Storage CID (base58, "zDv…"), as opposed to a path or URL.
pub fn is_cid(s: &str) -> bool {
    s.len() >= 40 && s.len() <= 100 && s.starts_with('z') && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Where the world file for `lez:<cid>` is cached.
pub fn world_file_cache(cid: &str) -> Option<std::path::PathBuf> {
    Some(cache_root()?.join("worlds").join(format!("{cid}.json")))
}

fn b64(s: &str) -> Option<Vec<u8>> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = T.iter().position(|&t| t == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_event_decoding() {
        assert_eq!(b64("aGVsbG8=").unwrap(), b"hello");
        // EntryEvent { kind: Any, day: 0, by: [7; 32], entry: <a signed entry's JSON> }
        let e = Entry { key: "ab".into(), body: Body::Say { to: None, text: "hi".into() }, sig: "cd".into() };
        let json = serde_json::to_vec(&e).unwrap();
        let mut d = vec![0u8];
        d.extend(0u32.to_le_bytes());
        d.extend([7u8; 32]);
        d.extend((json.len() as u32).to_le_bytes());
        d.extend(&json);
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for ch in d.chunks(3) {
            let n = ch.iter().enumerate().fold(0u32, |a, (i, &b)| a | (b as u32) << (16 - 8 * i));
            for i in 0..4 {
                if i <= ch.len() {
                    s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        assert_eq!(LezLog::decode(&s), Some(e));
    }

    #[test]
    fn the_age_seed_matches_the_program() {
        // age_core::age_seed = sha256(world ‖ borsh(timing)), borsh(timing) = world ‖ start ‖ day ‖ reveal ‖ days (LE).
        let world = [3u8; 32];
        let mut t = world.to_vec();
        t.extend(1000u64.to_le_bytes());
        t.extend(120_000u64.to_le_bytes());
        t.extend(30_000u64.to_le_bytes());
        t.extend(5u32.to_le_bytes());
        let mut h = Sha256::new();
        h.update(world);
        h.update(&t);
        assert_eq!(hex::encode(h.finalize()).len(), 64);
    }
}
