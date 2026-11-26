//! The networked protocol (ADR-0018, ADR-0022): a world is an ordered log of
//! signed entries; every client folds the same log into the same world.
//!
//! The log is abstract here — a list of `(slot, entry)` in log order. In the
//! real game it is a Bedrock channel (the slot is the including block's slot);
//! in tests and local play it is a file.
//!
//! Day *d* spans slots `[start + d·L, start + (d+1)·L)`. Its first `R` slots
//! are the **reveal window** for day *d−1*; the rest is the **order window**
//! for day *d*. A day is folded once its reveal window (in day *d+1*) is over.

use crate::bots;
use crate::*;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub name: String,
    pub focus: Vec<Focus>,
    /// Hex Ed25519 verifying key.
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcInfo {
    pub name: String,
    pub focus: Vec<Focus>,
}

/// Everything needed to start folding a world. Its hash is the world id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Genesis {
    pub config: Config,
    pub regions: Vec<String>,
    /// Human players: community ids 0..players.len().
    pub players: Vec<PlayerInfo>,
    /// Bot communities (deterministic orders), ids after the players.
    pub npcs: Vec<NpcInfo>,
    pub npc_raiders: i64,
    pub start_slot: u64,
    pub day_slots: u64,
    pub reveal_slots: u64,
}

impl Genesis {
    pub fn world_id(&self) -> String {
        hex::encode(Sha256::digest(serde_json::to_vec(self).expect("genesis serialises")))
    }

    pub fn world(&self) -> World {
        let n = self.regions.len().max(1) as u32;
        let mut specs: Vec<CommunitySpec> = self
            .players
            .iter()
            .map(|p| (p.name.clone(), p.focus.clone()))
            .chain(self.npcs.iter().map(|b| (b.name.clone(), b.focus.clone())))
            .enumerate()
            .map(|(i, (name, focus))| CommunitySpec {
                name,
                focus,
                home: i as u32 % n,
            })
            .collect();
        specs.truncate(u32::MAX as usize);
        World::new(self.config.clone(), self.regions.clone(), specs)
    }

    pub fn is_npc(&self, id: CommunityId) -> bool {
        id as usize >= self.players.len()
    }

    /// Where a slot falls: `None` before the world starts.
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

    /// First slot after which day `day` can be folded (its reveal window is over).
    pub fn fold_slot(&self, day: u32) -> u64 {
        self.start_slot + (day as u64 + 1) * self.day_slots + self.reveal_slots
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Reveal window at the start of `day` (reveals for `day - 1`).
    Reveal { day: u32 },
    /// Order window of `day` (commits for `day`).
    Orders { day: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Sealed orders for `day`: ChaCha20-Poly1305 under a one-time key.
    Commit { day: u32, cipher: String, digest: String },
    /// The one-time key for `day`'s commit.
    Reveal { day: u32, key: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub author: CommunityId,
    pub body: Body,
    /// Hex Ed25519 signature over (world id, author, body).
    pub sig: String,
}

/// An entry as it appears in the log, with the slot that included it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logged {
    pub slot: u64,
    pub entry: Entry,
}

fn signing_bytes(world_id: &str, author: CommunityId, body: &Body) -> Vec<u8> {
    serde_json::to_vec(&(world_id, author, body)).expect("entry serialises")
}

pub fn sign(world_id: &str, author: CommunityId, body: Body, key: &SigningKey) -> Entry {
    let sig = key.sign(&signing_bytes(world_id, author, &body));
    Entry {
        author,
        body,
        sig: hex::encode(sig.to_bytes()),
    }
}

pub fn verify(g: &Genesis, world_id: &str, e: &Entry) -> bool {
    let Some(p) = g.players.get(e.author as usize) else {
        return false;
    };
    let Ok(vk_bytes) = hex::decode(&p.key) else {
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
        &signing_bytes(world_id, e.author, &e.body),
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

pub fn signing_key(secret: &[u8; 32]) -> SigningKey {
    SigningKey::from_bytes(secret)
}

pub fn public_key_hex(secret: &[u8; 32]) -> String {
    hex::encode(signing_key(secret).verifying_key().to_bytes())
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

/// The result of folding a log.
#[derive(Debug, Clone)]
pub struct Fold {
    pub world: World,
    /// Days fully resolved (0 = none yet).
    pub resolved: u32,
    pub reports: Vec<DayReport>,
    /// Entries ignored, with the reason (bad signature, wrong window, …).
    pub rejected: Vec<String>,
}

/// Morale lost by a player who committed orders but never revealed them.
pub const SILENT_MORALE: i64 = 60;

/// Fold the log up to `now_slot`. Deterministic: the same genesis, log and
/// slot give the same world on every client.
pub fn fold(g: &Genesis, log: &[Logged], now_slot: u64) -> Fold {
    let world_id = g.world_id();
    let mut rejected = Vec::new();
    // Latest valid commit and first valid reveal per (day, author).
    let mut commits: BTreeMap<(u32, CommunityId), (String, String)> = BTreeMap::new();
    let mut reveals: BTreeMap<(u32, CommunityId), String> = BTreeMap::new();

    for (i, l) in log.iter().enumerate() {
        let e = &l.entry;
        if !verify(g, &world_id, e) {
            rejected.push(format!("#{i}: bad signature or unknown author"));
            continue;
        }
        match (&e.body, g.phase(l.slot)) {
            (Body::Commit { day, cipher, digest }, Some(Phase::Orders { day: d })) if *day == d => {
                commits.insert((*day, e.author), (cipher.clone(), digest.clone()));
            }
            (Body::Reveal { day, key }, Some(Phase::Reveal { day: d })) if *day + 1 == d => {
                reveals.entry((*day, e.author)).or_insert_with(|| key.clone());
            }
            (body, phase) => rejected.push(format!("#{i}: {body:?} outside its window ({phase:?})")),
        }
    }

    let mut world = g.world();
    let mut reports = Vec::new();
    while world.outcome.is_none() && now_slot >= g.fold_slot(world.day) {
        let day = world.day;
        let mut orders: BTreeMap<CommunityId, Vec<Order>> = BTreeMap::new();
        let mut silent = Vec::new();
        for author in 0..g.players.len() as CommunityId {
            let Some((cipher, digest)) = commits.get(&(day, author)) else {
                continue;
            };
            match reveals.get(&(day, author)).and_then(|k| open_orders(cipher, digest, k)) {
                Some(o) => {
                    orders.insert(author, o);
                }
                None => silent.push(author),
            }
        }
        for (id, o) in bots::all_orders(&world, g.npc_raiders) {
            if g.is_npc(id) {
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
        reports.push(rep);
    }
    Fold {
        resolved: world.day,
        world,
        reports,
        rejected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct P {
        secret: [u8; 32],
    }

    fn setup(n: usize) -> (Genesis, Vec<P>) {
        let ps: Vec<P> = (0..n)
            .map(|i| P {
                secret: [i as u8 + 1; 32],
            })
            .collect();
        let g = Genesis {
            config: Config {
                seed: 4,
                max_days: 5,
                ..Config::default()
            },
            regions: vec!["North".into(), "South".into(), "East".into()],
            players: ps
                .iter()
                .enumerate()
                .map(|(i, p)| PlayerInfo {
                    name: format!("P{i}"),
                    focus: vec![Focus::Growers],
                    key: public_key_hex(&p.secret),
                })
                .collect(),
            npcs: vec![NpcInfo {
                name: "Bot".into(),
                focus: vec![Focus::Makers],
            }],
            npc_raiders: 0,
            start_slot: 100,
            day_slots: 20,
            reveal_slots: 5,
        };
        (g, ps)
    }

    fn commit(g: &Genesis, p: &P, author: u32, day: u32, orders: &[Order], key: &[u8; 32]) -> Entry {
        let (cipher, digest) = seal_orders(orders, key);
        sign(
            &g.world_id(),
            author,
            Body::Commit { day, cipher, digest },
            &signing_key(&p.secret),
        )
    }

    fn reveal(g: &Genesis, p: &P, author: u32, day: u32, key: &[u8; 32]) -> Entry {
        sign(
            &g.world_id(),
            author,
            Body::Reveal {
                day,
                key: hex::encode(key),
            },
            &signing_key(&p.secret),
        )
    }

    #[test]
    fn windows() {
        let (g, _) = setup(1);
        assert_eq!(g.phase(99), None);
        assert_eq!(g.phase(100), Some(Phase::Reveal { day: 0 }));
        assert_eq!(g.phase(105), Some(Phase::Orders { day: 0 }));
        assert_eq!(g.phase(120), Some(Phase::Reveal { day: 1 }));
        assert_eq!(g.fold_slot(0), 125);
    }

    #[test]
    fn commit_reveal_fold_matches_direct_engine() {
        let (g, ps) = setup(2);
        let k0 = [7u8; 32];
        let k1 = [8u8; 32];
        let o0 = vec![Order::Produce { turns: 4 }];
        let o1 = vec![Order::Recruit { region: 1, turns: 3 }];
        let log = vec![
            Logged {
                slot: 106,
                entry: commit(&g, &ps[0], 0, 0, &o0, &k0),
            },
            Logged {
                slot: 110,
                entry: commit(&g, &ps[1], 1, 0, &o1, &k1),
            },
            Logged {
                slot: 121,
                entry: reveal(&g, &ps[0], 0, 0, &k0),
            },
            Logged {
                slot: 122,
                entry: reveal(&g, &ps[1], 1, 0, &k1),
            },
        ];
        let f = fold(&g, &log, 125);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);
        assert_eq!(f.resolved, 1);

        // Same result as calling the engine directly with the same orders.
        let mut w = g.world();
        let mut orders = BTreeMap::from([(0, o0), (1, o1)]);
        for (id, o) in bots::all_orders(&w, 0) {
            if g.is_npc(id) {
                orders.insert(id, o);
            }
        }
        recalculate(&mut w, &orders);
        assert_eq!(hash_world(&w), hash_world(&f.world));

        // Not yet foldable one slot earlier.
        assert_eq!(fold(&g, &log, 124).resolved, 0);
    }

    #[test]
    fn late_commits_and_forgeries_are_rejected() {
        let (g, ps) = setup(2);
        let k = [9u8; 32];
        let orders = vec![Order::Produce { turns: 2 }];
        // Commit in the reveal window: too late for day 0, wrong window.
        let late = Logged {
            slot: 121,
            entry: commit(&g, &ps[0], 0, 0, &orders, &k),
        };
        // Player 1 signing as player 0.
        let mut forged = commit(&g, &ps[1], 0, 0, &orders, &k);
        forged.author = 0;
        let f = fold(
            &g,
            &[
                late,
                Logged {
                    slot: 107,
                    entry: forged,
                },
            ],
            125,
        );
        assert_eq!(f.rejected.len(), 2, "{:?}", f.rejected);
    }

    #[test]
    fn committing_without_revealing_costs_morale() {
        let (g, ps) = setup(1);
        let k = [3u8; 32];
        let log = vec![Logged {
            slot: 106,
            entry: commit(&g, &ps[0], 0, 0, &[Order::Produce { turns: 2 }], &k),
        }];
        let f = fold(&g, &log, 125);
        assert!(f.reports[0].events.iter().any(|e| e.contains("never revealed")));
        let honest = fold(&g, &[], 125);
        assert!(f.world.communities[&0].morale < honest.world.communities[&0].morale);
    }

    #[test]
    fn a_wrong_key_counts_as_silence() {
        let (g, ps) = setup(1);
        let log = vec![
            Logged {
                slot: 106,
                entry: commit(&g, &ps[0], 0, 0, &[Order::Produce { turns: 2 }], &[1u8; 32]),
            },
            Logged {
                slot: 121,
                entry: reveal(&g, &ps[0], 0, 0, &[2u8; 32]),
            },
        ];
        let f = fold(&g, &log, 125);
        assert!(f.reports[0].events.iter().any(|e| e.contains("never revealed")));
    }

    #[test]
    fn entries_from_another_world_do_not_verify() {
        let (g, ps) = setup(1);
        let mut other = g.clone();
        other.config.seed = 99;
        let e = commit(&other, &ps[0], 0, 0, &[], &[1u8; 32]);
        assert!(!verify(&g, &g.world_id(), &e));
    }

    #[test]
    fn a_whole_age_folds() {
        let (g, _) = setup(1);
        let end = g.fold_slot(g.config.max_days);
        let f = fold(&g, &[], end);
        assert!(f.world.outcome.is_some());
    }
}
