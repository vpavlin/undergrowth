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
/// rules-2 (ADR-0025): keepers, broken seals, distinct issue needs per region.
/// rules-3 (ADR-0026): per-age encryption keys, private groups, talk opened with the archive.
/// rules-4 (ADR-0032): grip cuts scale with communities per region and the age's length.
/// rules-5 (ADR-0034): commits may carry a drand-timelocked copy of the key (`tl`).
/// rules-6 (ADR-0037): the balance package — crackdowns, the Watch listens, player author seats.
/// rules-7 (ADR-0038): succession moves each setting by a bounded step; ending the chain needs
/// every author; the Concord's strength only adjusts itself.
/// rules-8 (ADR-0039): an age waits for `min_players`; votes count among the authors who voted.
/// rules-9 (ADR-0040): Concord seats — AI or human players run the houses with sealed plans.
/// rules-10 (ADR-0041): one shared crackdown a day, only on (nearly) free regions, costing
/// legitimacy; the Concord's seats vote after a Concord win.
/// rules-11 (ADR-0043): the Concord's states of emergency (blackout, devaluation, bank closure).
/// An age is published as rules-11 only when it turns them on; otherwise it stays rules-10.
/// rules-12 (ADR-0042): issue trees (an age may carry its issue catalogue; issues open by
/// dependencies, commons and tier gates; perks with upkeep; the Concord can dismantle).
/// rules-13: joins made before a day's order window opens enter that day (Config::join_until_orders).
/// rules-14 (ADR-0044): issue tree v3 — every issue moves a number: free time (+turns), home
/// production and food, faster progress, cheaper pledges (only trees with version ≥ 3).
/// rules-15 (ADR-0047): seals open from a posted drand beacon (`Beacon`, `AgeConfig::drand_chain`):
/// one entry per player per day; reveals optional.
pub const RULES_VERSION: &str = "rules-15";

/// Most keepers one commit may name.
pub const MAX_KEEPERS: usize = 5;

/// Highest rules level this client folds correctly.
pub const SUPPORTED_RULES: u32 = 15;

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
    /// Reveal services this age trusts (ADR-0031): always-on clients that reveal for players who
    /// choose them, like a keeper that isn't a player. Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reveal_services: Vec<RevealService>,
    /// Succession (ADR-0030): when this age ends, the next one follows from it deterministically.
    /// Omitted when absent (older ages).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub succession: Option<crate::succession::Succession>,
    /// rules-8: the age waits for this many players — if fewer have joined when it should start,
    /// the start moves on a day at a time until enough have (ADR-0039). 0 = starts on time.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub min_players: usize,
    /// How far the start has moved, worked out from the log (`settle`). Not part of the age's
    /// definition — not serialised, so it never changes the world id.
    #[serde(skip)]
    pub delay: u64,
    /// rules-9 (ADR-0040): Concord seats — the key that plays each house. A house without a seat
    /// (or whose seat doesn't reveal a plan) keeps the bot rules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub concord_seats: Vec<ConcordSeat>,
    /// rules-15 (ADR-0047): the drand chain seals are timelocked to. Set: the fold opens seals
    /// with `Beacon` entries itself (each checked against the chain's public key); reveals optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drand_chain: Option<DrandChain>,
}

/// rules-9: who plays a Concord house.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcordSeat {
    pub house: crate::model::House,
    pub key: String,
}

fn is_zero_usize(n: &usize) -> bool {
    *n == 0
}

/// A reveal service listed in an age (ADR-0031).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevealService {
    pub name: String,
    /// Hex Ed25519 key it signs its reveals with.
    pub key: String,
    /// Hex X25519 key players encrypt their copies to (fixed, not per age: the age config can't
    /// contain a key derived from its own hash).
    pub enc: String,
}

/// A reveal service's X25519 secret: fixed per identity (see [`RevealService::enc`]).
pub fn service_enc_key(identity: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"undergrowth-reveal-service-v1");
    h.update(identity);
    h.finalize().into()
}

impl AgeConfig {
    /// Numeric rules level: `None` (ages before the field existed) is 1.
    pub fn rules_level(&self) -> u32 {
        self.rules
            .as_deref()
            .and_then(|r| r.strip_prefix("rules-"))
            .and_then(|n| n.parse().ok())
            .unwrap_or(1)
    }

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
        let mut config = self.config.clone();
        if self.rules_level() >= 2 {
            config.distinct_needs = true;
        }
        World::new(config, self.regions.clone(), specs)
    }

    /// When day 1 actually begins: the published start, moved on while the age waits for
    /// players (rules-8).
    pub fn start(&self) -> u64 {
        self.start_slot + self.delay
    }

    /// rules-8: work out how far the start moves. The start stays at the published slot when
    /// `min_players` players (valid Joins, distinct keys) joined before it; otherwise it moves on
    /// one day at a time to the first day boundary that has them — or, while that is still in
    /// the future (`now`), to the next boundary to come. Deterministic: every client reading the
    /// same log agrees.
    pub fn settle(&mut self, log: &[Logged], now: u64) {
        self.delay = 0;
        if self.rules_level() < 8 || self.min_players == 0 || self.day_slots == 0 {
            return;
        }
        let wid = self.world_id();
        let mut joins: Vec<(u64, &str)> = Vec::new();
        for l in log.iter().filter(|l| !l.heard) {
            if matches!(&l.entry.body, Body::Join { name, focus, .. } if !name.trim().is_empty() && focus.len() <= 2)
                && !joins.iter().any(|(_, k)| *k == l.entry.key)
                && verify(&wid, &l.entry)
            {
                joins.push((l.slot, &l.entry.key));
            }
        }
        for k in 0..100_000u64 {
            let boundary = self.start_slot + k * self.day_slots;
            let joined = joins.iter().filter(|(slot, _)| *slot < boundary).count();
            if joined >= self.min_players || boundary > now {
                self.delay = k * self.day_slots;
                return;
            }
        }
    }

    /// Players joined so far, and whether the age is still waiting for more (rules-8).
    pub fn waiting_for_players(&self, now: u64) -> bool {
        self.rules_level() >= 8 && self.min_players > 0 && now < self.start() && self.delay > 0
    }

    /// Where a slot falls: `None` before the age starts.
    pub fn phase(&self, slot: u64) -> Option<Phase> {
        if slot < self.start() || self.day_slots == 0 {
            return None;
        }
        let since = slot - self.start();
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
        self.start() + day as u64 * self.day_slots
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

/// A keeper's copy of a commit's one-time key (ADR-0025).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeeperCopy {
    /// Hex Ed25519 key of the keeper.
    pub keeper: String,
    /// The one-time key, encrypted to the keeper (hex).
    pub copy: String,
}

// New fields are omitted when empty so that entries written by older clients
// re-encode byte for byte and keep verifying.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Register a community. Signed by the new player's key.
    Join {
        name: String,
        focus: Vec<Focus>,
        /// rules-2: hex X25519 key keepers' copies are encrypted with.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enc: Option<String>,
    },
    /// Sealed orders for `day`: ChaCha20-Poly1305 under a one-time key.
    Commit {
        day: u32,
        cipher: String,
        digest: String,
        /// rules-2: copies of the one-time key for the author's keepers.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keepers: Vec<KeeperCopy>,
        /// rules-5: the one-time key (hex), timelocked to the drand round at the start of the
        /// reveal window (armored tlock/age). Anyone can open it then and reveal (ADR-0034).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tl: Option<String>,
    },
    /// The one-time key for `day`'s commit — of the author, or of `owner`
    /// when a keeper reveals on their behalf (rules-2).
    Reveal {
        day: u32,
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
    },
    /// A public message (to everyone, or addressed to one key). Not part of the fold.
    Say { to: Option<String>, text: String },
    /// ADR-0030: an Accord author's vote on the next age's amendments, posted in the break
    /// after the age ends (key → value, see `succession::AMENDMENTS`). Not part of the fold.
    Vote { amend: BTreeMap<String, i64> },
    /// rules-2: a keeper's copy for `owner`'s commit of `day` did not open.
    Unopenable { owner: String, day: u32 },
    /// rules-2: a private message to one or more players (keys), readable only by
    /// them and the sender until the age ends (ADR-0026). Not part of the fold.
    Whisper {
        to: Vec<String>,
        cipher: String,
        wraps: Vec<String>,
    },
    /// A day bundle on Logos Storage (ADR-0028): `cid` holds day `day`'s entries, and the
    /// world's state root after it is `root`. Not part of the fold.
    Bundle {
        day: u32,
        cid: String,
        root: String,
        /// The CIDs of days 0..day-1, so one announcement is enough to catch up.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        earlier: Vec<String>,
    },
    /// rules-2: a player's enc secret for this age, published when the age ends —
    /// it opens their private talk with the archive (ADR-0016, ADR-0026).
    Disclose { enc: String },
    /// rules-15 (ADR-0047): the drand signature for `round` (hex). With it the fold opens every
    /// seal timelocked to that round — no reveals needed. Anyone may post it; a wrong signature
    /// simply opens nothing (it is the round's IBE key), so the fold tries each poster's once.
    Beacon { round: u64, sig: String },
    /// Where the age config is stored (a Logos Storage CID). Clients that know only the world id
    /// fetch it and accept it only if sha256(age.json) == world id. Not part of the fold.
    AgeRef { cid: String },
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
    /// Heard over gossip only (not in the shared log): shown, never counted by rules that need
    /// every client to agree (it carries this client's arrival time).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heard: bool,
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

// ------------------------------------------------------- encryption keys

/// A player's X25519 secret for one age, derived from their identity secret and
/// the world id. Per age, so disclosing it when the age ends (opening its private
/// talk with the archive) reveals nothing about other ages.
pub fn enc_key(identity: &[u8; 32], world_id: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"undergrowth-enc-v2");
    h.update(world_id.as_bytes());
    h.update(identity);
    h.finalize().into()
}

/// Hex X25519 public key of an enc secret (published in the player's `Join`).
pub fn enc_public_hex(enc: &[u8; 32]) -> String {
    let s = x25519_dalek::StaticSecret::from(*enc);
    hex::encode(x25519_dalek::PublicKey::from(&s).as_bytes())
}

fn dh(my_enc: &[u8; 32], their_enc_hex: &str) -> Option<[u8; 32]> {
    let pk = <[u8; 32]>::try_from(hex::decode(their_enc_hex).ok()?.as_slice()).ok()?;
    let shared = x25519_dalek::StaticSecret::from(*my_enc).diffie_hellman(&x25519_dalek::PublicKey::from(pk));
    shared.was_contributory().then(|| *shared.as_bytes())
}

/// A key bound to (label, shared secret, ciphertext, the two parties): unique per
/// ciphertext, which makes a fixed nonce safe for what it protects.
fn bound_key(label: &[u8], shared: &[u8; 32], cipher: &str, a: &str, b: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(label);
    h.update(shared);
    h.update(Sha256::digest(cipher.as_bytes()));
    h.update(a.as_bytes());
    h.update(b.as_bytes());
    h.finalize().into()
}

fn lock32(key: &[u8; 32], secret: &[u8; 32]) -> Option<String> {
    let c = ChaCha20Poly1305::new(key.into())
        .encrypt(Nonce::from_slice(&[0u8; 12]), secret.as_slice())
        .ok()?;
    Some(hex::encode(c))
}

fn unlock32(key: &[u8; 32], hex_c: &str) -> Option<[u8; 32]> {
    let plain = ChaCha20Poly1305::new(key.into())
        .decrypt(Nonce::from_slice(&[0u8; 12]), hex::decode(hex_c).ok()?.as_slice())
        .ok()?;
    <[u8; 32]>::try_from(plain.as_slice()).ok()
}

// ------------------------------------------------------------ keeper crypto

/// The owner encrypts their one-time key for a keeper (whose `enc` key is known
/// from the keeper's Join).
pub fn keeper_copy(
    owner_enc: &[u8; 32],
    owner: &str,
    keeper: &str,
    keeper_enc: &str,
    cipher: &str,
    one_time: &[u8; 32],
) -> Option<KeeperCopy> {
    let k = bound_key(
        b"undergrowth-keeper-v2",
        &dh(owner_enc, keeper_enc)?,
        cipher,
        owner,
        keeper,
    );
    Some(KeeperCopy {
        keeper: keeper.to_string(),
        copy: lock32(&k, one_time)?,
    })
}

/// A keeper (`me`) opens their copy of `owner`'s one-time key (hex), if it opens.
pub fn open_keeper_copy(
    my_enc: &[u8; 32],
    me: &str,
    owner: &str,
    owner_enc: &str,
    cipher: &str,
    copy: &str,
) -> Option<String> {
    let k = bound_key(b"undergrowth-keeper-v2", &dh(my_enc, owner_enc)?, cipher, owner, me);
    unlock32(&k, copy).map(hex::encode)
}

// ------------------------------------------------------- private messages

/// Most recipients of one private message (a group).
pub const MAX_GROUP: usize = 12;

/// Encrypt a private message from `me` to `members` (key, enc): the text under a
/// fresh message key, and that key wrapped for each member and, last, for the
/// sender. Returns (cipher hex = nonce ‖ ciphertext, wraps).
pub fn seal_message(
    my_enc: &[u8; 32],
    me: &str,
    my_enc_pub: &str,
    members: &[(String, String)],
    text: &str,
) -> Option<(String, Vec<String>)> {
    let msg_key = random_secret();
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).ok()?;
    let c = ChaCha20Poly1305::new((&msg_key).into())
        .encrypt(Nonce::from_slice(&nonce), text.as_bytes())
        .ok()?;
    let cipher = hex::encode([nonce.as_slice(), &c].concat());
    let mut wraps = Vec::with_capacity(members.len() + 1);
    for (key, enc) in members
        .iter()
        .map(|(k, e)| (k.as_str(), e.as_str()))
        .chain([(me, my_enc_pub)])
    {
        let k = bound_key(b"undergrowth-wrap-v1", &dh(my_enc, enc)?, &cipher, me, key);
        wraps.push(lock32(&k, &msg_key)?);
    }
    Some((cipher, wraps))
}

/// Open a private message as player `as_key` (a member or the sender), with that
/// player's enc secret — our own, or one disclosed when the age ended.
pub fn open_message(
    as_enc: &[u8; 32],
    as_key: &str,
    from: &str,
    from_enc: &str,
    to: &[String],
    cipher: &str,
    wraps: &[String],
) -> Option<String> {
    let i = if as_key == from {
        to.len()
    } else {
        to.iter().position(|k| k == as_key)?
    };
    let k = bound_key(b"undergrowth-wrap-v1", &dh(as_enc, from_enc)?, cipher, from, as_key);
    let msg_key = unlock32(&k, wraps.get(i)?)?;
    let bytes = hex::decode(cipher).ok()?;
    if bytes.len() < 12 {
        return None;
    }
    let plain = ChaCha20Poly1305::new((&msg_key).into())
        .decrypt(Nonce::from_slice(&bytes[..12]), &bytes[12..])
        .ok()?;
    String::from_utf8(plain).ok()
}

/// Upper bound on a whisper's ciphertext (hex), so nobody floods the log.
pub const MAX_WHISPER_HEX: usize = 2 * (12 + 16 + 4 * MAX_SAY);

/// A public message from the log.
#[derive(Debug, Clone, Serialize)]
pub struct Said {
    pub slot: u64,
    pub from: Option<CommunityId>,
    pub from_key: String,
    pub to: Option<String>,
    pub text: String,
    /// rules-2 private message: recipients, ciphertext and key wraps (text is empty).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cipher: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wraps: Vec<String>,
}

/// An announced day bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleNote {
    pub day: u32,
    pub cid: String,
    pub root: String,
    pub by: String,
}

// ------------------------------------------------------------ day bundles

/// The file a day bundle is stored under — fixed, so every client's upload of the same
/// bytes yields the same CID (the manifest includes the file name).
pub fn bundle_name(age: &AgeConfig, day: u32) -> String {
    format!("undergrowth-{}-day-{day}.json", &age.world_id()[..16])
}

/// The log entries that belong to day `day`'s bundle: stamped after the previous day's
/// fold slot, up to (excluding) this day's.
fn in_day(age: &AgeConfig, day: u32, slot: u64) -> bool {
    let from = if day == 0 { 0 } else { age.fold_slot(day - 1) };
    slot >= from && slot < age.fold_slot(day)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayBundle {
    pub world_id: String,
    pub day: u32,
    /// State root after folding up to and including this day.
    pub root: String,
    pub entries: Vec<Logged>,
}

/// Build day `day`'s bundle from the hub log. Entries keep the hub's order (the fold depends
/// on it — e.g. joins in the same second), which every client reading the hub sees alike, so
/// the bytes are identical on every client.
pub fn day_bundle(age: &AgeConfig, hub_log: &[Logged], day: u32, root: &str) -> Vec<u8> {
    let mut seen = std::collections::BTreeSet::new();
    let entries: Vec<Logged> = hub_log
        .iter()
        .filter(|l| in_day(age, day, l.slot))
        .filter(|l| !matches!(l.entry.body, Body::Bundle { .. }))
        .filter(|l| seen.insert(l.entry.sig.clone()))
        .cloned()
        .collect();
    let b = DayBundle {
        world_id: age.world_id(),
        day,
        root: root.to_string(),
        entries,
    };
    serde_json::to_vec(&b).expect("bundle serialises")
}

/// Read a bundle: right world and day, every entry signed and in the day's span.
pub fn read_bundle(age: &AgeConfig, day: u32, bytes: &[u8]) -> Result<DayBundle, String> {
    let b: DayBundle = serde_json::from_slice(bytes).map_err(|e| format!("not a day bundle: {e}"))?;
    let wid = age.world_id();
    if b.world_id != wid || b.day != day {
        return Err("bundle is for another world or day".into());
    }
    if let Some(bad) = b
        .entries
        .iter()
        .find(|l| !verify(&wid, &l.entry) || !in_day(age, day, l.slot))
    {
        return Err(format!(
            "bundle has a bad entry from {}",
            &bad.entry.key[..12.min(bad.entry.key.len())]
        ));
    }
    Ok(b)
}

/// The notes one announcement makes: its day (with root) and each earlier day it lists
/// (root unknown — checked by folding once the chain is complete).
pub fn bundle_notes(day: u32, cid: &str, root: &str, earlier: &[String], by: &str) -> Vec<BundleNote> {
    let mut v: Vec<BundleNote> = earlier
        .iter()
        .enumerate()
        .map(|(d, c)| BundleNote {
            day: d as u32,
            cid: c.clone(),
            root: String::new(),
            by: by.to_string(),
        })
        .collect();
    v.push(BundleNote {
        day,
        cid: cid.to_string(),
        root: root.to_string(),
        by: by.to_string(),
    });
    v
}

/// For each day, the CID announced by the most distinct players (ties: smallest CID).
pub fn best_bundles(notes: &[BundleNote]) -> BTreeMap<u32, (String, String)> {
    let mut votes: BTreeMap<(u32, String, String), std::collections::BTreeSet<&str>> = BTreeMap::new();
    let mut roots: BTreeMap<(u32, String), String> = BTreeMap::new();
    for n in notes {
        if !n.root.is_empty() {
            roots.entry((n.day, n.cid.clone())).or_insert(n.root.clone());
        }
    }
    for n in notes {
        let root = roots.get(&(n.day, n.cid.clone())).cloned().unwrap_or_default();
        votes.entry((n.day, n.cid.clone(), root)).or_default().insert(&n.by);
    }
    let mut best: BTreeMap<u32, ((String, String), usize)> = BTreeMap::new();
    for ((day, cid, root), who) in votes {
        let e = best.entry(day).or_insert(((cid.clone(), root.clone()), 0));
        if who.len() > e.1 {
            *e = ((cid, root), who.len());
        }
    }
    best.into_iter().map(|(d, (cr, _))| (d, cr)).collect()
}

/// The result of folding a log.
#[derive(Debug, Clone)]
pub struct Fold {
    pub world: World,
    /// Registered players: key → community id.
    pub players: BTreeMap<String, CommunityId>,
    /// Keys whose Join is waiting for the next day boundary.
    pub joining: Vec<String>,
    /// The names in those Joins (for talk from players still waiting to enter).
    pub join_names: BTreeMap<String, String>,
    pub reports: Vec<DayReport>,
    pub said: Vec<Said>,
    /// rules-2: X25519 keys from Joins (player key → enc key).
    pub encs: BTreeMap<String, String>,
    /// rules-2: enc secrets disclosed when the age ended (player key → secret).
    pub disclosed: BTreeMap<String, [u8; 32]>,
    /// Day bundles announced on Logos Storage (ADR-0028).
    pub bundles: Vec<BundleNote>,
    /// Entries ignored, with the reason (bad signature, wrong window, …).
    pub rejected: Vec<String>,
    /// ADR-0030 votes: (slot, key, amendments), in log order.
    pub votes: Vec<(u64, String, BTreeMap<String, i64>)>,
}

/// A Join waiting to be admitted: (slot, key, name, focus).
type PendingJoin = (u64, String, String, Vec<Focus>);

/// Morale lost by a player who committed orders but never revealed them.
pub const SILENT_MORALE: i64 = 60;
pub const MAX_SAY: usize = 500;

/// A commit as kept by the fold.
struct Sealed {
    cipher: String,
    digest: String,
    keepers: Vec<String>,
    tl: Option<String>,
}

/// rules-15: a drand chain (bls-unchained-g1-rfc9380, e.g. quicknet): its hash and public key (hex).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrandChain {
    pub hash: String,
    pub public_key: String,
}

impl DrandChain {
    pub fn quicknet() -> Self {
        DrandChain {
            hash: "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971".into(),
            public_key: "83cf0f2896adee7eb8b5f01fcad3912212c437e0073e911fb90022d3e760183c8c4b450b6a0a6c3ac6a5776a2d1064510d1fec758c921cc22b0e17e63aaf4bcb5ed66304de9cf809bd274ca73bab4af5a6e9c76a4bc09e76eae8991ef5ece45a".into(),
        }
    }
    /// Is `sig_hex` this chain's signature for `round`? (A wrong one must never reach tlock:
    /// it panics on a bad key instead of failing.)
    pub fn verifies(&self, round: u64, sig_hex: &str) -> bool {
        use drand_verify::{G2PubkeyRfc, Pubkey};
        let (Ok(pk), Ok(sig)) = (hex::decode(&self.public_key), hex::decode(sig_hex)) else { return false };
        let Ok(pk) = <[u8; 96]>::try_from(pk.as_slice()) else { return false };
        let Ok(pk) = G2PubkeyRfc::from_fixed(pk) else { return false };
        pk.verify(round, b"", &sig).unwrap_or(false)
    }
}

/// The round a timelocked key is sealed to (from its tlock/age header).
pub fn tl_round(tl: &str) -> Option<u64> {
    tlock_age::decrypt_header(tl.as_bytes()).ok().map(|h| h.round())
}

/// Open a timelocked key with a round's signature (both hex chain hash and signature).
pub fn tl_open(tl: &str, chain_hex: &str, sig_hex: &str) -> Option<String> {
    let mut out = Vec::new();
    tlock_age::decrypt(&mut out, tl.as_bytes(), &hex::decode(chain_hex).ok()?, &hex::decode(sig_hex).ok()?).ok()?;
    Some(String::from_utf8(out).ok()?.trim().to_string())
}

/// For tools that replay a log: `key`'s orders for `day` (its last seal), opened by a reveal or,
/// in rules-15 ages, by a verified beacon. Not used by the fold (which has its own bookkeeping).
pub fn opened_orders(age: &AgeConfig, log: &[Logged], key: &str, day: u32) -> Option<Vec<Order>> {
    let (cipher, digest, tl) = log.iter().rev().find_map(|l| match &l.entry.body {
        Body::Commit { day: d, cipher, digest, tl, .. } if *d == day && l.entry.key == key => Some((cipher.clone(), digest.clone(), tl.clone())),
        _ => None,
    })?;
    let reveals: Vec<String> = log
        .iter()
        .filter_map(|l| match &l.entry.body {
            Body::Reveal { day: d, key: k, owner } if *d == day && owner.as_deref().unwrap_or(&l.entry.key) == key => Some(k.clone()),
            _ => None,
        })
        .collect();
    let mut beacons: BTreeMap<u64, Vec<(String, String, u64)>> = BTreeMap::new();
    if let Some(c) = age.drand_chain.as_ref() {
        for l in log {
            if let Body::Beacon { round, sig } = &l.entry.body {
                if beacons.get(round).is_none() && c.verifies(*round, sig) {
                    beacons.insert(*round, vec![(l.entry.key.clone(), sig.clone(), l.slot)]);
                }
            }
        }
    }
    open_sealed(&Sealed { cipher, digest, keepers: Vec::new(), tl }, &reveals, &beacons, age.drand_chain.as_ref(), age.fold_slot(day))
}

/// A seal's orders: from a posted reveal, else (rules-15) from the round's beacons.
fn open_sealed(
    sealed: &Sealed,
    candidates: &[String],
    beacons: &BTreeMap<u64, Vec<(String, String, u64)>>,
    chain: Option<&DrandChain>,
    deadline: u64,
) -> Option<Vec<Order>> {
    if let Some(o) = candidates.iter().find_map(|k| open_orders(&sealed.cipher, &sealed.digest, k)) {
        return Some(o);
    }
    let (Some(chain), Some(tl)) = (chain, sealed.tl.as_deref()) else { return None };
    let round = tl_round(tl)?;
    // Only a beacon that was in the log by the day's deadline (the end of its reveal window)
    // counts: a late one must not change a day every client has already folded.
    beacons.get(&round)?.iter().filter(|(_, _, slot)| *slot < deadline).find_map(|(_, sig, _)| {
        let key = tl_open(tl, &chain.hash, sig)?;
        open_orders(&sealed.cipher, &sealed.digest, &key)
    })
}

/// Fold the log up to `now_slot`. Deterministic: the same age config, log and
/// slot give the same world on every client.
pub fn fold(age: &AgeConfig, log: &[Logged], now_slot: u64) -> Fold {
    // rules-8: the start may have moved while the age waited for players.
    let mut settled = age.clone();
    settled.settle(log, now_slot);
    let age = &settled;
    let world_id = age.world_id();
    let keepers_on = age.rules_level() >= 2;
    let mut rejected = Vec::new();
    let mut joins: Vec<PendingJoin> = Vec::new();
    let mut encs: BTreeMap<String, String> = BTreeMap::new();
    if keepers_on {
        for svc in &age.reveal_services {
            encs.insert(svc.key.clone(), svc.enc.clone());
        }
    }
    let mut commits: BTreeMap<(u32, String), Sealed> = BTreeMap::new();
    // Candidate keys per (day, owner), in log order. rules-1 only tries the first.
    let mut reveals: BTreeMap<(u32, String), Vec<String>> = BTreeMap::new();
    // (day, owner, keeper) for each Unopenable.
    let mut unopenable: std::collections::BTreeSet<(u32, String, String)> = Default::default();
    // (day, key): the key posted a valid entry in the reveal window after `day`.
    let mut active: std::collections::BTreeSet<(u32, String)> = Default::default();
    let mut says = Vec::new();
    // rules-6: public messages in the shared log (not gossip-only), for "the Watch listens".
    let mut public_talk: Vec<(u64, String)> = Vec::new();
    let mut disclosures: Vec<(String, String)> = Vec::new();
    let mut bundles: Vec<BundleNote> = Vec::new();
    let mut votes: Vec<(u64, String, BTreeMap<String, i64>)> = Vec::new();
    // rules-15: drand signatures per round, one per poster (first wins), at most MAX_BEACONS_PER_ROUND.
    let mut beacons: BTreeMap<u64, Vec<(String, String, u64)>> = BTreeMap::new();
    let chain = age.drand_chain.as_ref();

    for (i, l) in log.iter().enumerate() {
        let e = &l.entry;
        if !verify(&world_id, e) {
            rejected.push(format!("#{i}: bad signature"));
            continue;
        }
        if l.slot > now_slot {
            continue; // not yet visible at this point in time
        }
        if !keepers_on && uses_rules_2(&e.body) {
            rejected.push(format!("#{i}: {} uses rules-2 fields in a rules-1 age", kind(&e.body)));
            continue;
        }
        let phase = age.phase(l.slot);
        let accepted = match (&e.body, phase) {
            (Body::Join { name, focus, enc }, _) if l.slot < age.end_slot() => {
                if !joins.iter().any(|(_, k, _, _)| *k == e.key) && !name.trim().is_empty() && focus.len() <= 2 {
                    joins.push((l.slot, e.key.clone(), name.trim().to_string(), focus.clone()));
                    if let Some(enc) = enc {
                        encs.insert(e.key.clone(), enc.clone());
                    }
                }
                true
            }
            (Body::Commit { day, keepers, .. }, Some(Phase::Orders { day: d }))
                if *day == d && !valid_keepers(&e.key, keepers) =>
            {
                rejected.push(format!("#{i}: Commit names bad keepers"));
                false
            }
            (
                Body::Commit {
                    day,
                    cipher,
                    digest,
                    keepers,
                    tl,
                },
                Some(Phase::Orders { day: d }),
            ) if *day == d => {
                let sealed = Sealed {
                    cipher: cipher.clone(),
                    digest: digest.clone(),
                    keepers: keepers.iter().map(|k| k.keeper.clone()).collect(),
                    tl: tl.clone(),
                };
                commits.insert((*day, e.key.clone()), sealed);
                true
            }
            (Body::Reveal { day, key, owner }, Some(Phase::Reveal { day: d })) if *day + 1 == d => {
                let owner = owner.clone().unwrap_or_else(|| e.key.clone());
                reveals.entry((*day, owner)).or_default().push(key.clone());
                true
            }
            (Body::Unopenable { owner, day }, Some(Phase::Reveal { day: d })) if *day + 1 == d && *owner != e.key => {
                unopenable.insert((*day, owner.clone(), e.key.clone()));
                true
            }
            (Body::Say { to, text }, _) => {
                if to.is_none() && !l.heard {
                    public_talk.push((l.slot, e.key.clone()));
                }
                says.push((
                    l.slot,
                    e.key.clone(),
                    to.clone(),
                    text.chars().take(MAX_SAY).collect(),
                    None,
                    Vec::new(),
                    Vec::new(),
                ));
                true
            }
            (Body::Whisper { to, cipher, wraps }, _)
                if cipher.len() <= MAX_WHISPER_HEX
                    && !to.is_empty()
                    && to.len() <= MAX_GROUP
                    && wraps.len() == to.len() + 1
                    && !to.contains(&e.key) =>
            {
                says.push((
                    l.slot,
                    e.key.clone(),
                    None,
                    String::new(),
                    Some(cipher.clone()),
                    to.clone(),
                    wraps.clone(),
                ));
                true
            }
            (
                Body::Bundle {
                    day,
                    cid,
                    root,
                    earlier,
                },
                _,
            ) if cid.len() <= 200 && root.len() == 64 && earlier.len() <= *day as usize => {
                bundles.extend(bundle_notes(*day, cid, root, earlier, &e.key));
                true
            }
            (Body::Beacon { round, sig }, _) if sig.len() <= 256 && chain.is_some_and(|c| c.verifies(*round, sig)) => {
                // Verified against the chain's key, so one per round is enough.
                let v = beacons.entry(*round).or_default();
                if v.is_empty() {
                    v.push((e.key.clone(), sig.clone(), l.slot));
                }
                true
            }
            (Body::AgeRef { cid }, _) if cid.len() <= 200 => true,
            (Body::Disclose { enc }, _) => {
                disclosures.push((e.key.clone(), enc.clone()));
                true
            }
            (Body::Vote { amend }, _) if amend.len() <= 16 => {
                votes.push((l.slot, e.key.clone(), amend.clone()));
                true
            }
            (body, phase) => {
                rejected.push(format!("#{i}: {} outside its window ({phase:?})", kind(body)));
                false
            }
        };
        if let (true, Some(Phase::Reveal { day: r })) = (accepted, phase) {
            if r > 0 {
                active.insert((r - 1, e.key.clone()));
            }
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
    // rules-13: joins count until the day's order window opens (the reveal window that begins
    // each period still admits them for that day); before, only until the period began.
    let grace = if age.config.join_until_orders { age.reveal_slots } else { 0 };
    // Joins before the age starts are there from day 1.
    admit(&mut world, &mut players, age.day_start(0) + grace, &mut pending_joins);

    let mut reports = Vec::new();
    while world.outcome.is_none() && now_slot >= age.fold_slot(world.day) {
        let day = world.day;
        let mut orders: BTreeMap<CommunityId, Vec<Order>> = BTreeMap::new();
        let mut silent = Vec::new();
        let mut seal_events = Vec::new();
        for (key, &id) in &players {
            let Some(sealed) = commits.get(&(day, key.clone())) else {
                continue;
            };
            let candidates = reveals.get(&(day, key.clone()));
            let tried = candidates.map(|c| if keepers_on { &c[..] } else { &c[..c.len().min(1)] });
            match open_sealed(sealed, tried.unwrap_or_default(), &beacons, chain, age.fold_slot(day)) {
                Some(o) => {
                    orders.insert(id, o);
                }
                None if keepers_on && !sealed.keepers.is_empty() => {
                    let breakers = broken_seals(
                        &mut world,
                        &players,
                        day,
                        key,
                        sealed,
                        &unopenable,
                        &active,
                        &age.reveal_services,
                        &mut seal_events,
                    );
                    if !breakers {
                        silent.push(id);
                    }
                }
                None => silent.push(id),
            }
        }
        // rules-9: the Concord seats' revealed plans for their houses.
        world.house_plans.clear();
        if age.rules_level() >= 9 {
            for seat in &age.concord_seats {
                let Some(sealed) = commits.get(&(day, seat.key.clone())) else { continue };
                let candidates = reveals.get(&(day, seat.key.clone())).cloned().unwrap_or_default();
                let Some(o) = open_sealed(sealed, &candidates, &beacons, chain, age.fold_slot(day)) else { continue };
                for order in o {
                    if let Order::HousePlan { house, watch, crackdown, emergency, dismantle } = order {
                        if house == seat.house {
                            world.house_plans.insert(house, crate::model::HousePlan { watch: watch.into_iter().take(64).collect(), crackdown, emergency, dismantle });
                        }
                    }
                }
            }
        }
        let player_ids: Vec<CommunityId> = players.values().copied().collect();
        // rules-6: the world knows its players (reserved Accord author seats).
        if world.config.player_author_seats > 0 {
            world.players = player_ids.clone();
        }
        // rules-6, "the Watch listens": public messages in the log during this day raise the
        // speaker's exposure (private and group messages don't).
        if world.config.talk_exposure > 0 {
            let cap = if world.config.talk_exposure_cap > 0 { world.config.talk_exposure_cap } else { 3 };
            let (from, until) = (age.day_start(day), age.day_start(day + 1));
            let mut heard: BTreeMap<CommunityId, i64> = BTreeMap::new();
            for (slot, key) in public_talk.iter().filter(|(slot, _)| *slot >= from && *slot < until) {
                let _ = slot;
                if let Some(&id) = players.get(key) {
                    *heard.entry(id).or_insert(0) += 1;
                }
            }
            for (id, n) in heard {
                if let Some(c) = world.communities.get_mut(&id) {
                    c.exposure = (c.exposure + n.min(cap) * world.config.talk_exposure).min(1000);
                }
            }
        }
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
        world.house_plans.clear();
        rep.events.extend(seal_events);
        for id in silent {
            rep.events.push(format!(
                "{} committed orders but never revealed them.",
                world.communities[&id].name
            ));
        }
        // Joins made during this day enter before the next one.
        let before = players.len();
        admit(&mut world, &mut players, age.day_start(day + 1) + grace, &mut pending_joins);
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
    let pending: Vec<(u64, String, String, Vec<Focus>)> = pending_joins.collect();
    let join_names: BTreeMap<String, String> = pending.iter().map(|(_, k, n, _)| (k.clone(), n.clone())).collect();
    let joining = pending.into_iter().map(|(_, k, _, _)| k).collect();
    // Talk heard over gossip comes after the log; show it in time order.
    says.sort_by_key(|s| s.0);
    let said = says
        .into_iter()
        .map(|(slot, key, to, text, cipher, group, wraps)| Said {
            slot,
            from: players.get(&key).copied(),
            from_key: key,
            to,
            text,
            cipher,
            group,
            wraps,
        })
        .collect();
    Fold {
        world,
        players,
        joining,
        join_names,
        reports,
        said,
        bundles,
        disclosed: disclosures
            .into_iter()
            .filter_map(|(k, enc)| {
                let secret = <[u8; 32]>::try_from(hex::decode(&enc).ok()?.as_slice()).ok()?;
                (encs.get(&k) == Some(&enc_public_hex(&secret))).then_some((k, secret))
            })
            .collect(),
        encs,
        rejected,
        votes,
    }
}

/// Entries that only exist under rules-2.
fn uses_rules_2(b: &Body) -> bool {
    match b {
        Body::Join { enc, .. } => enc.is_some(),
        Body::Commit { keepers, .. } => !keepers.is_empty(),
        Body::Reveal { owner, .. } => owner.is_some(),
        Body::Unopenable { .. } => true,
        Body::Say { .. } => false,
        Body::Whisper { .. } | Body::Disclose { .. } => true,
        Body::Bundle { .. } => false,
        Body::Vote { .. } => false,
        Body::Beacon { .. } | Body::AgeRef { .. } => false,
    }
}

fn valid_keepers(author: &str, keepers: &[KeeperCopy]) -> bool {
    keepers.len() <= MAX_KEEPERS
        && keepers
            .iter()
            .enumerate()
            .all(|(i, k)| k.keeper != author && !keepers[..i].iter().any(|o| o.keeper == k.keeper))
}

/// A commit with keepers was never opened. Keepers who were active in the
/// reveal window and did not report their copy as unopenable broke the seal
/// (ADR-0025). Returns true if anyone broke it — then the owner is the victim
/// and is spared the silent penalty.
#[allow(clippy::too_many_arguments)]
fn broken_seals(
    world: &mut World,
    players: &BTreeMap<String, CommunityId>,
    day: u32,
    owner_key: &str,
    sealed: &Sealed,
    unopenable: &std::collections::BTreeSet<(u32, String, String)>,
    active: &std::collections::BTreeSet<(u32, String)>,
    services: &[RevealService],
    ev: &mut Vec<String>,
) -> bool {
    let owner = players[owner_key];
    let oname = world.communities[&owner].name.clone();
    let mut any_broke = false;
    let mut any_kept = false;
    for k in &sealed.keepers {
        let Some(&kid) = players.get(k) else {
            if let Some(svc) = services.iter().find(|s| s.key == *k) {
                ev.push(format!(
                    "The reveal service {} did not reveal {oname}'s seal.",
                    svc.name
                ));
            }
            continue;
        };
        if unopenable.contains(&(day, owner_key.to_string(), k.clone())) {
            any_kept = true;
            ev.push(format!(
                "{} could not open the key {oname} gave them — {oname}'s seal was bad.",
                world.communities[&kid].name
            ));
            continue;
        }
        if !active.contains(&(day, k.clone())) || world.communities[&kid].shattered {
            continue;
        }
        any_broke = true;
        let kname = world.communities[&kid].name.clone();
        ev.push(format!(
            "{kname} held {oname}'s key, was there when it mattered, and never revealed it. The seal is broken."
        ));
        match world.pacts.iter().position(|p| p.binds(kid, owner)) {
            Some(i) => crate::recalc::break_pact(world, i, kid, ev),
            None => {
                let c = world.communities.get_mut(&kid).unwrap();
                c.res.trust -= c.res.trust / 4;
                c.betrayals += 1;
            }
        }
    }
    if !any_broke && !any_kept {
        ev.push(format!("Nobody kept {oname}'s seal."));
    }
    any_broke
}

fn kind(b: &Body) -> &'static str {
    match b {
        Body::Join { .. } => "Join",
        Body::Commit { .. } => "Commit",
        Body::Reveal { .. } => "Reveal",
        Body::Say { .. } => "Say",
        Body::Unopenable { .. } => "Unopenable",
        Body::Whisper { .. } => "Whisper",
        Body::Disclose { .. } => "Disclose",
        Body::Bundle { .. } => "Bundle",
        Body::Vote { .. } => "Vote",
        Body::Beacon { .. } => "Beacon",
        Body::AgeRef { .. } => "AgeRef",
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
            reveal_services: vec![],
            succession: None,
            min_players: 0,
            delay: 0,
            concord_seats: vec![],
            drand_chain: None,
        }
    }

    fn join(a: &AgeConfig, s: &[u8; 32], name: &str, slot: u64) -> Logged {
        Logged { heard: false,
            slot,
            entry: sign(
                &a.world_id(),
                Body::Join {
                    name: name.into(),
                    focus: vec![Focus::Growers],
                    enc: (a.rules_level() >= 2).then(|| enc_public_hex(&enc_key(s, &a.world_id()))),
                },
                s,
            ),
        }
    }

    fn commit(a: &AgeConfig, s: &[u8; 32], day: u32, orders: &[Order], key: &[u8; 32], slot: u64) -> Logged {
        let (cipher, digest) = seal_orders(orders, key);
        Logged { heard: false,
            slot,
            entry: sign(
                &a.world_id(),
                Body::Commit {
                    day,
                    cipher,
                    digest,
                    keepers: vec![],
                    tl: None,
                },
                s,
            ),
        }
    }

    fn reveal(a: &AgeConfig, s: &[u8; 32], day: u32, key: &[u8; 32], slot: u64) -> Logged {
        Logged { heard: false,
            slot,
            entry: sign(
                &a.world_id(),
                Body::Reveal {
                    day,
                    key: hex::encode(key),
                    owner: None,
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
    fn rules_13_a_join_in_the_reveal_window_enters_that_day() {
        // Period 1 is [120, 140): reveal of day 0 until 125, then day 1's orders.
        let old = age();
        let log = vec![join(&old, &A, "Alpha", 50), join(&old, &B, "Revealer", 122)];
        assert!(fold(&old, &log, 126).joining.contains(&public_key_hex(&B)), "before rules-13: waits a whole day");
        let mut new = age();
        new.config.join_until_orders = true;
        let log = vec![join(&new, &A, "Alpha", 50), join(&new, &B, "Revealer", 122)];
        let f = fold(&new, &log, 126);
        assert!(f.players.contains_key(&public_key_hex(&B)), "rules-13: in for day 1's orders");
        assert!(f.joining.is_empty());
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
            Logged { heard: false,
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

    // ------------------------------------------------------------ rules-2

    fn age2() -> AgeConfig {
        AgeConfig {
            rules: Some("rules-2".into()),
            ..age()
        }
    }

    fn entry(a: &AgeConfig, s: &[u8; 32], body: Body, slot: u64) -> Logged {
        Logged { heard: false,
            slot,
            entry: sign(&a.world_id(), body, s),
        }
    }

    const K: [u8; 32] = [5; 32]; // keeper

    fn ek(s: &[u8; 32], a: &AgeConfig) -> [u8; 32] {
        enc_key(s, &a.world_id())
    }
    fn ep(s: &[u8; 32], a: &AgeConfig) -> String {
        enc_public_hex(&ek(s, a))
    }

    /// A (owner) seals day 0 with K as keeper; B is a bystander.
    fn kept_commit(a: &AgeConfig, orders: &[Order], one_time: &[u8; 32]) -> Logged {
        let (cipher, digest) = seal_orders(orders, one_time);
        let copy = keeper_copy(
            &ek(&A, a),
            &public_key_hex(&A),
            &public_key_hex(&K),
            &ep(&K, a),
            &cipher,
            one_time,
        )
        .unwrap();
        entry(
            a,
            &A,
            Body::Commit {
                day: 0,
                cipher,
                digest,
                keepers: vec![copy],
                tl: None,
            },
            106,
        )
    }

    fn base2(a: &AgeConfig) -> Vec<Logged> {
        vec![
            join(a, &A, "Owner", 1),
            join(a, &K, "Keeper", 2),
            join(a, &B, "Other", 3),
        ]
    }

    #[test]
    fn an_age_waits_for_its_players() {
        let mut a = age(); // starts at 100, days of 20 slots
        a.rules = Some("rules-8".into());
        a.min_players = 2;
        let (p, q) = ([7u8; 32], [8u8; 32]);
        // One player before the start: not enough — the age waits.
        let log = vec![join(&a, &p, "First", 90)];
        let f = fold(&a, &log, 130);
        assert_eq!(f.world.day, 0, "nothing folded while waiting");
        let mut s1 = a.clone();
        s1.settle(&log, 130);
        assert_eq!(s1.start(), 140, "moved to the next boundary to come");
        assert!(s1.waiting_for_players(130));
        assert_eq!(s1.phase(130), None);
        // A second player joins on day "1.5": the age starts at the next boundary (160).
        let log = vec![join(&a, &p, "First", 90), join(&a, &q, "Second", 151)];
        let mut s2 = a.clone();
        s2.settle(&log, 400);
        assert_eq!(s2.start(), 160);
        assert!(!s2.waiting_for_players(400));
        let f = fold(&a, &log, s2.fold_slot(0));
        assert_eq!(f.world.day, 1, "day 1 folds a day after the settled start");
        assert_eq!(f.players.len(), 2, "both are there from day 1");
        // The world id never changes: entries signed before stay valid.
        assert_eq!(s2.world_id(), a.world_id());
        // Older rules ignore it.
        let mut old = a.clone();
        old.rules = Some("rules-7".into());
        old.settle(&log, 400);
        assert_eq!(old.start(), 100);
    }

    #[test]
    fn the_watch_listens_to_public_talk_in_the_log_only() {
        let mut a = age();
        a.config.talk_exposure = 10;
        let (p, q) = ([7u8; 32], [8u8; 32]);
        let mut log = vec![join(&a, &p, "Loud", 90), join(&a, &q, "Quiet", 91)];
        for slot in [101, 103, 105, 107] {
            log.push(say(&a, &p, slot)); // four public messages on day 0: three count
        }
        let mut gossip = say(&a, &q, 109);
        gossip.heard = true; // heard over gossip only: never counted
        log.push(gossip);
        let f = fold(&a, &log, 125);
        let id = |s: &[u8; 32]| f.players[&public_key_hex(s)];
        let exp = |s: &[u8; 32]| f.world.communities[&id(s)].exposure;
        assert_eq!(exp(&p) - exp(&q), 30);
        // Without the rule (a different age, so a fresh log): talk costs nothing.
        let b = age();
        let mut log = vec![join(&b, &p, "Loud", 90), join(&b, &q, "Quiet", 91)];
        for slot in [101, 103, 105, 107] {
            log.push(say(&b, &p, slot));
        }
        let f = fold(&b, &log, 125);
        let exp = |s: &[u8; 32]| f.world.communities[&f.players[&public_key_hex(s)]].exposure;
        assert_eq!(exp(&p), exp(&q));
    }

    fn say(a: &AgeConfig, s: &[u8; 32], slot: u64) -> Logged {
        entry(
            a,
            s,
            Body::Say {
                to: None,
                text: "hi".into(),
            },
            slot,
        )
    }

    #[test]
    fn a_keeper_reveals_for_an_offline_owner() {
        let a = age2();
        let ot = [11u8; 32];
        let orders = vec![Order::Produce { turns: 4 }];
        let mut log = base2(&a);
        let (owner_hex, keeper_hex) = (public_key_hex(&A), public_key_hex(&K));
        log.push(kept_commit(&a, &orders, &ot));
        // The keeper opens their copy, as the client does.
        let Body::Commit { cipher, keepers, .. } = &log[3].entry.body else {
            panic!()
        };
        let key = open_keeper_copy(
            &ek(&K, &a),
            &public_key_hex(&K),
            &owner_hex,
            &ep(&A, &a),
            cipher,
            &keepers[0].copy,
        )
        .unwrap();
        assert_eq!(key, hex::encode(ot));
        assert_eq!(keepers[0].keeper, keeper_hex);
        // A bystander cannot open it.
        assert!(open_keeper_copy(
            &ek(&B, &a),
            &public_key_hex(&B),
            &owner_hex,
            &ep(&A, &a),
            cipher,
            &keepers[0].copy
        )
        .is_none());
        // A junk reveal first must not block the real one.
        log.push(entry(
            &a,
            &B,
            Body::Reveal {
                day: 0,
                key: hex::encode([0u8; 32]),
                owner: Some(owner_hex.clone()),
            },
            120,
        ));
        log.push(entry(
            &a,
            &K,
            Body::Reveal {
                day: 0,
                key,
                owner: Some(owner_hex.clone()),
            },
            121,
        ));
        let f = fold(&a, &log, 125);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);

        // Same world as if the owner had revealed themselves.
        let mut own = base2(&a);
        own.push(kept_commit(&a, &orders, &ot));
        own.push(reveal(&a, &A, 0, &ot, 121));
        assert_eq!(hash_world(&f.world), hash_world(&fold(&a, &own, 125).world));
        assert!(!f.reports[0]
            .events
            .iter()
            .any(|e| e.contains("never revealed") || e.contains("seal")));
    }

    #[test]
    fn a_keeper_who_was_there_and_kept_quiet_broke_the_seal() {
        let a = age2();
        let mut log = base2(&a);
        log.push(kept_commit(&a, &[Order::Produce { turns: 4 }], &[12u8; 32]));
        let quiet = fold(&a, &log, 125);
        log.push(say(&a, &K, 122)); // the keeper was online in the reveal window
        let f = fold(&a, &log, 125);
        let (ka, kk) = (f.players[&public_key_hex(&A)], f.players[&public_key_hex(&K)]);
        let ev = &f.reports[0].events;
        assert!(ev.iter().any(|e| e.contains("seal is broken")), "{ev:?}");
        assert_eq!(f.world.communities[&kk].betrayals, 1);
        assert!(
            f.world.communities[&kk].res.trust < quiet.world.communities[&kk].res.trust
                || quiet.world.communities[&kk].res.trust < 4
        );
        // The owner is the victim: no silent penalty.
        assert!(f.world.communities[&ka].morale > quiet.world.communities[&ka].morale);
        // Absent keeper: nobody kept it, the owner pays.
        assert!(quiet.reports[0].events.iter().any(|e| e.contains("Nobody kept")));
        assert_eq!(quiet.world.communities[&kk].betrayals, 0);
    }

    #[test]
    fn an_unopenable_copy_shifts_the_blame_to_the_owner() {
        let a = age2();
        let mut log = base2(&a);
        // A junk copy: encrypted to the wrong key.
        let (cipher, digest) = seal_orders(&[Order::Produce { turns: 4 }], &[13u8; 32]);
        let mut copy = keeper_copy(
            &ek(&A, &a),
            &public_key_hex(&A),
            &public_key_hex(&B),
            &ep(&B, &a),
            &cipher,
            &[13u8; 32],
        )
        .unwrap();
        copy.keeper = public_key_hex(&K);
        log.push(entry(
            &a,
            &A,
            Body::Commit {
                day: 0,
                cipher,
                digest,
                keepers: vec![copy],
                tl: None,
            },
            106,
        ));
        log.push(entry(
            &a,
            &K,
            Body::Unopenable {
                owner: public_key_hex(&A),
                day: 0,
            },
            121,
        ));
        let f = fold(&a, &log, 125);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);
        let kk = f.players[&public_key_hex(&K)];
        assert_eq!(f.world.communities[&kk].betrayals, 0);
        assert!(f.reports[0].events.iter().any(|e| e.contains("could not open")));
        assert!(f.reports[0].events.iter().any(|e| e.contains("never revealed")));
    }

    #[test]
    fn a_keeper_breaking_the_seal_breaks_their_pact_with_the_owner() {
        let a = age2();
        let mut log = base2(&a);
        let ids = fold(&a, &log, 100).players;
        let ik = ids[&public_key_hex(&K)];
        let (k0, k1) = ([31u8; 32], [32u8; 32]);
        let propose = vec![Order::ProposePact {
            target: ik,
            kind: PactKind::Truce,
            bond: 5,
            days: 10,
        }];
        log.push(commit(&a, &A, 0, &propose, &k0, 106));
        log.push(reveal(&a, &A, 0, &k0, 121));
        let pact = fold(&a, &log, 125).world.pacts.last().expect("proposed").id;
        log.push(commit(&a, &K, 1, &[Order::AcceptPact { pact }], &k1, 126));
        log.push(reveal(&a, &K, 1, &k1, 141));
        let before = fold(&a, &log, 145);
        assert!(
            before
                .world
                .pacts
                .iter()
                .any(|p| p.id == pact && p.status == PactStatus::Active),
            "{:?}",
            before.world.pacts
        );
        // Day 2: the owner seals with the keeper, the keeper is online and silent.
        let (cipher, digest) = seal_orders(&[Order::Produce { turns: 2 }], &[33u8; 32]);
        let copy = keeper_copy(
            &ek(&A, &a),
            &public_key_hex(&A),
            &public_key_hex(&K),
            &ep(&K, &a),
            &cipher,
            &[33u8; 32],
        )
        .unwrap();
        log.push(entry(
            &a,
            &A,
            Body::Commit {
                day: 2,
                cipher,
                digest,
                keepers: vec![copy],
                tl: None,
            },
            146,
        ));
        log.push(say(&a, &K, 162));
        let f = fold(&a, &log, 165);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);
        let p = f.world.pacts.iter().find(|p| p.id == pact).unwrap();
        assert_eq!(p.status, PactStatus::Broken { by: ik, day: 2 });
        assert_eq!(f.world.communities[&ik].betrayals, 1);
    }

    #[test]
    fn rules_1_ages_refuse_rules_2_entries() {
        let a1 = age();
        let mut l1 = vec![join(&a1, &A, "Owner", 1)];
        l1.push(entry(
            &a1,
            &A,
            Body::Unopenable {
                owner: public_key_hex(&B),
                day: 0,
            },
            121,
        ));
        l1.push(entry(
            &a1,
            &A,
            Body::Reveal {
                day: 0,
                key: "00".into(),
                owner: Some(public_key_hex(&B)),
            },
            121,
        ));
        l1.push(entry(
            &a1,
            &B,
            Body::Join {
                name: "E".into(),
                focus: vec![],
                enc: Some(enc_public_hex(&enc_key(&B, &a1.world_id()))),
            },
            2,
        ));
        let f = fold(&a1, &l1, 125);
        assert_eq!(f.rejected.len(), 3, "{:?}", f.rejected);
    }

    #[test]
    fn bad_keeper_lists_are_rejected() {
        let a = age2();
        let (cipher, digest) = seal_orders(&[], &[1u8; 32]);
        let me = KeeperCopy {
            keeper: public_key_hex(&A),
            copy: "00".into(),
        };
        let mut log = base2(&a);
        log.push(entry(
            &a,
            &A,
            Body::Commit {
                day: 0,
                cipher: cipher.clone(),
                digest: digest.clone(),
                keepers: vec![me],
                tl: None,
            },
            106,
        ));
        let dup = KeeperCopy {
            keeper: public_key_hex(&K),
            copy: "00".into(),
        };
        log.push(entry(
            &a,
            &A,
            Body::Commit {
                day: 0,
                cipher,
                digest,
                keepers: vec![dup.clone(), dup],
                tl: None,
            },
            107,
        ));
        assert_eq!(fold(&a, &log, 110).rejected.len(), 2);
    }

    #[test]
    fn old_entries_encode_exactly_as_before() {
        let j = Body::Join {
            name: "X".into(),
            focus: vec![Focus::Makers],
            enc: None,
        };
        assert_eq!(
            serde_json::to_string(&j).unwrap(),
            r#"{"Join":{"name":"X","focus":["Makers"]}}"#
        );
        let c = Body::Commit {
            day: 1,
            cipher: "aa".into(),
            digest: "bb".into(),
            keepers: vec![],
            tl: None,
        };
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"Commit":{"day":1,"cipher":"aa","digest":"bb"}}"#
        );
        let r = Body::Reveal {
            day: 1,
            key: "cc".into(),
            owner: None,
        };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"Reveal":{"day":1,"key":"cc"}}"#);
        let parsed: Body = serde_json::from_str(r#"{"Reveal":{"day":1,"key":"cc"}}"#).unwrap();
        assert_eq!(parsed, r);
        // An age without the new fields keeps its id.
        assert_eq!(age().rules_level(), 1);
        assert!(!serde_json::to_string(&age()).unwrap().contains("distinct_needs"));
    }

    #[test]
    fn rules_2_regions_never_need_the_same_focus_twice() {
        let a = AgeConfig {
            config: Config {
                issues_per_region: 4,
                ..age2().config
            },
            ..age2()
        };
        let f = fold(&a, &base2(&a), a.end_slot());
        for w in [a.base_world(), f.world] {
            for r in &w.regions {
                let mut needs: Vec<Focus> = r.issues.iter().map(|i| i.need).collect();
                needs.sort();
                needs.dedup();
                assert_eq!(needs.len(), r.issues.len(), "{}: {:?}", r.name, r.issues);
            }
        }
    }

    #[test]
    fn group_messages_open_for_members_and_with_the_archive() {
        let a = age2();
        let (ka, kb, kk) = (public_key_hex(&A), public_key_hex(&B), public_key_hex(&K));
        let members = vec![(kb.clone(), ep(&B, &a)), (kk.clone(), ep(&K, &a))];
        let (cipher, wraps) = seal_message(&ek(&A, &a), &ka, &ep(&A, &a), &members, "north at dawn").unwrap();
        let to = vec![kb.clone(), kk.clone()];
        for (s, k) in [(&A, &ka), (&B, &kb), (&K, &kk)] {
            assert_eq!(
                open_message(&ek(s, &a), k, &ka, &ep(&A, &a), &to, &cipher, &wraps).as_deref(),
                Some("north at dawn")
            );
        }
        // An outsider can't, even claiming to be a member.
        assert!(open_message(&ek(&[9u8; 32], &a), &kb, &ka, &ep(&A, &a), &to, &cipher, &wraps).is_none());

        // In the log: the fold keeps it; a disclosure is accepted only if it matches the Join.
        let mut log = base2(&a);
        log.push(entry(
            &a,
            &A,
            Body::Whisper {
                to: to.clone(),
                cipher,
                wraps,
            },
            50,
        ));
        log.push(entry(
            &a,
            &B,
            Body::Disclose {
                enc: hex::encode(ek(&B, &a)),
            },
            60,
        ));
        log.push(entry(
            &a,
            &K,
            Body::Disclose {
                enc: hex::encode([1u8; 32]),
            },
            61,
        ));
        let f = fold(&a, &log, 70);
        assert!(f.rejected.is_empty(), "{:?}", f.rejected);
        assert_eq!(f.said[0].group, to);
        assert_eq!(f.disclosed.len(), 1);
        // Anyone can now open it, as B.
        let s = &f.said[0];
        let opened = open_message(
            &f.disclosed[&kb],
            &kb,
            &ka,
            &f.encs[&ka],
            &s.group,
            s.cipher.as_ref().unwrap(),
            &s.wraps,
        );
        assert_eq!(opened.as_deref(), Some("north at dawn"));
        // Keys differ per age.
        assert_ne!(enc_key(&A, "one"), enc_key(&A, "two"));
    }

    #[test]
    fn day_bundles_are_canonical_checked_and_refold_to_the_same_world() {
        let a = age2();
        let ot = [41u8; 32];
        let mut log = base2(&a);
        log.push(commit(&a, &A, 0, &[Order::Produce { turns: 4 }], &ot, 106));
        log.push(reveal(&a, &A, 0, &ot, 121));
        log.push(join(&a, &B, "Late", 130));
        let f = fold(&a, &log, 125);
        let root0 = f.reports[0].root.clone();
        // Same bytes for the same log (and duplicates don't change them).
        let b1 = day_bundle(&a, &log, 0, &root0);
        let mut doubled = log.clone();
        doubled.push(log[0].clone());
        assert_eq!(b1, day_bundle(&a, &doubled, 0, &root0));
        let read = read_bundle(&a, 0, &b1).unwrap();
        assert_eq!(read.entries.len(), 5); // 3 joins + commit + reveal; the late join is day 1's
                                           // Folding only the bundle gives the same world.
        assert_eq!(hash_world(&fold(&a, &read.entries, 125).world), hash_world(&f.world));
        assert_eq!(read.root, root0);
        // Tampering is caught.
        let mut bad: DayBundle = serde_json::from_slice(&b1).unwrap();
        bad.entries[3].slot = 300;
        assert!(read_bundle(&a, 0, &serde_json::to_vec(&bad).unwrap()).is_err());
        assert!(read_bundle(&a, 1, &b1).is_err());
        // The most-announced CID wins.
        let notes = vec![
            BundleNote {
                day: 0,
                cid: "good".into(),
                root: root0.clone(),
                by: "a".into(),
            },
            BundleNote {
                day: 0,
                cid: "good".into(),
                root: root0.clone(),
                by: "b".into(),
            },
            BundleNote {
                day: 0,
                cid: "evil".into(),
                root: root0.clone(),
                by: "c".into(),
            },
        ];
        assert_eq!(best_bundles(&notes)[&0].0, "good");
    }
}
