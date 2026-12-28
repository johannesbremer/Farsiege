//! All purchases are commands. Only the simulation can debit stock or apply an upgrade.
use crate::{Item, Player};
use serde::{Deserialize, Serialize};

pub const IRON_YIELD: u8 = 3;
pub const MAX_IRON: u8 = 24;
pub const STACK: u8 = 32;
pub const BATCH: u8 = 8;
pub const PLATE_REDUCTION: i16 = 30;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Pack {
    pub iron: u8,
    pub plate: bool,
    pub blade: bool,
    pub axe: bool,
    pub ladders: u8,
    pub stairs: u8,
    pub buttons: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Recipe {
    Plate,
    Blade,
    Axe,
    Ladders,
    Stairs,
    Buttons,
}

impl Recipe {
    pub const ALL: [Self; 6] =
        [Self::Plate, Self::Blade, Self::Axe, Self::Ladders, Self::Stairs, Self::Buttons];

    pub fn name(self) -> &'static str {
        match self {
            Self::Plate => "Iron armor",
            Self::Blade => "Iron blade",
            Self::Axe => "Iron axe",
            Self::Ladders => "Ladders",
            Self::Stairs => "Stairs",
            Self::Buttons => "Buttons",
        }
    }

    pub fn item(self) -> Option<Item> {
        Some(match self {
            Self::Plate => return None,
            Self::Blade => Item::Blade,
            Self::Axe => Item::Axe,
            Self::Ladders => Item::Ladder,
            Self::Stairs => Item::Stair,
            Self::Buttons => Item::Button,
        })
    }

    pub fn iron(self) -> u8 {
        match self {
            Self::Plate => 6,
            Self::Axe | Self::Blade => 3,
            _ => 0,
        }
    }

    pub fn bricks(self) -> u8 {
        match self {
            Self::Ladders => 4,
            Self::Stairs => 8,
            Self::Buttons => 2,
            _ => 0,
        }
    }

    pub fn full(self, pack: &Pack) -> bool {
        match self {
            Self::Plate => pack.plate,
            Self::Blade => pack.blade,
            Self::Axe => pack.axe,
            Self::Ladders => pack.ladders > STACK - BATCH,
            Self::Stairs => pack.stairs > STACK - BATCH,
            Self::Buttons => pack.buttons > STACK - BATCH,
        }
    }

    pub fn available(self, p: &Player) -> bool {
        p.alive() && p.pack.iron >= self.iron() && p.bricks >= self.bricks() && !self.full(&p.pack)
    }

    pub(crate) fn craft(self, p: &mut Player) -> bool {
        if !self.available(p) {
            return false;
        }
        let pack = &mut p.pack;
        pack.iron -= self.iron();
        p.bricks -= self.bricks();
        match self {
            Self::Plate => pack.plate = true,
            Self::Blade => pack.blade = true,
            Self::Axe => pack.axe = true,
            Self::Ladders => pack.ladders += BATCH,
            Self::Stairs => pack.stairs += BATCH,
            Self::Buttons => pack.buttons += BATCH,
        }
        true
    }
}

impl Player {
    pub fn melee_damage(&self) -> i16 {
        match self.item {
            Item::Axe if self.pack.axe => 44,
            Item::Axe => 36,
            Item::Blade if self.pack.blade => 34,
            Item::Blade => 25,
            _ => 0,
        }
    }

    pub fn mining_speed(&self) -> u16 {
        match self.item {
            Item::Axe if self.pack.axe => 3,
            Item::Axe => 2,
            _ => 0,
        }
    }

    pub fn item_name(&self) -> &'static str {
        match self.item {
            Item::Blade if self.pack.blade => Recipe::Blade.name(),
            Item::Axe if self.pack.axe => Recipe::Axe.name(),
            _ => self.item.name(),
        }
    }
}
