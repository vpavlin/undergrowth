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
            match client.start("{}") {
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

/// The Delivery bearer of one world.
pub struct LoamGossip {
    topic: String,
}

impl LoamGossip {
    pub fn new(world_id: &str) -> Self {
        start();
        let topic = topic_for(world_id);
        if let Some(sh) = shared() {
            let _ = sh.commands.lock().unwrap().send(Command::Join(topic.clone()));
        }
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
