//! The Undergrowth age program (LEZ v0.4 actor model).
//!
//! It does not run the game. Every client folds the same log deterministically (ADR-0005);
//! what they need from a chain is an ordered, timestamped, public log and a clock nobody owns.
//! So the program does one thing: it accepts a game entry (already signed with the player's
//! game key) only inside the time window its kind belongs to, and emits it as an event.
//!
//! * One account per age, at an address derived from the world id (`age_account_id`). It holds
//!   the age's timing, written once (`CreateAge` → `InitAge`).
//! * `Publish` → `PublishAt`: the age account sets the transaction's validity window for the
//!   entry's kind and day — a seal only in its day's order window, a reveal only in the next
//!   day's reveal window — and emits the entry. The sequencer refuses the transaction outside
//!   it, so the chain enforces the deadlines.
//! * Users message their own actor (authorized by their signature), which forwards to the age
//!   account; the age account accepts internal messages only from this program's actors.

use borsh::{BorshDeserialize, BorshSerialize};
use lee_core::account::{AccountId, Actor};
use lee_core::program::{PdaSeed, ProgramEvent, ReceiveInput, Response, SyncMessage};
use sha2::{Digest, Sha256};

/// The age's timing, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct Timing {
    /// The world id (sha256 of the published age config). Also the account's seed.
    pub world: [u8; 32],
    pub start_ms: u64,
    pub day_ms: u64,
    pub reveal_ms: u64,
    pub days: u32,
}

/// Which window an entry belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub enum Kind {
    /// Joins, talk, bundle announcements, disclosures: any time until the age ends.
    Any,
    /// A seal for `day`: only in that day's order window.
    Commit,
    /// A reveal (or keeper reveal / unopenable) for `day`: only in the next day's reveal window.
    Reveal,
}

#[derive(Debug, Clone, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub enum Message {
    /// To your own actor: create the age account (once per world id).
    CreateAge { timing: Timing },
    /// To your own actor: publish a signed game entry into the age with this timing.
    Publish { timing: Timing, kind: Kind, day: u32, entry: Vec<u8> },
    /// Internal, to the age account.
    InitAge { timing: Timing },
    /// Internal, to the age account. `by` is the publishing account (the forwarding actor).
    PublishAt { kind: Kind, day: u32, entry: Vec<u8>, by: [u8; 32] },
}

/// What the program emits for each accepted entry (event data, borsh).
#[derive(Debug, Clone, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct EntryEvent {
    pub kind: Kind,
    pub day: u32,
    pub by: [u8; 32],
    pub entry: Vec<u8>,
}

/// Largest entry accepted (a seal with five keeper copies is ~2 KB).
pub const MAX_ENTRY: usize = 16 * 1024;

/// The age account's seed binds the world id **and** its timing: sha256(world ‖ borsh(timing)).
/// Nobody can squat a world id with other timing — that would be a different account, which
/// clients (who know the age config) never look at.
pub fn age_seed(timing: &Timing) -> PdaSeed {
    let mut h = Sha256::new();
    h.update(timing.world);
    h.update(borsh::to_vec(timing).expect("timing serialises"));
    PdaSeed::new(h.finalize().into())
}

pub fn age_account_id(program: AccountId, timing: &Timing) -> AccountId {
    AccountId::for_public_pda(&program, &age_seed(timing))
}

/// The selector of an entry event: the first 8 bytes of sha256("undergrowth::Entry").
pub fn entry_selector() -> [u8; 8] {
    let h = Sha256::digest(b"undergrowth::Entry");
    let mut s = [0u8; 8];
    s.copy_from_slice(&h[..8]);
    s
}

impl Timing {
    /// [from, to) in ms for an entry of `kind` for `day`; None if the day is out of range or
    /// the timing is nonsensical (all arithmetic checked — hostile timing can't wrap).
    pub fn window(&self, kind: Kind, day: u32) -> Option<(Option<u64>, u64)> {
        if self.day_ms == 0 || self.reveal_ms >= self.day_ms {
            return None;
        }
        let day_start = |d: u32| self.day_ms.checked_mul(d as u64)?.checked_add(self.start_ms);
        let end = day_start(self.days)?.checked_add(self.reveal_ms)?;
        match kind {
            Kind::Any => Some((None, end)),
            Kind::Commit if day < self.days => Some((Some(day_start(day)?.checked_add(self.reveal_ms)?), day_start(day + 1)?)),
            Kind::Reveal if day < self.days => {
                let from = day_start(day + 1)?;
                Some((Some(from), from.checked_add(self.reveal_ms)?))
            }
            _ => None,
        }
    }
}

fn id32(a: AccountId) -> [u8; 32] {
    a.as_ref().try_into().unwrap_or_else(|_| unreachable!("an account id is 32 bytes"))
}

pub fn handle(input: &ReceiveInput, msg: Message) -> Response {
    let program = input.receiver.program_account_id;
    let me = input.receiver.account_id;
    match msg {
        // ---- user entrypoints: sent to the caller's own actor ----
        Message::CreateAge { timing } => {
            assert!(input.is_authorized(), "sign with the account you send from");
            assert!(timing.window(Kind::Any, 0).is_some(), "bad timing");
            Response::keep_state().send(
                SyncMessage::new(Actor::new(age_account_id(program, &timing), program), &Message::InitAge { timing })
                    .with_pda_seeds(vec![age_seed(&timing)]),
            )
        }
        Message::Publish { timing, kind, day, entry } => {
            assert!(input.is_authorized(), "sign with the account you send from");
            assert!(entry.len() <= MAX_ENTRY, "entry too large");
            Response::keep_state().send(SyncMessage::new(
                Actor::new(age_account_id(program, &timing), program),
                &Message::PublishAt { kind, day, entry, by: id32(me) },
            ))
        }
        // ---- internal: the age account ----
        Message::InitAge { timing } => {
            assert!(input.from_own_program(), "internal message");
            assert!(input.pre_state.is_empty(), "this age already exists");
            assert_eq!(me, age_account_id(program, &timing), "wrong age account");
            Response::set_state(borsh::to_vec(&timing).expect("timing serialises"))
        }
        Message::PublishAt { kind, day, entry, by } => {
            assert!(input.from_own_program(), "internal message");
            let timing = Timing::try_from_slice(&input.pre_state).expect("no such age");
            assert_eq!(me, age_account_id(program, &timing), "wrong age account");
            let (from, to) = timing.window(kind, day).expect("no such day");
            let event = ProgramEvent {
                selector: entry_selector(),
                data: borsh::to_vec(&EntryEvent { kind, day, by, entry }).expect("event serialises"),
            };
            // (from, to): from = None means "since the beginning".
            Response::keep_state()
                .try_timestamp_window((from, Some(to)))
                .expect("valid window")
                .event(event)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing() -> Timing {
        Timing { world: [7; 32], start_ms: 1_000_000, day_ms: 600_000, reveal_ms: 120_000, days: 30 }
    }

    #[test]
    fn windows_match_the_game() {
        let t = timing();
        // Day 0: orders 1_120_000..1_600_000; its reveal 1_600_000..1_720_000.
        assert_eq!(t.window(Kind::Commit, 0), Some((Some(1_120_000), 1_600_000)));
        assert_eq!(t.window(Kind::Reveal, 0), Some((Some(1_600_000), 1_720_000)));
        assert_eq!(t.window(Kind::Commit, 30), None);
        assert_eq!(t.window(Kind::Any, 5), Some((None, 1_000_000 + 30 * 600_000 + 120_000)));
        assert_eq!(Timing { reveal_ms: 600_000, ..t }.window(Kind::Any, 0), None);
        // Hostile timing can't wrap.
        assert_eq!(Timing { start_ms: u64::MAX - 5, ..t }.window(Kind::Commit, 3), None);
        assert_eq!(Timing { day_ms: u64::MAX / 2, ..t }.window(Kind::Reveal, 9), None);
        // Another timing for the same world is another account (no squatting).
        assert_ne!(age_account_id(PROGRAM, &t), age_account_id(PROGRAM, &Timing { start_ms: 5, ..t }));
    }

    const PROGRAM: AccountId = AccountId::new([9; 32]);
    const USER: AccountId = AccountId::new([3; 32]);

    fn input(receiver: AccountId, from: Option<Actor>, authorized: bool, state: Vec<u8>) -> ReceiveInput {
        let me = Actor::new(receiver, PROGRAM);
        ReceiveInput {
            receiver: me,
            from,
            grants: if authorized { [me].into_iter().collect() } else { Default::default() },
            pre_state: state.into(),
            message: Vec::new(),
        }
    }

    #[test]
    fn create_publish_and_refuse() {
        let t = timing();
        let age = age_account_id(PROGRAM, &t);
        // A user creates the age through their own (authorized) actor; it forwards with the seed.
        let r = handle(&input(USER, None, true, vec![]), Message::CreateAge { timing: t });
        assert_eq!(r.sync_messages.len(), 1);
        // The age account takes it only from this program, once.
        let own = Some(Actor::new(USER, PROGRAM));
        let r = handle(&input(age, own, false, vec![]), Message::InitAge { timing: t });
        let state = r.post_state.expect("state written").into_inner();
        assert_eq!(Timing::try_from_slice(&state).unwrap(), t);
        assert!(std::panic::catch_unwind(|| handle(&input(age, own, false, state.clone()), Message::InitAge { timing: t })).is_err());
        assert!(std::panic::catch_unwind(|| handle(&input(age, None, false, vec![]), Message::InitAge { timing: t })).is_err());
        // Publishing: unsigned is refused; signed is forwarded; the age account sets the window
        // and emits the entry.
        let publish = Message::Publish { timing: t, kind: Kind::Commit, day: 2, entry: b"sealed".to_vec() };
        assert!(std::panic::catch_unwind(|| handle(&input(USER, None, false, vec![]), publish.clone())).is_err());
        assert_eq!(handle(&input(USER, None, true, vec![]), publish).sync_messages.len(), 1);
        let at = Message::PublishAt { kind: Kind::Commit, day: 2, entry: b"sealed".to_vec(), by: [3; 32] };
        let r = handle(&input(age, own, false, state.clone()), at.clone());
        assert!(r.post_state.is_none());
        assert_eq!(r.events.len(), 1);
        assert_eq!(r.events[0].selector, entry_selector());
        let ev = EntryEvent::try_from_slice(&r.events[0].data).unwrap();
        assert_eq!((ev.kind, ev.day, ev.entry.as_slice()), (Kind::Commit, 2, b"sealed".as_slice()));
        let w = r.validity.timestamps;
        assert_eq!((w.start(), w.end()), (Some(2_320_000), Some(2_800_000)));
        // Not from this program, or for an age that doesn't exist: refused.
        assert!(std::panic::catch_unwind(|| handle(&input(age, None, false, state.clone()), at.clone())).is_err());
        assert!(std::panic::catch_unwind(|| handle(&input(age, own, false, vec![]), at.clone())).is_err());
    }

    #[test]
    fn messages_round_trip() {
        let m = Message::Publish { timing: timing(), kind: Kind::Reveal, day: 3, entry: b"{}".to_vec() };
        assert_eq!(Message::try_from_slice(&borsh::to_vec(&m).unwrap()).unwrap(), m);
        assert_eq!(entry_selector(), entry_selector());
    }
}
