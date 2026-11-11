//! A small, stable hash used to fingerprint the game state for replay tests.
//!
//! FNV-1a (32-bit): simple, no tables, and identical on every platform. It is
//! not cryptographic; it only needs to change whenever the state changes.

/// FNV-1a 32-bit hasher.
#[derive(Clone, Copy, Debug)]
pub struct StateHasher(u32);

impl StateHasher {
    /// Start a new hash.
    pub const fn new() -> Self {
        StateHasher(0x811c_9dc5)
    }

    /// Mix in one byte.
    pub fn u8(&mut self, b: u8) {
        self.0 ^= u32::from(b);
        self.0 = self.0.wrapping_mul(0x0100_0193);
    }

    /// Mix in a `u16` (little-endian bytes).
    pub fn u16(&mut self, v: u16) {
        for b in v.to_le_bytes() {
            self.u8(b);
        }
    }

    /// Mix in a `u32` (little-endian bytes).
    pub fn u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.u8(b);
        }
    }

    /// Mix in an `i32`.
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }

    /// The hash value.
    pub const fn finish(&self) -> u32 {
        self.0
    }
}

impl Default for StateHasher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vector() {
        // FNV-1a("a") is a published test vector.
        let mut h = StateHasher::new();
        h.u8(b'a');
        assert_eq!(h.finish(), 0xe40c_292c);
    }
}
