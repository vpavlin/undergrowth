//! Undergrowth game engine.
//!
//! Deterministic: given a world and the day's revealed orders, `recalculate`
//! always produces the same next world and the same state root (ADR-0005,
//! ADR-0006). No floats, no OS randomness, ordered collections only.

#![recursion_limit = "256"]

pub mod bots;
pub mod config;
pub mod content;
pub mod model;
pub mod net;
pub mod lez;
pub mod orders;
pub mod pair;
pub mod parts;
pub mod practice;
pub mod protocol;
pub mod recalc;
pub mod rng;
pub mod setup;
pub mod succession;
pub mod tree;
pub mod view;

pub use config::Config;
pub use model::*;
pub use orders::Order;
pub use setup::{generate_map, region_names};
pub use recalc::{authors_now, preview, recalculate, seal, DayReport};
pub use setup::CommunitySpec;

use sha2::{Digest, Sha256};

/// Canonical state root: SHA-256 of the world's JSON encoding. The world
/// contains the previous root, so roots form a hash chain.
pub fn hash_world(world: &World) -> String {
    let bytes = serde_json::to_vec(world).expect("world serialises");
    let digest = Sha256::digest(&bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn decode_root(hex: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = hex
            .get(i * 2..i * 2 + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0);
    }
    out
}
