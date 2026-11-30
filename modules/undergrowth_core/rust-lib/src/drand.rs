//! Timelocked seals through `drand_core` (ADR-0034): the drand quicknet beacon, relayed over
//! Logos Delivery and BLS-verified by the module.
//!
//! Module calls are Logos IPC that wait for the other module, so — as with Storage — one
//! background thread makes every call and the game waits a few seconds at most. The round to
//! seal to is computed here from quicknet's public schedule; only seal/open go to the module.
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use ug_engine::net::Timelock;

use crate::modules;

/// quicknet: round 1 at this unix time, one round every 3 s.
const GENESIS: u64 = 1_692_803_367;
const PERIOD: u64 = 3;
/// The Delivery relay publishes every 3rd round only: seal to those.
const RELAY_STEP: u64 = 3;

enum Req {
    /// Prepare a (key, timelocked key) pair for a round and put it in PREPARED.
    Prepare(u64),
    Seal(String, u64, mpsc::Sender<Result<String, String>>),
    Open(String, mpsc::Sender<Result<Option<String>, String>>),
}

static TX: OnceLock<Mutex<mpsc::Sender<Req>>> = OnceLock::new();
/// Ready pairs by round, and the rounds being prepared (so a poll doesn't queue duplicates).
static PREPARED: Mutex<Vec<(u64, [u8; 32], String)>> = Mutex::new(Vec::new());
static PREPARING: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// The first relayed round published at or after `unix_secs`.
pub fn relayed_round_at(unix_secs: u64) -> u64 {
    let mut r = if unix_secs <= GENESIS { 1 } else { (unix_secs - GENESIS).div_ceil(PERIOD) + 1 };
    while GENESIS + (r - 1) * PERIOD < unix_secs {
        r += 1;
    }
    r.div_ceil(RELAY_STEP) * RELAY_STEP
}

/// The value inside a module answer: the raw value, or wrapped as {"value": …} or {"result": …}
/// (possibly as JSON strings, possibly nested) — Basecamp versions differ.
fn value(v: &serde_json::Value) -> serde_json::Value {
    let mut v = v.clone();
    for _ in 0..4 {
        if let serde_json::Value::String(s) = &v {
            match serde_json::from_str(s) {
                Ok(parsed) => v = parsed,
                Err(_) => return v,
            }
        }
        match v.get("value").or_else(|| v.get("result")) {
            Some(inner) if v.get("ciphertext").is_none() && v.get("plaintext").is_none() && v.get("ok").is_none() => v = inner.clone(),
            _ => return v,
        }
    }
    v
}

fn run(rx: mpsc::Receiver<Req>) {
    std::thread::sleep(Duration::from_millis(2000));
    eprintln!("undergrowth: drand worker up");
    let client = modules().drand_core;
    for req in rx {
        match req {
            Req::Prepare(round) => {
                let key = ug_engine::protocol::random_secret();
                let r = client
                    .seal(&key.iter().map(|b| format!("{b:02x}")).collect::<String>(), &round.to_string())
                    .map_err(|e| format!("drand_core: {e:?}"))
                    .and_then(|x| {
                        let v = value(&serde_json::json!(x));
                        v["ciphertext"].as_str().map(String::from).ok_or_else(|| format!("drand_core seal: {v}"))
                    });
                match r {
                    Ok(tl) => {
                        eprintln!("undergrowth: timelocked key ready for round {round}");
                        PREPARED.lock().unwrap().push((round, key, tl));
                    }
                    Err(e) => eprintln!("undergrowth: preparing a timelocked key failed: {e}"),
                }
                PREPARING.lock().unwrap().retain(|r| *r != round);
            }
            Req::Seal(text, round, reply) => {
                eprintln!("undergrowth: timelock seal → drand_core round {round}");
                let r = client
                    .seal(&text, &round.to_string())
                    .map_err(|e| format!("drand_core: {e:?}"))
                    .and_then(|x| {
                        let v = value(&serde_json::json!(x));
                        v["ciphertext"].as_str().map(String::from).ok_or_else(|| format!("drand_core seal: {v}"))
                    });
                match &r {
                    Err(e) => eprintln!("undergrowth: timelock seal failed: {e}"),
                    Ok(c) => eprintln!("undergrowth: timelock sealed ({} bytes)", c.len()),
                }
                let _ = reply.send(r);
            }
            Req::Open(ct, reply) => {
                let r = client.open(&ct).map_err(|e| format!("drand_core: {e:?}")).map(|x| {
                    let v = value(&serde_json::json!(x));
                    (v["ok"] == true).then(|| v["plaintext"].as_str().unwrap_or("").to_string())
                });
                let _ = reply.send(r);
            }
        }
    }
}

/// The drand timelock, or None if disabled (`UNDERGROWTH_NO_DRAND=1`).
pub fn timelock() -> Option<Box<dyn Timelock>> {
    if std::env::var("UNDERGROWTH_NO_DRAND").is_ok_and(|v| v == "1") {
        return None;
    }
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("undergrowth-drand".into()).spawn(move || run(rx));
        Mutex::new(tx)
    });
    Some(Box::new(Drand))
}

struct Drand;

impl Timelock for Drand {
    fn prepared(&self, round: u64) -> Option<([u8; 32], String)> {
        let pair = {
            let mut p = PREPARED.lock().unwrap();
            p.iter().position(|(r, _, _)| *r == round).map(|i| p.remove(i))
        };
        self.prepare(round); // and get the next one ready for a re-seal
        pair.map(|(_, k, tl)| (k, tl))
    }

    fn prepare(&self, round: u64) {
        let ready = PREPARED.lock().unwrap().iter().any(|(r, _, _)| *r == round);
        let mut busy = PREPARING.lock().unwrap();
        if ready || busy.contains(&round) {
            return;
        }
        busy.push(round);
        if let Some(tx) = TX.get() {
            let _ = tx.lock().unwrap().send(Req::Prepare(round));
        }
    }

    fn round_for(&self, unix_secs: u64) -> Result<u64, String> {
        Ok(relayed_round_at(unix_secs))
    }

    fn seal(&self, text: &str, round: u64) -> Result<String, String> {
        let (tx, rx) = mpsc::channel();
        TX.get().ok_or("drand off")?.lock().unwrap().send(Req::Seal(text.into(), round, tx)).map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(15)).map_err(|_| {
            eprintln!("undergrowth: timelock seal: drand_core didn't answer within 15 s");
            "drand_core didn't answer".to_string()
        })?
    }

    fn open(&self, ciphertext: &str) -> Result<Option<String>, String> {
        let (tx, rx) = mpsc::channel();
        TX.get().ok_or("drand off")?.lock().unwrap().send(Req::Open(ciphertext.into(), tx)).map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(3)).map_err(|_| "drand_core didn't answer".to_string())?
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rounds_follow_the_quicknet_schedule_and_the_relay_step() {
        // Round 34350021 (seen live, 2026-11-28) is at 1692803367 + 34350020·3.
        let t = 1_692_803_367 + 34_350_020 * 3;
        assert_eq!(super::relayed_round_at(t), 34_350_021);
        assert_eq!(super::relayed_round_at(t + 1), 34_350_024);
        assert_eq!(super::relayed_round_at(t) % 3, 0);
    }
}

#[cfg(test)]
mod unwrap_tests {
    #[test]
    fn answers_unwrap_in_every_shape() {
        let inner = r#"{"ciphertext":"X","ok":true}"#;
        for raw in [
            serde_json::json!(inner),
            serde_json::json!({"result": inner}),
            serde_json::json!({"value": inner}),
            serde_json::json!(serde_json::json!({"result": inner}).to_string()),
        ] {
            assert_eq!(super::value(&raw)["ciphertext"], "X", "{raw}");
        }
    }
}
