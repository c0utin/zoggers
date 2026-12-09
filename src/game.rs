//! App state: the current run, what the player has tapped so far, and how taps change both.
//! All rules live in `zoggers-rules`; this only translates taps into rule calls.

use bevy::prelude::*;
use zoggers_rules::ai::auto_orders;
use zoggers_rules::battle::{Battle, Order, Side};
use zoggers_rules::data::Tuning;
use zoggers_rules::moments::{self, Moment};
use zoggers_rules::run::{Run, Stage};

/// What the player has tapped and not yet completed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pick {
    #[default]
    None,
    /// Battle: one of the player's heroes is selected.
    Hero(usize),
    /// Battle: the selected hero's skill is waiting for a target.
    SkillTarget(usize),
    /// Battle: the selected slot is waiting for a slot to swap with.
    SwapWith(usize),
    /// Formation: the first of two party positions to trade places.
    Party(usize),
}

/// Something a tap does. Attached to the button that does it.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Draft(usize),
    Choose(usize),
    /// Skip the Skirmish on offer for its token.
    Skip,
    Party(usize),
    AutoArrange,
    Fight,
    Unit(Side, usize),
    UseSkill,
    StartSwap,
    Cancel,
    EndTurn,
    /// Leave a finished battle.
    Continue,
    BuyHero(usize),
    BuyRelic(usize),
    /// Buy the shop's scroll and use it on the hero at this party position.
    BuyScroll(usize),
    /// Sell a held relic, by its position.
    SellRelic(usize),
    /// Move a held relic one place left.
    MoveRelic(usize),
    Reroll,
    LeaveShop,
    Shrine {
        rest: bool,
    },
    NewRun,
    /// Start a run at the boss with a random party.
    BossTrial,
    /// Switch between the auto-battle with big moments and full control.
    ToggleMode,
    /// Close the title screen and play.
    Start,
    /// Open the title screen, which explains the goal and the rules.
    HowToPlay,
    /// Take one of the choices at a big moment.
    TakeChoice(usize),
    /// Show the rest of the round at once.
    SkipPlayback,
}

#[derive(Resource)]
pub struct Game {
    pub run: Run,
    pub seed: u64,
    pub pick: Pick,
    /// Auto-battle with big moments; false is full control every round.
    pub auto: bool,
    /// Auto-battle: log lines of the current battle revealed so far.
    pub shown: usize,
    /// Auto-battle: the battle is paused for this decision.
    pub moment: Option<Moment>,
    /// The title screen is open; the battle waits behind it.
    pub intro: bool,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Self::with_run(Run::new(seed, Tuning::default()), seed, true)
    }

    fn with_run(run: Run, seed: u64, auto: bool) -> Self {
        Self {
            run,
            seed,
            pick: Pick::None,
            auto,
            shown: 0,
            moment: None,
            intro: true,
        }
    }

    pub fn act(&mut self, action: Action) {
        let pick = std::mem::take(&mut self.pick);
        match action {
            Action::Draft(pick) => self.run.draft(pick),
            Action::Choose(option) => self.run.choose(option),
            Action::Skip => self.run.skip(),
            Action::Party(position) => match pick {
                Pick::Party(first) if first != position => self.run.arrange(first, position),
                Pick::Party(_) => {}
                _ => self.pick = Pick::Party(position),
            },
            Action::AutoArrange => self.run.auto_arrange(),
            Action::Fight => {
                self.run.fight();
                self.shown = 0;
                self.moment = None;
            }
            Action::Unit(side, slot) => self.tap_unit(pick, side, slot),
            Action::UseSkill => {
                if let Pick::Hero(slot) = pick {
                    self.use_skill(slot);
                }
            }
            Action::StartSwap => {
                if let Pick::Hero(slot) = pick {
                    self.pick = Pick::SwapWith(slot);
                }
            }
            Action::Cancel => {}
            Action::EndTurn => {
                if let Some(battle) = self.run.battle_mut() {
                    battle.end_turn();
                }
            }
            Action::Continue => self.run.conclude(),
            Action::BuyHero(index) => self.run.buy_hero(index),
            Action::BuyRelic(index) => self.run.buy_relic(index),
            Action::BuyScroll(position) => self.run.buy_scroll(position),
            Action::SellRelic(index) => self.run.sell_relic(index),
            Action::MoveRelic(index) => self.run.move_relic_left(index),
            Action::Reroll => self.run.reroll(),
            Action::LeaveShop => self.run.leave_shop(),
            Action::Shrine { rest } => self.run.shrine(rest),
            Action::NewRun => {
                let seed = self.seed.wrapping_add(1);
                *self = Game::with_run(Run::new(seed, Tuning::default()), seed, self.auto);
                self.intro = false;
            }
            Action::BossTrial => {
                let seed = self.seed.wrapping_add(1);
                *self = Game::with_run(Run::boss_trial(seed, Tuning::default()), seed, self.auto);
                self.intro = false;
            }
            Action::Start => self.intro = false,
            Action::HowToPlay => self.intro = true,
            Action::ToggleMode => {
                self.auto = !self.auto;
                self.moment = None;
                self.shown = self.run.battle().map_or(0, |battle| battle.log.len());
            }
            Action::TakeChoice(index) => {
                let choice = self
                    .moment
                    .take()
                    .and_then(|m| m.choices.into_iter().nth(index));
                if let (Some(choice), Some(battle)) = (choice, self.run.battle_mut()) {
                    for order in choice.orders {
                        let _ = battle.order(order);
                    }
                    auto_orders(battle);
                    battle.end_turn();
                }
            }
            Action::SkipPlayback => {
                self.shown = self.run.battle().map_or(0, |battle| battle.log.len());
            }
        }
    }

    /// The selected hero's skill: cast it now, or wait for a target if it needs one.
    fn use_skill(&mut self, slot: usize) {
        let Some(battle) = self.run.battle_mut() else {
            return;
        };
        let Some(unit) = battle.unit(Side::Player, slot) else {
            return;
        };
        if unit.def().skill.area.is_targeted() {
            self.pick = Pick::SkillTarget(slot);
        } else {
            // An order the rules reject changes nothing, and the button for it is disabled.
            let _ = battle.order(Order::Skill { slot, target: slot });
        }
    }

    fn tap_unit(&mut self, pick: Pick, side: Side, slot: usize) {
        let Some(battle) = self.run.battle_mut() else {
            return;
        };
        match pick {
            Pick::SkillTarget(caster) => {
                let aims_at = match battle.unit(Side::Player, caster) {
                    Some(unit) if unit.def().skill.area.hits_enemies() => Side::Enemy,
                    _ => Side::Player,
                };
                let order = Order::Skill {
                    slot: caster,
                    target: slot,
                };
                // Tapping anything that is not a legal target cancels the skill.
                if side == aims_at {
                    let _ = battle.order(order);
                }
            }
            Pick::SwapWith(first) if side == Side::Player => {
                let _ = battle.order(Order::Swap { a: first, b: slot });
            }
            Pick::Hero(selected) if side == Side::Player && selected == slot => {}
            _ => {
                if side == Side::Player && battle.unit(side, slot).is_some() {
                    self.pick = Pick::Hero(slot);
                }
            }
        }
    }

    /// Whether the auto-battle has something to do on its next tick.
    pub fn wants_tick(&self) -> bool {
        match (self.auto && !self.intro, self.run.battle()) {
            (true, Some(battle)) => {
                self.shown < battle.log.len() || (battle.outcome.is_none() && self.moment.is_none())
            }
            _ => false,
        }
    }

    /// Auto-battle: reveal the next line of the round, or once the round is shown, pause for a
    /// big moment or play the next round.
    pub fn tick(&mut self) {
        let shown = self.shown;
        let Some(battle) = self.run.battle_mut() else {
            return;
        };
        if shown < battle.log.len() {
            self.shown = next_stop(battle, shown);
            return;
        }
        if battle.outcome.is_some() || self.moment.is_some() {
            return;
        }
        match moments::detect(battle) {
            Some(moment) => self.moment = Some(moment),
            None => {
                auto_orders(battle);
                battle.end_turn();
            }
        }
    }

    /// The stage the view should draw.
    pub fn stage(&self) -> &Stage {
        &self.run.stage
    }
}

/// How far one playback step reveals: an action line together with the lines indented under it
/// ("takes 12", "is stunned"), so each step is one thing happening.
fn next_stop(battle: &Battle, shown: usize) -> usize {
    let mut end = shown + 1;
    while battle
        .log
        .get(end)
        .is_some_and(|line| line.starts_with("  "))
    {
        end += 1;
    }
    end
}
