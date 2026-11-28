//! Print a borsh-encoded age-program message as hex, for `wallet program call --message-hex`.
//!   msg create-age <world-hex> <start_ms> <day_ms> <reveal_ms> <days>
//!   msg publish <world-hex> <any|commit|reveal> <day> <entry-file>
//!   msg selector
use undergrowth_age_core::{Kind, Message, Timing, entry_selector};

fn hex32(s: &str) -> [u8; 32] {
    let v: Vec<u8> = (0..64).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect();
    v.try_into().expect("32 bytes")
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let msg = match a.first().map(String::as_str) {
        Some("create-age") => Message::CreateAge {
            timing: Timing {
                world: hex32(&a[1]),
                start_ms: a[2].parse().unwrap(),
                day_ms: a[3].parse().unwrap(),
                reveal_ms: a[4].parse().unwrap(),
                days: a[5].parse().unwrap(),
            },
        },
        Some("publish") => Message::Publish {
            world: hex32(&a[1]),
            kind: match a[2].as_str() {
                "commit" => Kind::Commit,
                "reveal" => Kind::Reveal,
                _ => Kind::Any,
            },
            day: a[3].parse().unwrap(),
            entry: std::fs::read(&a[4]).expect("entry file"),
        },
        Some("selector") => {
            println!("{}", entry_selector().iter().map(|b| format!("{b:02x}")).collect::<String>());
            return;
        }
        _ => panic!("usage: msg create-age … | publish … | selector"),
    };
    let bytes = borsh::to_vec(&msg).unwrap();
    println!("{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
}
