//! Balance lab: plays thousands of battles and runs with bots to test design questions.
//!
//! ```sh
//! cargo run -p zoggers-rules --example lab --release            # full
//! cargo run -p zoggers-rules --example lab --release -- quick   # about ten times fewer games
//! cargo run -p zoggers-rules --example lab --release -- runs    # only full runs and the shop
//! ```
//!
//! "Auto" never gives an order, which is how the 2013 card battlers played. "Masher" fires every
//! skill as soon as it can, like the auto mode of a modern idle RPG. "Planner" looks ahead. The
//! gap between Masher and Planner measures how much the player's decisions matter.

use std::thread;

use zoggers_rules::ai::Bot;
use zoggers_rules::battle::{Battle, Order, SLOTS, Side, Unit, synergy_tiers};
use zoggers_rules::data::{Area, FAMILIES, HEROES, HeroId, Tuning, recruitable};
use zoggers_rules::rng::Rng;
use zoggers_rules::run::{
    INTEREST_CAP, INTEREST_STEP, NodeKind, REGIONS, Run, STEPS, STOPS, Stage, front_melee,
};

const PLANNER: Bot = Bot::Planner { depth: 2 };

fn main() {
    let quick = std::env::args().any(|arg| arg == "quick");
    let games = if quick { 200 } else { 2000 };
    if std::env::args().any(|arg| arg == "heroes") {
        heroes(games * 2);
        return;
    }
    if std::env::args().any(|arg| arg == "fun") {
        fun(games);
        return;
    }
    if std::env::args().any(|arg| arg == "excalibur") {
        excalibur(games);
        return;
    }
    if std::env::args().any(|arg| arg == "runs") {
        runs(games / 2);
        shop(games / 2);
        return;
    }

    println!("Zoggers balance lab ({games} battles per cell)\n");
    agency(games);
    variants(games / 2);
    heroes(games * 2);
    synergies(games * 2);
    runs(games / 2);
    boss(games);
    moments(games);
    shop(games / 2);
    excalibur(games);
    fun(games);
}

/// How one battle felt, from the player's side.
#[derive(Default)]
struct Feel {
    games: usize,
    wins: usize,
    rounds: u32,
    /// Times the side ahead on HP changed.
    lead_changes: usize,
    /// Wins after being 15 points of HP share behind.
    comebacks: usize,
    /// Battles whose winner ended below 30% of its HP.
    close: usize,
    /// Rounds the auto-battle paused for a choice.
    pauses: usize,
}

impl Feel {
    fn add(&mut self, other: &Feel) {
        self.games += other.games;
        self.wins += other.wins;
        self.rounds += other.rounds;
        self.lead_changes += other.lead_changes;
        self.comebacks += other.comebacks;
        self.close += other.close;
        self.pauses += other.pauses;
    }
}

/// A side's HP as a share of its max HP, in percent.
fn hp_share(battle: &Battle, side: Side) -> i32 {
    let units = battle.team(side).slots.iter().flatten();
    let (hp, max) = units.fold((0, 0), |(hp, max), u| (hp + u.hp.max(0), max + u.max_hp));
    hp * 100 / max.max(1)
}

fn feel(bot: Bot, battle: &mut Battle, rng: &mut Rng) -> Feel {
    let mut feel = Feel {
        games: 1,
        ..Feel::default()
    };
    let mut leader = 0i32;
    let mut worst = 0i32;
    while battle.outcome.is_none() {
        if zoggers_rules::moments::detect(battle).is_some() {
            feel.pauses += 1;
        }
        bot.give_orders(battle, rng);
        battle.end_turn();
        let lead = hp_share(battle, Side::Player) - hp_share(battle, Side::Enemy);
        worst = worst.min(lead);
        let now = lead.signum();
        if now != 0 {
            if leader != 0 && now != leader {
                feel.lead_changes += 1;
            }
            leader = now;
        }
    }
    let won = battle.outcome == Some(Side::Player);
    let winner = if won { Side::Player } else { Side::Enemy };
    feel.wins = usize::from(won);
    feel.rounds = battle.round;
    feel.comebacks = usize::from(won && worst <= -15);
    feel.close = usize::from(hp_share(battle, winner) < 30);
    feel
}

/// Question 10: which battle twists make fights swingier and more decided by the player?
fn fun(games: usize) {
    println!(
        "## 10. Fun: battle twists ({games} battles per cell at +1 level, {} runs per row)",
        games / 2
    );
    println!("Gap: planner minus masher. Depth: planning two orders ahead minus one.");
    println!("Feel columns use auto + moments, the default way to play.\n");
    println!(
        "{:<26} {:>7} {:>8} {:>6} {:>6} {:>7} {:>8} {:>10} {:>6} {:>7} {:>8}",
        "twist",
        "masher",
        "planner",
        "gap",
        "depth",
        "auto+m",
        "rounds",
        "lead flips",
        "comeb.",
        "close",
        "run win"
    );
    let classic = Tuning {
        excalibur_pct: 0,
        overtime_round: 0,
        ..Tuning::default()
    };
    let sword = Tuning {
        excalibur_pct: Tuning::default().excalibur_pct,
        ..classic.clone()
    };
    let rows: Vec<(&str, Tuning)> = vec![
        ("classic (no twist)", classic.clone()),
        ("Excalibur", sword.clone()),
        (
            "overtime from round 5",
            Tuning {
                overtime_round: 5,
                ..classic.clone()
            },
        ),
        (
            "vengeance +2 mana",
            Tuning {
                vengeance_mana: 2,
                ..classic.clone()
            },
        ),
        (
            "Excalibur + overtime",
            Tuning {
                overtime_round: 5,
                ..sword.clone()
            },
        ),
        (
            "same, no hero passives",
            Tuning {
                overtime_round: 5,
                passives: false,
                ..sword.clone()
            },
        ),
        (
            "Excalibur + vengeance",
            Tuning {
                vengeance_mana: 2,
                ..sword.clone()
            },
        ),
        (
            "all three",
            Tuning {
                overtime_round: 5,
                vengeance_mana: 2,
                ..sword.clone()
            },
        ),
    ];
    for (name, tuning) in rows {
        let masher = battles(Bot::Masher, games, 1, &tuning);
        let planner = battles(PLANNER, games, 1, &tuning);
        let shallow = battles(Bot::Planner { depth: 1 }, games, 1, &tuning);
        let mut moments = Feel::default();
        for f in parallel(games, |seed| {
            let mut rng = Rng::new(seed);
            let (_, mut battle) = matchup(&mut rng, 1, &tuning);
            feel(Bot::Moments, &mut battle, &mut rng)
        }) {
            moments.add(&f);
        }
        let runs = parallel(games / 2, |seed| {
            play_run_with(seed, Bot::Moments, Route::Random, Shopper::Saver, &tuning)
        });
        let won = runs.iter().filter(|r| r.won).count();
        let n = moments.games as f64;
        println!(
            "{:<26} {:>6.1}% {:>7.1}% {:>5.1}% {:>5.1}% {:>6.1}% {:>8.1} {:>10.2} {:>5.1}% {:>6.1}% {:>7.1}%",
            name,
            masher.win_rate(),
            planner.win_rate(),
            planner.win_rate() - masher.win_rate(),
            planner.win_rate() - shallow.win_rate(),
            pct(moments.wins, moments.games),
            f64::from(moments.rounds) / n,
            moments.lead_changes as f64 / n,
            pct(moments.comebacks, moments.wins.max(1)),
            pct(moments.close, moments.games),
            pct(won, runs.len()),
        );
        println!(
            "{:<26} pauses per fight {:.2}",
            "",
            moments.pauses as f64 / n
        );
    }
    println!();
}

/// Question 9: does Excalibur add decisions and swings, and how much does it cost the player?
fn excalibur(games: usize) {
    println!(
        "## 9. Excalibur ({games} battles per cell at +1 level, {} runs per row)\n",
        games / 2
    );
    println!(
        "{:<22} {:>7} {:>8} {:>8} {:>9} {:>7} {:>12} {:>9}",
        "sword", "masher", "moments", "planner", "skill gap", "rounds", "hand-offs", "run win"
    );
    for (name, sword) in [
        ("none", 0),
        ("holder x1.5", 150),
        ("holder x2", 200),
        ("holder x2.5", 250),
    ] {
        let tuning = Tuning {
            excalibur_pct: sword,
            ..Tuning::default()
        };
        let masher = battles(Bot::Masher, games, 1, &tuning);
        let moments = battles(Bot::Moments, games, 1, &tuning);
        let planner = battles(PLANNER, games, 1, &tuning);
        let runs = parallel(games / 2, |seed| {
            play_run_with(seed, Bot::Moments, Route::Random, Shopper::Saver, &tuning)
        });
        let won = runs.iter().filter(|r| r.won).count();
        println!(
            "{:<22} {:>6.1}% {:>7.1}% {:>7.1}% {:>8.1}% {:>7.1} {:>12.2} {:>8.1}%",
            name,
            masher.win_rate(),
            moments.win_rate(),
            planner.win_rate(),
            planner.win_rate() - masher.win_rate(),
            f64::from(moments.rounds) / moments.games as f64,
            moments.moves as f64 / moments.games as f64,
            pct(won, runs.len()),
        );
    }
    println!();
}

/// Question 8: are the shop and relics worth engaging with?
fn shop(games: usize) {
    println!("## 8. Shop and relics ({games} runs per row, auto + moments, random route)\n");
    println!(
        "{:<24} {:>8} {:>26} {:>14}",
        "shop policy", "run win", "lost in region 1/2/3", "relics at end"
    );
    for shopper in [Shopper::Never, Shopper::Spender, Shopper::Saver] {
        let results = parallel(games, |seed| {
            play_run(seed, Bot::Moments, Route::Random, shopper)
        });
        let wins = results.iter().filter(|r| r.won).count();
        let lost_at = lost_by_region(&results);
        let relics = results.iter().map(|r| r.relics).sum::<usize>() as f64 / results.len() as f64;
        println!(
            "{:<24} {:>7.1}% {:>26} {:>14.1}",
            shopper.name(),
            pct(wins, results.len()),
            lost_at,
            relics
        );
    }
    println!();
}

/// Percent of runs lost in each region, as "a / b / c".
fn lost_by_region(results: &[RunResult]) -> String {
    (0..REGIONS)
        .map(|region| {
            let lost = results
                .iter()
                .filter(|r| !r.won && r.steps / STOPS == region)
                .count();
            format!("{:.0}", pct(lost, results.len()))
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Runs `job` for seeds `0..count` on all cores and returns the results in seed order.
fn parallel<T: Send>(count: usize, job: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let threads = thread::available_parallelism().map_or(4, |n| n.get());
    let job = &job;
    thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                scope.spawn(move || {
                    (worker..count)
                        .step_by(threads)
                        .map(|seed| (seed, job(seed as u64)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut results: Vec<(usize, T)> = workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("worker panicked"))
            .collect();
        results.sort_by_key(|&(seed, _)| seed);
        results.into_iter().map(|(_, result)| result).collect()
    })
}

fn pct(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}

/// The player's level in every random matchup, leaving room for enemies one level below.
const PLAYER_LEVEL: u8 = 1;

/// A random matchup: four random heroes a side, melee in front. `edge` is how many levels the
/// enemies are above the player, from -1 up.
fn matchup(rng: &mut Rng, edge: i8, tuning: &Tuning) -> (Vec<HeroId>, Battle) {
    let mut team = |level: u8| -> (Vec<HeroId>, [Option<Unit>; SLOTS]) {
        let mut pool: Vec<HeroId> = recruitable().collect();
        rng.shuffle(&mut pool);
        pool.truncate(SLOTS);
        let units = front_melee(&pool).map(|hero| Some(Unit::new(hero?, level, tuning)));
        (pool, units)
    };
    let (heroes, player) = team(PLAYER_LEVEL);
    let (_, enemy) = team(PLAYER_LEVEL.saturating_add_signed(edge));
    (heroes, Battle::new(player, enemy, tuning.clone()))
}

#[derive(Default)]
struct Tally {
    games: usize,
    wins: usize,
    rounds: u32,
    skills: usize,
    swaps: usize,
    /// Times Excalibur changed hands.
    moves: usize,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.games += other.games;
        self.wins += other.wins;
        self.rounds += other.rounds;
        self.skills += other.skills;
        self.swaps += other.swaps;
        self.moves += other.moves;
    }

    fn win_rate(&self) -> f64 {
        pct(self.wins, self.games)
    }

    fn per_round(&self, count: usize) -> f64 {
        count as f64 / f64::from(self.rounds.max(1))
    }
}

/// Plays one battle and counts the orders the bot gave.
fn play(bot: Bot, battle: &mut Battle, rng: &mut Rng) -> Tally {
    let mut tally = Tally {
        games: 1,
        ..Tally::default()
    };
    while battle.outcome.is_none() {
        for order in bot.give_orders(battle, rng) {
            match order {
                Order::Skill { .. } => tally.skills += 1,
                Order::Swap { .. } => tally.swaps += 1,
            }
        }
        battle.end_turn();
    }
    tally.wins = usize::from(battle.outcome == Some(Side::Player));
    tally.rounds = battle.round;
    tally.moves = battle.sword_moves.len();
    tally
}

fn battles(bot: Bot, games: usize, edge: i8, tuning: &Tuning) -> Tally {
    let mut total = Tally::default();
    for tally in parallel(games, |seed| {
        let mut rng = Rng::new(seed);
        let (_, mut battle) = matchup(&mut rng, edge, tuning);
        play(bot, &mut battle, &mut rng)
    }) {
        total.add(&tally);
    }
    total
}

/// Question 1: do the player's decisions change who wins?
fn agency(games: usize) {
    println!("## 1. Agency: win rate by how the player plays");
    println!(
        "Same random matchups for every bot. Columns are the enemies' level against the player's.\n"
    );
    println!(
        "{:<20} {:>9} {:>9} {:>9} {:>9} {:>8}",
        "player", "-1 level", "even", "+1 level", "+2 levels", "rounds"
    );
    let tuning = Tuning::default();
    for bot in [
        Bot::Auto,
        Bot::Random,
        Bot::Masher,
        Bot::Moments,
        Bot::Planner { depth: 1 },
        PLANNER,
    ] {
        let cells: Vec<Tally> = (-1..=2)
            .map(|edge| battles(bot, games, edge, &tuning))
            .collect();
        println!(
            "{:<20} {:>8.1}% {:>8.1}% {:>8.1}% {:>8.1}% {:>8.1}",
            bot.name(),
            cells[0].win_rate(),
            cells[1].win_rate(),
            cells[2].win_rate(),
            cells[3].win_rate(),
            f64::from(cells[2].rounds) / cells[2].games as f64,
        );
    }
    println!();
}

/// Question 2: which rules create the decisions? Remove or change one at a time.
fn variants(games: usize) {
    println!("## 2. Design variants: one rule changed at a time (enemies +1 level)");
    println!("Skill gap = Planner win rate minus Masher win rate.\n");
    println!(
        "{:<28} {:>7} {:>8} {:>9} {:>7} {:>13} {:>12}",
        "variant", "masher", "planner", "skill gap", "rounds", "skills/round", "swaps/round"
    );
    let base = Tuning::default();
    let table: Vec<(&str, Tuning)> = vec![
        ("baseline", base.clone()),
        (
            "no virtue counters",
            Tuning {
                counter_pct: 100,
                countered_pct: 100,
                ..base.clone()
            },
        ),
        (
            "strong counters (200/50)",
            Tuning {
                counter_pct: 200,
                countered_pct: 50,
                ..base.clone()
            },
        ),
        (
            "no synergies",
            Tuning {
                synergies: false,
                ..base.clone()
            },
        ),
        (
            "no back-row melee penalty",
            Tuning {
                back_row_melee_pct: 100,
                ..base.clone()
            },
        ),
        (
            "free swaps",
            Tuning {
                swap_cost: 0,
                ..base.clone()
            },
        ),
        (
            "swaps cost 2",
            Tuning {
                swap_cost: 2,
                ..base.clone()
            },
        ),
        (
            "2 mana a round",
            Tuning {
                mana_per_round: 2,
                ..base.clone()
            },
        ),
        (
            "4 mana a round, cap 8",
            Tuning {
                mana_per_round: 4,
                mana_cap: 8,
                ..base.clone()
            },
        ),
    ];
    for (name, tuning) in table {
        let masher = battles(Bot::Masher, games, 1, &tuning);
        let planner = battles(PLANNER, games, 1, &tuning);
        println!(
            "{:<28} {:>6.1}% {:>7.1}% {:>8.1}% {:>7.1} {:>13.2} {:>12.2}",
            name,
            masher.win_rate(),
            planner.win_rate(),
            planner.win_rate() - masher.win_rate(),
            f64::from(planner.rounds) / planner.games as f64,
            planner.per_round(planner.skills),
            planner.per_round(planner.swaps),
        );
    }
    println!();
}

/// Question 3: is any hero too strong or too weak?
fn heroes(games: usize) {
    println!(
        "## 3. Hero balance: Planner win rate with each hero on the team (enemies +1 level)\n"
    );
    let tuning = Tuning::default();
    let results = parallel(games, |seed| {
        let mut rng = Rng::new(seed);
        let (heroes, mut battle) = matchup(&mut rng, 1, &tuning);
        (heroes, PLANNER.play(&mut battle, &mut rng))
    });
    let overall = pct(
        results.iter().filter(|(_, won)| *won).count(),
        results.len(),
    );
    let mut rows: Vec<(f64, HeroId, usize)> = recruitable()
        .map(|hero| {
            let with: Vec<_> = results
                .iter()
                .filter(|(team, _)| team.contains(&hero))
                .collect();
            let wins = with.iter().filter(|(_, won)| *won).count();
            (pct(wins, with.len()), hero, with.len())
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "{:<10} {:<13} {:<8} {:>7} {:>7}  (overall {overall:.1}%)",
        "hero", "family", "virtue", "win", "games"
    );
    for (rate, hero, count) in rows {
        let def = &HEROES[hero];
        let flag = match rate - overall {
            delta if delta > 8.0 => "  <- strong",
            delta if delta < -8.0 => "  <- weak",
            _ => "",
        };
        println!(
            "{:<10} {:<13} {:<8} {:>6.1}% {:>7}{flag}",
            def.name,
            def.family.name(),
            def.virtue.name(),
            rate,
            count
        );
    }
    println!();
}

/// Question 4: does drafting a family pay off?
fn synergies(games: usize) {
    println!(
        "## 4. Synergies: Planner win rate by the shape of the player's team (enemies +1 level)\n"
    );
    let tuning = Tuning::default();
    let results = parallel(games, |seed| {
        let mut rng = Rng::new(seed);
        let (heroes, mut battle) = matchup(&mut rng, 1, &tuning);
        let tiers = synergy_tiers(heroes.iter().copied());
        let pairs = tiers.iter().filter(|&&tier| tier == 1).count();
        let shape = match (tiers.iter().max(), pairs) {
            (Some(2), _) => 2,
            (_, 2) => 3,
            (Some(1), _) => 1,
            _ => 0,
        };
        (shape, tiers, PLANNER.play(&mut battle, &mut rng))
    });
    let shapes = [
        "no synergy (1+1+1+1)",
        "one pair (2+1+1)",
        "full family (3+1)",
        "two pairs (2+2)",
    ];
    println!("{:<24} {:>7} {:>7}", "team shape", "win", "games");
    for (shape, name) in shapes.iter().enumerate() {
        let with: Vec<_> = results.iter().filter(|(s, _, _)| *s == shape).collect();
        let wins = with.iter().filter(|(_, _, won)| *won).count();
        println!(
            "{:<24} {:>6.1}% {:>7}",
            name,
            pct(wins, with.len()),
            with.len()
        );
    }
    println!("\n{:<24} {:>7} {:>7}", "family active", "win", "games");
    for family in &FAMILIES[..4] {
        let with: Vec<_> = results
            .iter()
            .filter(|(_, tiers, _)| tiers[*family as usize] > 0)
            .collect();
        let wins = with.iter().filter(|(_, _, won)| *won).count();
        println!(
            "{:<24} {:>6.1}% {:>7}",
            family.name(),
            pct(wins, with.len()),
            with.len()
        );
    }
    println!();
}

/// How a simulated player picks a path.
#[derive(Clone, Copy, PartialEq)]
enum Route {
    Random,
    /// Takes the shrine when offered, otherwise the easier fight.
    Careful,
    /// Takes the elite when offered, otherwise a battle.
    Greedy,
    /// Skips every Skirmish for its token, otherwise random.
    Skipper,
}

/// How a simulated player spends gold in the shop.
#[derive(Clone, Copy, PartialEq)]
enum Shopper {
    /// Never buys anything.
    Never,
    /// Buys relics, then heroes, whenever it can afford them.
    Spender,
    /// Keeps enough gold for full interest until the last region, then spends it all.
    Saver,
}

impl Shopper {
    fn name(self) -> &'static str {
        match self {
            Shopper::Never => "never buys",
            Shopper::Spender => "spends it all",
            Shopper::Saver => "saves, spends at the end",
        }
    }

    fn shop(self, run: &mut Run) {
        let keep = match self {
            Shopper::Never => {
                run.leave_shop();
                return;
            }
            Shopper::Spender => 0,
            Shopper::Saver if run.region() + 1 < REGIONS => INTEREST_STEP * INTEREST_CAP,
            Shopper::Saver => 0,
        };
        let Stage::Shop { heroes, relics, .. } = &run.stage else {
            return;
        };
        let (heroes, relics) = (heroes.clone(), relics.clone());
        for (index, relic) in relics.iter().enumerate() {
            if let Some(relic) = relic
                && run.gold - relic.price() >= keep
            {
                run.buy_relic(index);
            }
        }
        let has_room = |run: &Run| run.party.iter().any(Option::is_none);
        for index in 0..heroes.len() {
            if has_room(run) && run.gold - zoggers_rules::run::HERO_PRICE >= keep {
                run.buy_hero(index);
            }
        }
        run.leave_shop();
    }
}

struct RunResult {
    won: bool,
    /// Map steps completed.
    steps: usize,
    level: u8,
    relics: usize,
}

fn play_run(seed: u64, bot: Bot, route: Route, shopper: Shopper) -> RunResult {
    play_run_with(seed, bot, route, shopper, &Tuning::default())
}

fn play_run_with(
    seed: u64,
    bot: Bot,
    route: Route,
    shopper: Shopper,
    tuning: &Tuning,
) -> RunResult {
    let mut run = Run::new(seed, tuning.clone());
    let mut rng = Rng::new(seed ^ 0xABCD);
    loop {
        match &run.stage {
            Stage::Draft { offers, .. } => {
                let pick = rng.below(offers.len());
                run.draft(pick);
            }
            Stage::Map { .. } if route == Route::Skipper && run.skip_token().is_some() => {
                run.skip()
            }
            Stage::Map { options, .. } => {
                let wanted = match route {
                    Route::Random | Route::Skipper => None,
                    Route::Careful => Some([NodeKind::Shrine, NodeKind::Battle]),
                    Route::Greedy => Some([NodeKind::Elite, NodeKind::Battle]),
                };
                let pick = wanted
                    .and_then(|kinds| {
                        kinds
                            .iter()
                            .find_map(|kind| options.iter().position(|node| node.kind == *kind))
                    })
                    .unwrap_or_else(|| rng.below(options.len()));
                run.choose(pick);
            }
            Stage::Formation { .. } => {
                run.auto_arrange();
                run.fight();
            }
            Stage::Battle { .. } => {
                bot.play(run.battle_mut().expect("in battle"), &mut rng);
                run.conclude();
            }
            Stage::Shop { .. } => shopper.shop(&mut run),
            Stage::Shrine => {
                // Rest when the party is below two thirds health, otherwise train.
                let (hp, max): (i32, i32) = run
                    .party
                    .iter()
                    .flatten()
                    .map(|member| (member.hp, run.max_hp(member)))
                    .fold((0, 0), |(hp, max), (h, m)| (hp + h, max + m));
                run.shrine(hp * 3 < max * 2);
            }
            Stage::Won | Stage::Lost => {
                return RunResult {
                    won: matches!(run.stage, Stage::Won),
                    steps: run.step,
                    level: run.level,
                    relics: run.relics.len(),
                };
            }
        }
    }
}

/// Question 5: is a whole run winnable by thinking, and lost by not thinking?
fn runs(games: usize) {
    println!(
        "## 5. Full runs ({games} per row): draft, {REGIONS} regions of {STOPS} stops, Morgana last\n"
    );
    println!(
        "{:<20} {:<9} {:>8} {:>26} {:>11}",
        "player", "route", "run win", "lost in region 1/2/3", "boss level"
    );
    let rows = [
        (Bot::Auto, Route::Random),
        (Bot::Masher, Route::Random),
        (Bot::Masher, Route::Careful),
        (Bot::Moments, Route::Random),
        (Bot::Moments, Route::Careful),
        (Bot::Moments, Route::Skipper),
        (PLANNER, Route::Random),
        (PLANNER, Route::Careful),
        (PLANNER, Route::Greedy),
    ];
    for (bot, route) in rows {
        let results = parallel(games, |seed| play_run(seed, bot, route, Shopper::Saver));
        let wins = results.iter().filter(|result| result.won).count();
        let lost_at = lost_by_region(&results);
        let at_boss: Vec<&RunResult> = results.iter().filter(|r| r.steps == STEPS - 1).collect();
        let level =
            at_boss.iter().map(|r| f64::from(r.level)).sum::<f64>() / at_boss.len().max(1) as f64;
        let route = match route {
            Route::Random => "random",
            Route::Careful => "careful",
            Route::Greedy => "greedy",
            Route::Skipper => "skipper",
        };
        println!(
            "{:<20} {:<9} {:>7.1}% {:>26} {:>11.1}",
            bot.name(),
            route,
            pct(wins, results.len()),
            lost_at,
            level
        );
    }
    println!();
}

struct BossResult {
    won: bool,
    /// A fielded hero has a skill that can hit Morgana in the back row.
    reach: bool,
    charges: u32,
    breaks: u32,
}

fn boss_fight(seed: u64, bot: Bot, tuning: &Tuning) -> BossResult {
    let mut run = Run::boss_trial(seed, tuning.clone());
    let mut rng = Rng::new(seed ^ 0xB055);
    run.choose(0);
    run.auto_arrange();
    let reach = run.party[..SLOTS].iter().flatten().any(|member| {
        matches!(
            HEROES[member.hero].skill.area,
            Area::AnyEnemy | Area::AllEnemies | Area::MyLane
        )
    });
    run.fight();
    let battle = run.battle_mut().expect("the trial starts at the boss");
    let won = bot.play(battle, &mut rng);
    BossResult {
        won,
        reach,
        charges: battle.charges,
        breaks: battle.breaks,
    }
}

/// Question 6: does the charged boss attack ask a real question?
fn boss(games: usize) {
    println!(
        "## 6. Boss trial ({games} per row): random party of six at level {}, Morgana charges Doom\n",
        Run::TRIAL_LEVEL
    );
    println!(
        "{:<20} {:<22} {:>8} {:>15} {:>16} {:>14}",
        "player", "charges", "boss win", "win with reach", "win without reach", "charges broken"
    );
    let base = Tuning::default();
    let unbreakable = Tuning {
        break_pct: 10_000,
        ..base.clone()
    };
    let rows = [
        (Bot::Auto, "breakable", &base),
        (Bot::Masher, "breakable", &base),
        (Bot::Moments, "breakable", &base),
        (PLANNER, "breakable", &base),
        (PLANNER, "only a stun breaks", &unbreakable),
    ];
    for (bot, name, tuning) in rows {
        let results = parallel(games, |seed| boss_fight(seed, bot, tuning));
        let rate = |filter: &dyn Fn(&BossResult) -> bool| {
            let with: Vec<_> = results.iter().filter(|r| filter(r)).collect();
            let wins = with.iter().filter(|r| r.won).count();
            format!("{:.1}% ({})", pct(wins, with.len()), with.len())
        };
        let charges: u32 = results.iter().map(|r| r.charges).sum();
        let breaks: u32 = results.iter().map(|r| r.breaks).sum();
        println!(
            "{:<20} {:<22} {:>7.1}% {:>15} {:>16} {:>13.1}%",
            bot.name(),
            name,
            pct(results.iter().filter(|r| r.won).count(), results.len()),
            rate(&|r| r.reach),
            rate(&|r| !r.reach),
            pct(breaks as usize, charges as usize),
        );
    }
    println!();
}

/// Question 7: does the auto-battle pause rarely, and do the pauses decide fights?
fn moments(games: usize) {
    println!("## 7. Auto-battle with big moments (enemies +1 level, {games} battles)\n");
    let tuning = Tuning::default();
    let results = parallel(games, |seed| {
        let mut rng = Rng::new(seed);
        let (_, mut battle) = matchup(&mut rng, 1, &tuning);
        let (mut pauses, mut rounds) = (0u32, 0u32);
        while battle.outcome.is_none() {
            pauses += u32::from(zoggers_rules::moments::detect(&battle).is_some());
            rounds += 1;
            Bot::Moments.give_orders(&mut battle, &mut rng);
            battle.end_turn();
        }
        (battle.outcome == Some(Side::Player), pauses, rounds)
    });
    let wins = results.iter().filter(|r| r.0).count();
    let pauses: u32 = results.iter().map(|r| r.1).sum();
    let rounds: u32 = results.iter().map(|r| r.2).sum();
    let mut histogram = [0usize; 5];
    for r in &results {
        histogram[(r.1 as usize).min(4)] += 1;
    }
    println!(
        "win rate taking the best pick: {:.1}%",
        pct(wins, results.len())
    );
    println!(
        "pauses per battle: {:.2} (in {:.0}% of rounds)",
        f64::from(pauses) / results.len() as f64,
        pct(pauses as usize, rounds as usize)
    );
    println!(
        "battles with 0 / 1 / 2 / 3 / 4+ pauses: {}",
        histogram
            .map(|n| format!("{:.0}%", pct(n, results.len())))
            .join(" / ")
    );
    println!();
}
