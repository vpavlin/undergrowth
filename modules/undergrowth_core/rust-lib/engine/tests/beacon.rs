//! rules-15 (ADR-0047): a seal opens from the round's drand signature alone.
use ug_engine::protocol::{open_orders, tl_open, tl_round};

#[test]
fn a_real_seal_opens_with_the_rounds_drand_signature() {
    let f: serde_json::Value = serde_json::from_str(include_str!("fixtures/beacon-seal.json")).unwrap();
    let s = |k: &str| f[k].as_str().unwrap().to_string();
    let q = ug_engine::protocol::DrandChain::quicknet(); let chain = q.hash.as_str();
    assert_eq!(tl_round(&s("tl")), f["round"].as_u64());
    let key = tl_open(&s("tl"), chain, &s("sig")).expect("the round's signature opens the timelock");
    let orders = open_orders(&s("cipher"), &s("digest"), &key).expect("and the key opens the sealed orders");
    assert!(!orders.is_empty());
    // The fold accepts a beacon only if it verifies against the chain's public key (tlock panics
    // on a wrong key, so a forged signature must never reach it).
    let round = f["round"].as_u64().unwrap();
    assert!(q.verifies(round, &s("sig")));
    assert!(!q.verifies(round + 1, &s("sig")), "another round's signature");
    let mut bad = s("sig");
    bad.replace_range(0..2, if &bad[0..2] == "aa" { "bb" } else { "aa" });
    assert!(!q.verifies(round, &bad), "a forged signature");
    assert!(!q.verifies(round, "zz"), "junk");
}
