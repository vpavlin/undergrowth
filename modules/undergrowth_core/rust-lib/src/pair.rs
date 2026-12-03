//! Pairing two devices over Logos Delivery: `ug_engine::pair` is the protocol, this moves its
//! bytes. One session at a time, run by a background thread: it reads the pairing topic, feeds
//! the state machine and repeats what it says to send, every few seconds, until it's finished.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ug_engine::pair::{self, Giver, State, Taker};

use crate::loam;

/// How long a code stays good.
pub const CODE_LIFETIME: Duration = Duration::from_secs(600);
/// How often each side reads the topic and repeats itself (light on a rate-limited relay).
const TICK: Duration = Duration::from_millis(5000);
/// After it's done, the taker keeps repeating its thanks a while, in case the first got lost.
const LINGER: Duration = Duration::from_secs(20);

enum Role {
    Giver(Giver),
    Taker(Taker),
}

struct Session {
    id: u64,
    role: Role,
    topic: String,
    /// The code, on the device that shows it.
    code: Option<String>,
    started: Instant,
    finished_at: Option<Instant>,
    timed_out: bool,
}

impl Session {
    fn state(&self) -> State {
        if self.timed_out {
            return State::Failed("No answer from the other device in 10 minutes — start again.".into());
        }
        match &self.role {
            Role::Giver(g) => g.state.clone(),
            Role::Taker(t) => t.state.clone(),
        }
    }
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static RECEIVED: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Show a code and give `payload` to the device that types it. Returns the code.
pub fn offer(payload: Vec<u8>) -> String {
    let code = pair::new_code();
    let (number, _) = pair::parse_code(&code).expect("a fresh code parses");
    let giver = Giver::new(&code, payload).expect("a fresh code parses");
    start(Role::Giver(giver), pair::topic(number), Some(code.clone()));
    code
}

/// Pair with the device showing `code`.
pub fn accept(code: &str) -> Result<(), String> {
    let (number, _) = pair::parse_code(code)?;
    start(Role::Taker(Taker::new(code)?), pair::topic(number), None);
    Ok(())
}

pub fn cancel() {
    *SESSION.lock().unwrap() = None;
}

/// The payload a taker received, once (the core applies it).
pub fn take_received() -> Option<Vec<u8>> {
    RECEIVED.lock().unwrap().take()
}

/// For the view: {"active", "role", "state", "message", "code", "delivery"}. Nothing that ticks:
/// the snapshot's hash must stay put while nothing happens.
pub fn status() -> serde_json::Value {
    let guard = SESSION.lock().unwrap();
    let Some(s) = guard.as_ref() else {
        return serde_json::json!({ "active": false });
    };
    let state = s.state();
    serde_json::json!({
        "active": true,
        "role": match s.role { Role::Giver(_) => "giver", Role::Taker(_) => "taker" },
        "state": state.name(),
        "message": match &state { State::Failed(m) => m.clone(), _ => String::new() },
        "code": s.code,
        "elapsed": s.started.elapsed().as_secs(),
        "left": CODE_LIFETIME.saturating_sub(s.started.elapsed()).as_secs(),
        "delivery": loam::status_text(),
    })
}

fn start(role: Role, topic: String, code: Option<String>) {
    loam::join_topic(&topic);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    *SESSION.lock().unwrap() = Some(Session {
        id,
        role,
        topic,
        code,
        started: Instant::now(),
        finished_at: None,
        timed_out: false,
    });
    let _ = std::thread::Builder::new()
        .name("undergrowth-pair".into())
        .spawn(move || loop {
            {
                let mut guard = SESSION.lock().unwrap();
                // Cancelled, or replaced by a newer session: this thread is done.
                let Some(s) = guard.as_mut().filter(|s| s.id == id) else { return };
                for m in loam::drain_bytes(&s.topic) {
                    match &mut s.role {
                        Role::Giver(g) => g.handle(&m),
                        Role::Taker(t) => t.handle(&m),
                    }
                }
                if let Role::Taker(t) = &mut s.role {
                    if let Some(p) = t.received.take() {
                        *RECEIVED.lock().unwrap() = Some(p);
                    }
                }
                let state = s.state();
                if state.finished() && s.finished_at.is_none() {
                    s.finished_at = Some(Instant::now());
                }
                if !state.finished() && s.started.elapsed() > CODE_LIFETIME {
                    s.timed_out = true;
                    return;
                }
                if s.finished_at.is_some_and(|t| t.elapsed() > LINGER) {
                    return;
                }
                let out = match &s.role {
                    Role::Giver(g) => g.outgoing(),
                    Role::Taker(t) => t.outgoing(),
                };
                for m in out {
                    loam::send_bytes(&s.topic, m);
                }
            }
            std::thread::sleep(TICK);
        });
}
