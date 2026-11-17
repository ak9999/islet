//! The save blob in battery-backed SRAM, through agb's save slot manager
//! (which adds its own crash safety). The core decides what's in the blob.

use alloc::vec::Vec;
use game_core::Game;
use game_core::save::SAVE_SIZE;

/// Identifies islet saves; agb reformats SRAM holding anything else.
const MAGIC: [u8; 32] = *b"islet save data, slot format 1  ";

pub struct Saves {
    slots: Option<agb::save::SaveSlotManager<()>>,
}

impl Saves {
    pub fn new(manager: &mut agb::save::SaveManager) -> Saves {
        Saves { slots: manager.init_sram(1, MAGIC).ok() }
    }

    /// The stored blob: `None` if there's no save. If agb finds the slot
    /// damaged, an empty blob is returned, which the core reports as
    /// "SAVE DATA DAMAGED!" on the title screen.
    pub fn read(&mut self) -> Option<Vec<u8>> {
        match self.slots.as_mut()?.read::<Vec<u8>>(0) {
            Ok(bytes) => Some(bytes),
            Err(agb::save::SaveError::SlotEmpty) => None,
            Err(_) => Some(Vec::new()),
        }
    }

    pub fn write(&mut self, game: &Game) {
        let mut bytes = [0u8; SAVE_SIZE];
        game.save(&mut bytes);
        if let Some(slots) = self.slots.as_mut()
            && slots.write(0, &bytes.to_vec(), &()).is_err()
        {
            agb::println!("islet: saving failed");
        }
    }
}

/// With `--features save-check`: log what's in SRAM at boot, then store a
/// save made at the ruin's entrance. Boot twice with the same `.sav` file to
/// see it come back; damage the file to see it rejected.
#[cfg(feature = "save-check")]
pub fn check(saves: &mut Saves) {
    use game_core::save::SaveData;
    match saves.read() {
        None => agb::println!("save-check: no save in SRAM"),
        Some(bytes) => match SaveData::read(&bytes) {
            Ok(d) => agb::println!(
                "save-check: found save: map {} spawn {} keys {} health {}/{}",
                d.map,
                d.spawn,
                d.keys,
                d.health,
                d.max_health
            ),
            Err(e) => agb::println!("save-check: save rejected: {}", e),
        },
    }
    let game = Game::new_at(1, game_data::maps::DUNGEON, 0);
    saves.write(&game);
    agb::println!("save-check: wrote a save at map {}", game_data::maps::DUNGEON);
}
