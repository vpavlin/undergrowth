//! Logos Delivery through `loam_core`, the shared transport of the Basecamp host (ADR-0026).
//!
//! Every call to loam_core is Logos IPC that waits for the host's module thread, so the game
//! never calls it directly: one transport thread owns the calls (start, status, join, send)
//! and a receive thread collects `received` events into an inbox. The engine sees a
//! [`Gossip`] per world topic: publish queues a command, drain takes the inbox.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ug_engine::net::Gossip;
use ug_engine::protocol::Entry;

use crate::{loam_core, modules};

/// Store nodes of the logos.test fleet (every fleet node runs store), tried in order until one
/// answers: the preset's addresses (logos_delivery/waku/factory/networks_config.nim) first.
const STORE_PEERS: [&str; 6] = [
    // Rotated with the fleet's move to logos-delivery v0.41 on 2026-11-27 (loam_core 0.8.0).
    "/dns4/node-01.do-ams3.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmN2cCRGr3UWnuvrguHWGPbey2KjCwiCRHE1ELYiPob9uH",
    "/dns4/node-02.do-ams3.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmPafWwkUdmfNmm9agyNaKhHPkwLKRJx2WzP4YxCtZpsGT",
    "/dns4/node-01.gc-us-central1-a.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmF2zynDrd5N4C3feScpojZy7B7guRcqtVhvynTrmUWqcG",
    "/dns4/node-02.gc-us-central1-a.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmNaXL7SXLyAyqAPxpBDayVnD9R9S5AyMZUhoK6C2L5uEc",
    "/dns4/node-01.ac-cn-hongkong-c.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmLMrXFsmuf8vB9hffn9DuKmjeY1uTsCjZwDrVyBtcBB45",
    "/dns4/node-02.ac-cn-hongkong-c.logos.test.status.im/tcp/30303/p2p/16Uiu2HAmUZVardTBhqmmTK6wHUAm3SB66mEv5SdfoKwf2X77wTk9",
];
/// loam_core's start config. `UNDERGROWTH_ENTRY_NODES` (comma-separated multiaddrs) adds extra
/// bootstrap peers in front of the fleet — loam replaces its default list when `entryNodes` is
/// given, so the fleet nodes are passed too. Without it: "{}" (loam's defaults). Local setting
/// only: test addresses (e.g. a friend's node with a changing port) don't belong in releases.
fn start_config() -> String {
    let extra: Vec<String> = std::env::var("UNDERGROWTH_ENTRY_NODES")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with('/'))
        .collect();
    if extra.is_empty() {
        return "{}".into();
    }
    let nodes: Vec<String> = extra.into_iter().chain(STORE_PEERS.iter().map(|s| s.to_string())).collect();
    serde_json::json!({ "entryNodes": nodes }).to_string()
}

/// Autoshard of `/undergrowth/1/…` topics on cluster 2 (sha256("undergrowth" ‖ "1")[24..32] mod 8).
const PUBSUB_TOPIC: &str = "/waku/2/rs/2/0";
/// The store refuses ranges longer than 24 h; its pages hold at most 100 messages.
const WINDOW_SECS: u64 = 24 * 3600;

enum Command {
    Join(String),
    Send(String, Vec<u8>),
}

struct Shared {
    commands: Mutex<mpsc::Sender<Command>>,
    /// Payloads received per topic, waiting to be drained.
    inbox: Mutex<BTreeMap<String, Vec<Vec<u8>>>>,
    status: Mutex<String>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

const STARTUP_DELAY: Duration = Duration::from_millis(1500);
const MAX_QUEUED: usize = 500;
const MAX_INBOX: usize = 2000;

/// Content topic of a world: `/undergrowth/1/w-<16 hex of world id>/json`.
pub fn topic_for(world_id: &str) -> String {
    format!("/undergrowth/1/w-{}/json", &world_id[..16.min(world_id.len())])
}

/// Start the transport threads once per process. Safe to call repeatedly.
pub fn start() {
    SHARED.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("undergrowth-loam".into())
            .spawn(move || {
                std::thread::sleep(STARTUP_DELAY);
                spawn_receiver();
                run(rx);
            });
        Shared {
            commands: Mutex::new(tx),
            inbox: Mutex::new(BTreeMap::new()),
            status: Mutex::new("starting".into()),
        }
    });
}

fn shared() -> Option<&'static Shared> {
    SHARED.get()
}

fn set_status(s: impl Into<String>) {
    if let Some(sh) = shared() {
        *sh.status.lock().unwrap() = s.into();
    }
}

/// loam_core encodes payloads with either base64 alphabet, padded or not.
fn decode_b64(s: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let normalized: String = s
        .trim()
        .trim_matches('"')
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    base64::engine::general_purpose::STANDARD_NO_PAD.decode(normalized).ok()
}

fn encode_b64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn spawn_receiver() {
    let _ = std::thread::Builder::new()
        .name("undergrowth-rx".into())
        .spawn(|| loop {
            let mut client = modules().loam_core;
            if let Ok(sub) = client.on_received() {
                for ev in sub {
                    let Some(r) = loam_core::LoamCoreClient::decode_received(&ev) else {
                        continue;
                    };
                    // received fires for every app on the node: keep only our topics.
                    if !r.topic.starts_with("/undergrowth/") {
                        continue;
                    }
                    let Some(bytes) = decode_b64(&r.payload_b64) else {
                        continue;
                    };
                    if let Some(sh) = shared() {
                        let mut inbox = sh.inbox.lock().unwrap();
                        let q = inbox.entry(r.topic).or_default();
                        if q.len() < MAX_INBOX {
                            q.push(bytes);
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        });
}

/// loam_core methods return "" on success and an error sentence otherwise.
fn empty_ok(r: Result<String, logos_rust_sdk::LogosError>) -> Result<(), String> {
    let v = r.map_err(|e| format!("{e:?}"))?;
    let v = v.trim().trim_matches('"');
    if v.is_empty() {
        Ok(())
    } else {
        Err(v.to_owned())
    }
}

fn run(commands: mpsc::Receiver<Command>) {
    let mut client = modules().loam_core;
    let mut joined: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<(String, Vec<u8>)> = Vec::new();
    let (mut started, mut connected) = (false, false);
    let mut last_poll = Instant::now() - Duration::from_secs(60);
    loop {
        if !started {
            // The host's first app to start loam_core decides its configuration; "{}" asks
            // for loam_core's default (Logos test network, RLN off, plain relay).
            match client.start(&start_config()) {
                Ok(_) => started = true,
                Err(e) => set_status(format!("off: loam_core unavailable ({e:?})")),
            }
        }
        if started && last_poll.elapsed() >= Duration::from_secs(if connected { 5 } else { 1 }) {
            last_poll = Instant::now();
            match client.status() {
                Ok(s) => {
                    let s = s.trim().trim_matches('"').to_owned();
                    let now = s.contains("Connected");
                    if now && !connected {
                        for t in &joined {
                            let _ = empty_ok(client.join(t));
                        }
                        for (t, p) in queue.drain(..) {
                            let _ = empty_ok(client.send_sealed(&t, &encode_b64(&p)));
                        }
                    }
                    connected = now;
                    set_status(if now { "connected".to_string() } else { s.to_lowercase() });
                }
                Err(e) => set_status(format!("loam_core not answering ({e:?})")),
            }
        }
        match commands.recv_timeout(Duration::from_millis(500)) {
            Ok(Command::Join(t)) => {
                if joined.insert(t.clone()) && started {
                    let _ = empty_ok(client.join(&t));
                }
            }
            Ok(Command::Send(t, p)) => {
                if connected {
                    if let Err(e) = empty_ok(client.send_sealed(&t, &encode_b64(&p))) {
                        set_status(format!("connected (last send failed: {e})"));
                    }
                } else if queue.len() < MAX_QUEUED {
                    queue.push((t, p));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn push_inbox(topic: &str, bytes: Vec<u8>) {
    if let Some(sh) = shared() {
        let mut inbox = sh.inbox.lock().unwrap();
        let q = inbox.entry(topic.to_string()).or_default();
        if q.len() < MAX_INBOX {
            q.push(bytes);
        }
    }
}

/// A store message's payload: base64 (either alphabet), 0x-hex, or a byte array.
fn store_payload(v: &serde_json::Value) -> Option<Vec<u8>> {
    match v {
        serde_json::Value::String(s) if s.starts_with("0x") => hex_decode(&s[2..]),
        serde_json::Value::String(s) => decode_b64(s),
        serde_json::Value::Array(a) => a.iter().map(|x| x.as_u64().map(|n| n as u8)).collect(),
        _ => None,
    }
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Delivery store catch-up (loam_core doesn't do it for a topic joined late): walk the
/// topic's history from `since` to now in ≤24 h windows, page by page, and feed every
/// message into the inbox — the same verified path as live messages. Runs on its own thread.
pub fn catch_up(topic: String, since: u64) {
    let _ = std::thread::Builder::new()
        .name("undergrowth-store".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(8)); // let the node come up
            let client = modules().delivery_module;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut found = 0usize;
            let mut from = since.max(now.saturating_sub(3 * 24 * 3600));
            while from < now {
                let to = (from + WINDOW_SECS).min(now + 60);
                let mut cursor: Option<String> = None;
                for page in 0..200 {
                    let mut q = serde_json::json!({
                        "requestId": format!("ug-{from}-{page}"),
                        "includeData": true,
                        "paginationForward": true,
                        "pubsubTopic": PUBSUB_TOPIC,
                        "contentTopics": [topic],
                        "timeStart": (from as u128 * 1_000_000_000).to_string(),
                        "timeEnd": (to as u128 * 1_000_000_000).to_string(),
                        "paginationLimit": 100,
                    });
                    if let Some(c) = &cursor {
                        q["paginationCursor"] = serde_json::json!(c);
                    }
                    let answer = STORE_PEERS
                        .iter()
                        .find_map(|peer| client.store_query(&q.to_string(), peer, 20000).ok());
                    let Some(answer) = answer else {
                        set_status("connected (history unavailable)");
                        return;
                    };
                    let v: serde_json::Value = match &answer {
                        serde_json::Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
                        other => other.clone(),
                    };
                    let v = v
                        .get("value")
                        .cloned()
                        .map(|x| match x {
                            serde_json::Value::String(s) => serde_json::from_str(&s).unwrap_or_default(),
                            other => other,
                        })
                        .unwrap_or(v);
                    for m in v["messages"].as_array().into_iter().flatten() {
                        if let Some(bytes) = store_payload(&m["message"]["payload"]) {
                            push_inbox(&topic, bytes);
                            found += 1;
                        }
                    }
                    cursor = v["paginationCursor"]
                        .as_str()
                        .filter(|c| !c.is_empty())
                        .map(String::from);
                    if cursor.is_none() {
                        break;
                    }
                }
                from = to;
            }
            set_status(format!("connected ({found} from history)"));
        });
}

/// The Delivery bearer of one world.
pub struct LoamGossip {
    topic: String,
}

impl LoamGossip {
    /// `since`: when the world's history starts (the age's start), for store catch-up.
    pub fn new(world_id: &str, since: u64) -> Self {
        start();
        let topic = topic_for(world_id);
        if let Some(sh) = shared() {
            let _ = sh.commands.lock().unwrap().send(Command::Join(topic.clone()));
        }
        catch_up(topic.clone(), since);
        LoamGossip { topic }
    }
}

impl Gossip for LoamGossip {
    fn publish(&self, e: &Entry) {
        if let (Some(sh), Ok(bytes)) = (shared(), serde_json::to_vec(e)) {
            let _ = sh
                .commands
                .lock()
                .unwrap()
                .send(Command::Send(self.topic.clone(), bytes));
        }
    }

    fn drain(&self) -> Vec<Entry> {
        let Some(sh) = shared() else { return Vec::new() };
        let bytes = sh.inbox.lock().unwrap().remove(&self.topic).unwrap_or_default();
        bytes.iter().filter_map(|b| serde_json::from_slice(b).ok()).collect()
    }

    fn status(&self) -> String {
        shared()
            .map(|s| s.status.lock().unwrap().clone())
            .unwrap_or_else(|| "off".into())
    }
}

/// Raw access to one topic, for pairing devices (crate::pair): join it, send bytes, take what
/// arrived. Starts the transport if no world has yet.
pub fn join_topic(topic: &str) {
    start();
    if let Some(sh) = shared() {
        let _ = sh.commands.lock().unwrap().send(Command::Join(topic.to_string()));
    }
}

pub fn send_bytes(topic: &str, bytes: Vec<u8>) {
    if let Some(sh) = shared() {
        let _ = sh.commands.lock().unwrap().send(Command::Send(topic.to_string(), bytes));
    }
}

pub fn drain_bytes(topic: &str) -> Vec<Vec<u8>> {
    shared()
        .and_then(|sh| sh.inbox.lock().unwrap().remove(topic))
        .unwrap_or_default()
}

/// The transport's status line ("connected", "starting", …).
pub fn status_text() -> String {
    shared().map(|s| s.status.lock().unwrap().clone()).unwrap_or_else(|| "off".into())
}
