//! Enemy planning and the bots that stand in for players in simulations.
//!
//! Both look ahead the same way: try an order on a copy of the battle, play out the round, and
//! score the board that results.

use crate::battle::{Battle, Order, SLOTS, Side, Unit};
use crate::data::Area;
use crate::rng::Rng;

/// How good the board is for `side`. Higher is better.
pub fn score(battle: &Battle, side: Side) -> i32 {
    let outcome = match battle.outcome {
        Some(winner) if winner == side => 10_000,
        Some(_) => -10_000,
        None => 0,
    };
    let team_value = |side: Side| -> i32 {
        let team = battle.team(side);
        (0..SLOTS)
            .filter_map(|slot| team.unit(slot))
            .map(unit_value)
            .sum()
    };
    // Mana that would overflow the cap next round is worth nothing.
    let tuning = &battle.tuning;
    let kept_mana = battle
        .team(side)
        .mana
        .min(tuning.mana_cap - tuning.mana_per_round);
    // Excalibur is worth a few of its holder's hits to whoever holds it.
    let sword = match battle.holder() {
        Some((holder, slot)) if battle.tuning.excalibur_pct > 0 => {
            let value = 3 * battle.unit(holder, slot).map_or(0, Unit::attack);
            if holder == side { value } else { -value }
        }
        _ => 0,
    };
    outcome + team_value(side) - team_value(side.other()) + 2 * kept_mana + sword
}

/// A living unit is worth its HP, a bonus for still being on the board, and its lasting effects.
fn unit_value(unit: &Unit) -> i32 {
    let pending_burn = unit.burn * i32::from(unit.burn_rounds);
    let stun = if unit.stunned { unit.attack() } else { 0 };
    // A charge about to fire is a threat worth breaking.
    let charge = if unit.charging { 4 * unit.attack() } else { 0 };
    unit.hp + unit.max_hp / 3 + unit.shield / 2 - pending_burn - stun + charge
}

/// The enemy's plan for the round: skills only, chosen one at a time for as long as each one
/// improves the expected board. It assumes the player only makes basic attacks, which is what
/// lets the player outplay it. A charge started last round always fires.
pub fn plan_enemy(battle: &Battle) -> Vec<Order> {
    let evaluate = |plan: &[Order]| {
        let mut fork = battle.fork();
        fork.intents = plan.to_vec();
        fork.resolve_round();
        score(&fork, Side::Enemy)
    };
    let mut plan: Vec<Order> = (0..SLOTS)
        .filter(|&slot| {
            battle
                .unit(Side::Enemy, slot)
                .is_some_and(|unit| unit.charging && !unit.acted)
        })
        .map(|slot| Order::Skill { slot, target: slot })
        .collect();
    let mut best = evaluate(&plan);
    loop {
        let mut pick = None;
        for order in enemy_candidates(battle, &plan) {
            plan.push(order);
            let value = evaluate(&plan);
            plan.pop();
            if value > best {
                best = value;
                pick = Some(order);
            }
        }
        match pick {
            Some(order) => plan.push(order),
            None => return plan,
        }
    }
}

/// Skills the enemy could still add to `plan` with the mana it has left.
fn enemy_candidates(battle: &Battle, plan: &[Order]) -> Vec<Order> {
    let caster = |order: &Order| match *order {
        Order::Skill { slot, .. } => Some(slot),
        Order::Swap { .. } => None,
    };
    let spent: i32 = plan
        .iter()
        .filter_map(caster)
        .filter_map(|slot| battle.unit(Side::Enemy, slot))
        .map(Unit::skill_cost)
        .sum();
    let mana_left = battle.team(Side::Enemy).mana - spent;
    battle
        .legal_orders(Side::Enemy, false)
        .into_iter()
        .filter(|order| {
            let slot = caster(order).expect("swaps were excluded");
            let cost = battle.unit(Side::Enemy, slot).map_or(0, Unit::skill_cost);
            cost <= mana_left && !plan.iter().any(|planned| caster(planned) == Some(slot))
        })
        .collect()
}

/// A stand-in for a player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bot {
    /// Never gives an order: the battle plays itself, as in the original card battlers.
    Auto,
    /// Gives random legal orders.
    Random,
    /// Uses every skill as soon as it can afford it, on the obvious target, and never swaps:
    /// the "auto-battle with auto-skills" of modern idle RPGs.
    Masher,
    /// Plays the auto-battle and, at each big moment, takes the best choice offered.
    Moments,
    /// Looks `depth` orders ahead and takes the best line.
    Planner { depth: u8 },
}

/// Most orders a bot gives in one round. Mana normally stops it far sooner; this bounds variants
/// where swaps are free.
const MAX_ORDERS: usize = 8;

impl Bot {
    pub fn name(self) -> &'static str {
        match self {
            Bot::Auto => "Auto (no orders)",
            Bot::Random => "Random orders",
            Bot::Masher => "Masher (auto-skills)",
            Bot::Moments => "Auto + moments",
            Bot::Planner { depth: 1 } => "Planner (1 ahead)",
            Bot::Planner { .. } => "Planner (2 ahead)",
        }
    }

    /// Gives this bot's orders for the round. Does not end the turn.
    pub fn give_orders(self, battle: &mut Battle, rng: &mut Rng) -> Vec<Order> {
        let mut given = Vec::new();
        if self == Bot::Moments {
            let moment = crate::moments::detect(battle);
            if let Some(choice) = moment.as_ref().and_then(|m| m.choices.get(1)) {
                for &order in &choice.orders {
                    if battle.order(order).is_ok() {
                        given.push(order);
                    }
                }
            }
            auto_orders(battle);
            return given;
        }
        loop {
            let next = match self {
                Bot::Auto => None,
                Bot::Random => {
                    let orders = battle.legal_orders(Side::Player, true);
                    // Stop about a third of the time, so it gives one or two orders a round.
                    (!orders.is_empty() && rng.below(3) > 0)
                        .then(|| orders[rng.below(orders.len())])
                }
                Bot::Masher => next_auto_order(battle),
                Bot::Moments => unreachable!("handled above"),
                Bot::Planner { depth } => {
                    let stand_pat = round_score(battle);
                    best_line(battle, depth)
                        .filter(|&(value, _)| value > stand_pat)
                        .map(|(_, order)| order)
                }
            };
            match next {
                Some(order) if given.len() < MAX_ORDERS && battle.order(order).is_ok() => {
                    given.push(order);
                }
                _ => return given,
            }
        }
    }

    /// Plays a battle to its end and reports whether the player won.
    pub fn play(self, battle: &mut Battle, rng: &mut Rng) -> bool {
        while battle.outcome.is_none() {
            self.give_orders(battle, rng);
            battle.end_turn();
        }
        battle.outcome == Some(Side::Player)
    }
}

/// What the auto-battle does on its own each round: every affordable skill, on the obvious
/// target, and no swaps.
pub fn auto_orders(battle: &mut Battle) {
    for _ in 0..MAX_ORDERS {
        match next_auto_order(battle) {
            Some(order) if battle.order(order).is_ok() => {}
            _ => return,
        }
    }
}

fn next_auto_order(battle: &Battle) -> Option<Order> {
    (0..SLOTS).find_map(|slot| obvious_skill(battle, slot))
}

/// The skill order a player would give without thinking: attacks go at whoever the hero would
/// hit anyway, and help goes to the most wounded ally.
fn obvious_skill(battle: &Battle, slot: usize) -> Option<Order> {
    let targets = battle.skill_targets(Side::Player, slot);
    let health = |target: &usize| {
        let unit = battle.unit(Side::Player, *target)?;
        Some(unit.hp * 100 / unit.max_hp)
    };
    let target = match battle.unit(Side::Player, slot)?.def().skill.area {
        Area::Enemy | Area::AnyEnemy => battle
            .basic_target(Side::Player, slot)
            .filter(|&target| targets[target])
            .or_else(|| targets.iter().position(|&legal| legal))?,
        Area::Ally => (0..SLOTS)
            .filter(|&target| targets[target])
            .min_by_key(health)?,
        _ => slot,
    };
    let order = Order::Skill { slot, target };
    battle.check(Side::Player, order).is_ok().then_some(order)
}

/// The player's score if the turn ended now.
fn round_score(battle: &Battle) -> i32 {
    score(&battle.forecast(), Side::Player)
}

/// The best score reachable within `depth` more orders, and the first order of that line.
fn best_line(battle: &Battle, depth: u8) -> Option<(i32, Order)> {
    let mut best: Option<(i32, Order)> = None;
    for order in battle.legal_orders(Side::Player, true) {
        let mut fork = battle.fork();
        if fork.order(order).is_err() {
            continue;
        }
        let mut value = round_score(&fork);
        if depth > 1
            && let Some((deeper, _)) = best_line(&fork, depth - 1)
        {
            value = value.max(deeper);
        }
        if best.is_none_or(|(best_value, _)| value > best_value) {
            best = Some((value, order));
        }
    }
    best
}
