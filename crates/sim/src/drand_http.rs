//! Timelocked seals for the command-line client (ADR-0034): drand quicknet over its public HTTP
//! API (the Basecamp app gets the same beacon over Delivery through drand_core). With it, every
//! CLI player seals with a timelock and opens anyone's timelock once the round has passed — so
//! orders get revealed even when their owner is away.
use std::time::{SystemTime, UNIX_EPOCH};
use ug_engine::net::Timelock;

const API: &str = "https://api.drand.sh";
/// quicknet (bls-unchained-g1-rfc9380), as drand_core uses.
const CHAIN: &str = "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971";
const PUBLIC_KEY: &str = "83cf0f2896adee7eb8b5f01fcad3912212c437e0073e911fb90022d3e760183c8c4b450b6a0a6c3ac6a5776a2d1064510d1fec758c921cc22b0e17e63aaf4bcb5ed66304de9cf809bd274ca73bab4af5a6e9c76a4bc09e76eae8991ef5ece45a";
const GENESIS: u64 = 1_692_803_367;
const PERIOD: u64 = 3;
/// The Basecamp core seals to every 3rd round (what its Delivery relay publishes): do the same,
/// so seals from either client open on the same schedule.
const RELAY_STEP: u64 = 3;

pub struct HttpDrand;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn hexd(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

impl Timelock for HttpDrand {
    fn round_for(&self, unix_secs: u64) -> Result<u64, String> {
        let mut r = if unix_secs <= GENESIS { 1 } else { (unix_secs - GENESIS).div_ceil(PERIOD) + 1 };
        while GENESIS + (r - 1) * PERIOD < unix_secs {
            r += 1;
        }
        Ok(r.div_ceil(RELAY_STEP) * RELAY_STEP)
    }

    fn seal(&self, text: &str, round: u64) -> Result<String, String> {
        let out = tlock_age::armor::ArmoredWriter::wrap_output(Vec::new()).map_err(|e| e.to_string())?;
        let mut out = out;
        tlock_age::encrypt(&mut out, text.as_bytes(), &hexd(CHAIN), &hexd(PUBLIC_KEY), round).map_err(|e| e.to_string())?;
        let bytes = out.finish().map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    }

    fn open(&self, ciphertext: &str) -> Result<Option<String>, String> {
        let header = tlock_age::decrypt_header(ciphertext.as_bytes()).map_err(|e| e.to_string())?;
        let round = header.round();
        if GENESIS + (round - 1) * PERIOD > now() {
            return Ok(None); // not yet
        }
        let v: serde_json::Value = ureq::get(&format!("{API}/{CHAIN}/public/{round}"))
            .timeout(std::time::Duration::from_secs(10))
            .call()
            .map_err(|e| format!("drand: {e}"))?
            .into_json()
            .map_err(|e| format!("drand: {e}"))?;
        let sig = hexd(v["signature"].as_str().ok_or("drand: no signature")?);
        let mut plain = Vec::new();
        tlock_age::decrypt(&mut plain, ciphertext.as_bytes(), &hexd(CHAIN), &sig).map_err(|e| e.to_string())?;
        Ok(Some(String::from_utf8_lossy(&plain).into_owned()))
    }
}
