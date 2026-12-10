//! `ug-hub` — the world-log server for public test flights (until the log moves to LEZ).
//!
//! It serves a folder of ages the way the test-flight file server did (`<age>/age.json`,
//! `<age>/entries/<file>.json`, directory listings with `?json`), so clients need no changes —
//! but it only accepts **new, signed entries from invited players**:
//!
//! * **reads** are open: anyone can fetch every age and every entry (the archive stays public);
//! * **writes** are `PUT <age>/entries/<key12>-<hash16>.json` only: the body must be a game entry
//!   whose signature checks against that age's world id, named by its key and content hash, not
//!   already there, at most 16 KB, from a key that is **invited** — or carrying an unused invite
//!   code (header `X-Undergrowth-Invite`), which is then bound to that key and burnt;
//! * no overwrites, no deletes, no new ages over HTTP (publish ages on the server with
//!   `ug-sim tf age-new --world <root>/<age>`) — except the settled next age of a succession
//!   chain (ADR-0030), which anyone may publish; a per-key rate limit.
//!
//! The server's clock (the `Date` header, file times) is still what decides windows — the one
//! trusted part, as before.
//!
//!   ug-hub serve --root DIR --listen 127.0.0.1:8090 --state invites.json [--open]
//!   ug-hub invites new N --state invites.json [--note TEXT]
//!   ug-hub invites list --state invites.json

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server};
use ug_engine::net::read_served_dir;
use ug_engine::protocol::{fold, verify, AgeConfig, Entry};

const MAX_ENTRY: usize = 16 * 1024;
const INVITE_HEADER: &str = "X-Undergrowth-Invite";
/// Writes per key per minute.
const RATE_PER_MIN: usize = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// code → invite
    pub invites: BTreeMap<String, Invite>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Invite {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The player key the code was redeemed by (None: unused).
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub redeemed_at: Option<u64>,
}

impl State {
    pub fn load(path: &Path) -> State {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap())?;
        std::fs::rename(tmp, path)
    }
    /// Take in what another copy of the invites knows (the file on disk, written by
    /// `invites new` while the server runs): new codes, and bindings this copy lacks.
    /// A binding this copy already has is kept.
    pub fn merge_from(&mut self, other: State) {
        for (code, inv) in other.invites {
            match self.invites.get_mut(&code) {
                None => {
                    self.invites.insert(code, inv);
                }
                Some(mine) if mine.key.is_none() && inv.key.is_some() => *mine = inv,
                Some(_) => {}
            }
        }
    }
    /// Read-modify-write the invites file under an exclusive lock (`<file>.lock`), so the
    /// server and `ug-hub invites new` never overwrite each other's changes.
    pub fn locked<T>(path: &Path, f: impl FnOnce(&mut State) -> T) -> std::io::Result<T> {
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path.with_extension("lock"))?;
        lock.lock()?;
        let mut st = State::load(path);
        let out = f(&mut st);
        let saved = st.save(path);
        let _ = lock.unlock();
        saved.map(|()| out)
    }
    pub fn is_invited(&self, key: &str) -> bool {
        self.invites.values().any(|i| i.key.as_deref() == Some(key))
    }
    /// Redeem `code` for `key`: true if the code was unused (now bound) or already bound to `key`.
    pub fn redeem(&mut self, code: &str, key: &str, now: u64) -> bool {
        match self.invites.get_mut(code) {
            Some(i) if i.key.is_none() => {
                i.key = Some(key.to_string());
                i.redeemed_at = Some(now);
                true
            }
            Some(i) => i.key.as_deref() == Some(key),
            None => false,
        }
    }
    pub fn new_codes(&mut self, n: usize, note: &str) -> Vec<String> {
        (0..n)
            .map(|_| {
                let mut b = [0u8; 6];
                getrandom::getrandom(&mut b).expect("OS randomness");
                let code = format!("ug-{}", hex::encode(b));
                self.invites.insert(code.clone(), Invite { note: note.to_string(), ..Default::default() });
                code
            })
            .collect()
    }
}

/// Why a write is refused (sent to the client as the 403 body).
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    TooLarge,
    NotAnEntry,
    BadName,
    NoSuchAge,
    BadSignature,
    NotInvited,
    Exists,
    TooFast,
}

impl Refusal {
    fn message(&self) -> &'static str {
        match self {
            Refusal::TooLarge => "entry too large",
            Refusal::NotAnEntry => "not a game entry",
            Refusal::BadName => "the file name must be <key12>-<sha256-16>.json of the entry",
            Refusal::NoSuchAge => "no such age on this server",
            Refusal::BadSignature => "the entry's signature doesn't check against this age",
            Refusal::NotInvited => "this world only accepts invited players — enter your invite code when you join",
            Refusal::Exists => "already there",
            Refusal::TooFast => "too many entries — slow down",
        }
    }
}

/// Check a write of `body` to `<age_dir>/entries/<name>`. On success returns the entry's key.
pub fn check_write(
    state: &mut State,
    age_dir: &Path,
    name: &str,
    body: &[u8],
    invite: Option<&str>,
    open: bool,
    now: u64,
) -> Result<String, Refusal> {
    if body.len() > MAX_ENTRY {
        return Err(Refusal::TooLarge);
    }
    let entry: Entry = serde_json::from_slice(body).map_err(|_| Refusal::NotAnEntry)?;
    let expected = format!(
        "{}-{}.json",
        &entry.key[..12.min(entry.key.len())],
        &hex::encode(Sha256::digest(body))[..16]
    );
    if name != expected {
        return Err(Refusal::BadName);
    }
    let age: AgeConfig = std::fs::read_to_string(age_dir.join("age.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or(Refusal::NoSuchAge)?;
    if !verify(&age.world_id(), &entry) {
        return Err(Refusal::BadSignature);
    }
    if age_dir.join("entries").join(name).exists() {
        return Err(Refusal::Exists);
    }
    if !open && !state.is_invited(&entry.key) {
        match invite {
            Some(code) if state.redeem(code.trim(), &entry.key, now) => {}
            _ => return Err(Refusal::NotInvited),
        }
    }
    Ok(entry.key)
}

/// Accept `body` as `<dir>/age.json` only if it is the settled successor of an age next to it.
pub fn check_successor(dir: &Path, body: &[u8], now: u64) -> Result<(), String> {
    if body.len() > 256 * 1024 {
        return Err("age config too large".into());
    }
    let next: AgeConfig = serde_json::from_slice(body).map_err(|_| "not an age config".to_string())?;
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name != ug_engine::succession::next_dir(&next) {
        return Err("the folder must be named w-<first 16 hex of the age's world id>".into());
    }
    if dir.join("age.json").exists() {
        return Err("already there".into());
    }
    let parent = dir.parent().ok_or("no parent folder")?;
    for sib in std::fs::read_dir(parent).map_err(|e| e.to_string())?.flatten() {
        let Some(prev) = std::fs::read(sib.path().join("age.json")).ok().and_then(|b| serde_json::from_slice::<AgeConfig>(&b).ok()) else {
            continue;
        };
        if prev.succession.is_none() {
            continue;
        }
        // The previous age's log exactly as clients read it over HTTP.
        let f = fold(&prev, &read_served_dir(&sib.path()), now);
        if ug_engine::succession::votes_close(&prev, &f).is_some_and(|c| now >= c)
            && ug_engine::succession::next_age(&prev, &f).as_ref() == Some(&next)
        {
            return Ok(());
        }
    }
    Err("not the settled successor of any age here (votes may still be open)".into())
}

/// A request path inside the root, refusing `..` and absolute tricks.
fn safe_path(root: &Path, url_path: &str) -> Option<PathBuf> {
    let p = Path::new(url_path.trim_start_matches('/'));
    if p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(root.join(p))
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}

fn date_header() -> Header {
    header("Date", &httpdate::fmt_http_date(SystemTime::now()))
}

/// The directory listing the client reads (`?json`): files with their modification time (ms).
fn listing(dir: &Path) -> serde_json::Value {
    let mut paths = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let md = match e.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let mtime = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        paths.push(serde_json::json!({
            "name": e.file_name().to_string_lossy(),
            "path_type": if md.is_dir() { "Dir" } else { "File" },
            "mtime": mtime,
            "size": md.len(),
        }));
    }
    serde_json::json!({ "paths": paths })
}

struct Hub {
    root: PathBuf,
    state_path: PathBuf,
    state: Mutex<State>,
    open: bool,
    recent: Mutex<BTreeMap<String, Vec<Instant>>>,
}

impl Hub {
    fn respond(&self, mut req: Request) {
        let url = req.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
        let res = match req.method() {
            Method::Get | Method::Head => self.read(path, query),
            Method::Put => {
                let invite = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv(INVITE_HEADER))
                    .map(|h| h.value.as_str().to_string());
                let mut body = Vec::new();
                let _ = req.as_reader().take(MAX_ENTRY as u64 + 1).read_to_end(&mut body);
                self.write(path, &body, invite.as_deref())
            }
            _ => Response::from_string("method not allowed").with_status_code(405),
        };
        let _ = req.respond(res.with_header(date_header()));
    }

    fn read(&self, path: &str, query: &str) -> Response<std::io::Cursor<Vec<u8>>> {
        let Some(p) = safe_path(&self.root, path) else {
            return Response::from_string("bad path").with_status_code(400);
        };
        if p.is_dir() {
            if query.contains("json") {
                return Response::from_string(listing(&p).to_string())
                    .with_header(header("Content-Type", "application/json"));
            }
            return Response::from_string("undergrowth hub").with_status_code(200);
        }
        match std::fs::read(&p) {
            Ok(b) => Response::from_data(b).with_header(header("Content-Type", "application/json")),
            Err(_) => Response::from_string("not found").with_status_code(404),
        }
    }

    fn write(&self, path: &str, body: &[u8], invite: Option<&str>) -> Response<std::io::Cursor<Vec<u8>>> {
        // The next age of a succession chain (ADR-0030): anyone may publish it, but only the
        // exact config every client computes from the previous age's log.
        if let Some(dir_rel) = path.trim_matches('/').strip_suffix("/age.json") {
            let Some(dir) = safe_path(&self.root, dir_rel) else {
                return Response::from_string("bad path").with_status_code(400);
            };
            return match check_successor(&dir, body, unix_now()) {
                Ok(()) => {
                    let _ = std::fs::create_dir_all(dir.join("entries"));
                    match std::fs::write(dir.join("age.json"), body) {
                        Ok(()) => Response::from_string("ok").with_status_code(201),
                        Err(e) => Response::from_string(format!("cannot store: {e}")).with_status_code(500),
                    }
                }
                Err(why) => Response::from_string(why).with_status_code(403),
            };
        }
        // Only <age>/entries/<file>.json
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let [.., age, "entries", name] = parts.as_slice() else {
            return Response::from_string("writes go to <age>/entries/<file>.json only").with_status_code(403);
        };
        let age_rel = &path.trim_matches('/')[..path.trim_matches('/').len() - "/entries/".len() - name.len()];
        let _ = age;
        let Some(age_dir) = safe_path(&self.root, age_rel) else {
            return Response::from_string("bad path").with_status_code(400);
        };
        let mut state = self.state.lock().unwrap();
        // The invites file may have new codes (`ug-hub invites new` while serving): check and
        // bind against the merged state, and write it back under the file lock.
        let checked = State::locked(&self.state_path, |disk| {
            state.merge_from(std::mem::take(disk));
            let r = check_write(&mut state, &age_dir, name, body, invite, self.open, unix_now());
            *disk = state.clone();
            r
        });
        let key = match checked {
            Ok(Ok(k)) => k,
            Ok(Err(r)) => {
                let code = if r == Refusal::Exists { 409 } else { 403 };
                return Response::from_string(r.message()).with_status_code(code);
            }
            Err(e) => return Response::from_string(format!("cannot store invites: {e}")).with_status_code(500),
        };
        {
            let mut recent = self.recent.lock().unwrap();
            let v = recent.entry(key.clone()).or_default();
            v.retain(|t| t.elapsed().as_secs() < 60);
            if v.len() >= RATE_PER_MIN {
                return Response::from_string(Refusal::TooFast.message()).with_status_code(429);
            }
            v.push(Instant::now());
        }
        let dir = age_dir.join("entries");
        let _ = std::fs::create_dir_all(&dir);
        match std::fs::write(dir.join(name), body) {
            Ok(()) => Response::from_string("ok").with_status_code(201),
            Err(e) => Response::from_string(format!("cannot store: {e}")).with_status_code(500),
        }
    }
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn die(msg: &str) -> ! {
    eprintln!("ug-hub: {msg}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let state_path = PathBuf::from(arg(&args, "--state").unwrap_or("invites.json"));
    match (args.first().map(String::as_str), args.get(1).map(String::as_str)) {
        (Some("lez-relay"), _) => lez_relay(&args),
        (Some("serve"), _) => {
            let root = PathBuf::from(arg(&args, "--root").unwrap_or_else(|| die("--root DIR")));
            let listen = arg(&args, "--listen").unwrap_or("127.0.0.1:8090");
            let open = args.iter().any(|a| a == "--open");
            let hub = std::sync::Arc::new(Hub {
                root,
                state: Mutex::new(State::load(&state_path)),
                state_path,
                open,
                recent: Mutex::new(BTreeMap::new()),
            });
            let server = Server::http(listen).unwrap_or_else(|e| die(&format!("cannot listen on {listen}: {e}")));
            eprintln!("ug-hub on {listen} ({})", if open { "open writes" } else { "invited writes only" });
            let server = std::sync::Arc::new(server);
            // Run behind a proxy that buffers request bodies (see deploy/hub/Caddyfile.site): a
            // worker reads a body without a timeout, so slow uploads straight to the hub would
            // hold workers.
            let workers: Vec<_> = (0..32)
                .map(|_| {
                    let (server, hub) = (server.clone(), hub.clone());
                    std::thread::spawn(move || {
                        for req in server.incoming_requests() {
                            hub.respond(req);
                        }
                    })
                })
                .collect();
            for w in workers {
                let _ = w.join();
            }
        }
        (Some("invites"), Some("new")) => {
            let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
            // Under the file lock: safe while the server runs (it merges the file on every write).
            let codes = State::locked(&state_path, |st| st.new_codes(n, arg(&args, "--note").unwrap_or("")))
                .unwrap_or_else(|e| die(&e.to_string()));
            for c in codes {
                println!("{c}");
            }
        }
        (Some("invites"), Some("list")) => {
            let st = State::load(&state_path);
            for (code, i) in &st.invites {
                println!(
                    "{code}  {}  {}",
                    i.key.as_deref().map(|k| format!("used by {}", &k[..12])).unwrap_or_else(|| "unused".into()),
                    i.note
                );
            }
        }
        _ => die("usage: ug-hub serve --root DIR [--listen ADDR] [--state FILE] [--open] | invites new N [--note T] | invites list"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ug_engine::protocol::{sign, Body};
    use ug_engine::Focus;

    fn age_dir() -> (PathBuf, AgeConfig) {
        let dir = std::env::temp_dir().join(format!("ug-hub-test-{}-{}", std::process::id(), rand_suffix()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let age = ug_engine::net::age_from_spec(&serde_json::json!({"days": 5, "start_at": 1000}), 900).unwrap();
        std::fs::write(dir.join("age.json"), serde_json::to_vec(&age).unwrap()).unwrap();
        (dir, age)
    }

    fn rand_suffix() -> String {
        let mut b = [0u8; 4];
        getrandom::getrandom(&mut b).unwrap();
        hex::encode(b)
    }

    fn entry(age: &AgeConfig, secret: &[u8; 32]) -> (String, Vec<u8>) {
        let e = sign(&age.world_id(), Body::Join { name: "A".into(), focus: vec![Focus::Growers], enc: None }, secret);
        let body = serde_json::to_vec(&e).unwrap();
        let name = format!("{}-{}.json", &e.key[..12], &hex::encode(Sha256::digest(&body))[..16]);
        (name, body)
    }

    #[test]
    fn invites_gate_writes_and_bind_to_one_key() {
        let (dir, age) = age_dir();
        let mut st = State::default();
        let code = st.new_codes(1, "for Ruth").remove(0);
        let (name, body) = entry(&age, &[1; 32]);
        // No code: refused. A wrong code: refused. The right code: accepted and bound.
        assert_eq!(check_write(&mut st, &dir, &name, &body, None, false, 1), Err(Refusal::NotInvited));
        assert_eq!(check_write(&mut st, &dir, &name, &body, Some("ug-nope"), false, 1), Err(Refusal::NotInvited));
        assert!(check_write(&mut st, &dir, &name, &body, Some(&code), false, 1).is_ok());
        // From now on the key needs no code; another key can't reuse it.
        assert!(check_write(&mut st, &dir, &name, &body, None, false, 2).is_ok());
        let (name2, body2) = entry(&age, &[2; 32]);
        assert_eq!(check_write(&mut st, &dir, &name2, &body2, Some(&code), false, 2), Err(Refusal::NotInvited));
        // Open mode lets anyone write (signed entries still required).
        assert!(check_write(&mut st, &dir, &name2, &body2, None, true, 2).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn junk_forgeries_and_misnamed_entries_are_refused() {
        let (dir, age) = age_dir();
        let mut st = State::default();
        let (name, body) = entry(&age, &[1; 32]);
        assert_eq!(check_write(&mut st, &dir, &name, b"not json", None, true, 1), Err(Refusal::NotAnEntry));
        assert_eq!(check_write(&mut st, &dir, "x.json", &body, None, true, 1), Err(Refusal::BadName));
        assert_eq!(check_write(&mut st, &dir, &name, &vec![b' '; MAX_ENTRY + 1], None, true, 1), Err(Refusal::TooLarge));
        // Signed for another age: refused.
        let other = ug_engine::net::age_from_spec(&serde_json::json!({"days": 6, "start_at": 1000}), 900).unwrap();
        let (oname, obody) = entry(&other, &[1; 32]);
        assert_eq!(check_write(&mut st, &dir, &oname, &obody, None, true, 1), Err(Refusal::BadSignature));
        // Already there: refused.
        std::fs::create_dir_all(dir.join("entries")).unwrap();
        std::fs::write(dir.join("entries").join(&name), &body).unwrap();
        assert_eq!(check_write(&mut st, &dir, &name, &body, None, true, 1), Err(Refusal::Exists));
        assert!(safe_path(&dir, "/../etc/passwd").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invites_created_while_serving_are_kept() {
        let dir = std::env::temp_dir().join(format!("ug-hub-inv-{}", rand_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("invites.json");
        // The server starts with one code and keeps its own copy in memory.
        let first = State::locked(&path, |st| st.new_codes(1, "a")).unwrap().remove(0);
        let mut server = State::load(&path);
        // `invites new` while it runs.
        let second = State::locked(&path, |st| st.new_codes(1, "b")).unwrap().remove(0);
        // The server binds the first code (as in write()).
        State::locked(&path, |disk| {
            server.merge_from(std::mem::take(disk));
            assert!(server.redeem(&first, "k1", 1));
            *disk = server.clone();
        })
        .unwrap();
        let st = State::load(&path);
        assert_eq!(st.invites[&first].key.as_deref(), Some("k1"));
        assert!(st.invites.contains_key(&second), "a code made while serving must survive");
        assert!(server.redeem(&second, "k2", 2), "and the server must accept it");
        // A binding on disk is not lost to a stale copy.
        let mut stale = State::default();
        stale.invites.insert(first.clone(), Invite::default());
        stale.merge_from(State::load(&path));
        assert_eq!(stale.invites[&first].key.as_deref(), Some("k1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

}

/// `ug-hub lez-relay --world lez:<world file> --listen ADDR --accounts A,B,…`: accepts signed
/// game entries (POST /entry) for this one world and publishes them on LEZ, paying from the
/// funded accounts in turn (ADR-0029: players sign with their game key, the relay only pays).
/// Bounded per key: at most 40 entries a day of the age, so a player can't drain the accounts.
fn lez_relay(args: &[String]) {
    use std::sync::{mpsc, Arc};
    use ug_engine::net::WorldLog;
    let world = arg(args, "--world").unwrap_or_else(|| die("--world lez:<world file>"));
    let path = world.strip_prefix("lez:").unwrap_or_else(|| die("--world must be lez:<world file>"));
    let listen = arg(args, "--listen").unwrap_or("127.0.0.1:4770");
    let accounts: Vec<String> = arg(args, "--accounts").unwrap_or_else(|| die("--accounts A,B,…")).split(',').map(String::from).collect();
    let log = Arc::new(ug_engine::lez::LezLog::open(path).unwrap_or_else(|e| die(&e)));
    let age = log.age().unwrap_or_else(|e| die(&e));
    let wid = age.world_id();
    // One worker per paying account, each with its own copy of the wallet home: requests are
    // served in parallel (a call waits for its block, ~15–30 s), and no two calls share files.
    let cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default()).unwrap_or_default();
    let home = cfg["wallet_home"].as_str().unwrap_or_else(|| die("world file: wallet_home")).to_string();
    let cache = cfg["cache"].as_str().unwrap_or("/tmp").to_string();
    type Job = (tiny_http::Request, ug_engine::protocol::Entry, String);
    let (tx, rx) = mpsc::channel::<Job>();
    let rx = Arc::new(Mutex::new(rx));
    let refused = Arc::new(Mutex::new(std::collections::BTreeSet::<String>::new()));
    for (i, account) in accounts.iter().enumerate() {
        let w = format!("{cache}/relay-wallet-{i}");
        let _ = std::fs::remove_dir_all(&w);
        copy_dir(&home, &w).unwrap_or_else(|e| die(&format!("copy wallet home: {e}")));
        let (rx, log, refused, account) = (rx.clone(), log.clone(), refused.clone(), account.clone());
        std::thread::spawn(move || loop {
            let job = rx.lock().unwrap().recv();
            let Ok((req, entry, id)) = job else { return };
            let what = kind_name(&entry.body);
            let (code, text) = match log.append_with(&entry, &account, Some(&w)) {
                Ok(tx) => {
                    eprintln!("published {what} for {} (tx {}, account {i})", &entry.key[..12], &tx[..12.min(tx.len())]);
                    (200, tx)
                }
                Err(e) => {
                    eprintln!("refused {what} for {}: {e}", &entry.key[..12]);
                    if e.starts_with("LEZ refused") {
                        refused.lock().unwrap().insert(id);
                    }
                    (422, e)
                }
            };
            let _ = req.respond(Response::from_string(text).with_status_code(code));
        });
    }
    let server = Server::http(listen).unwrap_or_else(|e| die(&format!("cannot listen on {listen}: {e}")));
    eprintln!("lez-relay for world {} on {listen}, {} paying accounts (parallel)", &wid[..8], accounts.len());
    let mut used: BTreeMap<(String, u64), u32> = BTreeMap::new();
    for mut req in server.incoming_requests() {
        let reply = |req: Request, code: u16, text: String| {
            let _ = req.respond(Response::from_string(text).with_status_code(code));
        };
        if req.method() != &Method::Post || req.url() != "/entry" {
            reply(req, 404, "POST /entry".into());
            continue;
        }
        let mut body = Vec::new();
        if std::io::Read::read_to_end(&mut std::io::Read::take(req.as_reader(), 64 * 1024), &mut body).is_err() {
            reply(req, 400, "bad body".into());
            continue;
        }
        let Ok(entry) = serde_json::from_slice::<ug_engine::protocol::Entry>(&body) else {
            reply(req, 400, "not an entry".into());
            continue;
        };
        if !ug_engine::protocol::verify(&wid, &entry) {
            reply(req, 403, "not signed for this world".into());
            continue;
        }
        let id = hex::encode(sha2::Sha256::digest(&body));
        if refused.lock().unwrap().contains(&id) {
            reply(req, 409, "this entry was already refused by LEZ (not sent again)".into());
            continue;
        }
        let now = log.now_slot().unwrap_or(0);
        let day = now.saturating_sub(age.start()) / age.day_slots.max(1);
        let n = used.entry((entry.key.clone(), day)).or_insert(0);
        if *n >= 40 {
            reply(req, 429, "daily limit for this key".into());
            continue;
        }
        *n += 1;
        let _ = tx.send((req, entry, id));
    }
}

fn copy_dir(from: &str, to: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = std::path::Path::new(to).join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path().to_string_lossy(), &dst.to_string_lossy())?;
        } else {
            std::fs::copy(e.path(), dst)?;
        }
    }
    Ok(())
}

fn kind_name(b: &ug_engine::protocol::Body) -> &'static str {
    use ug_engine::protocol::Body;
    match b {
        Body::Join { .. } => "Join",
        Body::Commit { .. } => "Commit",
        Body::Reveal { .. } => "Reveal",
        Body::Beacon { .. } => "Beacon",
        Body::AgeRef { .. } => "AgeRef",
        Body::Say { .. } | Body::Whisper { .. } => "Talk",
        _ => "Entry",
    }
}
