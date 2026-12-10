//! A networked session: you are one player in the world folded from a shared log.
//!
//! The log backend is a trait:
//! * `DirLog` — a folder with `age.json` + `log.jsonl` (tests, LAN play); slot = Unix seconds.
//! * `HttpLog` — an HTTP file server (dufs) with `age.json` + one file per entry in
//!   `entries/`; slot = the server's file time, "now" = the server's `Date` header,
//!   so players' clocks don't matter. A **test-flight backend only**: the server is
//!   a hub that could drop or reorder files (ADR-0023). The chain backend replaces it.

use crate::protocol::*;
use crate::view::{advise, player_view_with};
use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub trait WorldLog {
    fn age(&self) -> Result<AgeConfig, String>;
    fn read(&self) -> Result<Vec<Logged>, String>;
    fn append(&self, entry: &Entry) -> Result<(), String>;
    fn now_slot(&self) -> Result<u64, String>;
    /// An invite code for hubs that only accept invited players (sent with writes until the
    /// hub has bound it to our key). Ignored by logs that don't need one.
    fn set_invite(&self, _code: Option<String>) {}
}

/// A timelock source (ADR-0034), e.g. the drand_core module: seal text to a future round,
/// open it once the round is out. Only used to post reveals — the fold never needs it.
pub trait Timelock: Send {
    /// The round to seal to so that it opens at (or just after) `unix_secs`.
    fn round_for(&self, unix_secs: u64) -> Result<u64, String>;
    fn seal(&self, text: &str, round: u64) -> Result<String, String>;
    /// Some(plaintext) once the round is out; None while it's locked or being fetched.
    fn open(&self, ciphertext: &str) -> Result<Option<String>, String>;
    /// A fresh one-time key and its timelocked copy for `round`, if one is ready — never blocks
    /// (sealing must not wait on another module). Each call hands out a pair once and starts
    /// preparing the next. Default: prepare synchronously with `seal`.
    fn prepared(&self, round: u64) -> Option<([u8; 32], String)> {
        let key = random_secret();
        self.seal(&hex::encode(key), round).ok().map(|tl| (key, tl))
    }
    /// rules-15: the round's signature (hex), if this source has it. Default: none (the caller
    /// asks drand's HTTP API).
    fn signature(&self, _round: u64) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// Start preparing a pair for `round` in the background (no-op by default).
    fn prepare(&self, _round: u64) {}
}

/// Header carrying an invite code to a gated hub (`ug-hub`).
pub const INVITE_HEADER: &str = "X-Undergrowth-Invite";

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ------------------------------------------------------------------ DirLog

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

    pub fn publish_age(&self, age: &AgeConfig) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
        let p = self.dir.join("age.json");
        if p.exists() {
            return Err(format!("an age already exists in {}", self.dir.display()));
        }
        std::fs::write(&p, serde_json::to_vec_pretty(age).unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join("log.jsonl"), b"").map_err(|e| e.to_string())
    }
}

impl WorldLog for DirLog {
    fn age(&self) -> Result<AgeConfig, String> {
        let s = std::fs::read_to_string(self.dir.join("age.json"))
            .map_err(|_| format!("no age in {}", self.dir.display()))?;
        serde_json::from_str(&s).map_err(|e| format!("age.json is corrupt: {e}"))
    }

    fn read(&self) -> Result<Vec<Logged>, String> {
        let s = std::fs::read_to_string(self.dir.join("log.jsonl")).unwrap_or_default();
        Ok(s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
    }

    fn append(&self, entry: &Entry) -> Result<(), String> {
        let line = serde_json::to_string(&Logged { heard: false,
            slot: self.now_slot()?,
            entry: entry.clone(),
        })
        .unwrap();
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(self.dir.join("log.jsonl"))
            .map_err(|e| format!("cannot write the world log: {e}"))?;
        writeln!(f, "{line}").map_err(|e| e.to_string())
    }

    fn now_slot(&self) -> Result<u64, String> {
        Ok(self.fixed_slot.unwrap_or_else(unix_now))
    }
}

// ----------------------------------------------------------------- HttpLog

pub struct HttpLog {
    /// Base URL of the age folder, ending without a slash, e.g. http://host/undergrowth-tf/age-1
    pub base: String,
    agent: ureq::Agent,
    /// Entries already fetched, by file name.
    cache: Mutex<BTreeMap<String, Entry>>,
    age: Mutex<Option<AgeConfig>>,
    /// Server clock minus ours (seconds), and when we last measured it.
    clock: Mutex<Option<(std::time::Instant, i64)>>,
    invite: Mutex<Option<String>>,
    /// The last full read, reused for a moment: one click runs several reads in a row,
    /// and each would otherwise be a round trip to the server.
    listing: Mutex<Option<(std::time::Instant, Vec<Logged>)>>,
    /// Optional folder caching entry files on disk (they never change: named by content hash),
    /// so a fresh process doesn't download the whole log again.
    disk: Mutex<Option<PathBuf>>,
}

/// Entry files fetched at once when catching up.
const FETCH_PARALLEL: usize = 16;

/// How long a log listing is reused (writes through this client refresh it at once).
const LISTING_TTL: std::time::Duration = std::time::Duration::from_millis(1500);
/// How often the server's clock offset is re-measured.
const CLOCK_TTL: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Deserialize)]
struct Listing {
    #[serde(default)]
    paths: Vec<ListedFile>,
}

#[derive(Deserialize)]
struct ListedFile {
    name: String,
    #[serde(default)]
    mtime: u64,
    #[serde(default)]
    path_type: String,
}

impl HttpLog {
    pub fn new(base: &str) -> Self {
        HttpLog {
            base: base.trim_end_matches('/').to_string(),
            agent: ureq::AgentBuilder::new()
                // Try IPv6 addresses first, then the rest: on some meshes the name's IPv4
                // address answers with an unrelated server (a 404 for everything).
                .resolver(|netloc: &str| -> std::io::Result<Vec<std::net::SocketAddr>> {
                    use std::net::ToSocketAddrs;
                    let mut addrs: Vec<std::net::SocketAddr> = netloc.to_socket_addrs()?.collect();
                    addrs.sort_by_key(|a| !a.is_ipv6());
                    Ok(addrs)
                })
                .timeout_connect(std::time::Duration::from_secs(4))
                .timeout(std::time::Duration::from_secs(8))
                .build(),
            cache: Mutex::new(BTreeMap::new()),
            age: Mutex::new(None),
            clock: Mutex::new(None),
            listing: Mutex::new(None),
            invite: Mutex::new(None),
            disk: Mutex::new(None),
        }
    }

    /// Cache entry files in `dir` (created if needed) across processes.
    pub fn with_disk_cache(self, dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let _ = std::fs::create_dir_all(&dir);
        *self.disk.lock().unwrap() = Some(dir);
        self
    }

    fn server_time(&self) -> Result<u64, String> {
        let r = self
            .agent
            .head(&format!("{}/", self.base))
            .call()
            .map_err(|e| format!("could not reach the world server: {e}"))?;
        let date = r.header("date").ok_or("the world server sent no time")?;
        httpdate::parse_http_date(date)
            .map_err(|e| format!("bad server time: {e}"))?
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|e| e.to_string())
    }

    fn read_uncached(&self) -> Result<Vec<Logged>, String> {
        let listing: Listing = match self.agent.get(&format!("{}/entries/?json", self.base)).call() {
            Ok(r) => r.into_json().map_err(|e| format!("bad listing: {e}"))?,
            // No entries folder yet: an empty log. Anything else means we can't see the log.
            Err(ureq::Error::Status(404, _)) => Listing { paths: Vec::new() },
            Err(e) => return Err(format!("could not reach the world server: {e}")),
        };
        let mut files: Vec<ListedFile> = listing
            .paths
            .into_iter()
            // Plain file names only (they also name files in the disk cache).
            .filter(|f| {
                f.path_type == "File"
                    && f.name.ends_with(".json")
                    && f.name.len() <= 64
                    && f.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
                    && !f.name.starts_with('.')
            })
            .collect();
        files.sort_by(|a, b| (a.mtime, &a.name).cmp(&(b.mtime, &b.name)));
        // Fill the memory cache: first from the disk cache, then fetch the rest in parallel.
        let disk = self.disk.lock().unwrap().clone();
        let missing: Vec<String> = {
            let mut cache = self.cache.lock().unwrap();
            let mut missing = Vec::new();
            for f in &files {
                if cache.contains_key(&f.name) {
                    continue;
                }
                let on_disk = disk
                    .as_ref()
                    .and_then(|d| std::fs::read(d.join(&f.name)).ok())
                    .and_then(|b| serde_json::from_slice::<Entry>(&b).ok());
                match on_disk {
                    Some(e) => {
                        cache.insert(f.name.clone(), e);
                    }
                    None => missing.push(f.name.clone()),
                }
            }
            missing
        };
        for chunk in missing.chunks(FETCH_PARALLEL) {
            let got: Vec<(String, Vec<u8>)> = std::thread::scope(|sc| {
                let hs: Vec<_> = chunk
                    .iter()
                    .map(|name| {
                        sc.spawn(move || {
                            let url = format!("{}/entries/{}", self.base, name);
                            let mut body = Vec::new();
                            self.get(&url).ok()?.into_reader().take(64 * 1024).read_to_end(&mut body).ok()?;
                            Some((name.clone(), body))
                        })
                    })
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
            });
            let mut cache = self.cache.lock().unwrap();
            for (name, body) in got {
                if let Ok(e) = serde_json::from_slice::<Entry>(&body) {
                    if let Some(d) = &disk {
                        let _ = std::fs::write(d.join(&name), &body);
                    }
                    cache.insert(name, e);
                }
            }
        }
        let cache = self.cache.lock().unwrap();
        Ok(files
            .into_iter()
            .filter_map(|f| {
                cache.get(&f.name).map(|e| Logged { heard: false,
                    slot: f.mtime / 1000,
                    entry: e.clone(),
                })
            })
            .collect())
    }

}

/// Read an age folder in the layout a world server serves (`entries/<file>.json`, one entry per
/// file) exactly as [`HttpLog`] sees it over HTTP: ordered by (modification time in ms, name),
/// slot = modification time in seconds. Used by servers that check what clients will compute.
pub fn read_served_dir(dir: &std::path::Path) -> Vec<Logged> {
    let mut files: Vec<(u64, String, std::path::PathBuf)> = std::fs::read_dir(dir.join("entries"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().to_string();
            if !md.is_file() || !name.ends_with(".json") {
                return None;
            }
            let ms = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
            Some((ms, name, e.path()))
        })
        .collect();
    files.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    files
        .into_iter()
        .filter_map(|(ms, _, path)| {
            let entry: Entry = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
            Some(Logged { heard: false, slot: ms / 1000, entry })
        })
        .collect()
}

impl HttpLog {
    pub fn publish_age(&self, age: &AgeConfig) -> Result<(), String> {
        if self.age().is_ok() {
            return Err(format!("an age already exists at {}", self.base));
        }
        self.put(
            &format!("{}/age.json", self.base),
            &serde_json::to_vec_pretty(age).unwrap(),
        )
    }

    fn put(&self, url: &str, body: &[u8]) -> Result<(), String> {
        let mut req = self.agent.put(url).set("Content-Type", "application/json");
        if let Some(code) = self.invite.lock().unwrap().as_deref() {
            req = req.set(INVITE_HEADER, code);
        }
        match req.send_bytes(body) {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(403, r)) => Err(format!(
                "the world server refused the entry: {}",
                r.into_string().unwrap_or_default().trim()
            )),
            Err(e) => Err(format!("could not reach the world server: {e}")),
        }
    }

    fn get(&self, url: &str) -> Result<ureq::Response, String> {
        self.agent
            .get(url)
            .call()
            .map_err(|e| format!("could not reach the world server: {e}"))
    }
}

impl WorldLog for HttpLog {
    fn set_invite(&self, code: Option<String>) {
        *self.invite.lock().unwrap() = code;
    }

    fn age(&self) -> Result<AgeConfig, String> {
        if let Some(a) = self.age.lock().unwrap().clone() {
            return Ok(a);
        }
        let a: AgeConfig = self
            .get(&format!("{}/age.json", self.base))?
            .into_json()
            .map_err(|e| format!("age.json is corrupt: {e}"))?;
        *self.age.lock().unwrap() = Some(a.clone());
        Ok(a)
    }

    fn read(&self) -> Result<Vec<Logged>, String> {
        if let Some((at, l)) = self.listing.lock().unwrap().as_ref() {
            if at.elapsed() < LISTING_TTL {
                return Ok(l.clone());
            }
        }
        let l = self.read_uncached()?;
        *self.listing.lock().unwrap() = Some((std::time::Instant::now(), l.clone()));
        Ok(l)
    }

    fn append(&self, entry: &Entry) -> Result<(), String> {
        let body = serde_json::to_vec(entry).unwrap();
        let name = format!(
            "{}-{}.json",
            &entry.key[..12.min(entry.key.len())],
            &hex::encode(sha2::Sha256::digest(&body))[..16]
        );
        let r = self.put(&format!("{}/entries/{}", self.base, name), &body);
        // Our own write must show up at once.
        *self.listing.lock().unwrap() = None;
        r
    }

    fn now_slot(&self) -> Result<u64, String> {
        // The server's clock (it stamps the entries), measured once a minute and
        // followed with ours in between — not a round trip on every call.
        if let Some((at, offset)) = *self.clock.lock().unwrap() {
            if at.elapsed() < CLOCK_TTL {
                return Ok((unix_now() as i64 + offset).max(0) as u64);
            }
        }
        let server = self.server_time()?;
        let offset = server as i64 - unix_now() as i64;
        *self.clock.lock().unwrap() = Some((std::time::Instant::now(), offset));
        Ok(server)
    }
}

use sha2::Digest as _;

// ---------------------------------------------------------------- identity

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
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.public_key())
    }
}

impl Default for Identity {
    fn default() -> Self {
        Self::new()
    }
}

/// "1m 05s" style.
pub fn clock(secs: u64) -> String {
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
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

pub fn read_identity(path: &Path) -> Identity {
    // Identity files written by older versions were world-readable: tighten them.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.exists() {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| {
            let id = Identity::new();
            if let Some(p) = path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            write_private(path, &serde_json::to_vec(&id).unwrap());
            id
        })
}

/// Write a file only the owner can read (secret keys).
pub fn write_private(path: &Path, bytes: &[u8]) {
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt;
        let f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path);
        if let Ok(mut f) = f {
            let _ = f.write_all(bytes);
        }
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = std::fs::write(path, bytes);
    }
}

// ----------------------------------------------------------------- session

/// The persisted part of a networked session.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetState {
    /// Where the world lives: a folder path or an http(s) URL.
    pub source: String,
    pub pending: Vec<Order>,
    /// One-time keys of my commits, by day (needed to reveal).
    pub keys: BTreeMap<u32, String>,
    /// The orders last sealed, and for which day (to re-seal changed orders).
    #[serde(default)]
    pub sealed: Option<(u32, Vec<Order>)>,
    /// The player pressed seal outside the order window: seal as soon as it opens.
    #[serde(default)]
    pub seal_when_open: bool,
    /// rules-2: players (keys) who get a copy of my one-time key (ADR-0025).
    #[serde(default)]
    pub keepers: Vec<String>,
    /// Days whose reveal we already published (to the hub or, failing that, to peers).
    #[serde(default)]
    pub revealed: Vec<u32>,
    /// rules-15: drand rounds this client already posted a beacon for (a chain shows our own entry
    /// only after a block or two — don't post it again meanwhile).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beacons_posted: Vec<(u64, u64)>,
    /// Talk up to this slot has been seen (unread counts).
    #[serde(default)]
    pub read_slot: u64,
    /// Our enc secret was published when the age ended (opens our private talk).
    #[serde(default)]
    pub disclosed: bool,
    /// Days whose bundle we have stored on Logos Storage (ADR-0028).
    #[serde(default)]
    pub bundled: Vec<u32>,
    /// Their CIDs, to list in later announcements.
    #[serde(default)]
    pub bundle_cids: BTreeMap<u32, String>,
    /// Invite code for a gated hub (sent with writes; the hub binds it to our key once).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    /// The day the pending orders were made for: orders don't carry over to a later day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_day: Option<u32>,
    /// Orders cleared at a new day (day, orders) — one click repeats them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_orders: Option<(u32, Vec<Order>)>,
    /// When the pending orders last changed (slot): a minute of no changes seals them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_at: Option<u64>,
    /// My own names for conversations (conversation id → name); local, never shared.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conv_names: BTreeMap<String, String>,
}

/// Seconds before the order window closes when pending orders are sealed automatically.
pub const AUTO_SEAL_SECS: u64 = 45;
/// Pending orders unchanged this long are sealed automatically.
pub const SETTLE_SECS: u64 = 60;

/// What a fold was computed from: (log length, last entry's signature, foldable days).
type FoldKey = (usize, String, u32);

pub struct Net<L: WorldLog> {
    pub log: Bearers<L>,
    pub state: NetState,
    pub identity: Identity,
    /// The last fold and what it was computed from: the world only changes when the log
    /// grows or a day becomes foldable, so most polls reuse it (big worlds fold slowly).
    fold_cache: Mutex<Option<(FoldKey, Fold)>>,
    /// The log as last read, with when and in which phase. Clicks work on this copy;
    /// the network is read by `refresh` (the background poll), when a phase boundary
    /// passes, and right after we write.
    seen: Mutex<Option<Seen>>,
    /// rules-5: where timelocked seals come from and open (ADR-0034). None: not used.
    pub timelock: Option<Box<dyn Timelock>>,
}

struct Seen {
    at: std::time::Instant,
    phase: Option<Phase>,
    log: Vec<Logged>,
}

/// A log copy older than this is re-read even without a poll.
const SEEN_STALE: std::time::Duration = std::time::Duration::from_secs(30);

// ----------------------------------------------------------------- bearers

/// A second bearer for entries, e.g. Logos Delivery (ADR-0026). Best effort:
/// publishing never fails loudly, receiving is a drain of what arrived.
pub trait Gossip: Send {
    fn publish(&self, e: &Entry);
    fn drain(&self) -> Vec<Entry>;
    /// Short human status ("connected", "starting", "off: …").
    fn status(&self) -> String;
}

/// Logos Storage, as the game uses it (ADR-0028). Non-blocking: both calls start work in
/// the background and answer from what has arrived so far.
pub trait Shelf: Send {
    /// Store a file; its CID once the upload is done (None while working or failed).
    fn put(&self, name: &str, bytes: &[u8]) -> Option<String>;
    /// Fetch a file by CID; its bytes once they are here.
    fn get(&self, cid: &str, name: &str) -> Option<Vec<u8>>;
    fn status(&self) -> String;
}

/// Most entries heard over gossip kept in memory.
pub const MAX_HEARD: usize = 4000;

/// The hub log plus gossip, seen as one log (ADR-0026):
/// * the age config is cached (it never changes) and the last good read is
///   reused while the hub is unreachable;
/// * every append goes to the hub and to gossip;
/// * talk and whispers heard over gossip are merged in (first-seen time);
/// * fold entries heard over gossip that the hub lacks are relayed to it.
pub struct Bearers<L: WorldLog> {
    pub hub: L,
    pub gossip: Option<Box<dyn Gossip>>,
    pub shelf: Option<Box<dyn Shelf>>,
    /// Day bundles read so far, by day; used when the hub can't be read and we have no copy.
    bundled: Mutex<BTreeMap<u32, Vec<Logged>>>,
    age: Mutex<Option<AgeConfig>>,
    cache: Mutex<Option<Vec<Logged>>>,
    heard: Mutex<Vec<Logged>>,
    hub_error: Mutex<Option<String>>,
    heard_in: Mutex<usize>,
    cache_file: Option<PathBuf>,
}

impl<L: WorldLog> Bearers<L> {
    /// Keep the last good log on disk too, so the world opens with its hub down.
    pub fn set_cache_file(&mut self, path: PathBuf) {
        if self.cache.lock().unwrap().is_none() {
            let saved: Option<Vec<Logged>> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
            *self.cache.lock().unwrap() = saved;
        }
        self.cache_file = Some(path);
    }

    pub fn new(hub: L) -> Self {
        Bearers {
            hub,
            gossip: None,
            shelf: None,
            bundled: Mutex::new(BTreeMap::new()),
            age: Mutex::new(None),
            cache: Mutex::new(None),
            heard: Mutex::new(Vec::new()),
            hub_error: Mutex::new(None),
            heard_in: Mutex::new(0),
            cache_file: None,
        }
    }

    /// The last hub error, if the latest hub call failed.
    pub fn hub_error(&self) -> Option<String> {
        self.hub_error.lock().unwrap().clone()
    }

    /// The hub log as last read (without talk heard over gossip) — what bundles are made of.
    pub fn hub_copy(&self) -> Option<Vec<Logged>> {
        self.cache.lock().unwrap().clone()
    }

    /// Signed entries heard over gossip (bundle announcements among them).
    pub fn heard_entries(&self) -> Vec<Entry> {
        self.heard.lock().unwrap().iter().map(|l| l.entry.clone()).collect()
    }

    /// Keep a verified day bundle (stand-in for the hub when it's unreachable).
    pub fn add_bundled(&self, day: u32, entries: Vec<Logged>) {
        self.bundled.lock().unwrap().insert(day, entries);
    }

    /// The log rebuilt from bundles: days 0, 1, … in order, up to the first missing day
    /// (a gap would fold a different world).
    fn bundled_log(&self) -> Vec<Logged> {
        let b = self.bundled.lock().unwrap();
        let mut out = Vec::new();
        for (expect, (day, entries)) in b.iter().enumerate() {
            if *day != expect as u32 {
                break;
            }
            out.extend(entries.iter().cloned());
        }
        out
    }

    pub fn bundled_len(&self) -> usize {
        self.bundled_log().len()
    }

    /// Entries received over gossip (not counting our own).
    pub fn heard_count(&self) -> usize {
        self.heard_in.lock().map(|n| *n).unwrap_or(0)
    }

    pub fn gossip_status(&self) -> Option<String> {
        self.gossip.as_ref().map(|g| g.status())
    }

    fn note<T>(&self, r: Result<T, String>) -> Result<T, String> {
        *self.hub_error.lock().unwrap() = r.as_ref().err().cloned();
        r
    }

    /// Add the talk heard over gossip (local — no network) to a copy of the log.
    pub fn with_heard(&self, mut log: Vec<Logged>) -> Vec<Logged> {
        self.pump(Some(&log));
        let heard = self.heard.lock().unwrap();
        let extra: Vec<Logged> = heard
            .iter()
            .filter(|h| matches!(h.entry.body, Body::Say { .. } | Body::Whisper { .. }))
            .filter(|h| !log.iter().any(|l| l.entry.sig == h.entry.sig))
            .cloned()
            .collect();
        log.extend(extra);
        log
    }

    /// Take in what gossip brought: verify, dedup, keep talk, relay the rest.
    fn pump(&self, hub_log: Option<&[Logged]>) {
        let Some(g) = &self.gossip else { return };
        let incoming = g.drain();
        if incoming.is_empty() {
            return;
        }
        let Ok(age) = self.age() else { return };
        let wid = age.world_id();
        let now = self.now_slot().unwrap_or_else(|_| unix_now());
        let mut heard = self.heard.lock().unwrap();
        for e in incoming {
            if heard.iter().any(|l| l.entry.sig == e.sig) || !verify(&wid, &e) {
                continue;
            }
            let in_hub = hub_log.is_some_and(|log| log.iter().any(|l| l.entry.sig == e.sig));
            let talk = matches!(e.body, Body::Say { .. } | Body::Whisper { .. });
            if !talk && !in_hub && relay_worthy(&age, &e.body, now) {
                let _ = self.hub.append(&e);
            }
            heard.push(Logged { heard: true, slot: now, entry: e });
            *self.heard_in.lock().unwrap() += 1;
        }
        let n = heard.len();
        if n > MAX_HEARD {
            heard.drain(..n - MAX_HEARD);
        }
    }
}

/// Is a fold entry heard over gossip still inside a window where it counts?
fn relay_worthy(age: &AgeConfig, body: &Body, now: u64) -> bool {
    match (body, age.phase(now)) {
        (Body::Join { .. }, _) => now < age.end_slot(),
        (Body::Commit { day, .. }, Some(Phase::Orders { day: d })) => *day == d,
        (Body::Reveal { day, .. } | Body::Unopenable { day, .. }, Some(Phase::Reveal { day: d })) => *day + 1 == d,
        _ => false,
    }
}

impl<L: WorldLog> WorldLog for Bearers<L> {
    fn age(&self) -> Result<AgeConfig, String> {
        if let Some(a) = self.age.lock().unwrap().clone() {
            return Ok(a);
        }
        let a = self.note(self.hub.age())?;
        *self.age.lock().unwrap() = Some(a.clone());
        Ok(a)
    }

    fn read(&self) -> Result<Vec<Logged>, String> {
        let fresh = self.note(self.hub.read());
        let log = match fresh {
            Ok(l) => {
                let mut cache = self.cache.lock().unwrap();
                let changed = cache.as_ref().map(|c| c.len()) != Some(l.len());
                if changed {
                    if let (Some(path), Ok(bytes)) = (&self.cache_file, serde_json::to_vec(&l)) {
                        let _ = std::fs::write(path, bytes);
                    }
                }
                *cache = Some(l.clone());
                l
            }
            Err(e) => match self.cache.lock().unwrap().clone() {
                Some(c) => c,
                None => {
                    let b = self.bundled_log();
                    if b.is_empty() {
                        // Still take in what gossip brought (e.g. bundle announcements).
                        self.pump(None);
                        return Err(e);
                    }
                    b
                }
            },
        };
        Ok(self.with_heard(log))
    }

    fn append(&self, e: &Entry) -> Result<(), String> {
        let r = self.note(self.hub.append(e));
        if let Some(g) = &self.gossip {
            g.publish(e);
            let now = self.now_slot().unwrap_or_else(|_| unix_now());
            let mut heard = self.heard.lock().unwrap();
            if !heard.iter().any(|l| l.entry.sig == e.sig) {
                heard.push(Logged { heard: true,
                    slot: now,
                    entry: e.clone(),
                });
            }
            // Talk only needs one bearer; fold entries need the timestamping hub.
            if r.is_err() && matches!(e.body, Body::Say { .. } | Body::Whisper { .. }) {
                return Ok(());
            }
        }
        r.map_err(|err| match &self.gossip {
            Some(_) => format!(
                "{err} — sent to peers over Delivery; it counts if one of them can reach the world log in time."
            ),
            None => err,
        })
    }

    fn set_invite(&self, code: Option<String>) {
        self.hub.set_invite(code)
    }

    fn now_slot(&self) -> Result<u64, String> {
        // The hub's clock while it answers; our own clock when it doesn't.
        Ok(self.hub.now_slot().unwrap_or_else(|_| unix_now()))
    }
}

/// Open a world by its source string: an http(s) URL or a folder.
/// Where fetched entry files are kept between runs: `$UNDERGROWTH_CACHE`, else
/// `$XDG_CACHE_HOME/undergrowth`, else `~/.cache/undergrowth` (one folder per world address).
fn entry_cache_dir(source: &str) -> Option<PathBuf> {
    let root = std::env::var_os("UNDERGROWTH_CACHE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(|d| PathBuf::from(d).join("undergrowth")))
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".cache").join("undergrowth")))?;
    let tag = hex::encode(sha2::Sha256::digest(source.trim_end_matches('/').as_bytes()));
    Some(root.join(&tag[..16]))
}

pub fn open_source(source: &str) -> Box<dyn WorldLog + Send> {
    // "lez:<world file>": the age's entries live on LEZ (ADR-0029); see lez.rs.
    if let Some(path) = source.strip_prefix("lez:") {
        return match crate::lez::LezLog::open(path) {
            Ok(l) => Box::new(l),
            Err(e) => Box::new(BrokenLog(e)),
        };
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        let log = HttpLog::new(source);
        Box::new(match entry_cache_dir(source) {
            Some(dir) => log.with_disk_cache(dir),
            None => log,
        })
    } else {
        Box::new(DirLog::new(source))
    }
}

/// A source that couldn't be opened: every call reports why.
struct BrokenLog(String);
impl WorldLog for BrokenLog {
    fn age(&self) -> Result<AgeConfig, String> {
        Err(self.0.clone())
    }
    fn read(&self) -> Result<Vec<Logged>, String> {
        Err(self.0.clone())
    }
    fn append(&self, _: &Entry) -> Result<(), String> {
        Err(self.0.clone())
    }
    fn now_slot(&self) -> Result<u64, String> {
        Err(self.0.clone())
    }
}

impl WorldLog for Box<dyn WorldLog + Send> {
    fn age(&self) -> Result<AgeConfig, String> {
        (**self).age()
    }
    fn read(&self) -> Result<Vec<Logged>, String> {
        (**self).read()
    }
    fn append(&self, e: &Entry) -> Result<(), String> {
        (**self).append(e)
    }
    fn now_slot(&self) -> Result<u64, String> {
        (**self).now_slot()
    }
    fn set_invite(&self, code: Option<String>) {
        (**self).set_invite(code)
    }
}

impl<L: WorldLog> Net<L> {
    pub fn open(log: L, identity: Identity, source: &str) -> Result<Self, String> {
        Self::open_cached(log, identity, source, None)
    }

    /// Open with a cached age config, so a world whose hub is down still opens
    /// (talk keeps flowing over gossip).
    pub fn open_cached(log: L, identity: Identity, source: &str, age: Option<AgeConfig>) -> Result<Self, String> {
        let log = Bearers::new(log);
        if let Some(a) = age {
            *log.age.lock().unwrap() = Some(a);
        }
        log.age()?; // must exist
        Ok(Net {
            log,
            state: NetState {
                source: source.to_string(),
                ..NetState::default()
            },
            identity,
            fold_cache: Mutex::new(None),
            seen: Mutex::new(None),
            timelock: None,
        })
    }

    /// Re-read the log from the network if our copy is older than `max_age`.
    pub fn refresh(&self, max_age: std::time::Duration) -> Result<(), String> {
        if let Some(seen) = self.seen.lock().unwrap().as_ref() {
            if seen.at.elapsed() < max_age {
                return Ok(());
            }
        }
        let mut age = self.log.age()?;
        let now = self.log.now_slot()?;
        let log = self.log.read()?;
        age.settle(&log, now);
        *self.seen.lock().unwrap() = Some(Seen {
            at: std::time::Instant::now(),
            phase: age.phase(now),
            log,
        });
        Ok(())
    }

    /// The age as it stands: rules-8 ages may have moved their start while waiting for players,
    /// worked out from the log we last read.
    fn age_now(&self) -> Result<AgeConfig, String> {
        let mut age = self.log.age()?;
        if age.rules_level() >= 8 && age.min_players > 0 {
            let now = self.log.now_slot()?;
            let seen = self.seen.lock().unwrap().as_ref().map(|s| s.log.clone());
            let log = match seen {
                Some(l) => l,
                None => self.log.read()?,
            };
            age.settle(&log, now);
        }
        Ok(age)
    }

    /// The log as we know it: our copy, unless it is stale or a phase boundary has passed.
    fn known_log(&self) -> Result<Vec<Logged>, String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        if let Some(seen) = self.seen.lock().unwrap().as_ref() {
            if seen.at.elapsed() < SEEN_STALE && seen.phase == age.phase(now) {
                return Ok(self.log.with_heard(seen.log.clone()));
            }
        }
        self.refresh(std::time::Duration::ZERO)?;
        Ok(self
            .seen
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.log.clone())
            .unwrap_or_default())
    }

    /// Write an entry; the next look at the log re-reads it so our write shows.
    fn post(&self, e: &Entry) -> Result<(), String> {
        let r = self.log.append(e);
        *self.seen.lock().unwrap() = None;
        r
    }

    fn current(&self) -> Result<(AgeConfig, Fold, u64), String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        let log = self.known_log()?;
        // Days whose reveal window is over (the fold only advances when this grows).
        let foldable = (0..age.config.max_days)
            .take_while(|d| now >= age.fold_slot(*d))
            .count() as u32;
        let key = (
            log.len(),
            log.last().map(|l| l.entry.sig.clone()).unwrap_or_default(),
            foldable,
        );
        // Entries stamped in the future (clock skew) would be hidden by `now`; don't cache then.
        let cacheable = log.iter().all(|l| l.slot <= now);
        if cacheable {
            if let Some((k, f)) = self.fold_cache.lock().unwrap().as_ref() {
                if *k == key {
                    return Ok((age, f.clone(), now));
                }
            }
        }
        let f = fold(&age, &log, now);
        if cacheable {
            *self.fold_cache.lock().unwrap() = Some((key, f.clone()));
        }
        Ok((age, f, now))
    }

    fn me(&self, f: &Fold) -> Option<CommunityId> {
        f.players.get(&self.identity.public_key()).copied()
    }

    /// Our X25519 secret for this age (a listed reveal service uses its fixed one, ADR-0031).
    fn enc(&self, age: &AgeConfig) -> [u8; 32] {
        let me = self.identity.public_key();
        if age.reveal_services.iter().any(|s| s.key == me) {
            return service_enc_key(&self.identity.secret_bytes());
        }
        enc_key(&self.identity.secret_bytes(), &age.world_id())
    }

    fn sign(&self, age: &AgeConfig, body: Body) -> Entry {
        sign(&age.world_id(), body, &self.identity.secret_bytes())
    }

    /// Use an invite code for a hub that only accepts invited players.
    pub fn set_invite(&mut self, code: Option<String>) {
        let code = code.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
        self.state.invite = code.clone();
        self.log.set_invite(code);
    }

    /// Register a community (takes effect at the next day boundary).
    pub fn join(&mut self, name: &str, focus: Vec<Focus>) -> Result<(), String> {
        let (age, f, now) = self.current()?;
        newer_rules(&age)?;
        if self.me(&f).is_some() || f.joining.contains(&self.identity.public_key()) {
            return Err("You have already joined this age.".into());
        }
        // A name too close to one already here (case, spaces, a leading "The") confuses everyone.
        let norm = |n: &str| -> String {
            let n = n.trim().to_lowercase();
            n.strip_prefix("the ").unwrap_or(&n).chars().filter(|c| c.is_alphanumeric()).collect()
        };
        if name.trim().is_empty() {
            return Err("Choose a name for your community.".into());
        }
        if let Some(c) = f.world.communities.values().find(|c| norm(&c.name) == norm(name)) {
            return Err(format!("\"{}\" is already at the table — choose a name that's clearly different.", c.name));
        }
        if now >= age.end_slot() {
            return Err("This age is over.".into());
        }
        if name.trim().is_empty() || focus.is_empty() || focus.len() > 2 {
            return Err("Pick a name and one or two focuses.".into());
        }
        if f.players.len() >= age.max_players {
            return Err("This age is full.".into());
        }
        let enc = (age.rules_level() >= 2).then(|| enc_public_hex(&self.enc(&age)));
        let e = self.sign(
            &age,
            Body::Join {
                name: name.trim().chars().take(32).collect(),
                focus,
                enc,
            },
        );
        self.post(&e)
    }

    /// Talk: to everyone (`to` empty) or privately to one player or a group.
    /// A private message to a lasting group (`group`: 8–16 hex, the group's id) or to a region's
    /// channel (`region`: everyone with presence there). The tag travels inside the encrypted text
    /// ("[[g:…]] " / "[[r:N]] "), so the protocol and older clients are unchanged.
    pub fn say_in(&mut self, to: Vec<String>, group: Option<&str>, region: Option<u32>, text: &str) -> Result<(), String> {
        if let Some(r) = region {
            let (_, f, _) = self.current()?;
            let me = self.identity.public_key();
            let Some(&my_id) = f.players.get(&me) else { return Err("Only players in the world can use region channels.".into()) };
            let name = f.world.regions.get(r as usize).map(|x| x.name.clone()).ok_or("No such region.")?;
            if !f.world.present(my_id, r) {
                return Err(format!("You have no presence in {name}: its channel is for the communities there."));
            }
            let keys: Vec<String> = f.players.iter().filter(|(k, id)| **k != me && f.world.present(**id, r)).map(|(k, _)| k.clone()).collect();
            if keys.is_empty() {
                return Err(format!("No other player is in {name} yet — its channel opens when someone else arrives."));
            }
            return self.say(keys, &format!("[[r:{r}]] {}", text.trim()));
        }
        if let Some(g) = group {
            if !(8..=16).contains(&g.len()) || !g.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("Bad group id.".into());
            }
            if to.is_empty() {
                return Err("A group needs at least one other person.".into());
            }
            return self.say(to, &format!("[[g:{g}]] {}", text.trim()));
        }
        self.say(to, text)
    }

    /// Players with presence in each region I'm in (for the region channels).
    fn region_channels(&self, f: &Fold, me_key: &str) -> Vec<Value> {
        let Some(&me) = f.players.get(me_key) else { return Vec::new() };
        f.world
            .regions
            .iter()
            .filter(|r| f.world.present(me, r.id))
            .map(|r| {
                let others: Vec<(&String, &CommunityId)> = f.players.iter().filter(|(k, id)| k.as_str() != me_key && f.world.present(**id, r.id)).collect();
                json!({
                    "conv": format!("r:{}", r.id), "region": r.id, "name": r.name,
                    "keys": others.iter().map(|(k, _)| k).collect::<Vec<_>>(),
                    "people": others.iter().map(|(_, id)| f.world.communities[id].name.clone()).collect::<Vec<_>>(),
                })
            })
            .collect()
    }

    pub fn say(&mut self, to: Vec<String>, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("Say something.".into());
        }
        let n = text.chars().count();
        if n > MAX_SAY {
            return Err(format!("Too long: {n} characters, the limit is {MAX_SAY}. Shorten it or split it into two messages."));
        }
        let age = self.age_now()?;
        let text: String = text.to_string();
        let me = self.identity.public_key();
        let mut to: Vec<String> = to.into_iter().filter(|k| *k != me).collect();
        to.sort();
        to.dedup();
        // rules-2: messages to players are private (ADR-0026); rules-1 keeps the old public addressed message.
        let body = if to.is_empty() {
            Body::Say { to: None, text }
        } else if age.rules_level() >= 2 {
            if to.len() > MAX_GROUP {
                return Err(format!("A group can have at most {MAX_GROUP} other players."));
            }
            let (_, f, _) = self.current()?;
            let members = to
                .iter()
                .map(|k| {
                    f.encs
                        .get(k)
                        .map(|e| (k.clone(), e.clone()))
                        .ok_or("A player in this group has no key for private messages.")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let enc = self.enc(&age);
            let (cipher, wraps) = seal_message(&enc, &me, &enc_public_hex(&enc), &members, &text)
                .ok_or("Could not encrypt the message.")?;
            Body::Whisper { to, cipher, wraps }
        } else if to.len() == 1 {
            Body::Say { to: to.pop(), text }
        } else {
            return Err("Group messages need an age with rules-2.".into());
        };
        let e = self.sign(&age, body);
        self.post(&e)
    }

    /// rules-9: the house this client plays, if its key holds a Concord seat.
    pub fn my_seat(&self, age: &AgeConfig) -> Option<House> {
        let me = self.identity.public_key();
        (age.rules_level() >= 9).then(|| age.concord_seats.iter().find(|s| s.key == me).map(|s| s.house)).flatten()
    }

    /// rules-9: the brief for a Concord seat — what its house sees: the whole public world,
    /// everyone's exposure and presence, announced crackdowns, yesterday and public talk.
    pub fn house_brief(&mut self) -> Result<String, String> {
        let _ = self.tick();
        let (age, f, now) = self.current()?;
        let house = self.my_seat(&age).ok_or("Your key holds no Concord seat in this age.")?;
        let w = &f.world;
        let h = house.idx();
        let mut out = String::new();
        let mut line = |t: String| {
            out.push_str(&t);
            out.push('\n');
        };
        let phase = match age.phase(now) {
            None => format!("the age starts in {}", clock(age.start().saturating_sub(now))),
            Some(Phase::Orders { day }) => format!("day {} — ORDER window ({} left)", day + 1, clock(age.day_start(day + 1).saturating_sub(now))),
            Some(Phase::Reveal { day }) => format!("day {} — reveal window (plans for day {} open soon)", day.max(1), day + 1),
        };
        line(format!("=== {} · you play {} ({:?}) · {phase} ===", age.name, house.name().to_uppercase(), house));
        if let Some(o) = &w.outcome {
            line(format!("THE AGE IS OVER: {o:?}"));
        }
        let strength: i64 = w.communities.values().filter(|c| !c.shattered).map(|c| c.res.people + c.res.trust).sum();
        let mut watch = 1 + strength / w.config.attention_per_strength.max(1);
        let mut cap = w.config.raids_per_community;
        if w.accord_streak > 0 {
            watch *= 2;
            cap *= 2;
        }
        let freed = w.regions.iter().filter(|r| r.avg_grip() < w.config.accord_grip_threshold).count();
        let need = (w.config.accord_region_share * w.regions.len() as i64 + 999) / 1000;
        line(format!(
            "YOU WIN if the Accord is NOT ratified by day {}. Accord: {freed}/{} regions free (need {need}, avg grip < {}), held {}/{} days. Legitimacy {}.",
            w.config.max_days, w.regions.len(), w.config.accord_grip_threshold, w.accord_streak, w.config.accord_defence_days, w.concord.legitimacy
        ));
        line(format!(
            "TODAY YOU CAN: watch up to {watch} communities (raids land only on watched ones; each raid's chance = their exposure/10 %; a community is raided at most {cap}× a day) and propose a crackdown for tomorrow (+{} to your grip in a region; campaigns against you there tomorrow blunt it){}. Your raid: {}.",
            w.config.house_crackdown_grip,
            if w.config.concord_crackdowns_per_day > 0 {
                format!(
                    " — the Concord makes {} crackdown(s) a day IN TOTAL: the region most houses propose wins; only regions with average grip below {}; each costs {} legitimacy, and the lower your legitimacy the more campaigns blunt it",
                    w.config.concord_crackdowns_per_day, w.config.crackdown_below, w.config.crackdown_legitimacy
                )
            } else {
                String::new()
            },
            match house { House::Creditor => "freezes credit and supplies", House::Watch => "arrests members (+80 their exposure)", House::Patronage => "buys off a leader (trust, morale)", House::Ministry => "confiscates knowledge and supplies" }
        ));
        line(String::new());
        line("REGIONS (your grip · all four Creditor/Watch/Patronage/Ministry · avg) — borders — strongest holders".into());
        for r in &w.regions {
            let holders: Vec<String> = {
                let mut v: Vec<(i64, CommunityId)> = r.influence.iter().map(|(&c, &i)| (i, c)).collect();
                v.sort_by(|a, b| b.cmp(a));
                v.iter().take(4).map(|(i, c)| format!("{} [{}] {}", w.communities.get(c).map(|x| x.name.as_str()).unwrap_or("?"), c, i)).collect()
            };
            let borders: Vec<String> = w.borders(r.id).iter().map(|b| format!("[{}]", b)).collect();
            line(format!(
                "[{}] {} — you {} · {}/{}/{}/{} avg {} {} · borders {} · {} communities: {}",
                r.id, r.name, r.grip[h], r.grip[0], r.grip[1], r.grip[2], r.grip[3], r.avg_grip(),
                if r.avg_grip() < w.config.accord_grip_threshold { "FREE" } else { "held" },
                borders.join(","), r.influence.len(), holders.join(", ")
            ));
        }
        let mut cds: Vec<String> = w.house_crackdowns.iter().map(|c| format!("{} → {} on day {}", c.house.name(), w.regions[c.region as usize].name, c.day + 1)).collect();
        if cds.is_empty() {
            cds.push("none".into());
        }
        line(format!("ANNOUNCED CRACKDOWNS: {}", cds.join("; ")));
        if w.config.emergency_grip > 0 {
            let budget = if w.config.emergency_max > 0 { w.config.emergency_max as usize } else { Emergency::ALL.len() };
            let spent = w.emergencies.len() >= budget;
            let left: Vec<String> = Emergency::ALL
                .iter()
                .filter(|_| !spent)
                .filter(|k| !w.emergencies.iter().any(|e| e.kind == **k))
                .map(|k| {
                    let open = w.regions.iter().filter(|r| !r.has_commons(k.shield())).count();
                    format!("{:?} (hits {open} region(s) without a {:?})", k, k.shield())
                })
                .collect();
            let used: Vec<String> = w.emergencies.iter().map(|e| format!("{:?} by {} on day {}", e.kind, e.house.name(), e.day + 1)).collect();
            line(format!(
                "STATES OF EMERGENCY ({} per age, each kind at most once, announced a day ahead, cost {} legitimacy): tomorrow every house's grip +{} in each region without the matching commons; Blackout also halves issue work and campaigns there for {} days; Devaluation takes {}% credit from communities whose home has no Ledger and halves their trade for {} days; BankClosure takes {}% supplies from those whose home has no Vault. Still available: {}. Used: {}. To declare one, add \"emergency\":\"Blackout\" (or Devaluation / BankClosure) to your HousePlan.",
                if w.config.emergency_max > 0 { w.config.emergency_max.to_string() } else { "all three".into() },
                w.config.emergency_legitimacy, w.config.emergency_grip, w.config.emergency_days, w.config.emergency_loss_pct, w.config.emergency_days, w.config.emergency_loss_pct,
                if spent { format!("NONE — the age's budget of {budget} is spent (further proposals are ignored)") } else if left.is_empty() { "none".into() } else { left.join("; ") },
                if used.is_empty() { "none".into() } else { used.join("; ") }
            ));
        }
        // rules-12: what the undergrowth built and stopped keeping — the Concord can dismantle it.
        if let Some(tree) = w.config.issue_tree.as_ref().filter(|t| !t.rules.dismantle.is_off()) {
            let d = &tree.rules.dismantle;
            let mut targets = Vec::new();
            for (ri, r) in w.regions.iter().enumerate() {
                for (key, sv) in &r.solved {
                    if w.day < sv.kept + d.protected_if_maintained_within_days {
                        continue;
                    }
                    let n = crate::tree::nodes(tree, w.config.seed, &r.kind).into_iter().find(|n| &n.key == key);
                    let Some(n) = n else { continue };
                    if n.capstone && r.avg_grip() < w.config.accord_grip_threshold {
                        continue;
                    }
                    targets.push(format!("[{ri}] {} \"{}\" T{} key {key}{}", r.name, n.title, n.tier, if n.perk.is_some() { " (has a perk)" } else { "" }));
                }
            }
            let cooling = w.dismantled.iter().any(|x| x.house == house && w.day < x.day + d.cooldown_days_per_house.max(1));
            line(format!(
                "DISMANTLE (one a day for the Concord; per house every {} days; costs {} legitimacy; the issue reopens at {}%, its perk is gone, what depends on it pauses){}: add \"dismantle\":{{\"region\":ID,\"key\":\"KEY\"}} to your plan. Unkept and open to it now: {}",
                d.cooldown_days_per_house, d.legitimacy_cost, d.progress_kept_pct,
                if cooling { " — YOUR HOUSE IS COOLING DOWN" } else { "" },
                if targets.is_empty() { "none".into() } else { targets.join("; ") }
            ));
        }
        line(String::new());
        line("COMMUNITIES by exposure ([id] name · P = player · exposure · people/trust · regions: influence) — protected ones can't be raided".into());
        let mut cs: Vec<&Community> = w.communities.values().filter(|c| !c.shattered).collect();
        cs.sort_by(|a, b| b.exposure.cmp(&a.exposure).then(a.id.cmp(&b.id)));
        let players: Vec<CommunityId> = f.players.values().copied().collect();
        for c in cs.iter().take(60) {
            let pres: Vec<String> = w.regions.iter().filter(|r| r.influence_of(c.id) > 0).map(|r| format!("{} {}", r.name, r.influence_of(c.id))).collect();
            line(format!(
                "[{}] {}{} · exp {} · {}/{} · {}{}",
                c.id, c.name, if players.contains(&c.id) { " P" } else { "" }, c.exposure, c.res.people, c.res.trust,
                pres.join(", "), if c.is_protected(w.day) { " · PROTECTED" } else { "" }
            ));
        }
        line(String::new());
        if let Some(rep) = f.reports.last() {
            line(format!("YESTERDAY (day {}):", rep.day + 1));
            for e in rep.events.iter().filter(|e| !e.contains("campaigned against") || e.contains(house.name())).take(40) {
                line(format!("  • {e}"));
            }
        }
        line("PUBLIC TALK (newest first):".into());
        for m in f.said.iter().rev().filter(|m| m.to.is_none() && m.cipher.is_none()).take(15) {
            let who = m.from.and_then(|id| w.communities.get(&id)).map(|c| c.name.clone()).unwrap_or_else(|| "?".into());
            line(format!("  {who}: {}", m.text));
        }
        line(String::new());
        line(format!(
            "SEAL your plan (order window): echo '[{{\"HousePlan\":{{\"house\":\"{:?}\",\"watch\":[ids…],\"crackdown\":REGION_ID or null{}}}}}]' | ug-sim tf orders --world … --id … --orders -",
            house,
            if w.config.emergency_grip > 0 { ",\"emergency\":null or \"Blackout\"|\"Devaluation\"|\"BankClosure\"" } else { "" }
        ));
        Ok(out)
    }

    pub fn set_orders(&mut self, orders: Vec<Order>) -> Result<(), String> {
        let (age, f, _) = self.current()?;
        // rules-9: a Concord seat sets one plan for its house.
        if let Some(house) = self.my_seat(&age) {
            if orders.iter().any(|o| !matches!(o, Order::HousePlan { house: h, .. } if *h == house)) {
                return Err(format!("You play {} — seal one HousePlan for it: [{{\"HousePlan\":{{\"house\":\"{:?}\",\"watch\":[ids],\"crackdown\":region or null}}}}]", house.name(), house));
            }
            self.state.pending = orders.into_iter().take(1).collect();
            self.state.pending_day = Some(self.order_day()?);
            return Ok(());
        }
        let me = self
            .me(&f)
            .ok_or("You are not playing yet — join first (you enter at the next day).")?;
        // An issue id that is open in a *different* region than the order names: the id is
        // unambiguous, so point the order at the issue's region (it still needs presence there —
        // otherwise only that order is void). One typo must not void the whole day's seal.
        let mut orders = orders;
        for o in orders.iter_mut() {
            if let Order::TackleIssue { region, issue, .. } = o {
                let named_has = f.world.regions.get(*region as usize).is_some_and(|r| r.issues.iter().any(|i| i.id == *issue));
                if !named_has {
                    if let Some(other) = f.world.regions.iter().find(|r| r.issues.iter().any(|i| i.id == *issue)) {
                        *region = other.id;
                    }
                }
            }
        }
        if f.world.communities[&me].shattered {
            return Err("Your community is shattered — there is nothing to seal. You can still talk (TALK / tf say), advise the table, and keep other players' seals by being online in reveal windows.".into());
        }
        let turns = f.world.communities[&me].turns;
        let total: i64 = orders.iter().map(|o| o.turn_cost()).sum();
        if total > turns {
            return Err(format!("These orders cost {total} turns but you have {turns}."));
        }
        self.state.pending = orders;
        self.state.pending_day = Some(self.order_day()?);
        self.state.pending_at = self.log.now_slot().ok();
        Ok(())
    }

    /// The day orders set now are for: today in the order window, the coming day in a reveal
    /// window (its order window is next), day 1 before the age starts.
    fn order_day(&self) -> Result<u32, String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        Ok(match age.phase(now) {
            Some(Phase::Orders { day }) | Some(Phase::Reveal { day }) => day,
            None => 0,
        })
    }

    /// Orders are for one day. When a later day has begun, unsealed or old orders are moved to
    /// `last_orders` (one click repeats them) instead of being sealed for a day they weren't
    /// made for. Returns the day whose orders were cleared.
    pub fn expire_pending(&mut self) -> Result<Option<u32>, String> {
        if self.state.pending.is_empty() {
            return Ok(None);
        }
        let now_day = self.order_day()?;
        let made_for = match self.state.pending_day {
            Some(d) => d,
            // Older sessions: orders sealed for a day, or (unknown) — assume today.
            None => match &self.state.sealed {
                Some((d, o)) if *o == self.state.pending => *d,
                _ => {
                    self.state.pending_day = Some(now_day);
                    return Ok(None);
                }
            },
        };
        if made_for >= now_day {
            return Ok(None);
        }
        let orders = std::mem::take(&mut self.state.pending);
        self.state.last_orders = Some((made_for, orders));
        self.state.pending_day = None;
        self.state.seal_when_open = false;
        Ok(Some(made_for))
    }

    /// Seal the pending orders into the log (replaces an earlier commit today).
    pub fn commit(&mut self) -> Result<u32, String> {
        let (age, f, now) = self.current()?;
        newer_rules(&age)?;
        if self.my_seat(&age).is_none() {
            self.me(&f)
                .ok_or("You are not playing yet — you enter at the next day.")?;
        }
        let day = match age.phase(now) {
            Some(Phase::Orders { day }) => day,
            None => {
                return Err(format!(
                    "The age starts in {}. Your orders are kept — they are sealed when day 1 opens.",
                    clock(age.start().saturating_sub(now))
                ))
            }
            Some(Phase::Reveal { day }) => {
                return Err(format!(
                    "Yesterday's orders are being revealed; day {}'s order window opens in {}. Your orders are kept.",
                    day + 1,
                    clock(age.day_start(day) + age.reveal_slots - now)
                ))
            }
        };
        if day >= age.config.max_days || f.world.outcome.is_some() {
            return Err("The age is over.".into());
        }
        // rules-5 (ADR-0034): a one-time key whose timelocked copy was prepared in the background
        // (sealing never waits on drand); otherwise a fresh key and no timelock.
        let (key, tl) = match &self.timelock {
            Some(t) if age.rules_level() >= 5 => match t.prepared(t.round_for(age.day_start(day + 1)).unwrap_or(0)) {
                Some((k, tl)) => (k, Some(tl)),
                None => (random_secret(), None),
            },
            _ => (random_secret(), None),
        };
        // rules-15: a seal only opens through its timelock — never send one without it.
        let (key, tl) = match (&tl, age.drand_chain.is_some(), &self.timelock) {
            (None, true, Some(t)) => {
                let k = random_secret();
                match t.round_for(age.day_start(day + 1)).and_then(|r| t.seal(&hex::encode(k), r)) {
                    Ok(tl) => (k, Some(tl)),
                    Err(e) => return Err(format!("Can't timelock this seal yet (drand: {e}). Try SEAL again in a few seconds.")),
                }
            }
            (None, true, None) => return Err("This age opens seals by drand timelock, and the timelock (drand) isn't available here. Install/enable drand and try again.".into()),
            _ => (key, tl),
        };
        let (cipher, digest) = seal_orders(&self.state.pending, &key);
        let keepers = if age.rules_level() >= 2 {
            let (enc, me) = (self.enc(&age), self.identity.public_key());
            self.keepers_with_enc(&f)
                .iter()
                .filter_map(|(k, kenc)| keeper_copy(&enc, &me, k, kenc, &cipher, &key))
                .collect()
        } else {
            Vec::new()
        };
        let e = self.sign(
            &age,
            Body::Commit {
                day,
                cipher,
                digest,
                keepers,
                tl,
            },
        );
        // Keep the key first: if the hub is unreachable a peer may still relay the seal,
        // and then we must be able to reveal it.
        self.state.keys.insert(day, hex::encode(key));
        self.state.sealed = Some((day, self.state.pending.clone()));
        self.state.seal_when_open = false;
        self.post(&e)?;
        Ok(day)
    }

    /// My chosen keepers who are playing and can receive a copy: (key, enc key).
    fn keepers_with_enc(&self, f: &Fold) -> Vec<(String, String)> {
        let me = self.identity.public_key();
        let mut out: Vec<(String, String)> = Vec::new();
        for k in &self.state.keepers {
            if *k != me
                && (f.players.contains_key(k) || age_has_service(&f.encs, k))
                && !out.iter().any(|(o, _)| o == k)
            {
                if let Some(enc) = f.encs.get(k) {
                    out.push((k.clone(), enc.clone()));
                }
            }
        }
        out.truncate(MAX_KEEPERS);
        out
    }

    /// Choose keepers (player keys). Takes effect from the next seal.
    pub fn set_keepers(&mut self, keys: Vec<String>) -> Result<(), String> {
        let (age, f, _) = self.current()?;
        if age.rules_level() < 2 {
            return Err("This age was published before keepers existed.".into());
        }
        let me = self.identity.public_key();
        let mut out: Vec<String> = Vec::new();
        for k in keys {
            if k == me {
                return Err("You can't be your own keeper.".into());
            }
            let service = age.reveal_services.iter().any(|s| s.key == k);
            if !f.players.contains_key(&k) && !service {
                return Err("A keeper must be a player in this age (or one of its reveal services).".into());
            }
            if !f.encs.contains_key(&k) {
                return Err("That player joined without a keeper key and can't keep seals.".into());
            }
            if !out.contains(&k) {
                out.push(k);
            }
        }
        if out.len() > MAX_KEEPERS {
            return Err(format!("At most {MAX_KEEPERS} keepers."));
        }
        self.state.keepers = out;
        Ok(())
    }

    /// Re-seal today's commit (e.g. after the keepers changed) if there is one
    /// and the order window is still open.
    pub fn reseal_if_sealed(&mut self) -> Result<Option<u32>, String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        match (age.phase(now), &self.state.sealed) {
            (Some(Phase::Orders { day }), Some((d, _))) if *d == day => self.commit().map(Some),
            _ => Ok(None),
        }
    }

    /// Seal now if the order window is open, otherwise as soon as it opens.
    /// Returns the day sealed, or None if queued for later.
    pub fn request_seal(&mut self) -> Result<Option<u32>, String> {
        match self.commit() {
            Ok(d) => Ok(Some(d)),
            Err(e) if e.contains("orders are kept") => {
                self.state.seal_when_open = true;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// Seal automatically: when the player asked to seal before the window
    /// opened, or near the end of the window if the pending orders were never
    /// sealed (or changed since). Returns the day sealed.
    pub fn auto_seal(&mut self) -> Result<Option<u32>, String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        let Some(Phase::Orders { day }) = age.phase(now) else {
            return Ok(None);
        };
        let left = age.day_start(day + 1).saturating_sub(now);
        let unsealed = match &self.state.sealed {
            Some((d, o)) => *d != day || *o != self.state.pending,
            None => true,
        };
        let has_orders = !self.state.pending.is_empty();
        // Orders left unchanged for a minute are sealed (re-sealed after further changes), so
        // an open app never forgets; and in any case 45 s before the window closes.
        let settled = self.state.pending_at.is_some_and(|t| now >= t + SETTLE_SECS);
        if (self.state.seal_when_open || (has_orders && (left <= AUTO_SEAL_SECS || settled))) && unsealed {
            return self.commit().map(Some);
        }
        Ok(None)
    }

    /// Reveal yesterday's commit when its reveal window is open. Returns the day revealed.
    /// Name a conversation for myself (empty name: forget it). Local only.
    pub fn name_conv(&mut self, conv: &str, name: &str) {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            self.state.conv_names.remove(conv);
        } else {
            self.state.conv_names.insert(conv.to_string(), name);
        }
    }

    /// Mark all talk so far as read.
    pub fn mark_read(&mut self) -> Result<(), String> {
        let (_, f, _) = self.current()?;
        self.state.read_slot = f
            .said
            .iter()
            .map(|s| s.slot)
            .max()
            .unwrap_or(0)
            .max(self.state.read_slot);
        Ok(())
    }

    /// Day bundles (ADR-0028): store each folded day on Logos Storage and announce it while
    /// fewer than three players have; with no hub and no copy, rebuild from announced bundles.
    pub fn bundle_work(&mut self) -> Result<(), String> {
        if self.log.shelf.is_none() {
            return Ok(());
        }
        let age = self.age_now()?;
        // Catch-up: no hub, no copy — fetch the announced bundles we heard about.
        if self.log.hub_copy().is_none() && self.log.hub_error().is_some() {
            let wid = age.world_id();
            let notes: Vec<BundleNote> = self
                .log
                .heard_entries()
                .into_iter()
                .filter(|e| verify(&wid, e))
                .flat_map(|e| match e.body {
                    Body::Bundle {
                        day,
                        cid,
                        root,
                        earlier,
                    } => bundle_notes(day, &cid, &root, &earlier, &e.key),
                    _ => Vec::new(),
                })
                .collect();
            let shelf = self.log.shelf.as_ref().unwrap();
            for (day, (cid, _root)) in best_bundles(&notes) {
                if let Some(bytes) = shelf.get(&cid, &bundle_name(&age, day)) {
                    if let Ok(b) = read_bundle(&age, day, &bytes) {
                        self.log.add_bundled(day, b.entries);
                    }
                }
            }
            return Ok(());
        }
        // Upload: one folded day per tick, the oldest we haven't stored yet.
        let Some(hub) = self.log.hub_copy() else { return Ok(()) };
        if self.log.hub_error().is_some() {
            return Ok(());
        }
        let (_, f, _) = self.current()?;
        let Some(day) = (0..f.reports.len() as u32).find(|d| !self.state.bundled.contains(d)) else {
            return Ok(());
        };
        let root = f.reports[day as usize].root.clone();
        let bytes = day_bundle(&age, &hub, day, &root);
        let shelf = self.log.shelf.as_ref().unwrap();
        let Some(cid) = shelf.put(&bundle_name(&age, day), &bytes) else {
            return Ok(()); // still uploading — ask again next tick
        };
        let me = self.identity.public_key();
        let announced: Vec<&BundleNote> = f
            .bundles
            .iter()
            .filter(|n| n.day == day && !n.root.is_empty())
            .collect();
        // The chain so far, if we know every earlier day's CID.
        let earlier: Vec<String> = (0..day)
            .map_while(|d| self.state.bundle_cids.get(&d).cloned())
            .collect();
        let earlier = if earlier.len() == day as usize {
            earlier
        } else {
            Vec::new()
        };
        self.state.bundle_cids.insert(day, cid.clone());
        if announced.len() < 3 && !announced.iter().any(|n| n.by == me) {
            let e = self.sign(
                &age,
                Body::Bundle {
                    day,
                    cid,
                    root,
                    earlier,
                },
            );
            self.post(&e)?;
        }
        self.state.bundled.push(day);
        Ok(())
    }

    /// When the age is over, publish our enc secret for it: our private talk
    /// opens with the archive (ADR-0016, ADR-0026).
    fn disclose_if_over(&mut self, age: &AgeConfig, now: u64) -> Result<(), String> {
        if self.state.disclosed || age.rules_level() < 2 {
            return Ok(());
        }
        let over = now >= age.end_slot() || {
            let (_, f, _) = self.current()?;
            f.world.outcome.is_some() && f.players.contains_key(&self.identity.public_key())
        };
        if !over {
            return Ok(());
        }
        let (_, f, _) = self.current()?;
        if !f.players.contains_key(&self.identity.public_key()) {
            self.state.disclosed = true;
            return Ok(());
        }
        let e = self.sign(
            age,
            Body::Disclose {
                enc: hex::encode(self.enc(age)),
            },
        );
        self.post(&e)?;
        self.state.disclosed = true;
        Ok(())
    }

    pub fn tick(&mut self) -> Result<Option<u32>, String> {
        let age = self.age_now()?;
        let now = self.log.now_slot()?;
        self.disclose_if_over(&age, now)?;
        let Some(Phase::Reveal { day }) = age.phase(now) else {
            return Ok(None);
        };
        let Some(target) = day.checked_sub(1) else {
            return Ok(None);
        };
        let log = self.known_log()?;
        // rules-15 (ADR-0047): the fold opens seals from the round's beacon — post it if nobody has
        // (staggered, so usually one player does); no reveals, no keeper duty.
        if let Some(chain) = age.drand_chain.clone() {
            let _ = self.post_beacon(&age, &log, target, now, &chain);
            if self.state.revealed.contains(&target) {
                return Ok(None);
            }
            self.state.revealed.push(target);
            self.state.revealed.retain(|d| d + 3 > target);
            self.state.pending.clear();
            self.state.sealed = None;
            return Ok(Some(target));
        }
        if age.rules_level() >= 2 {
            self.keep_seals(&age, &log, target)?;
        }
        if age.rules_level() >= 5 && self.timelock.is_some() {
            let _ = self.reveal_timelocked(&age, &log, target, now);
        }
        let Some(key) = self.state.keys.get(&target).cloned() else {
            return Ok(None);
        };
        let me = self.identity.public_key();
        let already = log.iter().any(|l| {
            l.entry.key == me && matches!(&l.entry.body, Body::Reveal { day: d, owner: None, .. } if *d == target)
        });
        if already || self.state.revealed.contains(&target) {
            return Ok(None);
        }
        let e = self.sign(
            &age,
            Body::Reveal {
                day: target,
                key,
                owner: None,
            },
        );
        let posted = self.post(&e);
        // Over Delivery a peer relays it; don't re-post every poll.
        if posted.is_ok() || self.log.gossip.is_some() {
            self.state.revealed.push(target);
            self.state.revealed.retain(|d| d + 3 > target);
        }
        if self.log.gossip.is_none() {
            posted?;
        }
        self.state.pending.clear();
        self.state.sealed = None;
        Ok(Some(target))
    }

    /// Keeper duty (ADR-0025): for every commit of `day` that names me as a
    /// keeper and is not opened yet, reveal it — or report that my copy does
    /// not open. Returns how many entries were posted.
    pub fn keep_seals(&mut self, age: &AgeConfig, log: &[Logged], day: u32) -> Result<usize, String> {
        let wid = age.world_id();
        let me = self.identity.public_key();
        let my_enc = self.enc(age);
        let mut posted = 0;
        for (owner, cipher, digest, copy) in wards_commits(age, log, day, &me) {
            let opened = log.iter().any(|l| {
                matches!(&l.entry.body, Body::Reveal { day: d, key, owner: o }
                    if *d == day
                    && o.as_deref().unwrap_or(&l.entry.key) == owner
                    && open_orders(&cipher, &digest, key).is_some())
                    && verify(&wid, &l.entry)
            });
            let reported = log.iter().any(|l| {
                l.entry.key == me
                    && matches!(&l.entry.body, Body::Unopenable { owner: o, day: d } if *d == day && *o == owner)
            });
            if opened || reported {
                continue;
            }
            let enc = log.iter().find_map(|l| match &l.entry.body {
                // Only a validly signed Join: an earlier, rejected one (e.g. signed by an older
                // client for another world id) carries the wrong key.
                Body::Join { enc: Some(enc), .. } if l.entry.key == owner && verify(&wid, &l.entry) => Some(enc.clone()),
                _ => None,
            });
            let key = enc
                .and_then(|enc| open_keeper_copy(&my_enc, &me, &owner, &enc, &cipher, &copy))
                .filter(|k| open_orders(&cipher, &digest, k).is_some());
            let body = match key {
                Some(key) => Body::Reveal {
                    day,
                    key,
                    owner: Some(owner),
                },
                None => Body::Unopenable { owner, day },
            };
            self.post(&self.sign(age, body))?;
            posted += 1;
        }
        Ok(posted)
    }

    /// rules-5 (ADR-0034): reveal other players' timelocked seals of `day` that nobody has
    /// revealed yet. Each client waits a third of the reveal window plus a stagger derived from
    /// (its key, the owner), so owners and keepers go first and few duplicates appear.
    /// rules-15: post the drand signature for the round(s) `day`'s seals are timelocked to, unless
    /// someone already has. Waits a stagger (by key and round) into the reveal window first.
    pub fn post_beacon(&mut self, age: &AgeConfig, log: &[Logged], day: u32, now: u64, chain: &crate::protocol::DrandChain) -> Result<usize, String> {
        let me = self.identity.public_key();
        let start = age.day_start(day + 1);
        let third = (age.reveal_slots / 3).max(1);
        let rounds: std::collections::BTreeSet<u64> = log
            .iter()
            .filter_map(|l| match &l.entry.body {
                Body::Commit { day: d, tl: Some(tl), .. } if *d == day && age.phase(l.slot) == Some(Phase::Orders { day }) => tl_round(tl),
                _ => None,
            })
            .collect();
        let mut posted = 0;
        for round in rounds {
            if log.iter().any(|l| matches!(&l.entry.body, Body::Beacon { round: r, sig } if *r == round && chain.verifies(round, sig))) {
                continue;
            }
            // Posted by us but not in the log yet: give the chain 2 minutes (finality, a stall
            // that drops blocks), then post again.
            if self.state.beacons_posted.iter().any(|(r, at)| *r == round && now < at + 120) {
                continue;
            }
            // One poster per round: every client ranks the players the same way (by hash of key and
            // round); rank r waits r × 60 s and posts only if nothing has appeared by then. A chain
            // shows entries ~30 s late, so random staggers made every client post (sim-lez1: 92
            // beacons for 12 days).
            let mut keys: Vec<&String> = log.iter().filter(|l| matches!(l.entry.body, Body::Join { .. })).map(|l| &l.entry.key).collect();
            keys.sort();
            keys.dedup();
            let order = |k: &str| hex::encode(sha2::Sha256::digest(format!("{k}{round}").as_bytes()));
            keys.sort_by_key(|k| order(k));
            let rank = keys.iter().position(|k| **k == me).unwrap_or(keys.len()) as u64;
            let _ = third;
            if now < start + rank * 60 {
                continue;
            }
            let sig = match self.timelock.as_ref().and_then(|t| t.signature(round).ok().flatten()) {
                Some(s) => s,
                None => match drand_signature(&chain.hash, round).filter(|s| chain.verifies(round, s)) {
                    Some(s) => s,
                    None => continue, // not out yet, or unreachable: next poll
                },
            };
            self.post(&self.sign(age, Body::Beacon { round, sig }))?;
            self.state.beacons_posted.retain(|(r, _)| *r != round);
            self.state.beacons_posted.push((round, now));
            let keep = self.state.beacons_posted.len().saturating_sub(64);
            self.state.beacons_posted.drain(..keep);
            posted += 1;
        }
        Ok(posted)
    }

    pub fn reveal_timelocked(&mut self, age: &AgeConfig, log: &[Logged], day: u32, now: u64) -> Result<usize, String> {
        let Some(t) = self.timelock.as_ref() else { return Ok(0) };
        let wid = age.world_id();
        let me = self.identity.public_key();
        let start = age.day_start(day + 1);
        let third = (age.reveal_slots / 3).max(1);
        let mut last: BTreeMap<String, (String, String, String)> = BTreeMap::new();
        for l in log {
            if let Body::Commit { day: d, cipher, digest, tl: Some(tl), .. } = &l.entry.body {
                if *d == day && age.phase(l.slot) == Some(Phase::Orders { day }) && verify(&wid, &l.entry) {
                    last.insert(l.entry.key.clone(), (cipher.clone(), digest.clone(), tl.clone()));
                }
            }
        }
        let mut posted = 0;
        for (owner, (cipher, digest, tl)) in last {
            if owner == me {
                continue;
            }
            let stagger = u64::from_str_radix(&hex::encode(sha2::Sha256::digest(format!("{me}{owner}").as_bytes()))[..8], 16).unwrap_or(0) % third;
            if now < start + third + stagger {
                continue;
            }
            let opened = log.iter().any(|l| {
                matches!(&l.entry.body, Body::Reveal { day: d, key, owner: o }
                    if *d == day && o.as_deref().unwrap_or(&l.entry.key) == owner && open_orders(&cipher, &digest, key).is_some())
            });
            if opened {
                continue;
            }
            let Ok(Some(key)) = t.open(&tl) else { continue };
            let key = key.trim().to_string();
            if open_orders(&cipher, &digest, &key).is_none() {
                continue;
            }
            self.post(&self.sign(age, Body::Reveal { day, key, owner: Some(owner) }))?;
            posted += 1;
        }
        Ok(posted)
    }

    // ------------------------------------------------------------ succession (ADR-0030)

    /// Where the next age of this world lives (next to it: `<parent>/w-<16 hex>`).
    fn sibling(&self, dir: &str) -> String {
        let t = self.state.source.trim_end_matches('/');
        match t.rfind('/') {
            Some(i) => format!("{}/{dir}", &t[..i]),
            None => dir.to_string(),
        }
    }

    /// The succession state of this age, for the UI: whether it has a rule, when votes close
    /// and the next age starts, who votes, the current tally, and the next address once final.
    pub fn succession_info(&self) -> Value {
        let Ok((age, f, now)) = self.current() else { return Value::Null };
        let Some(rule) = age.succession.clone() else { return Value::Null };
        let Some(end) = crate::succession::end_slot(&age, &f) else {
            return json!({"rule": rule, "over": false});
        };
        let close = end + rule.break_secs / 2;
        let voters = crate::succession::voters(&age, &f);
        let me = self.identity.public_key();
        let next = crate::succession::next_age(&age, &f);
        json!({
            "rule": rule,
            "over": true,
            "ended_at": end,
            "votes_close": close,
            "seconds_to_close": close.saturating_sub(now),
            "next_start": end + rule.break_secs,
            "seconds_to_start": (end + rule.break_secs).saturating_sub(now),
            "can_vote": voters.contains(&me) && now < close,
            "voters": voters.len(),
            "tally": crate::succession::tally(&age, &f),
            "menu": crate::succession::AMENDMENTS.iter().map(|(k, lo, hi, what)| json!({"key": k, "min": lo, "max": hi, "what": what})).collect::<Vec<_>>(),
            "final": now >= close,
            "next_name": next.as_ref().map(|n| n.name.clone()),
            "next_address": next.as_ref().filter(|_| now >= close).map(|n| self.sibling(&crate::succession::next_dir(n))),
        })
    }

    /// Cast (or replace) my vote on the next age's amendments — Accord authors only, in the
    /// first half of the break.
    pub fn vote(&mut self, amend: BTreeMap<String, i64>) -> Result<(), String> {
        let (age, f, now) = self.current()?;
        let rule = age.succession.as_ref().ok_or("This age has no succession rule.")?;
        let end = crate::succession::end_slot(&age, &f).ok_or("The age isn't over yet.")?;
        if now >= end + rule.break_secs / 2 {
            return Err("Voting has closed.".into());
        }
        if !crate::succession::voters(&age, &f).contains(&self.identity.public_key()) {
            return Err("Only the Accord's authors vote on the next age.".into());
        }
        for (k, v) in &amend {
            let (_, lo, hi, _) = crate::succession::AMENDMENTS
                .iter()
                .find(|(n, ..)| n == k)
                .ok_or(format!("Unknown amendment {k}."))?;
            if !(*lo..=*hi).contains(v) {
                return Err(format!("{k} must be between {lo} and {hi}."));
            }
        }
        self.post(&self.sign(&age, Body::Vote { amend }))?;
        Ok(())
    }

    /// The next age and its address, once votes have closed (None before, or without a rule).
    pub fn next_age(&self) -> Result<Option<(AgeConfig, String)>, String> {
        let (age, f, now) = self.current()?;
        let Some(close) = crate::succession::votes_close(&age, &f) else { return Ok(None) };
        if now < close {
            return Ok(None);
        }
        Ok(crate::succession::next_age(&age, &f).map(|n| {
            let addr = self.sibling(&crate::succession::next_dir(&n));
            (n, addr)
        }))
    }

    /// Make sure the next age is published (anyone may; only the right config is accepted) and
    /// return its address.
    pub fn publish_next(&self) -> Result<String, String> {
        let (next, addr) = self.next_age()?.ok_or("The next age isn't settled yet.")?;
        let existing = if addr.starts_with("http") {
            HttpLog::new(&addr).age().ok()
        } else {
            DirLog::new(&addr).age().ok()
        };
        match existing {
            Some(a) if a.world_id() == next.world_id() => Ok(addr),
            Some(_) => Err(format!("{addr} holds a different age.")),
            None => {
                if addr.starts_with("http") {
                    HttpLog::new(&addr).publish_age(&next)?;
                } else {
                    DirLog::new(&addr).publish_age(&next)?;
                }
                Ok(addr)
            }
        }
    }

    pub fn snapshot(&self) -> Value {
        let (age, f, now) = match self.current() {
            Ok(x) => x,
            Err(e) => return json!({"ok": true, "mode": "net", "net": {"source": self.state.source, "error": e}}),
        };
        // Keep a timelocked key ready for today's seal (prepared in the background).
        if let (Some(t), Some(Phase::Orders { day })) = (&self.timelock, age.phase(now)) {
            if age.rules_level() >= 5 && self.me(&f).is_some() {
                if let Ok(round) = t.round_for(age.day_start(day + 1)) {
                    t.prepare(round);
                }
            }
        }
        let wid = age.world_id();
        let me_key = self.identity.public_key();
        let me = self.me(&f);
        let phase = age.phase(now);
        let over = f.world.outcome.is_some() || now >= age.end_slot();
        let (phase_name, phase_day) = match phase {
            _ if over => ("over", age.config.max_days.saturating_sub(1)),
            None => ("waiting", 0),
            Some(Phase::Reveal { day }) => ("reveal", day),
            Some(Phase::Orders { day }) => ("orders", day),
        };
        // The day everyone talks about (1-based): the one being ordered, or — in a reveal
        // window — the one being revealed; the last day once the age is over.
        let shown_day = match phase_name {
            "over" => age.config.max_days,
            "waiting" => 1,
            "reveal" => phase_day.max(1),
            _ => phase_day + 1,
        };
        let next_change = match phase {
            _ if over => 0,
            None => age.start().saturating_sub(now),
            Some(_) => {
                let into = (now - age.start()) % age.day_slots;
                if into < age.reveal_slots {
                    age.reveal_slots - into
                } else {
                    age.day_slots - into
                }
            }
        };
        let log = self.known_log().unwrap_or_default();
        let keepers_on = age.rules_level() >= 2;
        // Wards: whose seals I keep (today's commits, and yesterday's while they're being revealed).
        let mut wards: Vec<String> = Vec::new();
        if keepers_on {
            let days: Vec<u32> = match phase {
                Some(Phase::Orders { day }) => vec![day],
                Some(Phase::Reveal { day }) => day.checked_sub(1).into_iter().chain([day]).collect(),
                None => vec![],
            };
            for d in days {
                for (owner, ..) in wards_commits(&age, &log, d, &me_key) {
                    if let Some(c) = f.players.get(&owner).and_then(|i| f.world.communities.get(i)) {
                        if !wards.contains(&c.name) {
                            wards.push(c.name.clone());
                        }
                    }
                }
            }
        }
        let my_keepers: Vec<Value> = self
            .state
            .keepers
            .iter()
            .filter_map(|k| {
                f.players
                    .get(k)
                    .map(|id| json!({"key": k, "name": f.world.communities[id].name}))
            })
            .collect();
        let sealed: Vec<String> = log
            .iter()
            .filter(|l| {
                matches!(&l.entry.body, Body::Commit { day, .. } if *day == phase_day)
                    && matches!(age.phase(l.slot), Some(Phase::Orders { day }) if day == phase_day)
            })
            .map(|l| l.entry.key.clone())
            .collect();
        // In a reveal window: yesterday's seals, and whether each has been revealed yet
        // (by its owner, a keeper, a service or the timelock — anyone may reveal).
        let mut revealing: BTreeMap<String, bool> = BTreeMap::new();
        if let (Some(Phase::Reveal { day }), false) = (phase, over) {
            if let Some(target) = day.checked_sub(1) {
                let mut commits: BTreeMap<String, (String, String)> = BTreeMap::new();
                for l in &log {
                    if let Body::Commit { day: d, cipher, digest, .. } = &l.entry.body {
                        if *d == target && age.phase(l.slot) == Some(Phase::Orders { day: target }) {
                            commits.insert(l.entry.key.clone(), (cipher.clone(), digest.clone()));
                        }
                    }
                }
                let beacon_out = age.drand_chain.is_some() && beacon_for_day(&age, &log, target);
                for (owner, (cipher, digest)) in commits {
                    let opened = beacon_out || log.iter().any(|l| matches!(&l.entry.body, Body::Reveal { day: d, key, owner: o }
                        if *d == target && o.as_deref().unwrap_or(&l.entry.key) == owner && open_orders(&cipher, &digest, key).is_some()));
                    revealing.insert(owner, opened);
                }
            }
        }
        let mut chronicle: Vec<Value> = f
            .reports
            .iter()
            .map(|r| {
                json!({
                    "day": r.day + 1, "root": r.root, "events": r.events,
                    "private": r.private.iter().filter(|(id, _)| Some(*id) == me).map(|(_, m)| m).collect::<Vec<_>>(),
                })
            })
            .collect();
        chronicle.reverse();
        chronicle.truncate(40);
        let name_of = |id: Option<CommunityId>| id.and_then(|i| f.world.communities.get(&i)).map(|c| c.name.clone());
        let my_enc = self.enc(&age);
        let my_name = me
            .and_then(|id| f.world.communities.get(&id))
            .map(|c| c.name.to_lowercase());
        let (mut unread, mut unread_private, mut unread_mentions) = (0, 0, 0);
        let mut said: Vec<Value> = Vec::new();
        for s in &f.said {
            let mine = s.from_key == me_key;
            let member = mine || s.group.contains(&me_key);
            // Public talk; (rules-1) messages addressed to me; private talk I'm in, or opened with the archive.
            let (text, archived) = match &s.cipher {
                None if s.to.is_none() || s.to.as_deref() == Some(me_key.as_str()) || mine => (s.text.clone(), false),
                None => continue,
                Some(c) => {
                    let from_enc = f.encs.get(&s.from_key).cloned().unwrap_or_default();
                    let opened = if member {
                        open_message(&my_enc, &me_key, &s.from_key, &from_enc, &s.group, c, &s.wraps)
                            .map(|t| (t, false))
                    } else {
                        std::iter::once(&s.from_key)
                            .chain(s.group.iter())
                            .find_map(|k| f.disclosed.get(k).map(|sec| (k, sec)))
                            .and_then(|(k, sec)| open_message(sec, k, &s.from_key, &from_enc, &s.group, c, &s.wraps))
                            .map(|t| (t, true))
                    };
                    match opened {
                        Some(x) => x,
                        None if member => ("(sealed — could not open)".into(), false),
                        None => continue,
                    }
                }
            };
            // A lasting group or a region channel: the tag rides at the start of the text.
            let (tag, text) = split_conv_tag(&text);
            let tag = tag.filter(|_| s.cipher.is_some());
            let mention = !mine && my_name.as_ref().is_some_and(|n| mentions(&text, n));
            let fresh = !mine && s.slot > self.state.read_slot;
            if fresh {
                unread += 1;
                if s.cipher.is_some() && member {
                    unread_private += 1;
                }
                if mention {
                    unread_mentions += 1;
                }
            }
            let names = |keys: &mut dyn Iterator<Item = &String>| {
                keys.map(|k| {
                    f.players
                        .get(k)
                        .and_then(|i| name_of(Some(*i)))
                        .or_else(|| f.join_names.get(k).map(|n| format!("{n} (joining)")))
                        .unwrap_or_else(|| fingerprint(k))
                })
                .collect::<Vec<_>>()
            };
            let to_names = if s.cipher.is_some() {
                names(&mut s.group.iter())
            } else {
                names(&mut s.to.iter())
            };
            // Conversation: the table, or the set of people in it (sender + recipients).
            let conv = if let Some(t) = tag {
                t
            } else if s.cipher.is_some() {
                let mut ks: Vec<&String> = s.group.iter().chain([&s.from_key]).collect();
                ks.sort();
                ks.dedup();
                ks.iter().map(|k| &k[..8.min(k.len())]).collect::<Vec<_>>().join("+")
            } else {
                "table".to_string()
            };
            let mut people: Vec<String> = names(&mut s.group.iter().chain([&s.from_key]).filter(|k| **k != me_key));
            people.sort();
            said.push(json!({
                "from": name_of(s.from)
                    .or_else(|| f.join_names.get(&s.from_key).map(|n| format!("{n} (joining)")))
                    .unwrap_or_else(|| format!("({})", fingerprint(&s.from_key))),
                "to": if to_names.is_empty() { None } else { Some(to_names.join(", ")) },
                "text": text, "mine": mine, "private": s.cipher.is_some(), "archived": archived,
                "mention": mention, "unread": fresh, "conv": conv, "people": people,
                "day": if s.slot >= age.start() && age.day_slots > 0 { (s.slot - age.start()) / age.day_slots + 1 } else { 0 },
                "at": s.slot,
                "group_keys": s.group.iter().chain([&s.from_key]).filter(|k| **k != me_key).collect::<Vec<_>>(),
            }));
        }
        said.reverse();
        said.truncate(150);
        let pending_turns: i64 = self.state.pending.iter().map(|o| o.turn_cost()).sum();
        let check = match me {
            Some(id) if f.world.outcome.is_none() => preview(&f.world, id, &self.state.pending),
            _ => Vec::new(),
        };
        let status = if me.is_some() {
            "player"
        } else if f.joining.contains(&me_key) {
            "joining"
        } else {
            "visitor"
        };
        // Days each player sealed orders for (public: every commit is in the log).
        let mut sealed_days: BTreeMap<&str, std::collections::BTreeSet<u32>> = BTreeMap::new();
        for l in log.iter() {
            if let Body::Commit { day, .. } = &l.entry.body {
                sealed_days.entry(l.entry.key.as_str()).or_default().insert(*day);
            }
        }
        let mut players: Vec<Value> = f
            .players
            .iter()
            .map(|(k, id)| {
                let days = sealed_days.get(k.as_str());
                json!({
                    "id": id, "name": f.world.communities[id].name, "fingerprint": fingerprint(k), "key": k,
                    "sealed": sealed.contains(k), "me": *k == me_key,
                    "sealed_days": days.map_or(0, |d| d.len()),
                    "last_sealed_day": days.and_then(|d| d.iter().max()).map(|d| d + 1),
                    // reveal window only: "revealed", "waiting" (sealed, not yet revealed), "none" (didn't seal)
                    "reveal": if matches!(phase, Some(Phase::Reveal { day }) if day > 0) && !over {
                        json!(match revealing.get(k) { Some(true) => "revealed", Some(false) => "waiting", None => "none" })
                    } else { Value::Null },
                    "can_keep": f.encs.contains_key(k), "keeper": self.state.keepers.contains(k),
                })
            })
            .collect();
        players.sort_by_key(|p| p["id"].as_u64());
        let sealed_ok = matches!(&self.state.sealed, Some((d, o)) if *d == phase_day && *o == self.state.pending);
        let mut advice: Vec<Value> = Vec::new();
        let mut adv = |level: &str, text: String| advice.push(json!({"level": level, "text": text}));
        // What happened to me yesterday that's easy to miss in a crowded Chronicle.
        if let (Some(id), Some(rep), false) = (me, f.reports.last(), over) {
            let my_name = f.world.communities[&id].name.clone();
            // Pushes: "A pushed <me> back in R, taking N influence."
            let tag = format!(" pushed {my_name} back in ");
            let pushes: Vec<String> = rep
                .events
                .iter()
                .filter_map(|e| {
                    let (who, rest) = e.split_once(&tag)?;
                    let (region, rest) = rest.split_once(", taking ")?;
                    let n = rest.split_whitespace().next()?;
                    Some(format!("−{n} in {region} ({who})"))
                })
                .collect();
            if !pushes.is_empty() {
                adv("warn", format!(
                    "Yesterday you were pushed back {} time(s): {}. How a push is decided: each attacker turn brings 3–6 force; you hold with your influence there ÷ 8 (+50% for Wardens) plus the influence ÷ 8 of every ALLY present there, and each further push that day meets a stiffer defence. To hold: RECRUIT in that region, or ally (Diplomacy) with someone strong there. Influence is your life bar — at 0 in every region your community shatters.",
                    pushes.len(), pushes.join(", ")));
            }
            // A seal of mine that was never revealed (so those orders didn't count).
            let day = rep.day;
            let joined_before = f.world.communities[&id].protected_until.saturating_sub(age.config.protection_days) <= day;
            if let Ok(log) = self.known_log() {
                let mine = log.iter().rev().find_map(|l| match &l.entry.body {
                    Body::Commit { day: d, cipher, digest, .. }
                        if *d == day && l.entry.key == me_key && age.phase(l.slot) == Some(Phase::Orders { day }) =>
                    {
                        Some((cipher.clone(), digest.clone()))
                    }
                    _ => None,
                });
                if mine.is_none() && joined_before && !f.world.communities[&id].shattered {
                    adv("warn", format!(
                        "You sealed NOTHING for day {} — your turns were banked, nothing happened. If `orders` refused your orders, the reason was in its output.",
                        day + 1));
                }
                if let Some((cipher, digest)) = mine.filter(|_| age.drand_chain.is_none()) {
                    let opened = log.iter().any(|l| matches!(&l.entry.body, Body::Reveal { day: d, key, owner }
                        if *d == day && owner.as_deref().unwrap_or(&l.entry.key) == me_key && open_orders(&cipher, &digest, key).is_some()));
                    if !opened {
                        adv("warn", format!(
                            "Your orders for day {} were sealed but NEVER REVEALED, so they didn't count (and cost {} morale). A seal only counts if your client runs in the reveal window that follows — or a keeper reveals for you.",
                            day + 1, crate::protocol::SILENT_MORALE));
                    }
                }
            }
        }
        if let Some(id) = me {
            for p in f.world.pacts.iter().filter(|p| p.status == PactStatus::Proposed) {
                let name = |c: CommunityId| f.world.communities.get(&c).map(|c| c.name.clone()).unwrap_or_default();
                if p.b == id {
                    let accepting = self.state.pending.iter().any(|o| matches!(o, Order::AcceptPact { pact } if *pact == p.id));
                    if !accepting {
                        adv("tip", format!("{} offers you a {:?} (pact #{}, bond {}). It lapses unless you ACCEPT it today.", name(p.a), p.kind, p.id, p.bond));
                    } else if !sealed_ok {
                        adv("tip", format!("You're accepting {}'s {:?} (pact #{}) — seal today's orders to make it count.", name(p.a), p.kind, p.id));
                    }
                } else if p.a == id {
                    adv("tip", format!("Your {:?} offer to {} (pact #{}) waits for them to accept — it lapses after today. Tell them (TALK).", p.kind, name(p.b), p.id));
                }
            }
        }
        match phase_name {
            // No live numbers in advice: it would change every poll. The clock is in the header.
            "waiting" if me.is_some() => adv("tip", format!(
                "The age hasn't started yet (see the clock). Queue your orders now — press S once day 1 opens, or they're sealed automatically {}s before its window closes.",
                AUTO_SEAL_SECS)),
            "reveal" if me.is_some() && !wards.is_empty() => adv("warn", format!(
                "You keep the seal of {} — stay online until the reveal window ends. A keeper who is here and doesn't reveal breaks the seal, publicly.", wards.join(", "))),
            "reveal" if me.is_some() && (!my_keepers.is_empty() || age.reveal_services.iter().any(|svc| self.state.keepers.contains(&svc.key))) => adv("tip",
                "Reveal window: yesterday's orders are being opened. Your keepers can reveal yours if you go offline.".into()),
            "reveal" if me.is_some() => adv("tip",
                "Reveal window: yesterday's sealed orders are being opened. Keep Basecamp running until it ends so yours count — or choose keepers on Diplomacy (4). Today's orders open after it.".into()),
            "orders" if me.is_some() && sealed_ok => adv("good", "Sealed ✓ — you can still change orders and re-seal (S) until the window closes.".into()),
            "orders" if me.is_some() && self.state.sealed.as_ref().is_some_and(|(d, _)| *d == phase_day) => adv("warn", format!(
                "You changed orders after sealing — press S again (or they're re-sealed automatically {}s before the window closes).", AUTO_SEAL_SECS)),
            "orders" if me.is_some() && !self.state.pending.is_empty() => adv("tip", format!(
                "Press S to seal today's orders — or they're sealed automatically {}s before the window closes.", AUTO_SEAL_SECS)),
            _ => {}
        }
        // Notices for talk: mentions first, then private messages (no counts: the key must stay stable).
        let first = |pred: &dyn Fn(&Value) -> bool| {
            said.iter()
                .find(|m| m["unread"] == true && pred(m))
                .map(|m| m["from"].as_str().unwrap_or("").to_string())
        };
        if let Some(who) = first(&|m| m["mention"] == true) {
            advice.insert(
                0,
                json!({"level": "warn", "text": format!("{who} mentioned you at the table — open TALK (7).")}),
            );
        } else if let Some(who) = first(&|m| m["private"] == true) {
            advice.insert(
                0,
                json!({"level": "tip", "text": format!("New private message from {who} — open TALK (7).")}),
            );
        }
        let uses_service = age
            .reveal_services
            .iter()
            .any(|svc| self.state.keepers.contains(&svc.key));
        if keepers_on
            && me.is_some()
            && my_keepers.is_empty()
            && !uses_service
            && (f.players.len() > 1 || !age.reveal_services.is_empty())
            && phase_name == "orders"
        {
            advice.push(json!({"level": "tip", "text": "No keepers yet: if your Basecamp is off in the reveal window, your orders are lost. Pick a trusted player as keeper on Diplomacy (4)."}));
        }
        if let Some(id) = me {
            advice.extend(advise(&f.world, id, &self.state.pending, 4));
        }
        json!({
            "ok": true,
            "mode": "net",
            "engine": env!("CARGO_PKG_VERSION"),
            "root": hash_world(&f.world),
            "advice": advice,
            "succession": self.succession_info(),
            "view": me.map(|id| player_view_with(&f.world, id, age.catalog.as_ref().unwrap_or(crate::content::default_catalog()))),
            "rules_warning": match &age.rules {
                Some(r) if age.rules_level() > SUPPORTED_RULES => Some(format!("This age was published for {r}; your client runs {RULES_VERSION}. Your view of the world may differ from other players' — update the app.")),
                _ => None,
            },
            "pending": self.state.pending,
            "conv_names": self.state.conv_names,
            "last_orders": self.state.last_orders.as_ref().map(|(d, o)| serde_json::json!({"day": d + 1, "orders": o})),
            "pending_turns": pending_turns,
            "check": check,
            "chronicle": chronicle,
            "said": said,
            "region_channels": self.region_channels(&f, &me_key),
            "net": {
                "source": self.state.source,
                "age": age.name,
                "world_id": wid,
                "status": status,
                "day": shown_day,
                "max_days": age.config.max_days,
                "outcome": f.world.outcome,
                "phase": phase_name,
                "phase_day": phase_day + 1,
                "seconds_to_next_phase": next_change,
                "starts_in": age.start().saturating_sub(now),
            // rules-8: the age waits for players (ADR-0039).
            "min_players": age.min_players,
            "waiting_for_players": age.waiting_for_players(now),
                "day_slots": age.day_slots,
                "reveal_slots": age.reveal_slots,
                "sealed_today": phase_name == "orders" && self.state.keys.contains_key(&phase_day) && sealed.contains(&me_key),
                // The seal matches the orders on screen (false: edited since sealing — re-seal).
                "seal_current": sealed_ok,
                "sealed_current": sealed_ok,
                "seal_when_open": self.state.seal_when_open,
                "players": players,
                // Players who joined and wait for the next day boundary: they can talk already,
                // and get private messages (their Join carries their encryption key).
                "joining_players": f.joining.iter().filter(|k| **k != me_key).map(|k| json!({
                    "key": k, "name": f.join_names.get(k).cloned().unwrap_or_default(), "private_ok": f.encs.contains_key(k),
                })).collect::<Vec<_>>(),
                "keepers_on": keepers_on,
                "reveal_services": age.reveal_services.iter().map(|svc| json!({
                    "name": svc.name, "key": svc.key, "keeper": self.state.keepers.contains(&svc.key),
                })).collect::<Vec<_>>(),
                "private_talk": keepers_on,
                "unread": unread,
                "unread_private": unread_private,
                "unread_mentions": unread_mentions,
                "delivery": self.log.gossip_status(),
                "storage": self.log.shelf.as_ref().map(|s| s.status()),
                "bundles": {
                    "stored": self.state.bundled.len(),
                    "announced": f.bundles.iter().map(|b| b.day).collect::<std::collections::BTreeSet<_>>().len(),
                    "restored_entries": self.log.bundled_len(),
                },
                "heard": self.log.heard_count(),
                "hub_error": self.log.hub_error(),
                "keepers": my_keepers,
                "wards": wards,
                "joining": f.joining.len(),
                "max_players": age.max_players,
                "rejected": f.rejected.len(),
            },
        })
    }
}

/// Does `text` mention a community called `name` (lower case)? `@word` where the
/// word (3+ letters) is part of the name: "@lantern" mentions "The Lantern Co-op".
pub fn mentions(text: &str, name: &str) -> bool {
    let name_l = name.to_lowercase();
    let text_l = text.to_lowercase();
    let words: Vec<&str> = name_l
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3 && *w != "the")
        .collect();
    // "@Word" for a word of the name (or the start of the name without spaces)…
    let tagged = text_l.split('@').skip(1).any(|rest| {
        let tag: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
        tag.len() >= 3 && (words.contains(&tag.as_str()) || name_l.replace(' ', "").starts_with(&tag))
    });
    // …or the whole name written out ("Brnox, can you…", "ask Ink & Ledger"), as words.
    let named = name_l.len() >= 4
        && text_l.match_indices(&name_l).any(|(i, _)| {
            let before = text_l[..i].chars().next_back();
            let after = text_l[i + name_l.len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric()) && !after.is_some_and(|c| c.is_alphanumeric())
        });
    tagged || named
}

#[cfg(test)]
mod mention_tests {
    use super::mentions;
    #[test]
    fn mentions_ignore_case_and_count_the_written_out_name() {
        assert!(mentions("hey @Brnox, join us", "Brnox"));
        assert!(mentions("Brnox: can you help in Upwell?", "Brnox"));
        assert!(mentions("ask Ink & Ledger first", "Ink & Ledger"));
        assert!(mentions("@ink pledged", "Ink & Ledger"));
        assert!(!mentions("Brnoxes are not us", "Brnox"));
        assert!(!mentions("nothing here", "Brnox"));
    }
}

/// A key in `encs` that isn't a player's can only be a reveal service's (the fold adds them).
fn age_has_service(encs: &BTreeMap<String, String>, key: &str) -> bool {
    encs.contains_key(key)
}

/// The commits of `day` that name `keeper` (the last valid commit per author,
/// as the fold counts them): (owner, cipher, digest, keeper's copy).
pub fn wards_commits(age: &AgeConfig, log: &[Logged], day: u32, keeper: &str) -> Vec<(String, String, String, String)> {
    let wid = age.world_id();
    let mut last: BTreeMap<String, (String, String, Vec<KeeperCopy>)> = BTreeMap::new();
    for l in log {
        if let Body::Commit {
            day: d,
            cipher,
            digest,
            keepers,
            ..
        } = &l.entry.body
        {
            if *d == day && age.phase(l.slot) == Some(Phase::Orders { day }) && verify(&wid, &l.entry) {
                last.insert(l.entry.key.clone(), (cipher.clone(), digest.clone(), keepers.clone()));
            }
        }
    }
    last.into_iter()
        .filter_map(|(owner, (cipher, digest, keepers))| {
            let copy = keepers.into_iter().find(|k| k.keeper == keeper)?.copy;
            Some((owner, cipher, digest, copy))
        })
        .collect()
}

pub const REGIONS: [&str; 12] = [
    "Ashford",
    "Brinemouth",
    "Coldwater",
    "Dunmere",
    "Eastvale",
    "Fernhollow",
    "Greyport",
    "Harrowgate",
    "Ironbridge",
    "Juniper Flats",
    "Kettlemoor",
    "Lowmarket",
];
pub const NPCS: [&str; 8] = [
    "Saltroad Commune",
    "Hearthkeepers",
    "The Quiet Mill",
    "Seedbank Circle",
    "The Tinkers' Hall",
    "Riverwatch",
    "Oak & Wire",
    "Free Kitchen",
];

/// The `i`-th bot community of an age (same names and focuses in every client).
pub fn npc_info(i: usize) -> NpcInfo {
    NpcInfo {
        name: NPCS.get(i).map(|n| n.to_string()).unwrap_or_else(|| format!("Commune {}", i + 1)),
        focus: vec![Focus::ALL[(i * 5 + 2) % 8], Focus::ALL[(i * 3 + 1) % 8]],
    }
}

/// An age published for newer rules than this client folds: playing it would sign for a world
/// this client can't even identify correctly (unknown config fields change the world id), so
/// every entry would be silently rejected by everyone else. Refuse instead of warning.
fn newer_rules(age: &AgeConfig) -> Result<(), String> {
    if age.rules_level() > SUPPORTED_RULES {
        return Err(format!(
            "This age uses {} but your Undergrowth understands only up to rules-{SUPPORTED_RULES}. Update Undergrowth (and restart Basecamp) to play it.",
            age.rules.clone().unwrap_or_default()
        ));
    }
    Ok(())
}

/// Build an age config. `spec`:
/// `{"name", "npcs": n, "regions": n, "days", "seed", "day_secs", "reveal_secs", "start_at", "max_players"}`
pub fn age_from_spec(spec: &Value, now: u64) -> Result<AgeConfig, String> {
    let n_npcs = spec["npcs"].as_u64().unwrap_or(3).min(200) as usize;
    // rules-6: new ages get a map (borders, positions) and region names drawn from the pool;
    // `"map": false` keeps the old fixed names and no borders.
    let with_map = spec["map"].as_bool().unwrap_or(true);
    let seed = spec["seed"].as_u64().unwrap_or(now);
    let max_regions = if with_map { crate::setup::REGION_POOL.len() } else { REGIONS.len() } as u64;
    let n_regions = spec["regions"].as_u64().unwrap_or(6).clamp(3, max_regions) as usize;
    let (map, links) = if with_map { crate::setup::generate_map(n_regions, seed) } else { (Vec::new(), Vec::new()) };
    let day_secs = spec["day_secs"].as_u64().unwrap_or(86_400).max(30);
    let reveal_secs = spec["reveal_secs"]
        .as_u64()
        .unwrap_or(day_secs / 5)
        .clamp(10, day_secs / 2);
    let balance = spec["balance"].as_bool().unwrap_or(true);
    // rules-9 (ADR-0040): "concord_seats": [{"house": "Watch", "key": "<hex>"}, …].
    let concord_seats: Vec<crate::protocol::ConcordSeat> = match spec.get("concord_seats") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).map_err(|e| format!("concord_seats: {e}"))?,
        _ => Vec::new(),
    };
    let emergencies = !concord_seats.is_empty() && spec["emergencies"].as_bool().unwrap_or(false);
    // rules-12 (ADR-0042): "issue_tree": true (the built-in tree) or a tree object.
    let issue_tree: Option<crate::tree::IssueTree> = match spec.get("issue_tree") {
        Some(Value::Bool(true)) => Some(crate::tree::builtin()),
        Some(v) if v.is_object() => Some(serde_json::from_value(v.clone()).map_err(|e| format!("issue_tree: {e}"))?),
        _ => None,
    };
    Ok(AgeConfig {
        name: spec["name"].as_str().unwrap_or("An age").to_string(),
        config: Config {
            seed,
            links,
            map,
            max_days: spec["days"].as_u64().unwrap_or(30).clamp(5, 150) as u32,
            // rules-4 (ADR-0032): grip cuts scale to the table and the age's length.
            // `"table_scale": false` turns it off.
            table_density_pm: if spec["table_scale"].as_bool().unwrap_or(true) { 2000 } else { 0 },
            table_days: if spec["table_scale"].as_bool().unwrap_or(true) { 60 } else { 0 },
            // How many consecutive days the freed regions must hold before the Accord is ratified.
            // With the Concord's emergencies (ADR-0043) the default hold is 5 days (sim 2026-12-05:
            // emergencies delayed the Accord ~5 days; owner: 5 of 30 is enough).
            accord_defence_days: spec["hold_days"].as_u64().map(|d| d.clamp(1, 30) as u32).unwrap_or(
                if (spec["emergencies"].as_bool().unwrap_or(false) && spec.get("concord_seats").is_some_and(|v| !v.is_null())) || issue_tree.is_some() {
                    // Tree ages too (owner 2026-12-10): tree v4 frees as many regions as the
                    // controls but 3–4 days later (sim-t4a2/b2/c2), so a 6-day hold missed the clock.
                    5
                } else {
                    Config::default().accord_defence_days
                },
            ),
            // rules-6 (ADR-0037), the balance package: crackdowns once a third of the regions are
            // free, public talk raises exposure, two Accord author seats for players.
            // `"balance": false` turns it off.
            crackdown_grip: if balance { 200 } else { 0 },
            crackdown_from_pm: if balance { 333 } else { 0 },
            talk_exposure: if balance { 10 } else { 0 },
            talk_exposure_cap: if balance { 3 } else { 0 },
            player_author_seats: if balance { 2 } else { 0 },
            // rules-9: with seats, the houses choose their crackdowns (+400 to that house's grip).
            house_seats: concord_seats.len() as i64,
            house_crackdown_grip: if concord_seats.is_empty() { 0 } else { 400 },
            // rules-10 (age 13's lesson): one shared crackdown a day, only on free or nearly free
            // regions, each costing legitimacy.
            concord_crackdowns_per_day: if concord_seats.is_empty() { 0 } else { 1 },
            crackdown_below: if concord_seats.is_empty() { 0 } else { 450 },
            crackdown_legitimacy: if concord_seats.is_empty() { 0 } else { 15 },
            // rules-11 (ADR-0043): "emergencies": true (with seats) — blackout, devaluation, bank closure.
            // Simulations 2026-12-05/06: +60 and three emergencies won 4 of 4 for the Concord;
            // owner: two per age, and the hit halved.
            emergency_grip: if emergencies { 30 } else { 0 },
            emergency_max: if emergencies { 2 } else { 0 },
            emergency_days: if emergencies { 3 } else { 0 },
            emergency_legitimacy: if emergencies { 60 } else { 0 },
            emergency_loss_pct: if emergencies { 30 } else { 0 },
            issue_tree: issue_tree.clone(),
            join_until_orders: true,
            ..Config::default()
        },
        regions: if with_map {
            crate::setup::region_names(n_regions, seed)
        } else {
            REGIONS[..n_regions].iter().map(|s| s.to_string()).collect()
        },
        npcs: (0..n_npcs).map(npc_info).collect(),
        npc_raiders: 150,
        max_players: spec["max_players"].as_u64().unwrap_or(64) as usize,
        start_slot: spec["start_at"].as_u64().unwrap_or(now),
        day_slots: day_secs,
        reveal_slots: reveal_secs,
        catalog: match spec.get("catalog") {
            Some(c) if !c.is_null() => Some(serde_json::from_value(c.clone()).map_err(|e| format!("catalog: {e}"))?),
            _ => None,
        },
        // An age is rules-11 only when it uses rules-11 features, so rules-10 clients can still play the rest.
        // Every new age now admits joins until the order window (rules-13), so it needs a rules-13 client.
        rules: Some(RULES_VERSION.to_string()),
        // "reveal_services": [{"name", "key", "enc"}] — see ADR-0031.
        // "succession": {"name", "break_secs"} — the next age follows automatically (ADR-0030).
        succession: spec.get("succession").filter(|v| !v.is_null()).map(|v| crate::succession::Succession {
            number: v["number"].as_u64().unwrap_or(1) as u32,
            name: v["name"].as_str().map(String::from).unwrap_or_else(|| spec["name"].as_str().unwrap_or("An age").to_string()),
            break_secs: v["break_secs"].as_u64().unwrap_or(86_400).clamp(600, 604_800),
        }),
        reveal_services: match spec.get("reveal_services") {
            Some(v) if !v.is_null() => {
                serde_json::from_value(v.clone()).map_err(|e| format!("reveal_services: {e}"))?
            }
            _ => Vec::new(),
        },
        // rules-8: wait for this many players before day 1 (ADR-0039); 0 = start on time.
        min_players: spec["min_players"].as_u64().unwrap_or(0).min(64) as usize,
        delay: 0,
        concord_seats,
        // rules-15 (ADR-0047): seals open from the day's drand beacon; `"beacon": false` keeps reveals.
        drand_chain: if spec["beacon"].as_bool().unwrap_or(true) { Some(crate::protocol::DrandChain::quicknet()) } else { None },
    })
}

/// drand quicknet's chain hash (3 s rounds; what seals are timelocked to, ADR-0034).
pub const QUICKNET: &str = "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971";

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    struct TestLog {
        dir: PathBuf,
        clock: Arc<AtomicU64>,
    }
    impl WorldLog for TestLog {
        fn age(&self) -> Result<AgeConfig, String> {
            DirLog::new(&self.dir).age()
        }
        fn read(&self) -> Result<Vec<Logged>, String> {
            DirLog::new(&self.dir).read()
        }
        fn append(&self, e: &Entry) -> Result<(), String> {
            DirLog {
                dir: self.dir.clone(),
                fixed_slot: Some(self.clock.load(Ordering::SeqCst)),
            }
            .append(e)
        }
        fn now_slot(&self) -> Result<u64, String> {
            Ok(self.clock.load(Ordering::SeqCst))
        }
    }

    /// A stand-in timelock: "TL<round>:<text>", opens once the shared clock passes the round.
    struct FakeTimelock(Arc<AtomicU64>);
    impl Timelock for FakeTimelock {
        fn round_for(&self, unix_secs: u64) -> Result<u64, String> {
            Ok(unix_secs)
        }
        fn seal(&self, text: &str, round: u64) -> Result<String, String> {
            Ok(format!("TL{round}:{text}"))
        }
        fn open(&self, ct: &str) -> Result<Option<String>, String> {
            let (round, text) = ct.trim_start_matches("TL").split_once(':').ok_or("bad")?;
            Ok((self.0.load(Ordering::SeqCst) >= round.parse::<u64>().unwrap()).then(|| text.to_string()))
        }
    }

    #[test]
    fn timelocked_seals_are_revealed_by_others_when_the_owner_is_gone() {
        let dir = std::env::temp_dir().join(format!("ug-net-tl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "name": "t", "npcs": 2, "days": 5, "seed": 3, "day_secs": 60, "reveal_secs": 12, "start_at": 1000}),
            900,
        )
        .unwrap();
        assert!(age.rules_level() >= 5);
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = |id: Identity| {
            let mut n = Net::open(TestLog { dir: dir.clone(), clock: clock.clone() }, id, "x").unwrap();
            n.timelock = Some(Box::new(FakeTimelock(clock.clone())));
            n
        };
        let (mut pa, mut pb) = (mk(Identity::new()), mk(Identity::new()));
        pa.join("Alpha", vec![Focus::Growers]).unwrap();
        pb.join("Beta", vec![Focus::Weavers]).unwrap();
        clock.store(1015, Ordering::SeqCst);
        pa.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        pa.commit().unwrap();
        // Alpha goes offline. Early in the reveal window Beta waits (owner and keepers first) …
        clock.store(1061, Ordering::SeqCst);
        pb.tick().unwrap();
        let reveals = |n: &Net<TestLog>| n.known_log().unwrap().iter().filter(|l| matches!(l.entry.body, Body::Reveal { .. })).count();
        assert_eq!(reveals(&pb), 0);
        // … then opens Alpha's timelocked key and reveals for them.
        clock.store(1069, Ordering::SeqCst);
        pb.tick().unwrap();
        assert_eq!(reveals(&pb), 1);
        clock.store(1073, Ordering::SeqCst);
        let s = pb.snapshot();
        assert_eq!(s["net"]["rejected"], 0);
        assert!(s["chronicle"].to_string().contains("Alpha") || s["view"]["day"] == 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_seal_that_was_never_revealed_is_reported_the_next_day() {
        let dir = std::env::temp_dir().join(format!("ug-net-unrev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "name": "t", "npcs": 2, "days": 5, "seed": 3, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mut pa = Net::open(TestLog { dir: dir.clone(), clock: clock.clone() }, Identity::new(), "x").unwrap();
        pa.join("Alpha", vec![Focus::Growers]).unwrap();
        clock.store(1015, Ordering::SeqCst);
        pa.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        pa.commit().unwrap();
        // Offline through the reveal window; back in day 2's order window.
        clock.store(1075, Ordering::SeqCst);
        let advice = pa.snapshot()["advice"].to_string();
        assert!(advice.contains("NEVER REVEALED"), "{advice}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn players_join_seal_reveal_and_agree() {
        let dir = std::env::temp_dir().join(format!("ug-net2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "name": "t", "npcs": 2, "days": 5, "seed": 3, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = |id: Identity| {
            Net::open(
                TestLog {
                    dir: dir.clone(),
                    clock: clock.clone(),
                },
                id,
                "x",
            )
            .unwrap()
        };
        let (mut pa, mut pb) = (mk(Identity::new()), mk(Identity::new()));
        assert_eq!(pa.snapshot()["net"]["status"], "visitor");
        pa.join("Alpha", vec![Focus::Growers]).unwrap();
        pb.join("Beta", vec![Focus::Weavers]).unwrap();
        assert!(pa.join("Again", vec![Focus::Growers]).is_err());
        assert_eq!(pa.snapshot()["net"]["status"], "player"); // joined before the start
        pa.say(vec![], "hello table").unwrap();
        assert_eq!(pb.snapshot()["said"][0]["text"], "hello table");

        clock.store(1015, Ordering::SeqCst);
        pa.commit().unwrap();
        pb.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        pb.commit().unwrap();
        assert_eq!(pa.snapshot()["net"]["players"][1]["sealed"], true);

        clock.store(1062, Ordering::SeqCst);
        assert_eq!(pa.tick().unwrap(), Some(0));
        assert_eq!(pb.tick().unwrap(), Some(0));
        assert_eq!(pb.tick().unwrap(), None);

        clock.store(1071, Ordering::SeqCst);
        let (sa, sb) = (pa.snapshot(), pb.snapshot());
        assert_eq!(sa["root"], sb["root"]);
        assert_eq!(sa["view"]["day"], 2);
        assert_eq!(sa["net"]["rejected"], 0);

        // A late joiner watches as a visitor until the next day.
        let mut pc = mk(Identity::new());
        pc.join("Gamma", vec![Focus::Makers]).unwrap();
        assert_eq!(pc.snapshot()["net"]["status"], "joining");
        clock.store(1131, Ordering::SeqCst);
        assert_eq!(pc.snapshot()["net"]["status"], "player");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn early_seal_is_queued_and_unsealed_orders_are_sealed_before_the_window_closes() {
        let dir = std::env::temp_dir().join(format!("ug-net-seal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "days": 5, "seed": 1, "day_secs": 120, "reveal_secs": 20, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = || {
            Net::open(
                TestLog {
                    dir: dir.clone(),
                    clock: clock.clone(),
                },
                Identity::new(),
                "x",
            )
            .unwrap()
        };
        let (mut early, mut forgetful) = (mk(), mk());
        early.join("Early", vec![Focus::Growers]).unwrap();
        forgetful.join("Forgetful", vec![Focus::Growers]).unwrap();
        early.set_orders(vec![Order::Produce { turns: 2 }]).unwrap();
        // Before the start: seal is queued, with a clear reason, not an error.
        assert_eq!(early.request_seal().unwrap(), None);
        assert!(early.commit().unwrap_err().contains("starts in"));
        // The order window opens: the queued seal goes out.
        clock.store(1030, Ordering::SeqCst);
        assert_eq!(early.auto_seal().unwrap(), Some(0));
        // Forgetful adds orders mid-window and walks away: a minute later they're sealed.
        forgetful.set_orders(vec![Order::Produce { turns: 3 }]).unwrap();
        assert_eq!(forgetful.auto_seal().unwrap(), None, "not yet: still editing");
        clock.store(1030 + SETTLE_SECS, Ordering::SeqCst);
        assert_eq!(forgetful.auto_seal().unwrap(), Some(0));
        assert_eq!(forgetful.auto_seal().unwrap(), None, "sealed once");
        // A late change 50 s before the end: sealed in the last 45 s, settled or not.
        forgetful.set_orders(vec![Order::Produce { turns: 2 }]).unwrap();
        clock.store(1120 - AUTO_SEAL_SECS, Ordering::SeqCst);
        assert_eq!(forgetful.auto_seal().unwrap(), Some(0));
        assert_eq!(early.snapshot()["net"]["sealed_current"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn orders_do_not_carry_over_to_a_later_day() {
        let dir = std::env::temp_dir().join(format!("ug-net-expire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(&json!({"beacon": false, "days": 5, "seed": 1, "day_secs": 120, "reveal_secs": 20, "start_at": 1000}), 900).unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mut n = Net::open(TestLog { dir: dir.clone(), clock: clock.clone() }, Identity::new(), "x").unwrap();
        n.join("Away", vec![Focus::Growers]).unwrap();
        clock.store(1030, Ordering::SeqCst); // day 1, order window
        n.set_orders(vec![Order::Produce { turns: 2 }]).unwrap();
        assert_eq!(n.expire_pending().unwrap(), None, "today's orders stay");
        // The player goes away; day 2's order window opens.
        clock.store(1150, Ordering::SeqCst);
        assert_eq!(n.expire_pending().unwrap(), Some(0), "day 1's orders are cleared");
        assert!(n.state.pending.is_empty());
        assert_eq!(n.auto_seal().unwrap(), None, "nothing stale is sealed for day 2");
        assert_eq!(n.snapshot()["last_orders"]["day"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_keeper_client_reveals_for_an_offline_owner() {
        let dir = std::env::temp_dir().join(format!("ug-net-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "days": 5, "seed": 2, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        assert_eq!(age.rules_level(), crate::protocol::SUPPORTED_RULES, "new ages use the newest rules level");
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = |id: Identity| {
            let log = TestLog {
                dir: dir.clone(),
                clock: clock.clone(),
            };
            Net::open(log, id, "x").unwrap()
        };
        let (mut owner, mut keeper) = (mk(Identity::new()), mk(Identity::new()));
        owner.join("Owner", vec![Focus::Growers]).unwrap();
        keeper.join("Keeper", vec![Focus::Weavers]).unwrap();
        let kkey = keeper.identity.public_key();
        assert!(owner.set_keepers(vec![owner.identity.public_key()]).is_err());
        owner.set_keepers(vec![kkey.clone()]).unwrap();

        clock.store(1015, Ordering::SeqCst);
        owner.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        owner.commit().unwrap();
        let ks = keeper.snapshot();
        assert_eq!(ks["net"]["wards"][0], "Owner");
        assert_eq!(owner.snapshot()["net"]["keepers"][0]["name"], "Keeper");

        // Reveal window: the owner is offline; only the keeper's client ticks.
        clock.store(1062, Ordering::SeqCst);
        assert!(keeper.snapshot()["advice"][0]["text"]
            .as_str()
            .unwrap()
            .contains("You keep the seal of Owner"));
        keeper.tick().unwrap();
        keeper.tick().unwrap(); // idempotent
        let reveals = keeper
            .log
            .read()
            .unwrap()
            .iter()
            .filter(|l| matches!(l.entry.body, Body::Reveal { .. }))
            .count();
        assert_eq!(reveals, 1);

        clock.store(1071, Ordering::SeqCst);
        let s = keeper.snapshot();
        assert_eq!(s["net"]["rejected"], 0);
        let ev = s["chronicle"][0]["events"].to_string();
        assert!(!ev.contains("never revealed") && !ev.contains("seal"), "{ev}");
        assert_eq!(s["root"], owner.snapshot()["root"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An in-memory "Delivery": every client's publish reaches every other client.
    #[derive(Clone, Default)]
    struct Mesh(Arc<Mutex<Vec<(usize, Entry)>>>, usize, Arc<Mutex<usize>>);
    impl Gossip for Mesh {
        fn publish(&self, e: &Entry) {
            self.0.lock().unwrap().push((self.1, e.clone()));
        }
        fn drain(&self) -> Vec<Entry> {
            let all = self.0.lock().unwrap();
            let mut at = self.2.lock().unwrap();
            let out = all[*at..]
                .iter()
                .filter(|(from, _)| *from != self.1)
                .map(|(_, e)| e.clone())
                .collect();
            *at = all.len();
            out
        }
        fn status(&self) -> String {
            "connected".into()
        }
    }

    /// A hub that can be "down" for one client.
    struct FlakyLog {
        inner: TestLog,
        down: Arc<std::sync::atomic::AtomicBool>,
    }
    impl WorldLog for FlakyLog {
        fn age(&self) -> Result<AgeConfig, String> {
            self.inner.age()
        }
        fn read(&self) -> Result<Vec<Logged>, String> {
            if self.down.load(Ordering::SeqCst) {
                return Err("hub unreachable".into());
            }
            self.inner.read()
        }
        fn append(&self, e: &Entry) -> Result<(), String> {
            if self.down.load(Ordering::SeqCst) {
                return Err("hub unreachable".into());
            }
            self.inner.append(e)
        }
        fn now_slot(&self) -> Result<u64, String> {
            self.inner.now_slot()
        }
    }

    #[test]
    fn talk_and_whispers_over_gossip_and_relay_when_the_hub_is_down() {
        let dir = std::env::temp_dir().join(format!("ug-net-gossip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "days": 5, "seed": 4, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let wire: Arc<Mutex<Vec<(usize, Entry)>>> = Arc::default();
        let mk = |i: usize| {
            let down = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let log = FlakyLog {
                inner: TestLog {
                    dir: dir.clone(),
                    clock: clock.clone(),
                },
                down: down.clone(),
            };
            let mut n = Net::open(log, Identity::new(), "x").unwrap();
            n.log.gossip = Some(Box::new(Mesh(wire.clone(), i, Arc::default())));
            (n, down)
        };
        let ((mut a, a_down), (mut b, _), (mut c, _)) = (mk(0), mk(1), mk(2));
        a.join("Alpha", vec![Focus::Growers]).unwrap();
        b.join("Beta", vec![Focus::Weavers]).unwrap();
        c.join("Gamma", vec![Focus::Makers]).unwrap();
        let bkey = b.identity.public_key();

        // A whisper: B reads it, C sees nothing of it, A sees their own.
        a.say(vec![bkey.clone()], "meet me in Coldwater").unwrap();
        let sb = b.snapshot();
        assert_eq!(sb["said"][0]["text"], "meet me in Coldwater");
        assert_eq!(sb["said"][0]["private"], true);
        assert!(!c.snapshot()["said"].to_string().contains("Coldwater"));
        assert_eq!(a.snapshot()["said"][0]["text"], "meet me in Coldwater");

        // The hub goes down for A: A still talks (over gossip) …
        a_down.store(true, Ordering::SeqCst);
        a.say(vec![], "my hub is down").unwrap();
        assert!(b.snapshot()["said"].to_string().contains("my hub is down"));
        assert!(a.snapshot()["net"]["hub_error"].is_string());

        // … and A's seal reaches the log through B, who relays it.
        clock.store(1015, Ordering::SeqCst);
        a.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        let err = a.commit().unwrap_err();
        assert!(err.contains("sent to peers"), "{err}");
        assert!(a.state.keys.contains_key(&0));
        let _ = b.snapshot(); // B pumps gossip and relays
        let commits = DirLog::new(&dir)
            .read()
            .unwrap()
            .iter()
            .filter(|l| matches!(l.entry.body, Body::Commit { .. }))
            .count();
        assert_eq!(commits, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn groups_mentions_unread_and_the_archive_opens_private_talk() {
        let dir = std::env::temp_dir().join(format!("ug-net-groups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "days": 2, "seed": 5, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = || {
            let log = TestLog {
                dir: dir.clone(),
                clock: clock.clone(),
            };
            Net::open(log, Identity::new(), "x").unwrap()
        };
        let (mut a, mut b, mut c, mut d) = (mk(), mk(), mk(), mk());
        a.join("Alpha", vec![Focus::Growers]).unwrap();
        b.join("Beta Lanterns", vec![Focus::Weavers]).unwrap();
        c.join("Gamma", vec![Focus::Makers]).unwrap();
        d.join("Delta", vec![Focus::Makers]).unwrap();
        let (bk, ck) = (b.identity.public_key(), c.identity.public_key());
        a.say(
            vec![bk.clone(), ck.clone()],
            "@lanterns hold Coldwater, Gamma take the mill",
        )
        .unwrap();
        a.say(vec![], "hello all").unwrap();

        let sb = b.snapshot();
        assert_eq!(sb["net"]["unread"], 2);
        assert_eq!(sb["net"]["unread_private"], 1);
        assert_eq!(sb["net"]["unread_mentions"], 1);
        let group = sb["said"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["private"] == true)
            .unwrap()
            .clone();
        assert_eq!(group["people"], json!(["Alpha", "Gamma"]));
        assert!(group["text"].as_str().unwrap().contains("Coldwater"));
        b.mark_read().unwrap();
        assert_eq!(b.snapshot()["net"]["unread"], 0);
        // "Gamma take the mill": writing the name out counts as a mention too.
        assert_eq!(c.snapshot()["net"]["unread_mentions"], 1);
        // D is not in the group: sees only the public message.
        assert!(!d.snapshot()["said"].to_string().contains("Coldwater"));

        // The age ends: clients disclose their keys and the archive opens the group talk.
        clock.store(age.end_slot() + 1, Ordering::SeqCst);
        b.tick().unwrap();
        let sd = d.snapshot();
        let opened = sd["said"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["private"] == true)
            .unwrap();
        assert_eq!(opened["archived"], true);
        assert!(opened["text"].as_str().unwrap().contains("Coldwater"));
        assert!(mentions("ping @lantern", "the lantern co-op"));
        assert!(!mentions("ping @la", "the lantern co-op"));
        assert!(!mentions("lantern without at", "the lantern co-op"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An in-memory "Logos Storage": a CID is the hash of name and bytes.
    #[derive(Clone, Default)]
    struct MemShelf(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);
    impl Shelf for MemShelf {
        fn put(&self, name: &str, bytes: &[u8]) -> Option<String> {
            let cid = format!(
                "z{}",
                &hex::encode(Sha256::digest([name.as_bytes(), bytes].concat()))[..20]
            );
            self.0.lock().unwrap().insert(cid.clone(), bytes.to_vec());
            Some(cid)
        }
        fn get(&self, cid: &str, _name: &str) -> Option<Vec<u8>> {
            self.0.lock().unwrap().get(cid).cloned()
        }
        fn status(&self) -> String {
            "ready".into()
        }
    }

    #[test]
    fn day_bundles_let_a_new_client_rebuild_the_world_without_the_hub() {
        let dir = std::env::temp_dir().join(format!("ug-net-bundles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let age = age_from_spec(
            &json!({"beacon": false, "days": 5, "seed": 6, "day_secs": 60, "reveal_secs": 10, "start_at": 1000}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let wire: Arc<Mutex<Vec<(usize, Entry)>>> = Arc::default();
        let shelf = MemShelf::default();
        let mk = |i: usize, down: bool| {
            let flag = Arc::new(std::sync::atomic::AtomicBool::new(down));
            let log = FlakyLog {
                inner: TestLog {
                    dir: dir.clone(),
                    clock: clock.clone(),
                },
                down: flag,
            };
            let mut n = Net::open_cached(log, Identity::new(), "x", Some(age.clone())).unwrap();
            n.log.gossip = Some(Box::new(Mesh(wire.clone(), i, Arc::default())));
            n.log.shelf = Some(Box::new(shelf.clone()));
            n
        };
        let (mut a, mut b) = (mk(0, false), mk(1, false));
        a.join("Alpha", vec![Focus::Growers]).unwrap();
        b.join("Beta", vec![Focus::Weavers]).unwrap();
        for (day, t) in [(0u32, 1015u64), (1, 1075)] {
            clock.store(t, Ordering::SeqCst);
            a.set_orders(vec![Order::Produce { turns: 2 }]).unwrap();
            a.commit().unwrap();
            clock.store(t + 47, Ordering::SeqCst); // reveal window of the next day
            a.tick().unwrap();
            let _ = day;
        }
        clock.store(1135, Ordering::SeqCst); // days 0 and 1 folded
        for _ in 0..3 {
            a.refresh(std::time::Duration::ZERO).unwrap();
            b.refresh(std::time::Duration::ZERO).unwrap();
            a.bundle_work().unwrap();
            b.bundle_work().unwrap();
        }
        assert_eq!(a.state.bundled, vec![0, 1]);
        let sa = a.snapshot();
        assert_eq!(sa["net"]["bundles"]["announced"], 2);

        // A new client: the hub is down and it has never read the log.
        let mut c = mk(2, true);
        let _ = c.snapshot(); // hears the announcements over gossip
        c.bundle_work().unwrap();
        let sc = c.snapshot();
        assert!(
            sc["net"]["bundles"]["restored_entries"].as_u64().unwrap() > 0,
            "{}",
            sc["net"]
        );
        assert_eq!(sc["root"], sa["root"], "rebuilt from bundles: {}", sc["net"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reveal_service_reveals_for_a_player_who_chose_it() {
        let dir = std::env::temp_dir().join(format!("ug-net-service-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = Arc::new(AtomicU64::new(900));
        let service_id = Identity::new();
        let svc = json!([{
            "name": "Night Watch",
            "key": service_id.public_key(),
            "enc": enc_public_hex(&service_enc_key(&service_id.secret_bytes())),
        }]);
        let age = age_from_spec(
            &json!({"beacon": false, "days": 5, "seed": 8, "day_secs": 60, "reveal_secs": 10, "start_at": 1000, "reveal_services": svc}),
            900,
        )
        .unwrap();
        DirLog::new(&dir).publish_age(&age).unwrap();
        let mk = |id: Identity| {
            Net::open(
                TestLog {
                    dir: dir.clone(),
                    clock: clock.clone(),
                },
                id,
                "x",
            )
            .unwrap()
        };
        let (mut player, mut service) = (mk(Identity::new()), mk(service_id.clone()));
        player.join("Lonely", vec![Focus::Growers]).unwrap();
        assert_eq!(player.snapshot()["net"]["reveal_services"][0]["name"], "Night Watch");
        player.set_keepers(vec![service_id.public_key()]).unwrap();

        clock.store(1015, Ordering::SeqCst);
        player.set_orders(vec![Order::Produce { turns: 4 }]).unwrap();
        player.commit().unwrap();
        // The player goes offline; the service (not a player) reveals in the reveal window.
        clock.store(1062, Ordering::SeqCst);
        service.refresh(std::time::Duration::ZERO).unwrap();
        service.tick().unwrap();
        clock.store(1071, Ordering::SeqCst);
        let s = service.snapshot();
        let ev = s["chronicle"][0]["events"].to_string();
        assert!(!ev.contains("never revealed") && !ev.contains("did not reveal"), "{ev}");
        assert_eq!(s["net"]["rejected"], 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// "[[g:abcd1234]] hi" → (Some("g:abcd1234"), "hi"); "[[r:3]] hi" → (Some("r:3"), "hi").
pub fn split_conv_tag(text: &str) -> (Option<String>, String) {
    if let Some(rest) = text.strip_prefix("[[") {
        if let Some((tag, body)) = rest.split_once("]]") {
            let ok = match tag.split_once(':') {
                Some(("g", id)) => (8..=16).contains(&id.len()) && id.chars().all(|c| c.is_ascii_hexdigit()),
                Some(("r", n)) => !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit()),
                _ => false,
            };
            if ok {
                return (Some(tag.to_string()), body.trim_start().to_string());
            }
        }
    }
    (None, text.to_string())
}


#[cfg(test)]
mod conv_tag_tests {
    use super::split_conv_tag;
    #[test]
    fn tags_name_the_conversation_and_are_stripped() {
        assert_eq!(split_conv_tag("[[g:abcd1234]] hi all"), (Some("g:abcd1234".into()), "hi all".into()));
        assert_eq!(split_conv_tag("[[r:3]] [#Upwell] plan"), (Some("r:3".into()), "[#Upwell] plan".into()));
        assert_eq!(split_conv_tag("[[x:1]] no"), (None, "[[x:1]] no".into()));
        assert_eq!(split_conv_tag("[[g:zz]] short"), (None, "[[g:zz]] short".into()));
        assert_eq!(split_conv_tag("plain"), (None, "plain".into()));
    }
}

/// rules-15: is a beacon posted for a round `day`'s seals are timelocked to?
fn beacon_for_day(age: &AgeConfig, log: &[Logged], day: u32) -> bool {
    let rounds: std::collections::BTreeSet<u64> = log
        .iter()
        .filter_map(|l| match &l.entry.body {
            Body::Commit { day: d, tl: Some(tl), .. } if *d == day && age.phase(l.slot) == Some(Phase::Orders { day }) => tl_round(tl),
            _ => None,
        })
        .collect();
    !rounds.is_empty() && rounds.iter().all(|r| log.iter().any(|l| matches!(&l.entry.body, Body::Beacon { round, .. } if round == r)))
}

/// A drand round's signature (hex) from drand's public HTTP API (mirrors in turn); None if the
/// round isn't out yet or no mirror answers.
pub fn drand_signature(chain: &str, round: u64) -> Option<String> {
    for base in ["https://api.drand.sh", "https://api2.drand.sh", "https://api3.drand.sh", "https://drand.cloudflare.com"] {
        let url = format!("{base}/{chain}/public/{round}");
        let r = ureq::get(&url).timeout(std::time::Duration::from_secs(5)).call();
        if let Ok(resp) = r {
            if let Ok(v) = resp.into_json::<Value>() {
                if v["round"].as_u64() == Some(round) {
                    if let Some(s) = v["signature"].as_str() {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }
    None
}

