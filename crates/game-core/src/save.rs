//! Save data (M9): a small, versioned, checksummed blob produced by the core.
//! Frontends only store and return the bytes (a file, browser localStorage,
//! cartridge SRAM); the format and its checks live here, once.
//!
//! Layout (little-endian):
//!
//! | bytes | content |
//! |---|---|
//! | 0..4 | magic `ISLT` |
//! | 4..6 | format version |
//! | 6..8 | payload length |
//! | 8..  | payload (see `SaveData::write`) |
//! | end-4..end | FNV-1a checksum of everything before it |
//!
//! The player continues from their last entrance (the respawn point), as in
//! Link's Awakening, with items, hearts, keys and every flag (opened chests,
//! unlocked doors, beaten bosses) restored.

use crate::dungeon::FLAG_BYTES;
use crate::hash::StateHasher;
use crate::items::{Inventory, Item};
use core::fmt;

/// Size of a save blob.
pub const SAVE_SIZE: usize = 256;
/// Current format version. Bump when the payload changes.
pub const SAVE_VERSION: u16 = 1;
const MAGIC: [u8; 4] = *b"ISLT";
const HEADER: usize = 8;
const PAYLOAD: usize = 2 + 2 + 2 + 1 + 2 + 2 + FLAG_BYTES + 4;
const _: () = assert!(HEADER + PAYLOAD + 4 <= SAVE_SIZE);

/// Why a save couldn't be loaded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaveError {
    /// Fewer bytes than a save.
    TooShort,
    /// Not an islet save (or never written).
    BadMagic,
    /// Written by a different format version.
    BadVersion(u16),
    /// The bytes were damaged.
    BadChecksum,
    /// Checksum fine but the content makes no sense (e.g. unknown map).
    BadData,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::TooShort => write!(f, "save data is too short"),
            SaveError::BadMagic => write!(f, "no islet save data"),
            SaveError::BadVersion(v) => write!(f, "save data has unknown version {v}"),
            SaveError::BadChecksum => write!(f, "save data is corrupted (checksum mismatch)"),
            SaveError::BadData => write!(f, "save data contains invalid values"),
        }
    }
}

/// Everything a save remembers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SaveData {
    /// Where to continue: map and spawn (the last entrance used).
    pub map: u8,
    /// Spawn index within `map`.
    pub spawn: u8,
    /// Health and maximum, in half-hearts.
    pub health: u8,
    /// Maximum health in half-hearts.
    pub max_health: u8,
    /// Gems.
    pub gems: u16,
    /// Small keys.
    pub keys: u8,
    /// Owned items and A/B assignment.
    pub inventory: Inventory,
    /// Persistence flags.
    pub flags: [u8; FLAG_BYTES],
    /// Random number generator state (keeps a continued game deterministic).
    pub rng: u32,
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut h = StateHasher::new();
    for &b in bytes {
        h.u8(b);
    }
    h.finish()
}

fn item(v: u8) -> Option<Item> {
    match v {
        0 => Some(Item::None),
        1 => Some(Item::Sword),
        2 => Some(Item::Shield),
        3 => Some(Item::Grapple),
        _ => None,
    }
}

impl SaveData {
    /// Encode into a full save blob.
    pub fn write(&self, out: &mut [u8; SAVE_SIZE]) {
        *out = [0; SAVE_SIZE];
        out[0..4].copy_from_slice(&MAGIC);
        out[4..6].copy_from_slice(&SAVE_VERSION.to_le_bytes());
        out[6..8].copy_from_slice(&(PAYLOAD as u16).to_le_bytes());
        let p = &mut out[HEADER..HEADER + PAYLOAD];
        p[0] = self.map;
        p[1] = self.spawn;
        p[2] = self.health;
        p[3] = self.max_health;
        p[4..6].copy_from_slice(&self.gems.to_le_bytes());
        p[6] = self.keys;
        p[7..9].copy_from_slice(&self.inventory.owned.to_le_bytes());
        p[9] = self.inventory.a as u8;
        p[10] = self.inventory.b as u8;
        p[11..11 + FLAG_BYTES].copy_from_slice(&self.flags);
        p[11 + FLAG_BYTES..15 + FLAG_BYTES].copy_from_slice(&self.rng.to_le_bytes());
        let end = SAVE_SIZE - 4;
        let sum = checksum(&out[..end]);
        out[end..].copy_from_slice(&sum.to_le_bytes());
    }

    /// Decode and check a save blob.
    pub fn read(bytes: &[u8]) -> Result<SaveData, SaveError> {
        let b = bytes.get(..SAVE_SIZE).ok_or(SaveError::TooShort)?;
        if b[0..4] != MAGIC {
            return Err(SaveError::BadMagic);
        }
        let end = SAVE_SIZE - 4;
        let stored = u32::from_le_bytes([b[end], b[end + 1], b[end + 2], b[end + 3]]);
        if checksum(&b[..end]) != stored {
            return Err(SaveError::BadChecksum);
        }
        let version = u16::from_le_bytes([b[4], b[5]]);
        if version != SAVE_VERSION {
            return Err(SaveError::BadVersion(version));
        }
        if usize::from(u16::from_le_bytes([b[6], b[7]])) != PAYLOAD {
            return Err(SaveError::BadData);
        }
        let p = &b[HEADER..HEADER + PAYLOAD];
        let mut flags = [0; FLAG_BYTES];
        flags.copy_from_slice(&p[11..11 + FLAG_BYTES]);
        let d = SaveData {
            map: p[0],
            spawn: p[1],
            health: p[2],
            max_health: p[3],
            gems: u16::from_le_bytes([p[4], p[5]]),
            keys: p[6],
            inventory: Inventory {
                owned: u16::from_le_bytes([p[7], p[8]]),
                a: item(p[9]).ok_or(SaveError::BadData)?,
                b: item(p[10]).ok_or(SaveError::BadData)?,
            },
            flags,
            rng: u32::from_le_bytes([
                p[11 + FLAG_BYTES],
                p[12 + FLAG_BYTES],
                p[13 + FLAG_BYTES],
                p[14 + FLAG_BYTES],
            ]),
        };
        let valid_place = game_data::maps::MAPS
            .get(usize::from(d.map))
            .is_some_and(|m| usize::from(d.spawn) < m.spawns.len());
        let valid_health = d.max_health >= 2 && d.max_health <= 20 && d.health <= d.max_health;
        if !valid_place || !valid_health {
            return Err(SaveError::BadData);
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SaveData {
        let mut flags = [0; FLAG_BYTES];
        flags[0] = 0b101;
        SaveData {
            map: game_data::maps::DUNGEON,
            spawn: 0,
            health: 5,
            max_health: 8,
            gems: 42,
            keys: 1,
            inventory: Inventory::default(),
            flags,
            rng: 0xdead_beef,
        }
    }

    #[test]
    fn round_trip() {
        let mut buf = [0; SAVE_SIZE];
        sample().write(&mut buf);
        assert_eq!(SaveData::read(&buf), Ok(sample()));
    }

    #[test]
    fn every_damaged_byte_is_detected() {
        let mut buf = [0; SAVE_SIZE];
        sample().write(&mut buf);
        for i in 0..SAVE_SIZE {
            let mut bad = buf;
            bad[i] ^= 0x10;
            assert!(SaveData::read(&bad).is_err(), "flipping byte {i} went unnoticed");
        }
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(SaveData::read(&[0; 10]), Err(SaveError::TooShort));
        assert_eq!(SaveData::read(&[0xff; SAVE_SIZE]), Err(SaveError::BadMagic));
        let mut buf = [0; SAVE_SIZE];
        SaveData { map: 200, ..sample() }.write(&mut buf);
        assert_eq!(SaveData::read(&buf), Err(SaveError::BadData), "unknown map");
    }
}
