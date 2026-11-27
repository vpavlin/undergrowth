//! The networked protocol (ADR-0018, ADR-0023): one world per age, defined by a
//! published `AgeConfig`; everything else is an ordered log of signed entries
//! that every client folds into the same world.
//!
//! The log is abstract here — a list of `(slot, entry)` in log order. It can
//! live in a folder, on an HTTP file server (test flights) or on chain (LEZ).
//!
//! * **Open registration:** a `Join` entry signed by a new key registers a
//!   community. It takes effect at the next day boundary, with newcomer
//!   protection. No founder: the age config is published once, then anyone joins.
//! * **Days are slot windows:** day *d* spans `[start + d·L, start + (d+1)·L)`.
//!   Its first `R` slots are the reveal window for day *d−1*; the rest is the
//!   order window for day *d*. A day is folded once its reveal window is over.

use crate::bots;
use crate::*;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcInfo {
    pub name: String,
    pub focus: Vec<Focus>,
}

/// Version of the game rules. Bump it whenever a rule change would make an
/// older client fold the same log differently.
pub const RULES_VERSION: &str = "rules-1";

/// The published definition of an age. Its hash is the world id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeConfig {
    pub name: String,
    pub config: Config,
    pub regions: Vec<String>,
    /// Bot communities (deterministic orders), present from day 1.
    pub npcs: Vec<NpcInfo>,
    pub npc_raiders: i64,
    pub max_players: usize,
    pub start_slot: u64,
    pub day_slots: u64,
    pub reveal_slots: u64,
    /// The issue catalog of this age (None = the client's built-in one).
    /// Omitted from the JSON when absent, so older ages keep their world id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<crate::content::Catalog>,
    /// Rules version the age was published for (clients warn on mismatch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
}

impl AgeConfig {
    pub fn world_id(&self) -> String {
        hex::encode(Sha256::digest(serde_json::to_vec(self).expect("age config serialises")))
    }

    /// The world before any player joins: regions and bots.
    pub fn base_world(&self) -> World {
        let n = self.regions.len().max(1) as u32;
        let specs = self
            .npcs
            .iter()
            .enumerate()
            .map(|(i, b)| CommunitySpec {
                name: b.name.clone(),
                focus: b.focus.clone(),
                home: i as u32 % n,
            })
            .collect();
        World::new(self.config.clone(), self.regions.clone(), specs)
    }

    /// Where a slot falls: `None` before the age starts.
    pub fn phase(&self, slot: u64) -> Option<Phase> {
        if slot < self.start_slot || self.day_slots == 0 {
            return None;
        }
        let since = slot - self.start_slot;
        let day = (since / self.day_slots) as u32;
        let off = since % self.day_slots;
        Some(if off < self.reveal_slots {
            Phase::Reveal { day }
        } else {
            Phase::Orders { day }
        })
    }

    /// Slot at which day `day` begins.
    pub fn day_start(&self, day: u32) -> u64 {
        self.start_slot + day as u64 * self.day_slots
    }

    /// First slot at which day `day` can be folded (its reveal window is over).
    pub fn fold_slot(&self, day: u32) -> u64 {
        self.day_start(day + 1) + self.reveal_slots
    }

    pub fn end_slot(&self) -> u64 {
        self.fold_slot(self.config.max_days.saturating_sub(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Reveal window at the start of `day` (reveals for `day - 1`).
    Reveal { day: u32 },
    /// Order window of `day` (commits for `day`).
    Orders { day: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Register a community. Signed by the new player's key.
    Join { name: String, focus: Vec<Focus> },
    /// Sealed orders for `day`: ChaCha20-Poly1305 under a one-time key.
    Commit { day: u32, cipher: String, digest: String },
    /// The one-time key for `day`'s commit.
    Reveal { day: u32, key: String },
    /// A public message (to everyone, or addressed to one key). Not part of the fold.
    Say { to: Option<String>, text: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Hex Ed25519 verifying key of the author.
    pub key: String,
    pub body: Body,
    /// Hex Ed25519 signature over (world id, key, body).
    pub sig: String,
}

/// An entry as it appears in the log, with the slot that included it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logged {
    pub slot: u64,
    pub entry: Entry,
}

fn signing_bytes(world_id: &str, key: &str, body: &Body) -> Vec<u8> {
    serde_json::to_vec(&(world_id, key, body)).expect("entry serialises")
}

pub fn sign(world_id: &str, body: Body, secret: &[u8; 32]) -> Entry {
    let sk = SigningKey::from_bytes(secret);
    let key = hex::encode(sk.verifying_key().to_bytes());
    let sig = sk.sign(&signing_bytes(world_id, &key, &body));
    Entry {
        key,
        body,
        sig: hex::encode(sig.to_bytes()),
    }
}

pub fn verify(world_id: &str, e: &Entry) -> bool {
    let Ok(vk_bytes) = hex::decode(&e.key) else {
        return false;
    };
    let Ok(vk_arr) = <[u8; 32]>::try_from(vk_bytes.as_slice()) else {
        return false;
    };
    let Ok(vk) = VerifyingKey::from_bytes(&vk_arr) else {
        return false;
    };
    let Ok(sig_bytes) = hex::decode(&e.sig) else {
        return false;
    };
    let Ok(sig_arr) = <[u8; 64]>::try_from(sig_bytes.as_slice()) else {
        return false;
    };
    vk.verify(
        &signing_bytes(world_id, &e.key, &e.body),
        &Signature::from_bytes(&sig_arr),
    )
    .is_ok()
}

/// A fresh random 32-byte secret (signing keys, one-time order keys).
pub fn random_secret() -> [u8; 32] {
    let mut k = [0u8; 32];
    getrandom::getrandom(&mut k).expect("OS randomness");
    k
}

pub fn public_key_hex(secret: &[u8; 32]) -> String {
    hex::encode(SigningKey::from_bytes(secret).verifying_key().to_bytes())
}

/// Seal a day's orders: (ciphertext hex, digest hex). The key is used once, so a fixed nonce is safe.
pub fn seal_orders(orders: &[Order], key: &[u8; 32]) -> (String, String) {
    let plain = serde_json::to_vec(orders).expect("orders serialise");
    let cipher = ChaCha20Poly1305::new(key.into())
        .encrypt(Nonce::from_slice(&[0u8; 12]), plain.as_slice())
        .expect("encryption");
    (hex::encode(cipher), hex::encode(Sha256::digest(&plain)))
}

pub fn open_orders(cipher_hex: &str, digest_hex: &str, key_hex: &str) -> Option<Vec<Order>> {
    let key = <[u8; 32]>::try_from(hex::decode(key_hex).ok()?.as_slice()).ok()?;
    let plain = ChaCha20Poly1305::new((&key).into())
        .decrypt(Nonce::from_slice(&[0u8; 12]), hex::decode(cipher_hex).ok()?.as_slice())
        .ok()?;
    if hex::encode(Sha256::digest(&plain)) != digest_hex {
        return None;
    }
    serde_json::from_slice(&plain).ok()
}

/// A public message from the log.
#[derive(Debug, Clone, Serialize)]
pub struct Said {
    pub slot: u64,
    pub from: Option<CommunityId>,
    pub from_key: String,
    pub to: Option<String>,
    pub text: String,
}

/// The result of folding a log.
#[derive(Debug, Clone)]
pub struct Fold {
    pub world: World,
    /// Registered players: key → community id.
    pub players: BTreeMap<String, CommunityId>,
    /// Keys whose Join is waiting for the next day boundary.
    pub joining: Vec<String>,
    pub reports: Vec<DayReport>,
    pub said: Vec<Said>,
    /// Entries ignored, with the reason (bad signature, wrong window, …).
    pub rejected: Vec<String>,
}

/// A Join waiting to be admitted: (slot, key, name, focus).
type PendingJoin = (u64, String, String, Vec<Focus>);

/// Morale lost by a player who committed orders but never revealed them.
pub const SILENT_MORALE: i64 = 60;
pub const MAX_SAY: usize = 500;

/// Fold the log up to `now_slot`. Deterministic: the same age config, log and
/// slot give the same world on every client.
pub fn fold(age: &AgeConfig, log: &[Logged], now_slot: u64) -> Fold {
    let world_id = age.world_id();
    let mut rejected = Vec::new();
    let mut joins: Vec<PendingJoin> = Vec::new();
    let mut commits: BTreeMap<(u32, String), (String, String)> = BTreeMap::new();
    let mut reveals: BTreeMap<(u32, String), String> = BTreeMap::new();
    let mut says = Vec::new();

    for (i, l) in log.iter().enumerate() {
        let e = &l.entry;
        if !verify(&world_id, e) {
            rejected.push(format!("#{i}: bad signature"));
            continue;
        }
        if l.slot > now_slot {
            continue; // not yet visible at this point in time
        }
        match (&e.body, age.phase(l.slot)) {
            (Body::Join { name, focus }, _) if l.slot < age.end_slot() => {
                if !joins.iter().any(|(_, k, _, _)| *k == e.key) && !name.trim().is_empty() && focus.len() <= 2 {
                    joins.push((l.slot, e.key.clone(), name.trim().to_string(), focus.clone()));
                }
            }
            (Body::Commit { day, cipher, digest }, Some(Phase::Orders { day: d })) if *day == d => {
                commits.insert((*day, e.key.clone()), (cipher.clone(), digest.clone()));
            }
            (Body::Reveal { day, key }, Some(Phase::Reveal { day: d })) if *day + 1 == d => {
                reveals.entry((*day, e.key.clone())).or_insert_with(|| key.clone());
            }
            (Body::Say { to, text }, _) => {
                says.push((l.slot, e.key.clone(), to.clone(), text.chars().take(MAX_SAY).collect()))
            }
            (body, phase) => rejected.push(format!("#{i}: {} outside its window ({phase:?})", kind(body))),
        }
    }

    let mut world = age.base_world();
    let mut players: BTreeMap<String, CommunityId> = BTreeMap::new();
    let mut pending_joins = joins.into_iter().peekable();
    let admit = |world: &mut World,
                 players: &mut BTreeMap<String, CommunityId>,
                 until: u64,
                 pj: &mut std::iter::Peekable<std::vec::IntoIter<PendingJoin>>| {
        while let Some((slot, _, _, _)) = pj.peek() {
            if *slot >= until {
                break;
            }
            let (_, key, name, focus) = pj.next().unwrap();
            if players.len() >= age.max_players {
                continue;
            }
            let mut unique = name.clone();
            let mut n = 2;
            while world.communities.values().any(|c| c.name == unique) {
                unique = format!("{name} {n}");
                n += 1;
            }
            let id = world.add_community(&unique, focus);
            players.insert(key, id);
        }
    };
    // Joins before the age starts are there from day 1.
    admit(&mut world, &mut players, age.day_start(0), &mut pending_joins);

    let mut reports = Vec::new();
    while world.outcome.is_none() && now_slot >= age.fold_slot(world.day) {
        let day = world.day;
        let mut orders: BTreeMap<CommunityId, Vec<Order>> = BTreeMap::new();
        let mut silent = Vec::new();
        for (key, &id) in &players {
            let Some((cipher, digest)) = commits.get(&(day, key.clone())) else {
                continue;
            };
            match reveals
                .get(&(day, key.clone()))
                .and_then(|k| open_orders(cipher, digest, k))
            {
                Some(o) => {
                    orders.insert(id, o);
                }
                None => silent.push(id),
            }
        }
        let player_ids: Vec<CommunityId> = players.values().copied().collect();
        for (id, o) in bots::all_orders(&world, age.npc_raiders) {
            if !player_ids.contains(&id) {
                orders.insert(id, o);
            }
        }
        for &id in &silent {
            if let Some(c) = world.communities.get_mut(&id) {
                c.morale = (c.morale - SILENT_MORALE).max(0);
            }
        }
        let mut rep = recalculate(&mut world, &orders);
        for id in silent {
            rep.events.push(format!(
                "{} committed orders but never revealed them.",
                world.communities[&id].name
            ));
        }
        // Joins made during this day enter before the next one.
        let before = players.len();
        admit(&mut world, &mut players, age.day_start(day + 1), &mut pending_joins);
        let newcomers: Vec<String> = players
            .values()
            .copied()
            .filter(|id| !player_ids.contains(id))
            .map(|id| world.communities[&id].name.clone())
            .collect();
        if players.len() > before {
            rep.events.push(format!(
                "New communities join the undergrowth: {}.",
                newcomers.join(", ")
            ));
        }
        reports.push(rep);
    }
    let joining = pending_joins.map(|(_, k, _, _)| k).collect();
    let said = says
        .into_iter()
        .map(|(slot, key, to, text)| Said {
            slot,
            from: players.get(&key).copied(),
            from_key: key,
            to,
            text,
        })
        .collect();
    Fold {
        world,
        players,
        joining,
        reports,
        said,
        rejected,
    }
}

fn kind(b: &Body) -> &'static str {
    match b {
        Body::Join { .. } => "Join",
        Body::Commit { .. } => "Commit",
        Body::Reveal { .. } => "Reveal",
        Body::Say { .. } => "Say",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn age() -> AgeConfig {
        AgeConfig {
            name: "test".into(),
            config: Config {
                seed: 4,
                max_days: 5,
                ..Config::default()
            },
            regions: vec!["North".into(), "South".into(), "East".into()],
            npcs: vec![NpcInfo {
                name: "Bot".into(),
                focus: vec![Focus::Makers],
            }],
            npc_raiders: 0,
            max_players: 10,
            start_slot: 100,
            day_slots: 20,
            reveal_slots: 5,
            catalog: None,
            rules: None,
        }
    }

    fn join(a: &AgeConfig, s: &[u8; 32], name: &str, slot: u64) -> Logged {
        Logged {
            slot,
            entry: sign(
                &a.world_id(),
                Body::Join {
                    name: name.into(),
                    focus: vec![Focus::Growers],
                },
                s,
            ),
        }
    }

    fn commit(a: &AgeConfig, s: &[u8; 32], day: u32, orders: &[Order], key: &[u8; 32], slot: u64) -> Logged {
        let (cipher, digest) = seal_orders(orders, key);
        Logged {
            slot,
            entry: sign(&a.world_id(), Body::Commit { day, cipher, digest }, s),
        }
    }

    fn reveal(a: &AgeConfig, s: &[u8; 32], day: u32, key: &[u8; 32], slot: u64) -> Logged {
        Logged {
            slot,
            entry: sign(
                &a.world_id(),
                Body::Reveal {
                    day,
                    key: hex::encode(key),
                },
                s,
            ),
        }
    }

    const A: [u8; 32] = [1; 32];
    const B: [u8; 32] = [2; 32];

    #[test]
    fn windows() {
        let a = age();
        assert_eq!(a.phase(99), None);
        assert_eq!(a.phase(100), Some(Phase::Reveal { day: 0 }));
        assert_eq!(a.phase(105), Some(Phase::Orders { day: 0 }));
        assert_eq!(a.phase(120), Some(Phase::Reveal { day: 1 }));
        assert_eq!(a.fold_slot(0), 125);
    }

    #[test]
    fn early_joiners_play_from_day_one_and_fold_like_the_engine() {
        let a = age();
        let (k0, k1) = ([7u8; 32], [8u8; 32]);
        let o0 = vec![Order::Produce { turns: 4 }];
        let o1 = vec![Order::Recruit { region: 1, turns: 3 }];
        let log = vec![
            join(&a, &A, "Alpha", 50),
            join(&a, &B, "Beta", 60),
            commit(&a, &A, 0, &o0, &k0, 106),
            commit(&a, &B, 0, &o1, &k1, 110),
            reveal(&a, &A, 0, &k0, 121),
            reveal(&a, &B, 0, &k1, 122),
        ];
        let f = fold(&a, &log, 125);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);
        assert_eq!(f.world.day, 1);
        let (ia, ib) = (f.players[&public_key_hex(&A)], f.players[&public_key_hex(&B)]);

        let mut w = a.base_world();
        let x = w.add_community("Alpha", vec![Focus::Growers]);
        let y = w.add_community("Beta", vec![Focus::Growers]);
        assert_eq!((x, y), (ia, ib));
        let mut orders = BTreeMap::from([(x, o0), (y, o1)]);
        for (id, o) in bots::all_orders(&w, 0) {
            orders.entry(id).or_insert(o);
        }
        recalculate(&mut w, &orders);
        assert_eq!(hash_world(&w), hash_world(&f.world));
        assert_eq!(fold(&a, &log, 124).world.day, 0);
    }

    #[test]
    fn a_late_joiner_enters_at_the_next_day_boundary_with_protection() {
        let a = age();
        let log = vec![join(&a, &A, "Alpha", 50), join(&a, &B, "Late", 130)];
        let f = fold(&a, &log, 145); // day 1 (index) resolved at 145
        let late = f.players[&public_key_hex(&B)];
        assert!(f.reports.last().unwrap().events.iter().any(|e| e.contains("Late")));
        assert!(f.world.communities[&late].is_protected(f.world.day));
        let f0 = fold(&a, &log, 135);
        assert!(f0.joining.contains(&public_key_hex(&B)));
    }

    #[test]
    fn late_commits_and_forgeries_are_rejected() {
        let a = age();
        let k = [9u8; 32];
        let orders = vec![Order::Produce { turns: 2 }];
        let late = commit(&a, &A, 0, &orders, &k, 121);
        let mut forged = commit(&a, &B, 0, &orders, &k, 107);
        forged.entry.key = public_key_hex(&A);
        let f = fold(&a, &[join(&a, &A, "Alpha", 1), late, forged], 125);
        assert_eq!(f.rejected.len(), 2, "{:?}", f.rejected);
    }

    #[test]
    fn committing_without_revealing_costs_morale() {
        let a = age();
        let log = vec![
            join(&a, &A, "Alpha", 1),
            commit(&a, &A, 0, &[Order::Produce { turns: 2 }], &[3u8; 32], 106),
        ];
        let f = fold(&a, &log, 125);
        assert!(f.reports[0].events.iter().any(|e| e.contains("never revealed")));
        let honest = fold(&a, &log[..1], 125);
        let id = f.players[&public_key_hex(&A)];
        assert!(f.world.communities[&id].morale < honest.world.communities[&id].morale);
    }

    #[test]
    fn duplicate_names_and_double_joins() {
        let a = age();
        let log = vec![
            join(&a, &A, "Same", 1),
            join(&a, &A, "Again", 2),
            join(&a, &B, "Same", 3),
        ];
        let f = fold(&a, &log, 50);
        assert_eq!(f.players.len(), 2);
        let names: Vec<&str> = f.world.communities.values().map(|c| c.name.as_str()).collect();
        assert!(names.contains(&"Same") && names.contains(&"Same 2"));
    }

    #[test]
    fn entries_from_another_age_do_not_verify() {
        let a = age();
        let mut other = a.clone();
        other.config.seed = 99;
        let e = join(&other, &A, "X", 1);
        assert!(!verify(&a.world_id(), &e.entry));
    }

    #[test]
    fn says_are_collected_and_a_whole_age_folds() {
        let a = age();
        let log = vec![
            join(&a, &A, "Alpha", 1),
            Logged {
                slot: 2,
                entry: sign(
                    &a.world_id(),
                    Body::Say {
                        to: None,
                        text: "hello".into(),
                    },
                    &A,
                ),
            },
        ];
        let f = fold(&a, &log, a.end_slot());
        assert_eq!(f.said.len(), 1);
        assert_eq!(f.said[0].from, Some(f.players[&public_key_hex(&A)]));
        assert!(f.world.outcome.is_some());
    }
}
