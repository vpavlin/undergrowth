//! Pairing: a second device plays as the same identity (docs/research/identity-across-devices.md).
//!
//! The device that already plays (the **giver**) shows a code like `4821-amber-moss-kiln`; the new
//! device (the **taker**) types it. Both meet on a Delivery topic named by the number and run
//! SPAKE2 keyed by the whole code: the words never travel, a listener learns nothing it could test
//! guesses against, and someone who joins the topic gets one guess per try (24 bits), three tries
//! in all. Then the giver sends its identity and sessions sealed under the agreed key.
//!
//! The messages, JSON on the topic, the taker leading:
//! - taker → `{"t":"hello","sid","m"}`: its SPAKE2 message
//! - giver → `{"t":"reply","sid","to","m"}`: its SPAKE2 message, for that taker
//! - taker → `{"t":"proof","sid","c"}`: a fixed text sealed under the taker key — proves the code
//! - giver → `{"t":"gift","sid","to","c"}`: the payload sealed under the giver key
//!   (or `{"t":"nope","sid","to"}` when the proof didn't open: a wrong code)
//! - taker → `{"t":"thanks","sid","c"}`: sealed, received
//!
//! Delivery is best effort, so each side repeats what it last sent (`outgoing`) until the next
//! step arrives; repeats are harmless. These are pure state machines: the caller moves the bytes.
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity as SpakeId, Password, Spake2};

use crate::protocol::random_secret;

/// The code words: 256, so each word is one byte of the code.
pub const WORDS: [&str; 256] = [
    "acorn", "alder", "algae", "amber", "anise", "antler", "apple", "arbor", "ash", "aspen",
    "aster", "autumn", "badger", "balsam", "bark", "barley", "basil", "bay", "beech", "beetle",
    "berry", "birch", "bloom", "bluff", "bog", "bough", "bracken", "bramble", "briar", "brook",
    "bud", "bulb", "burrow", "burr", "cairn", "camas", "canopy", "caper", "carrot", "cedar",
    "chaff", "chalk", "cherry", "chive", "cider", "clay", "clover", "cobble", "comb", "conch",
    "coral", "cork", "corm", "cove", "crag", "cress", "crest", "crocus", "crow", "cumin", "daisy",
    "dale", "damson", "dawn", "delta", "dew", "dill", "dock", "dove", "drift", "drupe", "dune",
    "dusk", "eagle", "earth", "eddy", "elder", "elm", "ember", "fawn", "fennel", "fern", "fescue",
    "fig", "finch", "fir", "flax", "flint", "floss", "fog", "ford", "fox", "frond", "frost",
    "fungi", "furrow", "gale", "garlic", "gecko", "ginger", "glade", "glen", "gorse", "gourd",
    "grain", "grass", "grove", "gull", "hare", "hawk", "hazel", "heath", "hedge", "hemp", "heron",
    "hickory", "hive", "holly", "honey", "hops", "husk", "iris", "ivy", "jay", "juniper", "kale",
    "kelp", "kestrel", "kiln", "knoll", "lake", "larch", "lark", "laurel", "leaf", "leek", "lemon",
    "lichen", "lily", "lime", "linden", "loam", "lotus", "lupin", "maple", "marsh", "meadow",
    "medlar", "melon", "mint", "mire", "mole", "moon", "moor", "moss", "moth", "mulch", "myrtle",
    "nettle", "newt", "nut", "oak", "oat", "olive", "orchid", "osier", "otter", "owl", "oxlip",
    "pasture", "peat", "pebble", "pepper", "petal", "pine", "plum", "pod", "pollen", "pond",
    "poppy", "quail", "quince", "rain", "raven", "reed", "ridge", "river", "robin", "root", "rose",
    "rowan", "rush", "rye", "sage", "salt", "sand", "sedge", "seed", "shade", "shoal", "shrew",
    "sloe", "slug", "snail", "sorrel", "spore", "spring", "spruce", "stem", "stone", "straw",
    "stream", "sumac", "swift", "tansy", "tarn", "teal", "thatch", "thistle", "thorn", "thyme",
    "tide", "toad", "tuber", "tulip", "twig", "vale", "vetch", "vine", "violet", "vole", "walnut",
    "wasp", "weald", "weed", "wheat", "willow", "wind", "wren", "yarrow", "yew", "cloud", "hill",
    "mist", "lynx", "elk", "vapor", "wolf", "bee", "ant", "heather", "tundra", "cliff", "cave",
    "rock", "seal",
];

const ID_GIVER: &[u8] = b"undergrowth pair: giver";
const ID_TAKER: &[u8] = b"undergrowth pair: taker";
const PROOF: &[u8] = b"undergrowth pair";
const THANKS: &[u8] = b"thanks";
/// Wrong codes a giver takes before it stops: each one is a single guess at 24 bits.
pub const MAX_WRONG: u32 = 3;
/// Takers a giver talks to at once (strangers on the same number can't crowd out the real one).
const MAX_PEERS: usize = 8;

/// A fresh code: a number (the meeting place) and three words (the secret).
pub fn new_code() -> String {
    let r = random_secret();
    let number = 1000 + u16::from_le_bytes([r[0], r[1]]) % 9000;
    format!("{number}-{}-{}-{}", WORDS[r[2] as usize], WORDS[r[3] as usize], WORDS[r[4] as usize])
}

/// A typed code, read leniently (any separators, any case): its number and its canonical form.
pub fn parse_code(code: &str) -> Result<(u16, String), String> {
    let parts: Vec<String> = code
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| p.to_ascii_lowercase())
        .collect();
    if parts.len() != 4 {
        return Err("A pairing code is a number and three words, like 4821-amber-moss-kiln.".into());
    }
    let number: u16 = parts[0]
        .parse()
        .ok()
        .filter(|n| (1000..=9999).contains(n))
        .ok_or("The code starts with its four-digit number.")?;
    for w in &parts[1..] {
        if !WORDS.contains(&w.as_str()) {
            return Err(format!("\"{w}\" isn't one of the code words — check the spelling."));
        }
    }
    Ok((number, format!("{number}-{}-{}-{}", parts[1], parts[2], parts[3])))
}

/// The Delivery content topic where the two devices with this code's number meet.
pub fn topic(number: u16) -> String {
    let h = Sha256::digest(format!("undergrowth pair {number}").as_bytes());
    format!("/undergrowth/1/pair-{}/json", hex::encode(&h[..8]))
}

struct Keys {
    giver: [u8; 32],
    taker: [u8; 32],
}

fn keys(shared: &[u8]) -> Keys {
    let k = |label: &str| -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(label.as_bytes());
        h.update(shared);
        h.finalize().into()
    };
    Keys { giver: k("undergrowth pair key: giver"), taker: k("undergrowth pair key: taker") }
}

fn seal(key: &[u8; 32], aad: &str, plain: &[u8]) -> String {
    let nonce: [u8; 12] = random_secret()[..12].try_into().unwrap();
    let c = ChaCha20Poly1305::new(key.into())
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad: aad.as_bytes() })
        .expect("encrypt");
    hex::encode([nonce.as_slice(), &c].concat())
}

fn open(key: &[u8; 32], aad: &str, sealed: &str) -> Option<Vec<u8>> {
    let b = hex::decode(sealed).ok()?;
    if b.len() < 12 {
        return None;
    }
    ChaCha20Poly1305::new(key.into())
        .decrypt(Nonce::from_slice(&b[..12]), Payload { msg: &b[12..], aad: aad.as_bytes() })
        .ok()
}

fn new_sid() -> String {
    hex::encode(&random_secret()[..6])
}

fn bytes(v: Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Nobody has answered yet.
    Waiting,
    /// Talking to the other device.
    Exchanging,
    /// Given (giver) or received (taker).
    Done,
    Failed(String),
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Exchanging => "exchanging",
            State::Done => "done",
            State::Failed(_) => "failed",
        }
    }
    pub fn finished(&self) -> bool {
        matches!(self, State::Done | State::Failed(_))
    }
}

struct Peer {
    sid: String,
    reply: Vec<u8>,
    keys: Keys,
    gift: Option<Vec<u8>>,
    wrong: bool,
}

/// The device that plays already: answers takers and gives the payload to the one with the code.
pub struct Giver {
    password: Vec<u8>,
    sid: String,
    payload: Vec<u8>,
    peers: Vec<Peer>,
    wrong: u32,
    pub state: State,
}

impl Giver {
    pub fn new(code: &str, payload: Vec<u8>) -> Result<Giver, String> {
        let (_, canon) = parse_code(code)?;
        Ok(Giver {
            password: canon.into_bytes(),
            sid: new_sid(),
            payload,
            peers: Vec::new(),
            wrong: 0,
            state: State::Waiting,
        })
    }

    pub fn handle(&mut self, msg: &[u8]) {
        if self.state.finished() {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(msg) else { return };
        let from = v["sid"].as_str().unwrap_or("").to_string();
        if from.is_empty() || from == self.sid {
            return;
        }
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if self.peers.len() >= MAX_PEERS || self.peers.iter().any(|p| p.sid == from) {
                    return;
                }
                let Some(m) = v["m"].as_str().and_then(|m| hex::decode(m).ok()) else { return };
                let (s, mine) = Spake2::<Ed25519Group>::start_a(
                    &Password::new(&self.password),
                    &SpakeId::new(ID_GIVER),
                    &SpakeId::new(ID_TAKER),
                );
                let Ok(shared) = s.finish(&m) else { return };
                let reply = bytes(json!({"t": "reply", "sid": self.sid, "to": from, "m": hex::encode(mine)}));
                self.peers.push(Peer { sid: from, reply, keys: keys(&shared), gift: None, wrong: false });
                if self.state == State::Waiting {
                    self.state = State::Exchanging;
                }
            }
            "proof" => {
                let Some(p) = self.peers.iter_mut().find(|p| p.sid == from && !p.wrong && p.gift.is_none()) else {
                    return;
                };
                let opened = v["c"].as_str().and_then(|c| open(&p.keys.taker, &format!("proof {from}"), c));
                if opened.as_deref() == Some(PROOF) {
                    let c = seal(&p.keys.giver, &format!("gift {from}"), &self.payload);
                    p.gift = Some(bytes(json!({"t": "gift", "sid": self.sid, "to": from, "c": c})));
                } else {
                    p.wrong = true;
                    self.wrong += 1;
                    if self.wrong >= MAX_WRONG {
                        self.state = State::Failed("Three tries with a wrong code — start pairing again.".into());
                    }
                }
            }
            "thanks" => {
                let Some(p) = self.peers.iter().find(|p| p.sid == from && p.gift.is_some()) else { return };
                if v["c"].as_str().and_then(|c| open(&p.keys.taker, &format!("thanks {from}"), c)).as_deref()
                    == Some(THANKS)
                {
                    self.state = State::Done;
                }
            }
            _ => {}
        }
    }

    /// What to (re)send now.
    pub fn outgoing(&self) -> Vec<Vec<u8>> {
        if self.state.finished() {
            return Vec::new();
        }
        self.peers
            .iter()
            .map(|p| {
                if p.wrong {
                    bytes(json!({"t": "nope", "sid": self.sid, "to": p.sid}))
                } else {
                    p.gift.clone().unwrap_or_else(|| p.reply.clone())
                }
            })
            .collect()
    }
}

/// The new device: has typed the code, receives the payload.
pub struct Taker {
    sid: String,
    spake: Option<Spake2<Ed25519Group>>,
    hello: Vec<u8>,
    keys: Option<Keys>,
    giver: Option<String>,
    proof: Option<Vec<u8>>,
    thanks: Option<Vec<u8>>,
    pub state: State,
    /// The payload, once it arrived.
    pub received: Option<Vec<u8>>,
}

impl Taker {
    pub fn new(code: &str) -> Result<Taker, String> {
        let (_, canon) = parse_code(code)?;
        let sid = new_sid();
        let (s, m) = Spake2::<Ed25519Group>::start_b(
            &Password::new(canon.as_bytes()),
            &SpakeId::new(ID_GIVER),
            &SpakeId::new(ID_TAKER),
        );
        let hello = bytes(json!({"t": "hello", "sid": sid, "m": hex::encode(m)}));
        Ok(Taker {
            sid,
            spake: Some(s),
            hello,
            keys: None,
            giver: None,
            proof: None,
            thanks: None,
            state: State::Waiting,
            received: None,
        })
    }

    pub fn handle(&mut self, msg: &[u8]) {
        if self.state.finished() {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(msg) else { return };
        if v["to"].as_str() != Some(self.sid.as_str()) {
            return;
        }
        let from = v["sid"].as_str().unwrap_or("").to_string();
        if self.giver.as_ref().is_some_and(|g| *g != from) {
            return;
        }
        match v["t"].as_str().unwrap_or("") {
            "reply" => {
                let Some(m) = v["m"].as_str().and_then(|m| hex::decode(m).ok()) else { return };
                let Some(s) = self.spake.take() else { return };
                let Ok(shared) = s.finish(&m) else {
                    self.state = State::Failed("The other device answered with something broken — try again.".into());
                    return;
                };
                let k = keys(&shared);
                self.proof = Some(bytes(json!({
                    "t": "proof", "sid": self.sid, "c": seal(&k.taker, &format!("proof {}", self.sid), PROOF)
                })));
                self.keys = Some(k);
                self.giver = Some(from);
                self.state = State::Exchanging;
            }
            "nope" if self.giver.is_some() => {
                self.state = State::Failed(
                    "That code didn't match — check it on the other device and type it again.".into(),
                );
            }
            "gift" => {
                let Some(k) = self.keys.as_ref() else { return };
                let Some(payload) = v["c"].as_str().and_then(|c| open(&k.giver, &format!("gift {}", self.sid), c))
                else {
                    return;
                };
                self.thanks = Some(bytes(json!({
                    "t": "thanks", "sid": self.sid, "c": seal(&k.taker, &format!("thanks {}", self.sid), THANKS)
                })));
                self.received = Some(payload);
                self.state = State::Done;
            }
            _ => {}
        }
    }

    /// What to (re)send now — after Done, the thanks (the caller keeps repeating it a little while).
    pub fn outgoing(&self) -> Vec<Vec<u8>> {
        match &self.state {
            State::Waiting => vec![self.hello.clone()],
            State::Exchanging => self.proof.clone().into_iter().collect(),
            State::Done => self.thanks.clone().into_iter().collect(),
            State::Failed(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deliver everything each side sends to every other side (a shared topic), a few rounds.
    fn run(givers: &mut [&mut Giver], takers: &mut [&mut Taker]) {
        for _ in 0..6 {
            let mut wire: Vec<Vec<u8>> = Vec::new();
            for g in givers.iter() {
                wire.extend(g.outgoing());
            }
            for t in takers.iter() {
                wire.extend(t.outgoing());
            }
            for m in &wire {
                for g in givers.iter_mut() {
                    g.handle(m);
                }
                for t in takers.iter_mut() {
                    t.handle(m);
                }
            }
        }
    }

    #[test]
    fn the_words_are_256_and_distinct() {
        let set: std::collections::BTreeSet<_> = WORDS.iter().collect();
        assert_eq!(set.len(), 256);
        assert!(WORDS.iter().all(|w| w.chars().all(|c| c.is_ascii_lowercase())));
    }

    #[test]
    fn codes_read_leniently() {
        let code = new_code();
        let (n, canon) = parse_code(&code).unwrap();
        assert_eq!(canon, code);
        assert_eq!(topic(n), topic(parse_code(&code.to_uppercase().replace('-', "  ")).unwrap().0));
        assert_eq!(parse_code(" 4821 Amber moss,KILN ").unwrap().1, "4821-amber-moss-kiln");
        assert!(parse_code("4821-amber-moss").is_err());
        assert!(parse_code("482-amber-moss-kiln").is_err());
        assert!(parse_code("4821-amber-moss-banana").is_err());
    }

    #[test]
    fn the_right_code_moves_the_payload() {
        let code = "4821-amber-moss-kiln";
        let mut g = Giver::new(code, b"the identity".to_vec()).unwrap();
        let mut t = Taker::new("4821 AMBER moss kiln").unwrap();
        run(&mut [&mut g], &mut [&mut t]);
        assert_eq!(t.state, State::Done);
        assert_eq!(t.received.as_deref(), Some(b"the identity".as_slice()));
        assert_eq!(g.state, State::Done);
    }

    #[test]
    fn a_wrong_code_gets_nothing_and_is_told() {
        let mut g = Giver::new("4821-amber-moss-kiln", b"the identity".to_vec()).unwrap();
        let mut t = Taker::new("4821-amber-moss-kale").unwrap();
        run(&mut [&mut g], &mut [&mut t]);
        assert!(matches!(t.state, State::Failed(_)), "{:?}", t.state);
        assert!(t.received.is_none());
        assert_eq!(g.state, State::Exchanging);
        // …and the right device can still pair afterwards.
        let mut t2 = Taker::new("4821-amber-moss-kiln").unwrap();
        run(&mut [&mut g], &mut [&mut t2]);
        assert_eq!(t2.received.as_deref(), Some(b"the identity".as_slice()));
    }

    #[test]
    fn three_wrong_codes_end_it() {
        let mut g = Giver::new("4821-amber-moss-kiln", b"x".to_vec()).unwrap();
        for w in ["oak", "elm", "yew"] {
            let mut t = Taker::new(&format!("4821-amber-moss-{w}")).unwrap();
            run(&mut [&mut g], &mut [&mut t]);
        }
        assert!(matches!(g.state, State::Failed(_)));
        let mut t = Taker::new("4821-amber-moss-kiln").unwrap();
        run(&mut [&mut g], &mut [&mut t]);
        assert!(t.received.is_none());
    }

    #[test]
    fn a_stranger_on_the_topic_cannot_read_the_gift() {
        // The gift is sealed for the taker that proved the code; a listener sees only hex.
        let mut g = Giver::new("4821-amber-moss-kiln", b"secret identity".to_vec()).unwrap();
        let mut t = Taker::new("4821-amber-moss-kiln").unwrap();
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for _ in 0..6 {
            let wire: Vec<Vec<u8>> = g.outgoing().into_iter().chain(t.outgoing()).collect();
            for m in &wire {
                g.handle(m);
                t.handle(m);
            }
            seen.extend(wire);
        }
        assert_eq!(t.state, State::Done);
        assert!(seen.iter().all(|m| !String::from_utf8_lossy(m).contains("secret identity")));
        assert!(seen.iter().all(|m| !String::from_utf8_lossy(m).contains("kiln")));
    }
}
