//! Deterministic random numbers (PLAN.md §3.10).
//!
//! xorshift32: tiny, fast on the GBA (only shifts and XORs), and gives the
//! same sequence on every platform for the same seed.

/// A xorshift32 generator.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rng(u32);

impl Rng {
    /// Create from a seed. xorshift gets stuck on 0, so 0 is replaced.
    pub const fn new(seed: u32) -> Rng {
        Rng(if seed == 0 { 0x9e37_79b9 } else { seed })
    }

    /// Next 32 random bits.
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A number in `0..n` without division: scales the 32-bit value by `n`
    /// (multiply then keep the high half). `n == 0` returns 0.
    pub fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.next_u32()) * u64::from(n)) >> 32) as u32
    }

    /// Current internal state (for hashing/saving).
    pub const fn state(&self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_nonzero() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            let x = a.next_u32();
            assert_eq!(x, b.next_u32());
            assert_ne!(x, 0);
        }
        assert_ne!(Rng::new(0).state(), 0);
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = Rng::new(7);
        let mut seen = [false; 6];
        for _ in 0..1000 {
            let v = r.below(6) as usize;
            assert!(v < 6);
            seen[v] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(r.below(0), 0);
    }
}
