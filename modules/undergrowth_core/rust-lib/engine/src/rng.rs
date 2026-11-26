//! Deterministic pseudo-random numbers.
//!
//! The engine never uses OS or thread-local randomness: every random draw is
//! derived from a seed that anyone replaying the day can reconstruct
//! (see ADR-0005). In production the seed comes from on-chain data.

/// SplitMix64 — small, fast, fully specified and portable.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Derive a seed from a 32-byte root and extra domain-separation values.
    pub fn from_root(root: &[u8; 32], salt: &[u64]) -> Self {
        let mut s = u64::from_le_bytes(root[..8].try_into().unwrap());
        for (i, chunk) in root.chunks(8).enumerate().skip(1) {
            s ^= u64::from_le_bytes(chunk.try_into().unwrap()).rotate_left(i as u32 * 7);
        }
        let mut rng = Rng(s);
        for v in salt {
            rng.0 ^= v.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            rng.next_u64();
        }
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..n` (returns 0 when `n <= 0`).
    pub fn below(&mut self, n: i64) -> i64 {
        if n <= 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as i64
    }

    /// Uniform integer in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below(hi - lo + 1)
    }

    /// True with probability `permille / 1000`.
    pub fn chance(&mut self, permille: i64) -> bool {
        self.below(1000) < permille
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn range_is_inclusive() {
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            let v = r.range(3, 5);
            assert!((3..=5).contains(&v));
        }
    }
}
