//! Relics: run-long items bought in the shop that bend the rules, like Balatro's Jokers.
//!
//! A party holds at most [`RELIC_SLOTS`]. Their order matters: Merlin's Mirror copies the relic to
//! its right. In battle, relics only ever change fixed numbers, never chances.

use crate::battle::Boons;

pub const RELIC_SLOTS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relic {
    RoundTable,
    Excalibur,
    MerlinsMirror,
    HornOfBran,
    Cauldron,
    GrailVow,
    Whetstone,
    Mantle,
    Hamper,
    Spear,
}

pub const RELICS: [Relic; 10] = [
    Relic::RoundTable,
    Relic::Excalibur,
    Relic::MerlinsMirror,
    Relic::HornOfBran,
    Relic::Cauldron,
    Relic::GrailVow,
    Relic::Whetstone,
    Relic::Mantle,
    Relic::Hamper,
    Relic::Spear,
];

impl Relic {
    pub fn name(self) -> &'static str {
        match self {
            Relic::RoundTable => "The Round Table",
            Relic::Excalibur => "Excalibur",
            Relic::MerlinsMirror => "Merlin's Mirror",
            Relic::HornOfBran => "Horn of Bran",
            Relic::Cauldron => "Cauldron of Dyrnwch",
            Relic::GrailVow => "Grail Knight's Vow",
            Relic::Whetstone => "Whetstone of Tudwal",
            Relic::Mantle => "Mantle of Arthur",
            Relic::Hamper => "Hamper of Gwyddno",
            Relic::Spear => "Rhongomyniad",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Relic::RoundTable => "+0.1 Fury on every hit for each Round Table hero fielded",
            Relic::Excalibur => "x2 Fury on a Valor hero's first hit in each fight",
            Relic::MerlinsMirror => "Copies the relic to its right",
            Relic::HornOfBran => "+1 mana every round",
            Relic::Cauldron => "Win a fight with nobody fallen: the party heals 30%",
            Relic::GrailVow => "+0.05 Fury for every fight won since you took the vow",
            Relic::Whetstone => "+3 Might on basic attacks",
            Relic::Mantle => "Your back row takes 30% less damage",
            Relic::Hamper => "+2 gold after every won fight",
            Relic::Spear => "+2 Might on every hit",
        }
    }

    pub fn price(self) -> i32 {
        match self {
            Relic::Whetstone | Relic::Hamper => 4,
            Relic::RoundTable
            | Relic::Cauldron
            | Relic::GrailVow
            | Relic::Mantle
            | Relic::Spear => 5,
            Relic::Excalibur | Relic::MerlinsMirror | Relic::HornOfBran => 6,
        }
    }

    /// What selling it gives back.
    pub fn sell_price(self) -> i32 {
        self.price() / 2
    }
}

/// The relics in effect, with each Mirror replaced by a copy of the relic to its right.
pub fn effective(relics: &[Relic]) -> Vec<Relic> {
    relics
        .iter()
        .enumerate()
        .filter_map(|(index, &relic)| match relic {
            Relic::MerlinsMirror => relics
                .get(index + 1)
                .copied()
                .filter(|&next| next != Relic::MerlinsMirror),
            _ => Some(relic),
        })
        .collect()
}

/// How many copies of `relic` are in effect.
pub fn count(relics: &[Relic], relic: Relic) -> i32 {
    effective(relics).iter().filter(|&&r| r == relic).count() as i32
}

/// What the relics do in a battle with `round_table` Round Table heroes fielded. `vow_wins` is
/// the number of fights won since the Grail Knight's Vow was taken.
pub fn boons(relics: &[Relic], round_table: i32, vow_wins: i32) -> Boons {
    let mut boons = Boons::default();
    for relic in effective(relics) {
        match relic {
            Relic::RoundTable => boons.damage_pct += 10 * round_table,
            Relic::Excalibur => boons.first_strike_pct += 100,
            Relic::HornOfBran => boons.mana_per_round += 1,
            Relic::GrailVow => boons.damage_pct += 5 * vow_wins,
            Relic::Whetstone => boons.basic_might += 3,
            Relic::Spear => boons.might += 2,
            Relic::Mantle => boons.back_guard_pct += 30,
            Relic::MerlinsMirror | Relic::Cauldron | Relic::Hamper => {}
        }
    }
    boons.back_guard_pct = boons.back_guard_pct.min(90);
    boons
}
