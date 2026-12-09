//! Auto-battle with big moments.
//!
//! The battle plays itself: each round, every hero uses its skill when it can afford it and
//! otherwise attacks. It pauses only when a decision changes the outcome of the round: a boss is
//! charging or firing, or letting the round play would cost a hero. At a pause the player picks
//! one of a few choices, each with its result shown before they commit.

use crate::ai::{auto_orders, score};
use crate::battle::{Battle, Intent, Order, SLOTS, Side};

/// How much better than letting the round play a choice must be to be offered, in score points
/// (roughly HP).
const BETTER_BY: i32 = 6;
/// Choices offered besides "Let it play".
const CHOICES: usize = 2;

#[derive(Clone, Debug)]
pub struct Choice {
    pub label: String,
    /// What happens this round if this choice is taken.
    pub result: String,
    /// The player's order; empty for "Let it play".
    pub orders: Vec<Order>,
}

#[derive(Clone, Debug)]
pub struct Moment {
    /// Why the battle paused.
    pub reason: String,
    /// "Let it play" first, then the best alternatives.
    pub choices: Vec<Choice>,
}

/// Plays the round the auto-battle way, after `orders`, and returns the board at its end.
pub fn play_out(battle: &Battle, orders: &[Order]) -> Option<Battle> {
    let mut fork = battle.fork();
    for &order in orders {
        fork.order(order).ok()?;
    }
    auto_orders(&mut fork);
    Some(fork.forecast())
}

/// Who first draws Excalibur if the battle plays itself with no choices taken: the unit's id
/// and the round, 0 when a unit already holds it. Looks a few rounds ahead at most.
pub fn first_sword(battle: &Battle) -> Option<(usize, u32)> {
    if let Some(id) = battle.excalibur {
        return Some((id, 0));
    }
    let mut fork = battle.fork();
    for _ in 0..6 {
        if fork.outcome.is_some() {
            return None;
        }
        let round = fork.round;
        auto_orders(&mut fork);
        fork.end_turn();
        if let Some(id) = fork.excalibur {
            return Some((id, round));
        }
    }
    None
}

/// Whether the battle should pause before this round, and with which choices.
pub fn detect(battle: &Battle) -> Option<Moment> {
    if battle.outcome.is_some() {
        return None;
    }
    let auto = play_out(battle, &[])?;
    let mut reasons = Vec::new();
    for slot in 0..SLOTS {
        let Some(unit) = battle.unit(Side::Enemy, slot) else {
            continue;
        };
        let skill = unit.def().skill;
        match battle.intent(slot) {
            Some(Intent::Charging { .. }) => reasons.push(format!(
                "{} is charging {}. It fires next round unless you break it.",
                unit.def().name,
                skill.name
            )),
            Some(Intent::Skill { .. }) if unit.charging => reasons.push(format!(
                "{}'s {} fires this round!",
                unit.def().name,
                skill.name
            )),
            _ => {}
        }
    }
    if auto.excalibur != battle.excalibur
        && let Some((side, slot)) = auto.holder()
    {
        let name = auto.unit(side, slot).map_or("someone", |u| u.def().name);
        reasons.push(match side {
            Side::Enemy => format!("If the round plays on its own, {name} takes Excalibur."),
            // Who draws the sword matters: a tank soaks the attacks it draws, a striker doubles
            // its damage but becomes everyone's target.
            Side::Player => {
                let verb = if battle.excalibur.is_none() { "draw" } else { "take" };
                format!(
                    "{name} is about to {verb} Excalibur, and then every enemy's basic attack goes at {name}. Is that the right hero?"
                )
            }
        });
    }
    let lost = fallen(battle, &auto, Side::Player);
    if !lost.is_empty() {
        reasons.push(format!(
            "If the round plays on its own, {} will fall.",
            lost.join(" and ")
        ));
    }
    if reasons.is_empty() {
        return None;
    }

    let auto_value = score(&auto, Side::Player);
    let mut options: Vec<(i32, Choice)> = battle
        .legal_orders(Side::Player, true)
        .into_iter()
        .filter_map(|order| {
            let end = play_out(battle, &[order])?;
            let value = score(&end, Side::Player);
            (value >= auto_value + BETTER_BY).then(|| {
                let choice = Choice {
                    label: describe(battle, order),
                    result: result(battle, &end),
                    orders: vec![order],
                };
                (value, choice)
            })
        })
        .collect();
    options.sort_by_key(|(value, _)| -value);
    // Two choices with the same result are one choice to the player.
    let mut choices = vec![Choice {
        label: "Let it play".into(),
        result: result(battle, &auto),
        orders: Vec::new(),
    }];
    for (_, choice) in options {
        if choices.len() > CHOICES {
            break;
        }
        if choices.iter().all(|c| c.result != choice.result) {
            choices.push(choice);
        }
    }
    (choices.len() > 1).then(|| Moment {
        reason: reasons.join(" "),
        choices,
    })
}

/// Names of `side`'s units alive in `before` and fallen in `after`.
fn fallen(before: &Battle, after: &Battle, side: Side) -> Vec<&'static str> {
    (0..SLOTS)
        .filter_map(|slot| before.unit(side, slot))
        .filter(|unit| after.find(unit.id).is_none_or(|u| !u.alive()))
        .map(|unit| unit.def().name)
        .collect()
}

/// What a round's end looks like from where it started.
fn result(before: &Battle, after: &Battle) -> String {
    let mut parts = Vec::new();
    match after.outcome {
        Some(Side::Player) => parts.push("you win the battle".to_string()),
        Some(Side::Enemy) => parts.push("you lose the battle".to_string()),
        None => {}
    }
    if after.breaks > before.breaks {
        parts.push("breaks the charge".into());
    }
    if after.excalibur != before.excalibur && after.outcome.is_none() {
        parts.push(match after.holder() {
            Some((side, slot)) => {
                let name = after.unit(side, slot).map_or("someone", |u| u.def().name);
                format!("{name} gets Excalibur")
            }
            None => "Excalibur goes back to the stone".into(),
        });
    }
    let lost = fallen(before, after, Side::Player);
    if lost.is_empty() {
        parts.push("none of yours fall".into());
    } else {
        parts.push(format!("{} falls", lost.join(" and ")));
    }
    let killed = fallen(before, after, Side::Enemy);
    if !killed.is_empty() && after.outcome.is_none() {
        parts.push(format!("{} falls", killed.join(" and ")));
    }
    let hp = |battle: &Battle| -> i32 {
        (0..SLOTS)
            .filter_map(|slot| battle.unit(Side::Player, slot))
            .map(|unit| unit.hp)
            .sum()
    };
    parts.push(format!("your heroes lose {} HP", hp(before) - hp(after)));
    let mut text = parts.join(", ");
    text[..1].make_ascii_uppercase();
    text
}

/// A player order in words.
pub fn describe(battle: &Battle, order: Order) -> String {
    let name = |side: Side, slot: usize| {
        battle.team(side).slots[slot]
            .as_ref()
            .filter(|unit| unit.alive())
            .map_or("the empty slot", |unit| unit.def().name)
    };
    match order {
        Order::Skill { slot, target } => {
            let skill = battle
                .unit(Side::Player, slot)
                .map(|unit| unit.def().skill)
                .expect("orders come from legal_orders");
            if !skill.area.is_targeted() {
                return format!("{}: {}", name(Side::Player, slot), skill.name);
            }
            let side = if skill.area.hits_enemies() {
                Side::Enemy
            } else {
                Side::Player
            };
            format!(
                "{}: {} on {}",
                name(Side::Player, slot),
                skill.name,
                name(side, target)
            )
        }
        Order::Swap { a, b } => format!(
            "Swap {} and {}",
            name(Side::Player, a),
            name(Side::Player, b)
        ),
    }
}
