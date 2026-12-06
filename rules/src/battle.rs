//! The battle rules.
//!
//! Each side fields up to four heroes in two lanes, each with a front and a back slot:
//!
//! ```text
//!            lane 0   lane 1
//! back row     2        3
//! front row    0        1
//! ```
//!
//! A round has two phases. The enemy's plan for the round is revealed first. The player then spends
//! mana on orders (skills and swaps), which resolve immediately, and ends the turn. Every hero who
//! did not use a skill makes a basic attack, and then the enemy carries out its plan.
//!
//! Basic attacks are automatic and follow lanes: a hero hits the first living enemy in its own
//! lane (front, then back), and only crosses to the other lane when its own is empty. Where a hero
//! stands therefore decides whom it attacks and who attacks it.
//!
//! Some enemy skills are charged: the caster spends a round charging, in plain view, and fires in
//! its next phase. Enough damage to the charger, or a stun, breaks the charge and costs it that
//! phase too.
//!
//! Nothing is random, so the board can be forecast exactly.

use crate::ai;
use crate::data::{Area, Effect, FAMILIES, Family, HEROES, HeroDef, HeroId, Reach, Tuning, Virtue};

pub const SLOTS: usize = 4;

pub fn lane(slot: usize) -> usize {
    slot % 2
}

pub fn is_front(slot: usize) -> bool {
    slot < 2
}

/// The other slot in the same lane.
pub fn lane_mate(slot: usize) -> usize {
    (slot + 2) % SLOTS
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Player,
    Enemy,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Player => Side::Enemy,
            Side::Enemy => Side::Player,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A base stat raised to `level`.
pub fn scaled(base: i32, level: u8, tuning: &Tuning) -> i32 {
    percent(base, 100 + tuning.level_pct * i32::from(level))
}

/// `value * pct / 100`, rounded to nearest.
fn percent(value: i32, pct: i32) -> i32 {
    (value * pct + 50) / 100
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub hero: HeroId,
    /// Stable identity within a battle: units move between slots, ids do not change.
    pub id: usize,
    pub max_hp: i32,
    pub hp: i32,
    /// ATK before buffs.
    pub atk: i32,
    pub shield: i32,
    pub stunned: bool,
    /// Set for one round after a stun wears off.
    pub stun_immune: bool,
    pub burn: i32,
    pub burn_rounds: u8,
    pub buff_pct: i32,
    pub buff_rounds: u8,
    /// Used a skill or attacked this round.
    pub acted: bool,
    /// Charging its charged skill, which fires in its next phase.
    pub charging: bool,
    /// Damage taken since the charge started.
    pub charge_damage: i32,
    /// Rounds before it may charge again.
    pub charge_cooldown: u8,
    /// Has dealt damage this battle.
    pub struck: bool,
    /// The hero's virtue and reach, which a scroll can change for the run.
    pub virtue: Virtue,
    pub reach: Reach,
    /// A second family from a scroll.
    pub extra_family: Option<Family>,
}

impl Unit {
    pub fn new(hero: HeroId, level: u8, tuning: &Tuning) -> Self {
        let def = &HEROES[hero];
        let max_hp = scaled(def.hp, level, tuning);
        Self {
            hero,
            id: 0,
            max_hp,
            hp: max_hp,
            atk: scaled(def.atk, level, tuning),
            shield: 0,
            stunned: false,
            stun_immune: false,
            burn: 0,
            burn_rounds: 0,
            buff_pct: 0,
            buff_rounds: 0,
            acted: false,
            charging: false,
            charge_damage: 0,
            charge_cooldown: 0,
            struck: false,
            virtue: def.virtue,
            reach: def.reach,
            extra_family: None,
        }
    }

    /// The families this unit counts toward.
    pub fn families(&self) -> impl Iterator<Item = Family> {
        std::iter::once(self.def().family)
            .chain(self.extra_family.filter(|&f| f != self.def().family))
    }

    pub fn def(&self) -> &'static HeroDef {
        &HEROES[self.hero]
    }

    pub fn alive(&self) -> bool {
        self.hp > 0
    }

    /// Damage still needed to break this unit's charge, if it is charging.
    pub fn break_left(&self, tuning: &Tuning) -> Option<i32> {
        let threshold = (self.max_hp * tuning.break_pct + 99) / 100;
        self.charging
            .then(|| (threshold - self.charge_damage).max(0))
    }

    /// Mana its skill costs now: nothing when firing a charge that is already paid for.
    pub fn skill_cost(&self) -> i32 {
        if self.charging {
            0
        } else {
            self.def().skill.cost
        }
    }

    /// ATK including buffs.
    pub fn attack(&self) -> i32 {
        percent(self.atk, 100 + self.buff_pct)
    }
}

/// Synergy tier (0, 1, or 2) for each family, given how many of its heroes are fielded.
pub fn synergy_tiers(heroes: impl Iterator<Item = HeroId>) -> [u8; FAMILIES.len()] {
    family_tiers(heroes.map(|hero| HEROES[hero].family))
}

/// Synergy tier for each family, given one entry per fielded hero per family it counts toward.
pub fn family_tiers(families: impl Iterator<Item = Family>) -> [u8; FAMILIES.len()] {
    let mut counts = [0u8; FAMILIES.len()];
    for family in families {
        counts[family as usize] += 1;
    }
    counts[Family::Shadow as usize] = 0;
    counts.map(|count| match count {
        3.. => 2,
        2 => 1,
        _ => 0,
    })
}

#[derive(Clone, Debug)]
pub struct Team {
    pub slots: [Option<Unit>; SLOTS],
    pub mana: i32,
    /// Synergy tier per family, fixed at the start of the battle.
    pub synergy: [u8; FAMILIES.len()],
    pub free_swap_used: bool,
}

impl Team {
    fn new(slots: [Option<Unit>; SLOTS], synergies: bool) -> Self {
        let synergy = if synergies {
            family_tiers(slots.iter().flatten().flat_map(Unit::families))
        } else {
            [0; FAMILIES.len()]
        };
        Self {
            slots,
            mana: 0,
            synergy,
            free_swap_used: false,
        }
    }

    /// The living unit in `slot`.
    pub fn unit(&self, slot: usize) -> Option<&Unit> {
        self.slots[slot].as_ref().filter(|unit| unit.alive())
    }

    fn unit_mut(&mut self, slot: usize) -> Option<&mut Unit> {
        self.slots[slot].as_mut().filter(|unit| unit.alive())
    }

    pub fn tier(&self, family: Family) -> i32 {
        i32::from(self.synergy[family as usize])
    }

    pub fn any_alive(&self) -> bool {
        (0..SLOTS).any(|slot| self.unit(slot).is_some())
    }

    /// The first living unit in `lane`, front before back.
    fn foremost(&self, lane: usize) -> Option<usize> {
        [lane, lane + 2]
            .into_iter()
            .find(|&slot| self.unit(slot).is_some())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// The hero in `slot` uses its skill. `target` is a slot on the side the skill affects, and
    /// is ignored by skills that do not pick a target.
    Skill { slot: usize, target: usize },
    /// Two of your slots trade places.
    Swap { a: usize, b: usize },
}

/// What an enemy unit will do this round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intent {
    Stunned,
    /// Started charging this round; fires next round. `hits` as for `Skill`.
    Charging {
        hits: [bool; SLOTS],
    },
    Basic {
        target: Option<usize>,
    },
    /// `hits` marks the slots affected, on the player's side for attacks and the enemy's otherwise.
    Skill {
        hits: [bool; SLOTS],
    },
}

/// One hit, Balatro style: Might times Fury.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Attack times the skill's percentage, plus flat bonuses.
    pub might: i32,
    /// Every multiplier at once, in percent: virtue, rows, synergies, relics, curses.
    pub fury_pct: i32,
    pub damage: i32,
}

/// Fury as players read it: 150 is "1.5", 75 is "0.75".
pub fn fury_text(pct: i32) -> String {
    let text = format!("{}.{:02}", pct / 100, pct % 100);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// What the player's relics do in this battle. All values are percentages or flat amounts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Boons {
    /// Extra Fury, in percent, on every hit by the player's heroes.
    pub damage_pct: i32,
    /// Flat Might on every hit by the player's heroes.
    pub might: i32,
    /// Flat Might on the player's basic attacks.
    pub basic_might: i32,
    /// Extra damage on a Valor hero's first hit of the battle.
    pub first_strike_pct: i32,
    /// Less damage taken in the back row.
    pub back_guard_pct: i32,
    pub mana_per_round: i32,
    /// Curses from a Champion. The player's heroes of this virtue have half Fury.
    pub weakened: Option<Virtue>,
    /// Extra damage the player's back row takes, in percent.
    pub exposed_pct: i32,
    /// Extra mana the player's skills cost.
    pub skill_tax: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct HpMark {
    pub line: usize,
    pub id: usize,
    pub before: i32,
    pub after: i32,
}

#[derive(Clone, Debug)]
pub struct Battle {
    /// Indexed by `Side as usize`.
    pub teams: [Team; 2],
    pub round: u32,
    /// The enemy's revealed plan for this round.
    pub intents: Vec<Order>,
    pub outcome: Option<Side>,
    pub tuning: Tuning,
    /// The player's relics.
    pub boons: Boons,
    pub log: Vec<String>,
    /// HP changes, for replaying a round step by step: the log line that reports the change, the
    /// unit's id, and its HP before and after.
    pub hp_marks: Vec<HpMark>,
    /// Charges started and charges the player broke, for the balance lab.
    pub charges: u32,
    pub breaks: u32,
    /// Forks made for look-ahead do not write a log.
    logging: bool,
}

impl Battle {
    pub fn new(
        player: [Option<Unit>; SLOTS],
        enemy: [Option<Unit>; SLOTS],
        tuning: Tuning,
    ) -> Self {
        Self::with_boons(player, enemy, tuning, Boons::default())
    }

    pub fn with_boons(
        player: [Option<Unit>; SLOTS],
        enemy: [Option<Unit>; SLOTS],
        tuning: Tuning,
        boons: Boons,
    ) -> Self {
        let mut teams = [
            Team::new(player, tuning.synergies),
            Team::new(enemy, tuning.synergies),
        ];
        for (side, team) in teams.iter_mut().enumerate() {
            team.mana = tuning.mana_start;
            for (slot, unit) in team.slots.iter_mut().enumerate() {
                if let Some(unit) = unit {
                    unit.id = side * SLOTS + slot;
                }
            }
        }
        let mut battle = Self {
            teams,
            round: 0,
            intents: Vec::new(),
            outcome: None,
            tuning,
            boons,
            log: Vec::new(),
            hp_marks: Vec::new(),
            charges: 0,
            breaks: 0,
            logging: true,
        };
        battle.check_outcome();
        if battle.outcome.is_none() {
            battle.start_round();
        }
        battle
    }

    pub fn team(&self, side: Side) -> &Team {
        &self.teams[side.index()]
    }

    fn team_mut(&mut self, side: Side) -> &mut Team {
        &mut self.teams[side.index()]
    }

    pub fn unit(&self, side: Side, slot: usize) -> Option<&Unit> {
        self.team(side).unit(slot)
    }

    /// A copy for look-ahead: same state, no log.
    pub fn fork(&self) -> Battle {
        Battle {
            teams: self.teams.clone(),
            round: self.round,
            intents: self.intents.clone(),
            outcome: self.outcome,
            tuning: self.tuning.clone(),
            boons: self.boons,
            log: Vec::new(),
            hp_marks: Vec::new(),
            charges: self.charges,
            breaks: self.breaks,
            logging: false,
        }
    }

    fn say(&mut self, line: impl FnOnce(&Battle) -> String) {
        if self.logging {
            let line = line(self);
            self.log.push(line);
        }
    }

    /// Ties an HP change to the log line just written.
    fn mark(&mut self, (id, before, after): (usize, i32, i32)) {
        if self.logging {
            let line = self.log.len() - 1;
            self.hp_marks.push(HpMark {
                line,
                id,
                before,
                after,
            });
        }
    }

    fn name(&self, side: Side, slot: usize) -> &'static str {
        self.teams[side.index()].slots[slot]
            .as_ref()
            .map_or("nobody", |unit| unit.def().name)
    }

    // ---- Targeting ----

    /// Whom the hero in `slot` hits with a basic attack: its own lane first, front before back.
    pub fn basic_target(&self, attacker: Side, slot: usize) -> Option<usize> {
        let defenders = self.team(attacker.other());
        defenders
            .foremost(lane(slot))
            .or_else(|| defenders.foremost(1 - lane(slot)))
    }

    /// A unit is reachable when it is alive and nobody alive stands in front of it.
    pub fn reachable(&self, defender: Side, slot: usize) -> bool {
        self.team(defender).foremost(lane(slot)) == Some(slot)
    }

    /// The slots a targeted skill may pick. Empty for skills that do not pick a target.
    pub fn skill_targets(&self, side: Side, slot: usize) -> [bool; SLOTS] {
        let Some(unit) = self.unit(side, slot) else {
            return [false; SLOTS];
        };
        let foes = side.other();
        std::array::from_fn(|target| match unit.def().skill.area {
            Area::Enemy => self.reachable(foes, target),
            Area::AnyEnemy => self.unit(foes, target).is_some(),
            Area::Ally => self.unit(side, target).is_some(),
            _ => false,
        })
    }

    /// The slots a skill affects: on the opposing side for attacks, on the caster's side otherwise.
    pub fn skill_hits(&self, side: Side, slot: usize, target: usize) -> [bool; SLOTS] {
        let Some(unit) = self.unit(side, slot) else {
            return [false; SLOTS];
        };
        let area = unit.def().skill.area;
        let foes = self.team(side.other());
        let allies = self.team(side);
        let picks = self.skill_targets(side, slot);
        std::array::from_fn(|s| match area {
            Area::Enemy | Area::AnyEnemy | Area::Ally => s == target && picks[s],
            Area::MyLane => lane(s) == lane(slot) && foes.unit(s).is_some(),
            Area::FrontLine => foes.foremost(lane(s)) == Some(s),
            Area::AllEnemies => foes.unit(s).is_some(),
            Area::AllAllies => allies.unit(s).is_some(),
            Area::Myself => s == slot,
        })
    }

    /// Damage of one hit before shields. `basic` applies the basic-attack modifiers.
    pub fn hit_damage(
        &self,
        attacker: Side,
        slot: usize,
        target: usize,
        pct: i32,
        basic: bool,
    ) -> i32 {
        self.hit(attacker, slot, target, pct, basic).damage
    }

    /// One hit worked out as Might × Fury.
    pub fn hit(&self, attacker: Side, slot: usize, target: usize, pct: i32, basic: bool) -> Hit {
        let (Some(unit), Some(victim)) = (
            self.unit(attacker, slot),
            self.unit(attacker.other(), target),
        ) else {
            return Hit {
                might: 0,
                fury_pct: 0,
                damage: 0,
            };
        };
        let tuning = &self.tuning;
        let boons = &self.boons;
        let mut might = percent(unit.attack(), pct);
        if attacker == Side::Player {
            might += boons.might + if basic { boons.basic_might } else { 0 };
        }
        // Multiply every Fury percentage first and divide once, so rounding happens a single time.
        let mut numerator = 100i64;
        let mut denominator = 1i64;
        let mut times = |pct: i32| {
            numerator *= i64::from(pct);
            denominator *= 100;
        };
        if unit.virtue.beats(victim.virtue) {
            times(tuning.counter_pct);
        } else if victim.virtue.beats(unit.virtue) {
            times(tuning.countered_pct);
        }
        if basic {
            if unit.reach == Reach::Melee && !is_front(slot) {
                times(tuning.back_row_melee_pct);
            }
            times(100 + 20 * self.team(attacker).tier(Family::Saxon));
        }
        if is_front(target) {
            times(100 - 20 * self.team(attacker.other()).tier(Family::RoundTable));
        }
        if attacker == Side::Player {
            times(100 + boons.damage_pct);
            if unit.virtue == Virtue::Valor && !unit.struck {
                times(100 + boons.first_strike_pct);
            }
            if boons.weakened == Some(unit.virtue) {
                times(50);
            }
        } else if !is_front(target) {
            times(100 - boons.back_guard_pct);
            times(100 + boons.exposed_pct);
        }
        let fury_pct = ((numerator + denominator / 2) / denominator) as i32;
        let damage = percent(might, fury_pct).max(1);
        Hit {
            might,
            fury_pct,
            damage,
        }
    }

    /// Mana a unit's skill costs `side` right now, with curses.
    pub fn skill_cost(&self, side: Side, unit: &Unit) -> i32 {
        let tax = if side == Side::Player && !unit.charging {
            self.boons.skill_tax
        } else {
            0
        };
        unit.skill_cost() + tax
    }

    // ---- Orders ----

    /// Whether `side` may give `order` right now, or why not.
    pub fn check(&self, side: Side, order: Order) -> Result<(), &'static str> {
        if self.outcome.is_some() {
            return Err("the battle is over");
        }
        let team = self.team(side);
        match order {
            Order::Skill { slot, target } => {
                let unit = team.unit(slot).ok_or("no living hero in that slot")?;
                if unit.stunned {
                    return Err("that hero is stunned");
                }
                if unit.acted {
                    return Err("that hero has already acted");
                }
                if unit.def().skill.charged && !unit.charging {
                    return Err("that skill must be charged first");
                }
                if self.skill_cost(side, unit) > team.mana {
                    return Err("not enough mana");
                }
                if !self.skill_hits(side, slot, target).contains(&true) {
                    return Err("no valid target");
                }
                Ok(())
            }
            Order::Swap { a, b } => {
                if a == b || a >= SLOTS || b >= SLOTS {
                    return Err("pick two different slots");
                }
                if team.unit(a).is_none() && team.unit(b).is_none() {
                    return Err("nobody to move");
                }
                if self.swap_cost(side) > team.mana {
                    return Err("not enough mana");
                }
                Ok(())
            }
        }
    }

    /// What the next swap costs: free once a round for a team with the Fae synergy.
    pub fn swap_cost(&self, side: Side) -> i32 {
        let team = self.team(side);
        if team.tier(Family::Fae) > 0 && !team.free_swap_used {
            0
        } else {
            self.tuning.swap_cost
        }
    }

    /// Every order `side` may give right now. Each swap is listed once.
    pub fn legal_orders(&self, side: Side, swaps: bool) -> Vec<Order> {
        let mut orders = Vec::new();
        for slot in 0..SLOTS {
            let Some(unit) = self.unit(side, slot) else {
                continue;
            };
            if unit.def().skill.area.is_targeted() {
                let targets = self.skill_targets(side, slot);
                orders.extend(
                    (0..SLOTS)
                        .filter(|&target| targets[target])
                        .map(|target| Order::Skill { slot, target }),
                );
            } else {
                orders.push(Order::Skill { slot, target: slot });
            }
        }
        if swaps {
            for a in 0..SLOTS {
                for b in a + 1..SLOTS {
                    orders.push(Order::Swap { a, b });
                }
            }
        }
        orders.retain(|&order| self.check(side, order).is_ok());
        orders
    }

    /// The player gives an order. It resolves immediately.
    pub fn order(&mut self, order: Order) -> Result<(), &'static str> {
        self.check(Side::Player, order)?;
        self.apply(Side::Player, order);
        Ok(())
    }

    /// The player ends the turn: remaining heroes attack, the enemy acts, and the next round starts.
    pub fn end_turn(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        self.resolve_round();
        if self.outcome.is_none() {
            self.start_round();
        }
    }

    /// What the enemy unit in `slot` will do, given the board as it is now.
    pub fn intent(&self, slot: usize) -> Option<Intent> {
        let unit = self.unit(Side::Enemy, slot)?;
        if unit.stunned {
            return Some(Intent::Stunned);
        }
        if unit.charging && unit.acted {
            return Some(Intent::Charging {
                hits: self.skill_hits(Side::Enemy, slot, slot),
            });
        }
        let planned = self
            .intents
            .iter()
            .filter(|order| matches!(order, Order::Skill { slot: s, .. } if *s == slot))
            .filter_map(|&order| self.retarget(Side::Enemy, order))
            .find(|&order| self.check(Side::Enemy, order).is_ok());
        Some(match planned {
            Some(Order::Skill { target, .. }) => Intent::Skill {
                hits: self.skill_hits(Side::Enemy, slot, target),
            },
            _ => Intent::Basic {
                target: self.basic_target(Side::Enemy, slot),
            },
        })
    }

    /// The board at the end of this round if the player ended the turn now.
    pub fn forecast(&self) -> Battle {
        let mut fork = self.fork();
        fork.resolve_round();
        fork
    }

    /// Finds a unit by its stable id.
    pub fn find(&self, id: usize) -> Option<&Unit> {
        self.teams
            .iter()
            .flat_map(|team| team.slots.iter().flatten())
            .find(|unit| unit.id == id)
    }

    // ---- Resolution ----

    fn start_round(&mut self) {
        self.round += 1;
        let (per_round, cap) = (self.tuning.mana_per_round, self.tuning.mana_cap);
        for team in &mut self.teams {
            let fae_bonus = i32::from(team.tier(Family::Fae) >= 2);
            team.mana = (team.mana + per_round + fae_bonus).min(cap);
        }
        let horn = self.boons.mana_per_round;
        let player = &mut self.teams[Side::Player.index()];
        player.mana = (player.mana + horn).min(cap);
        for team in &mut self.teams {
            team.free_swap_used = false;
            for unit in team.slots.iter_mut().flatten() {
                unit.acted = false;
            }
        }
        self.clear_shields(Side::Player);
        self.say(|battle| format!("-- Round {} --", battle.round));
        self.start_charges();
        self.intents = ai::plan_enemy(self);
    }

    /// Enemies with a charged skill start charging whenever they can: not already charging, not
    /// stunned, off cooldown, and with the mana. The charge costs them this round's action.
    fn start_charges(&mut self) {
        for slot in 0..SLOTS {
            let team = &mut self.teams[Side::Enemy.index()];
            let mana = team.mana;
            let Some(unit) = team.unit_mut(slot) else {
                continue;
            };
            unit.charge_cooldown = unit.charge_cooldown.saturating_sub(1);
            let skill = unit.def().skill;
            if !skill.charged
                || unit.charging
                || unit.stunned
                || unit.charge_cooldown > 0
                || skill.cost > mana
            {
                continue;
            }
            unit.charging = true;
            unit.charge_damage = 0;
            unit.acted = true;
            team.mana -= skill.cost;
            self.charges += 1;
            self.say(|battle| {
                format!(
                    "{} begins charging {}",
                    battle.name(Side::Enemy, slot),
                    skill.name
                )
            });
        }
    }

    /// Ends a unit's charge. After firing it may charge again next round; after a break it
    /// rests a round first, so breaking buys real time.
    fn end_charge(unit: &mut Unit, broken: bool) {
        unit.charging = false;
        unit.charge_damage = 0;
        unit.charge_cooldown = if broken { 2 } else { 0 };
    }

    /// The charge breaks: the attack is lost, and so is the charger's next phase.
    fn break_charge(&mut self, side: Side, slot: usize) {
        let unit = self.unit_mut(side, slot);
        Battle::end_charge(unit, true);
        unit.stunned = true;
        self.breaks += 1;
        self.say(|battle| format!("  {}'s charge is broken!", battle.name(side, slot)));
    }

    /// Plays out the rest of the round: player attacks, enemy phase, end-of-round effects.
    /// Nothing more happens once the battle is decided.
    pub(crate) fn resolve_round(&mut self) {
        let phases: [fn(&mut Battle); 3] = [
            Battle::player_attacks,
            Battle::enemy_phase,
            Battle::end_round,
        ];
        for phase in phases {
            if self.outcome.is_some() {
                return;
            }
            phase(self);
        }
    }

    fn player_attacks(&mut self) {
        self.basic_attacks(Side::Player);
        self.end_phase(Side::Player);
    }

    fn enemy_phase(&mut self) {
        self.clear_shields(Side::Enemy);
        for order in self.intents.clone() {
            if let Some(order) = self.retarget(Side::Enemy, order)
                && self.check(Side::Enemy, order).is_ok()
            {
                self.apply(Side::Enemy, order);
            }
        }
        self.basic_attacks(Side::Enemy);
        self.end_phase(Side::Enemy);
    }

    /// A planned skill whose target moved or died falls back to the caster's basic-attack target.
    fn retarget(&self, side: Side, order: Order) -> Option<Order> {
        let Order::Skill { slot, target } = order else {
            return Some(order);
        };
        let unit = self.unit(side, slot)?;
        if self.skill_hits(side, slot, target).contains(&true) {
            return Some(order);
        }
        let fallback = match unit.def().skill.area {
            Area::Enemy | Area::AnyEnemy => self.basic_target(side, slot)?,
            _ => slot,
        };
        Some(Order::Skill {
            slot,
            target: fallback,
        })
    }

    fn apply(&mut self, side: Side, order: Order) {
        match order {
            Order::Swap { a, b } => {
                let cost = self.swap_cost(side);
                let team = self.team_mut(side);
                team.mana -= cost;
                team.free_swap_used = true;
                team.slots.swap(a, b);
                self.say(|battle| {
                    format!(
                        "{} and {} swap places",
                        battle.name(side, a),
                        battle.name(side, b)
                    )
                });
            }
            Order::Skill { slot, target } => self.cast(side, slot, target),
        }
    }

    fn cast(&mut self, side: Side, slot: usize, target: usize) {
        let Some(unit) = self.unit(side, slot) else {
            return;
        };
        let skill = unit.def().skill;
        let cost = self.skill_cost(side, unit);
        let caster_attack = unit.attack();
        let hits = self.skill_hits(side, slot, target);
        let receiving = if skill.area.hits_enemies() {
            side.other()
        } else {
            side
        };
        self.team_mut(side).mana -= cost;
        if let Some(unit) = self.team_mut(side).unit_mut(slot) {
            unit.acted = true;
            if unit.charging {
                Battle::end_charge(unit, false);
            }
        }
        self.say(|battle| format!("{} uses {}", battle.name(side, slot), skill.name));

        for &effect in skill.effects {
            if let Effect::Mana(amount) = effect {
                let cap = self.tuning.mana_cap;
                let team = self.team_mut(side);
                team.mana = (team.mana + amount).min(cap);
                continue;
            }
            if effect == Effect::Pull {
                // `target` is a single enemy; its lane's two slots trade places.
                let (a, b) = (target, lane_mate(target));
                self.team_mut(receiving).slots.swap(a, b);
                if receiving == Side::Enemy {
                    self.follow_moved_enemies(a, b);
                }
                continue;
            }
            for s in (0..SLOTS).filter(|&s| hits[s]) {
                let Some(victim) = self.unit(receiving, s) else {
                    continue;
                };
                match effect {
                    Effect::Damage(pct) => {
                        let hit = self.hit(side, slot, s, pct, false);
                        self.strike(receiving, s, hit);
                    }
                    Effect::Execute { pct, low_pct } => {
                        let low = victim.hp * 2 <= victim.max_hp;
                        let pct = if low { low_pct } else { pct };
                        let hit = self.hit(side, slot, s, pct, false);
                        self.strike(receiving, s, hit);
                    }
                    Effect::Stun => {
                        if victim.charging {
                            self.break_charge(receiving, s);
                        } else if !victim.stun_immune {
                            self.unit_mut(receiving, s).stunned = true;
                            self.say(|battle| {
                                format!("  {} is stunned", battle.name(receiving, s))
                            });
                        }
                    }
                    Effect::Shield(pct) => {
                        self.unit_mut(receiving, s).shield += percent(caster_attack, pct);
                    }
                    Effect::Heal(pct) => {
                        self.heal(receiving, s, percent(caster_attack, pct));
                    }
                    Effect::BuffAtk { pct, rounds } => {
                        let unit = self.unit_mut(receiving, s);
                        unit.buff_pct = pct;
                        unit.buff_rounds = rounds;
                    }
                    Effect::Burn { pct, rounds } => {
                        let burn = percent(caster_attack, pct).max(1);
                        let unit = self.unit_mut(receiving, s);
                        unit.burn = unit.burn.max(burn);
                        unit.burn_rounds = rounds;
                    }
                    Effect::Mana(_) | Effect::Pull => unreachable!("handled above"),
                }
            }
        }
        // Every hit of a skill counts as the caster's first strike, not only the first target.
        if skill.area.hits_enemies()
            && let Some(unit) = self.team_mut(side).unit_mut(slot)
        {
            unit.struck = true;
        }
    }

    /// Enemy slots `a` and `b` traded places, so the plan follows the units: each planned skill
    /// stays with its caster, and skills aimed at an ally stay on that ally. Skills aimed at the
    /// player's slots are untouched, because dodging those by moving is the point.
    fn follow_moved_enemies(&mut self, a: usize, b: usize) {
        let moved = |slot: usize| match slot {
            s if s == a => b,
            s if s == b => a,
            s => s,
        };
        let enemies = &self.teams[Side::Enemy.index()];
        for order in &mut self.intents {
            if let Order::Skill { slot, target } = order {
                *slot = moved(*slot);
                let area = enemies.slots[*slot]
                    .as_ref()
                    .map(|unit| unit.def().skill.area);
                if area == Some(Area::Ally) {
                    *target = moved(*target);
                }
            }
        }
    }

    /// The living unit in a slot the caller has just checked.
    fn unit_mut(&mut self, side: Side, slot: usize) -> &mut Unit {
        self.team_mut(side)
            .unit_mut(slot)
            .expect("slot was checked to hold a living unit")
    }

    fn basic_attacks(&mut self, side: Side) {
        for slot in 0..SLOTS {
            if self.outcome.is_some() {
                return;
            }
            let Some(unit) = self.unit(side, slot) else {
                continue;
            };
            if unit.acted || unit.stunned {
                continue;
            }
            let Some(target) = self.basic_target(side, slot) else {
                continue;
            };
            let hit = self.hit(side, slot, target, 100, true);
            self.unit_mut(side, slot).acted = true;
            self.say(|battle| {
                format!(
                    "{} attacks {}",
                    battle.name(side, slot),
                    battle.name(side.other(), target)
                )
            });
            self.strike(side.other(), target, hit);
            if let Some(unit) = self.team_mut(side).unit_mut(slot) {
                unit.struck = true;
            }
        }
    }

    /// A hit lands, and the log shows how it was worked out.
    fn strike(&mut self, side: Side, slot: usize, hit: Hit) {
        self.damage(side, slot, hit.damage, Some(hit));
    }

    fn damage(&mut self, side: Side, slot: usize, amount: i32, hit: Option<Hit>) {
        let tuning = self.tuning.clone();
        let Some(unit) = self.team_mut(side).unit_mut(slot) else {
            return;
        };
        let absorbed = amount.min(unit.shield);
        unit.shield -= absorbed;
        let before = unit.hp;
        unit.hp = (unit.hp - (amount - absorbed)).max(0);
        let mark = (unit.id, before, unit.hp);
        let died = unit.hp == 0;
        let broke = if unit.charging && !died {
            unit.charge_damage += amount - absorbed;
            unit.break_left(&tuning) == Some(0)
        } else {
            false
        };
        self.say(|battle| {
            let name = battle.name(side, slot);
            let math = hit.map_or(String::new(), |hit| {
                format!(" [{} x {}]", hit.might, fury_text(hit.fury_pct))
            });
            match (absorbed, died) {
                (0, false) => format!("  {name} takes {amount}{math}"),
                (0, true) => format!("  {name} takes {amount}{math} and falls"),
                (_, false) => format!(
                    "  {name} takes {}{math} ({absorbed} shielded)",
                    amount - absorbed
                ),
                (_, true) => format!("  {name} takes {}{math} and falls", amount - absorbed),
            }
        });
        self.mark(mark);
        if broke {
            self.break_charge(side, slot);
        }
        if died {
            self.check_outcome();
        }
    }

    fn heal(&mut self, side: Side, slot: usize, amount: i32) {
        let unit = self.unit_mut(side, slot);
        let healed = amount.min(unit.max_hp - unit.hp);
        unit.hp += healed;
        let mark = (unit.id, unit.hp - healed, unit.hp);
        if healed > 0 {
            self.say(|battle| format!("  {} heals {healed}", battle.name(side, slot)));
            self.mark(mark);
        }
    }

    fn clear_shields(&mut self, side: Side) {
        for unit in self.team_mut(side).slots.iter_mut().flatten() {
            unit.shield = 0;
        }
    }

    /// A stun lasts through one of the unit's own phases, then leaves it immune for a round.
    fn end_phase(&mut self, side: Side) {
        for unit in self.team_mut(side).slots.iter_mut().flatten() {
            unit.stun_immune = unit.stunned;
            unit.stunned = false;
        }
    }

    fn end_round(&mut self) {
        for side in [Side::Enemy, Side::Player] {
            for slot in 0..SLOTS {
                if self.outcome.is_some() {
                    return;
                }
                let Some(unit) = self.team_mut(side).unit_mut(slot) else {
                    continue;
                };
                unit.buff_rounds = unit.buff_rounds.saturating_sub(1);
                if unit.buff_rounds == 0 {
                    unit.buff_pct = 0;
                }
                if unit.burn_rounds > 0 {
                    unit.burn_rounds -= 1;
                    let burn = unit.burn;
                    if unit.burn_rounds == 0 {
                        unit.burn = 0;
                    }
                    // Burn ignores shields.
                    let shield = std::mem::take(&mut unit.shield);
                    self.damage(side, slot, burn, None);
                    if let Some(unit) = self.team_mut(side).unit_mut(slot) {
                        unit.shield = shield;
                    }
                }
            }
            if self.outcome.is_some() {
                return;
            }
            self.druid_heal(side);
        }
        if self.round >= self.tuning.max_rounds {
            self.outcome = Some(Side::Enemy);
            self.say(|_| "The battle drags on too long. Defeat.".into());
        }
    }

    fn druid_heal(&mut self, side: Side) {
        let tier = self.team(side).tier(Family::Druid);
        if tier == 0 {
            return;
        }
        let wounded = |battle: &Battle, slot: usize| {
            battle
                .unit(side, slot)
                .filter(|unit| unit.hp < unit.max_hp)
                .map(|unit| (unit.hp * 100 / unit.max_hp, slot))
        };
        let slots: Vec<usize> = if tier >= 2 {
            (0..SLOTS).filter(|&s| wounded(self, s).is_some()).collect()
        } else {
            let weakest = (0..SLOTS).filter_map(|s| wounded(self, s)).min();
            weakest.map(|(_, slot)| slot).into_iter().collect()
        };
        for slot in slots {
            let amount = percent(self.unit_mut(side, slot).max_hp, 10).max(1);
            self.heal(side, slot, amount);
        }
    }

    /// The player wins when the last enemy falls, even if the player's last hero falls with it.
    fn check_outcome(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        if !self.team(Side::Enemy).any_alive() {
            self.outcome = Some(Side::Player);
            self.say(|_| "Victory!".into());
        } else if !self.team(Side::Player).any_alive() {
            self.outcome = Some(Side::Enemy);
            self.say(|_| "Defeat.".into());
        }
    }
}
