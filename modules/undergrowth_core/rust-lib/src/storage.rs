//! Logos Storage through `storage_module` — the host's node on Basecamp 0.3 (ADR-0028).
//!
//! Storage calls are Logos IPC that wait for the host's module thread, and the module serves
//! one call at a time; so one background thread makes every call, and the game only ever
//! asks "is it there yet?" ([`Shelf`]). Completion events have been lost on some builds, so
//! uploads are confirmed by listing the stored manifests and downloads by the file appearing
//! and parsing — events are not used at all. Every transfer has a deadline; a failed one is
//! retried later. Nothing here blocks a click.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ug_engine::net::Shelf;

use crate::modules;

enum Command {
    Put(String, PathBuf),
    Get(String, String, PathBuf),
}

#[derive(Clone)]
enum State {
    Working(Instant),
    Done(String),
    Failed(Instant),
}

struct Shared {
    commands: Mutex<mpsc::Sender<Command>>,
    puts: Mutex<BTreeMap<String, State>>,
    gets: Mutex<BTreeMap<String, State>>,
    status: Mutex<String>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();
const CHUNK: i64 = 65536;
const UPLOAD_DEADLINE: Duration = Duration::from_secs(180);
const DOWNLOAD_DEADLINE: Duration = Duration::from_secs(600);
const RETRY_AFTER: Duration = Duration::from_secs(300);

fn shared() -> Option<&'static Shared> {
    SHARED.get()
}

fn set_status(s: impl Into<String>) {
    if let Some(sh) = shared() {
        *sh.status.lock().unwrap() = s.into();
    }
}

/// Start the storage thread once per process.
pub fn start() {
    SHARED.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("undergrowth-storage".into())
            .spawn(move || run(rx));
        Shared {
            commands: Mutex::new(tx),
            puts: Mutex::new(BTreeMap::new()),
            gets: Mutex::new(BTreeMap::new()),
            status: Mutex::new("starting".into()),
        }
    });
}

/// The value inside a StdLogosResult-ish answer: either the raw value, or {"value": …}
/// (possibly itself a JSON string).
fn value(v: &serde_json::Value) -> serde_json::Value {
    let v = match v {
        serde_json::Value::String(s) => serde_json::from_str(s).unwrap_or(v.clone()),
        other => other.clone(),
    };
    match v.get("value") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or(serde_json::Value::String(s.clone())),
        Some(inner) => inner.clone(),
        None => v,
    }
}

fn run(commands: mpsc::Receiver<Command>) {
    std::thread::sleep(Duration::from_millis(2500));
    let client = modules().storage_module;
    // Basecamp 0.3 initialises the node itself (then our init() is refused, which is fine);
    // a host that didn't gets the default configuration. start() is harmless if running.
    if !client.is_running().unwrap_or(false) {
        if let Ok(cfg) = client.load_config_or_default() {
            let cfg = match value(&serde_json::json!(cfg)) {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            };
            let _ = client.init(&cfg);
        }
        let _ = client.start();
    }
    // Uploads and downloads in flight: name/cid → (path, started).
    let mut uploads: Vec<(String, Instant)> = Vec::new();
    let mut downloads: Vec<(String, String, PathBuf, Instant, bool)> = Vec::new();
    let mut last_check = Instant::now() - Duration::from_secs(60);
    loop {
        match commands.recv_timeout(Duration::from_millis(1000)) {
            Ok(Command::Put(name, path)) => match client.upload_url(&path.to_string_lossy(), CHUNK, true) {
                Ok(_) => uploads.push((name, Instant::now())),
                Err(e) => {
                    set_status(format!("upload failed: {e:?}"));
                    mark(true, &name, State::Failed(Instant::now()));
                }
            },
            Ok(Command::Get(cid, name, path)) => {
                // Ask for the manifest first: it returns at once (downloadToUrl would block the
                // module's queue while it looks for a holder).
                let _ = client.download_manifest(&cid, false, true);
                downloads.push((cid, name, path, Instant::now(), false));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if (uploads.is_empty() && downloads.is_empty()) || last_check.elapsed() < Duration::from_secs(2) {
            continue;
        }
        last_check = Instant::now();
        // What the node holds (an upload is done when its manifest is listed; a download can
        // start once its manifest has arrived).
        let listed: Vec<serde_json::Value> = match client.manifests() {
            Ok(raw) => value(&raw).as_array().cloned().unwrap_or_default(),
            Err(e) => {
                set_status(format!("not answering ({e:?})"));
                continue;
            }
        };
        set_status("ready");
        uploads.retain(|(name, at)| {
            if let Some(m) = listed.iter().find(|m| m["filename"].as_str() == Some(name.as_str())) {
                mark(
                    true,
                    name,
                    State::Done(m["cid"].as_str().unwrap_or_default().to_string()),
                );
                return false;
            }
            if at.elapsed() > UPLOAD_DEADLINE {
                mark(true, name, State::Failed(Instant::now()));
                return false;
            }
            true
        });
        for d in downloads.iter_mut() {
            let (cid, _, path, _, started) = d;
            if !*started && listed.iter().any(|m| m["cid"].as_str() == Some(cid.as_str())) {
                let _ = client.download_to_url(cid, &path.to_string_lossy(), false, CHUNK, false, true);
                *started = true;
            }
        }
        downloads.retain(|(cid, _, path, at, _)| {
            if let Ok(bytes) = std::fs::read(path) {
                if serde_json::from_slice::<serde_json::Value>(&bytes).is_ok() {
                    mark(false, cid, State::Done(String::from_utf8_lossy(&bytes).into_owned()));
                    return false;
                }
            }
            if at.elapsed() > DOWNLOAD_DEADLINE {
                mark(false, cid, State::Failed(Instant::now()));
                return false;
            }
            true
        });
    }
}

fn mark(put: bool, key: &str, st: State) {
    if let Some(sh) = shared() {
        let map = if put { &sh.puts } else { &sh.gets };
        map.lock().unwrap().insert(key.to_string(), st);
    }
}

/// The Storage bearer of one world; files go under `dir`.
pub struct StorageShelf {
    dir: PathBuf,
}

impl StorageShelf {
    pub fn new(dir: PathBuf) -> Self {
        start();
        let _ = std::fs::create_dir_all(&dir);
        StorageShelf { dir }
    }
}

impl Shelf for StorageShelf {
    fn put(&self, name: &str, bytes: &[u8]) -> Option<String> {
        let sh = shared()?;
        let st = sh.puts.lock().unwrap().get(name).cloned();
        match st {
            Some(State::Done(cid)) => return Some(cid),
            Some(State::Working(_)) => return None,
            Some(State::Failed(at)) if at.elapsed() < RETRY_AFTER => return None,
            _ => {}
        }
        let path = self.dir.join(name);
        std::fs::write(&path, bytes).ok()?;
        sh.puts
            .lock()
            .unwrap()
            .insert(name.to_string(), State::Working(Instant::now()));
        let _ = sh.commands.lock().unwrap().send(Command::Put(name.to_string(), path));
        None
    }

    fn get(&self, cid: &str, name: &str) -> Option<Vec<u8>> {
        let sh = shared()?;
        let st = sh.gets.lock().unwrap().get(cid).cloned();
        match st {
            Some(State::Done(text)) => return Some(text.into_bytes()),
            Some(State::Working(_)) => return None,
            Some(State::Failed(at)) if at.elapsed() < RETRY_AFTER => return None,
            _ => {}
        }
        let path = self.dir.join(format!("in-{name}"));
        let _ = std::fs::remove_file(&path);
        sh.gets
            .lock()
            .unwrap()
            .insert(cid.to_string(), State::Working(Instant::now()));
        let _ = sh
            .commands
            .lock()
            .unwrap()
            .send(Command::Get(cid.to_string(), name.to_string(), path));
        None
    }

    fn status(&self) -> String {
        shared()
            .map(|s| s.status.lock().unwrap().clone())
            .unwrap_or_else(|| "off".into())
    }
}
