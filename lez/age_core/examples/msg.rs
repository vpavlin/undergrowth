//! Print a borsh-encoded age-program message as hex, for `wallet program call --message-hex`.
//!   msg create-age <world-hex> <start_ms> <day_ms> <reveal_ms> <days>
//!   msg publish <world-hex> <start_ms> <day_ms> <reveal_ms> <days> <any|commit|reveal> <day> <entry-file>
//!   msg seed <world-hex> <start_ms> <day_ms> <reveal_ms> <days>   (the age account's PDA seed, hex)
//!   msg selector
use undergrowth_age_core::{Kind, Message, Timing, entry_selector};

fn hex32(s: &str) -> [u8; 32] {
    let v: Vec<u8> = (0..64).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect();
    v.try_into().expect("32 bytes")
}

fn timing(a: &[String]) -> Timing {
    Timing {
        world: hex32(&a[0]),
        start_ms: a[1].parse().unwrap(),
        day_ms: a[2].parse().unwrap(),
        reveal_ms: a[3].parse().unwrap(),
        days: a[4].parse().unwrap(),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let msg = match a.first().map(String::as_str) {
        Some("create-age") => Message::CreateAge { timing: timing(&a[1..6]) },
        Some("publish") => Message::Publish {
            timing: timing(&a[1..6]),
            kind: match a[6].as_str() {
                "commit" => Kind::Commit,
                "reveal" => Kind::Reveal,
                _ => Kind::Any,
            },
            day: a[7].parse().unwrap(),
            entry: std::fs::read(&a[8]).expect("entry file"),
        },
        Some("seed") => {
            let seed = undergrowth_age_core::age_seed(&timing(&a[1..6]));
            println!("{}", borsh::to_vec(&seed).unwrap().iter().map(|b| format!("{b:02x}")).collect::<String>());
            return;
        }
        Some("selector") => {
            println!("{}", entry_selector().iter().map(|b| format!("{b:02x}")).collect::<String>());
            return;
        }
        _ => panic!("usage: msg create-age … | publish … | selector"),
    };
    let bytes = borsh::to_vec(&msg).unwrap();
    println!("{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
}
