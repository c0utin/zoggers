//! The design as data: heroes, skills, synergies, and tuning numbers.
//! Change the game by editing this file, then rerun `cargo run -p zoggers-rules --example lab --release`.

/// Counter triangle: Valor beats Cunning, Cunning beats Faith, Faith beats Valor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Virtue {
    Valor,
    Cunning,
    Faith,
}

impl Virtue {
    pub fn beats(self, other: Virtue) -> bool {
        matches!(
            (self, other),
            (Virtue::Valor, Virtue::Cunning)
                | (Virtue::Cunning, Virtue::Faith)
                | (Virtue::Faith, Virtue::Valor)
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Virtue::Valor => "Valor",
            Virtue::Cunning => "Cunning",
            Virtue::Faith => "Faith",
        }
    }
}

/// Synergy tag. Fielding two heroes of one family turns on its bonus; all three raise it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    RoundTable,
    Druid,
    Fae,
    Saxon,
    /// Enemy-only; has no synergy.
    Shadow,
}

pub const FAMILIES: [Family; 5] = [
    Family::RoundTable,
    Family::Druid,
    Family::Fae,
    Family::Saxon,
    Family::Shadow,
];

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Family::RoundTable => "Round Table",
            Family::Druid => "Druid Circle",
            Family::Fae => "Fae Court",
            Family::Saxon => "Saxon Host",
            Family::Shadow => "Shadow",
        }
    }

    /// What the family grants with two heroes fielded, and with all three.
    pub fn synergy_text(self) -> [&'static str; 2] {
        match self {
            Family::RoundTable => [
                "front row takes 20% less damage",
                "front row takes 40% less damage",
            ],
            Family::Druid => [
                "each round, heal the weakest ally 10%",
                "each round, heal all allies 10%",
            ],
            Family::Fae => [
                "first swap each round is free",
                "free swap, and +1 mana each round",
            ],
            Family::Saxon => ["basic attacks deal +20%", "basic attacks deal +40%"],
            Family::Shadow => ["", ""],
        }
    }
}

/// Melee heroes deal reduced basic-attack damage from the back row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    Melee,
    Ranged,
}

/// Who a skill affects.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    /// One enemy the caster can reach: front row, or a back-row unit with nobody alive in front of it.
    Enemy,
    /// One enemy anywhere.
    AnyEnemy,
    /// Every enemy in the caster's own lane.
    MyLane,
    /// The foremost living enemy of each lane.
    FrontLine,
    AllEnemies,
    Ally,
    AllAllies,
    Myself,
}

impl Area {
    /// True when the player picks a target for this area.
    pub fn is_targeted(self) -> bool {
        matches!(self, Area::Enemy | Area::AnyEnemy | Area::Ally)
    }

    pub fn hits_enemies(self) -> bool {
        matches!(
            self,
            Area::Enemy | Area::AnyEnemy | Area::MyLane | Area::FrontLine | Area::AllEnemies
        )
    }
}

/// One thing a skill does to each unit in its area. Percentages are of the caster's ATK.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Damage(i32),
    /// `pct` damage, or `low_pct` when the target is at or below half HP.
    Execute {
        pct: i32,
        low_pct: i32,
    },
    /// The target skips its next action. A unit cannot be stunned two rounds in a row.
    Stun,
    /// Absorbs damage until the start of the owner's next phase.
    Shield(i32),
    Heal(i32),
    /// Raises ATK by `pct` for `rounds` rounds.
    BuffAtk {
        pct: i32,
        rounds: u8,
    },
    /// Damage at the end of each round for `rounds` rounds.
    Burn {
        pct: i32,
        rounds: u8,
    },
    /// Swaps the front and back units of the target's lane.
    Pull,
    /// The caster's team gains mana.
    Mana(i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Skill {
    pub name: &'static str,
    pub cost: i32,
    pub area: Area,
    pub effects: &'static [Effect],
    pub text: &'static str,
    /// Takes a round to charge: the caster spends the mana and skips a round, then the skill
    /// fires in its next phase unless the player breaks the charge. Enemy-only.
    pub charged: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct HeroDef {
    pub name: &'static str,
    pub family: Family,
    pub virtue: Virtue,
    pub reach: Reach,
    pub hp: i32,
    pub atk: i32,
    pub skill: Skill,
    /// False for enemy-only units.
    pub recruitable: bool,
    /// A rule this hero bends, if any.
    pub passive: Option<Passive>,
}

impl HeroDef {
    const fn with_passive(mut self, passive: Passive) -> Self {
        self.passive = Some(passive);
        self
    }
}

/// How a hero reacts to Excalibur.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Passive {
    /// Draws Excalibur at the start of every fight.
    RightfulKing,
    /// Never holds Excalibur: his kills send it back to the stone.
    LakeKeeper,
    /// The ally holding Excalibur takes 25% less damage.
    LadyOfTheLake,
    /// +50% Fury against the enemy holding Excalibur.
    SwordHungry,
}

impl Passive {
    pub fn name(self) -> &'static str {
        match self {
            Passive::RightfulKing => "Rightful King",
            Passive::LakeKeeper => "Returns It to the Lake",
            Passive::LadyOfTheLake => "Lady of the Lake",
            Passive::SwordHungry => "Sword-Hungry",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Passive::RightfulKing => "draws Excalibur when the fight starts",
            Passive::LakeKeeper => {
                "never takes Excalibur; if he defeats its holder, it returns to the stone"
            }
            Passive::LadyOfTheLake => "the ally holding Excalibur takes 25% less damage",
            Passive::SwordHungry => "+50% damage to the enemy holding Excalibur",
        }
    }
}

/// Index into [`HEROES`].
pub type HeroId = usize;

use Area::*;
use Effect::*;
use Family::*;
use Reach::*;
use Virtue::*;

const fn hero(
    name: &'static str,
    family: Family,
    virtue: Virtue,
    reach: Reach,
    hp: i32,
    atk: i32,
    skill: Skill,
) -> HeroDef {
    HeroDef {
        name,
        family,
        virtue,
        reach,
        hp,
        atk,
        skill,
        recruitable: true,
        passive: None,
    }
}

const fn enemy_only(mut def: HeroDef) -> HeroDef {
    def.recruitable = false;
    def
}

const fn skill(
    name: &'static str,
    cost: i32,
    area: Area,
    effects: &'static [Effect],
    text: &'static str,
) -> Skill {
    Skill {
        name,
        cost,
        area,
        effects,
        text,
        charged: false,
    }
}

const fn charged(mut skill: Skill) -> Skill {
    skill.charged = true;
    skill
}

/// Twelve recruitable heroes (four families x three virtues), then enemy-only units.
pub static HEROES: &[HeroDef] = &[
    // Round Table: sturdy front line.
    hero(
        "Arthur",
        RoundTable,
        Valor,
        Melee,
        34,
        6,
        skill(
            "Rally",
            2,
            AllAllies,
            &[BuffAtk { pct: 30, rounds: 2 }],
            "All allies +30% ATK for 2 rounds",
        ),
    )
    .with_passive(Passive::RightfulKing),
    hero(
        "Galahad",
        RoundTable,
        Faith,
        Melee,
        38,
        4,
        skill(
            "Aegis",
            1,
            Ally,
            &[Shield(250)],
            "Shield an ally (250% ATK) until your next turn",
        ),
    ),
    hero(
        "Bedivere",
        RoundTable,
        Cunning,
        Melee,
        30,
        6,
        skill(
            "Shield Bash",
            2,
            Enemy,
            &[Damage(70), Stun],
            "70% damage and stun: the target skips its action",
        ),
    )
    .with_passive(Passive::LakeKeeper),
    // Druid Circle: sustain and magic.
    hero(
        "Merlin",
        Druid,
        Cunning,
        Ranged,
        22,
        6,
        skill(
            "Chain Lightning",
            3,
            AllEnemies,
            &[Damage(100)],
            "100% damage to all enemies",
        ),
    ),
    hero(
        "Nimue",
        Druid,
        Faith,
        Ranged,
        24,
        4,
        skill(
            "Healing Waters",
            2,
            Ally,
            &[Heal(300)],
            "Heal an ally (300% ATK)",
        ),
    )
    .with_passive(Passive::LadyOfTheLake),
    hero(
        "Bran",
        Druid,
        Valor,
        Melee,
        32,
        5,
        skill(
            "Briar Lash",
            2,
            FrontLine,
            &[Damage(130)],
            "130% damage to the foremost enemy in each lane",
        ),
    ),
    // Fae Court: tempo and repositioning.
    hero(
        "Puck",
        Fae,
        Cunning,
        Ranged,
        20,
        5,
        skill(
            "Trickster's Hook",
            1,
            AnyEnemy,
            &[Damage(60), Pull],
            "60% damage to any enemy, then swap its lane's front and back",
        ),
    ),
    hero(
        "Titania",
        Fae,
        Faith,
        Ranged,
        24,
        5,
        skill(
            "Starlight",
            0,
            Myself,
            &[Mana(2)],
            "Skip her attack to gain 2 mana",
        ),
    ),
    hero(
        "Oberon",
        Fae,
        Valor,
        Melee,
        28,
        7,
        skill(
            "Wild Hunt",
            2,
            AnyEnemy,
            &[Damage(150)],
            "150% damage to any enemy, even a protected one",
        ),
    ),
    // Saxon Host: raw damage.
    hero(
        "Hengist",
        Saxon,
        Valor,
        Melee,
        30,
        7,
        skill(
            "Executioner",
            2,
            Enemy,
            &[Execute {
                pct: 130,
                low_pct: 260,
            }],
            "130% damage, or 260% to a target at half HP or less",
        ),
    )
    .with_passive(Passive::SwordHungry),
    hero(
        "Rowena",
        Saxon,
        Cunning,
        Ranged,
        22,
        5,
        skill(
            "Poisoned Cup",
            2,
            AnyEnemy,
            &[Burn {
                pct: 130,
                rounds: 3,
            }],
            "Poison any enemy: 130% ATK each round for 3 rounds",
        ),
    ),
    hero(
        "Horsa",
        Saxon,
        Faith,
        Melee,
        34,
        6,
        skill(
            "Spear Charge",
            2,
            MyLane,
            &[Damage(130)],
            "130% damage to every enemy in his lane",
        ),
    ),
    // Enemy-only.
    enemy_only(hero(
        "Black Knight",
        Shadow,
        Valor,
        Melee,
        58,
        7,
        skill(
            "Cleave",
            2,
            FrontLine,
            &[Damage(130)],
            "130% damage to the foremost enemy in each lane",
        ),
    )),
    enemy_only(hero(
        "Morgana",
        Shadow,
        Cunning,
        Ranged,
        40,
        6,
        charged(skill(
            "Doom",
            3,
            AllEnemies,
            &[Damage(160), Burn { pct: 40, rounds: 2 }],
            "Charges for a round, then 160% damage to all enemies and burn for 2 rounds",
        )),
    )),
    enemy_only(hero(
        "Revenant",
        Shadow,
        Faith,
        Melee,
        26,
        5,
        skill(
            "Grave Chill",
            2,
            Enemy,
            &[Damage(80), Stun],
            "80% damage and stun",
        ),
    )),
];

pub const BLACK_KNIGHT: HeroId = 12;
pub const MORGANA: HeroId = 13;
pub const REVENANT: HeroId = 14;

/// Recruitable hero ids.
pub fn recruitable() -> impl Iterator<Item = HeroId> {
    (0..HEROES.len()).filter(|&id| HEROES[id].recruitable)
}

/// Global numbers. The lab sweeps these to compare design variants.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub mana_start: i32,
    pub mana_per_round: i32,
    pub mana_cap: i32,
    pub swap_cost: i32,
    /// Damage multiplier, in percent, when the attacker's virtue beats the defender's.
    pub counter_pct: i32,
    /// Damage multiplier, in percent, when the defender's virtue beats the attacker's.
    pub countered_pct: i32,
    /// Basic-attack multiplier, in percent, for a melee hero standing in the back row.
    pub back_row_melee_pct: i32,
    /// Stat bonus per level, in percent.
    pub level_pct: i32,
    /// Turns family synergies on or off.
    pub synergies: bool,
    /// The enemy wins a battle that reaches this round, so stalling is never a strategy.
    pub max_rounds: u32,
    /// Damage that breaks a charge, in percent of the charger's max HP. A stun also breaks it.
    pub break_pct: i32,
    /// Fury, in percent, of the unit holding Excalibur. 0 leaves the sword out of the game.
    pub excalibur_pct: i32,
    /// From this round on, all damage rises 25% a round, like Clash Royale's double elixir.
    /// 0 turns overtime off.
    pub overtime_round: u32,
    /// Mana a team gains when one of its heroes falls. 0 turns vengeance off.
    pub vengeance_mana: i32,
    /// Turns hero passives on or off, for the lab.
    pub passives: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            mana_start: 0,
            mana_per_round: 3,
            mana_cap: 6,
            swap_cost: 1,
            counter_pct: 150,
            countered_pct: 75,
            back_row_melee_pct: 50,
            level_pct: 20,
            synergies: true,
            max_rounds: 20,
            break_pct: 25,
            excalibur_pct: 200,
            overtime_round: 5,
            vengeance_mana: 0,
            passives: true,
        }
    }
}
