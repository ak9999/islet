//! Items the player owns and which buttons they're on (M6).

/// An item that can be put on A or B.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
pub enum Item {
    /// Nothing on this button.
    #[default]
    None = 0,
    /// Swing with a press.
    Sword = 1,
    /// Raise while held.
    Shield = 2,
    /// Fire at a brazier to cross pits (the dungeon item).
    Grapple = 3,
}

impl Item {
    /// Every real item, in menu order.
    pub const ALL: [Item; 3] = [Item::Sword, Item::Shield, Item::Grapple];

    /// Menu name.
    pub const fn name(self) -> &'static str {
        match self {
            Item::None => "",
            Item::Sword => "SWORD",
            Item::Shield => "SHIELD",
            Item::Grapple => "GRAPPLE",
        }
    }

    /// First UI tile of the 16×16 icon, if any.
    pub const fn icon(self) -> Option<u8> {
        match self {
            Item::None => None,
            Item::Sword => Some(game_data::ui::SWORD_ICON),
            Item::Shield => Some(game_data::ui::SHIELD_ICON),
            Item::Grapple => Some(game_data::ui::GRAPPLE_ICON),
        }
    }
}

/// Owned items and the A/B assignment.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Inventory {
    /// Bit `n` set = owns the item with discriminant `n`.
    pub owned: u16,
    /// On the A button.
    pub a: Item,
    /// On the B button.
    pub b: Item,
}

impl Default for Inventory {
    /// The start of the game: sword on A, shield on B.
    fn default() -> Self {
        let mut inv = Inventory { owned: 0, a: Item::Sword, b: Item::Shield };
        inv.give(Item::Sword);
        inv.give(Item::Shield);
        inv
    }
}

impl Inventory {
    /// Add an item.
    pub fn give(&mut self, item: Item) {
        self.owned |= 1 << (item as u16);
    }

    /// Owns `item`?
    pub const fn has(&self, item: Item) -> bool {
        self.owned & (1 << (item as u16)) != 0
    }

    /// Owned items in menu order (fixed-size, `None`-padded).
    pub fn list(&self) -> [Item; Item::ALL.len()] {
        let mut out = [Item::None; Item::ALL.len()];
        let mut n = 0;
        for it in Item::ALL {
            if self.has(it) {
                out[n] = it;
                n += 1;
            }
        }
        out
    }

    /// Put `item` on A (if it was on B, B gets A's old item: a swap).
    pub fn set_a(&mut self, item: Item) {
        if self.b == item {
            self.b = self.a;
        }
        self.a = item;
    }

    /// Put `item` on B (swapping like `set_a`).
    pub fn set_b(&mut self, item: Item) {
        if self.a == item {
            self.a = self.b;
        }
        self.b = item;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigning_swaps() {
        let mut inv = Inventory::default();
        assert_eq!((inv.a, inv.b), (Item::Sword, Item::Shield));
        inv.set_a(Item::Shield);
        assert_eq!((inv.a, inv.b), (Item::Shield, Item::Sword));
        inv.set_b(Item::Sword);
        assert_eq!((inv.a, inv.b), (Item::Shield, Item::Sword));
    }
}
