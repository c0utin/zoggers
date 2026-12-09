//! The rules players rely on, checked through the public API.
//! Expected numbers are worked out by hand from the hero table in `data.rs`.

use zoggers_rules::ai::Bot;
use zoggers_rules::battle::{Battle, Intent, Order, SLOTS, Side, Unit};
use zoggers_rules::data::{HEROES, Tuning, recruitable};
use zoggers_rules::rng::Rng;
use zoggers_rules::run::{Run, Stage};

fn unit(name: &str) -> Unit {
    let hero = HEROES
        .iter()
        .position(|def| def.name == name)
        .unwrap_or_else(|| panic!("no hero named {name}"));
    Unit::new(hero, 0, &Tuning::default())
}

/// The default rules with hero passives off, so worked numbers check one rule at a time.
fn without_passives() -> Tuning {
    Tuning {
        passives: false,
        ..Tuning::default()
    }
}

/// A battle between the named heroes, with the enemy planning nothing but basic attacks and
/// hero passives off.
fn battle(player: [Option<&str>; SLOTS], enemy: [Option<&str>; SLOTS]) -> Battle {
    let side = |names: [Option<&str>; SLOTS]| names.map(|name| name.map(unit));
    let mut battle = Battle::new(side(player), side(enemy), without_passives());
    battle.intents.clear();
    battle
}

/// Ends the turn, then clears the plan the enemy makes for the next round.
fn end_turn_without_enemy_skills(battle: &mut Battle) {
    battle.end_turn();
    battle.intents.clear();
}

fn hp(battle: &Battle, side: Side, slot: usize) -> i32 {
    battle.team(side).slots[slot]
        .as_ref()
        .expect("slot is filled")
        .hp
}

#[test]
fn basic_attacks_stay_in_lane_before_crossing() {
    // Hengist stands in the left lane. The left lane holds only a back-row Merlin; the right
    // lane has Galahad in front.
    let mut battle = battle(
        [Some("Hengist"), None, None, None],
        [None, Some("Galahad"), Some("Merlin"), None],
    );
    assert_eq!(battle.basic_target(Side::Player, 0), Some(2));

    // Hengist (Valor, ATK 7) beats Merlin (Cunning): 7 x 1.5 = 10.5, rounded to 11.
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Enemy, 2), 22 - 11);
    assert_eq!(hp(&battle, Side::Enemy, 1), 38);

    // Once his lane is empty he crosses to the other one.
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Enemy, 2), 0);
    assert_eq!(battle.basic_target(Side::Player, 0), Some(1));
}

#[test]
fn virtue_triangle_scales_damage_both_ways() {
    // Arthur is Valor with ATK 6.
    let against = |defender: &str| {
        let battle = battle(
            [Some("Arthur"), None, None, None],
            [Some(defender), None, None, None],
        );
        battle.hit_damage(Side::Player, 0, 0, 100, false)
    };
    assert_eq!(against("Merlin"), 9, "Valor beats Cunning: +50%");
    assert_eq!(against("Bran"), 6, "Valor against Valor is even");
    assert_eq!(
        against("Nimue"),
        5,
        "Faith beats Valor: 6 x 0.75 = 4.5, rounded up"
    );
}

#[test]
fn melee_heroes_hit_for_half_from_the_back_row() {
    // Hengist (melee, ATK 7) and Bran are both Valor, so only the row matters.
    let front = battle(
        [Some("Hengist"), None, None, None],
        [Some("Bran"), None, None, None],
    );
    let back = battle(
        [None, None, Some("Hengist"), None],
        [Some("Bran"), None, None, None],
    );
    assert_eq!(front.hit_damage(Side::Player, 0, 0, 100, true), 7);
    assert_eq!(back.hit_damage(Side::Player, 2, 0, 100, true), 4);

    // Rowena is ranged (ATK 5, Cunning, as is Merlin): the back row costs her nothing.
    let ranged = battle(
        [None, None, Some("Rowena"), None],
        [Some("Merlin"), None, None, None],
    );
    assert_eq!(ranged.hit_damage(Side::Player, 2, 0, 100, true), 5);
}

#[test]
fn swapping_moves_a_different_hero_into_a_telegraphed_skill() {
    let mut battle = battle(
        [Some("Galahad"), Some("Merlin"), None, None],
        [Some("Oberon"), None, None, None],
    );
    // Oberon plans Wild Hunt on the right-hand slot, where Merlin stands.
    battle.intents = vec![Order::Skill { slot: 0, target: 1 }];
    battle.order(Order::Swap { a: 0, b: 1 }).unwrap();
    battle.end_turn();

    // The skill hits the slot, so Galahad takes it. Oberon is Valor with ATK 7 and Galahad's
    // Faith beats Valor: 7 x 1.5 x 0.75 = 7.9, rounded to 8. Merlin, now on the left, is untouched.
    assert_eq!(hp(&battle, Side::Player, 1), 38 - 8);
    assert_eq!(hp(&battle, Side::Player, 0), 22);
}

#[test]
fn stun_cancels_one_action_and_cannot_be_chained() {
    let mut battle = battle(
        [Some("Bedivere"), None, None, None],
        [Some("Hengist"), None, None, None],
    );
    let bash = Order::Skill { slot: 0, target: 0 };

    battle.order(bash).unwrap();
    assert_eq!(battle.intent(0), Some(Intent::Stunned));
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(
        hp(&battle, Side::Player, 0),
        30,
        "a stunned enemy does not attack"
    );

    // The second bash still hurts but cannot stun again, so Hengist attacks: Valor beats
    // Bedivere's Cunning, 7 x 1.5 = 10.5, rounded to 11.
    battle.order(bash).unwrap();
    assert_ne!(battle.intent(0), Some(Intent::Stunned));
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Player, 0), 30 - 11);
}

#[test]
fn a_shield_absorbs_damage_for_one_enemy_turn() {
    let mut battle = battle(
        [Some("Galahad"), None, None, None],
        [Some("Hengist"), None, None, None],
    );
    // Aegis shields for 250% of Galahad's ATK 4 = 10. Hengist hits Galahad for 7 x 0.75 = 5.
    battle.order(Order::Skill { slot: 0, target: 0 }).unwrap();
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(
        hp(&battle, Side::Player, 0),
        38,
        "the shield takes the whole hit"
    );

    // The shield is gone by the next round, so the same hit lands.
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Player, 0), 38 - 5);
}

#[test]
fn pulling_an_enemy_keeps_its_plan_with_it() {
    let mut battle = battle(
        [Some("Puck"), None, None, None],
        [Some("Galahad"), None, Some("Merlin"), None],
    );
    // Merlin, in the back row, plans Chain Lightning.
    battle.intents = vec![Order::Skill { slot: 2, target: 2 }];
    assert!(matches!(battle.intent(2), Some(Intent::Skill { .. })));

    // Puck's hook drags Merlin to the front and sends Galahad to the back.
    battle.order(Order::Skill { slot: 0, target: 2 }).unwrap();
    assert_eq!(battle.unit(Side::Enemy, 0).unwrap().def().name, "Merlin");
    assert!(matches!(battle.intent(0), Some(Intent::Skill { .. })));
    assert!(matches!(battle.intent(2), Some(Intent::Basic { .. })));
}

/// A random four-a-side battle.
fn random_battle(rng: &mut Rng) -> Battle {
    let tuning = Tuning::default();
    let mut team = |level: u8| -> [Option<Unit>; SLOTS] {
        let mut pool: Vec<usize> = recruitable().collect();
        rng.shuffle(&mut pool);
        std::array::from_fn(|slot| Some(Unit::new(pool[slot], level, &tuning)))
    };
    let (player, enemy) = (team(1), team(1));
    Battle::new(player, enemy, tuning)
}

#[test]
fn the_forecast_is_exactly_what_ending_the_turn_does() {
    for seed in 0..150 {
        let mut rng = Rng::new(seed);
        let mut battle = random_battle(&mut rng);
        while battle.outcome.is_none() {
            Bot::Random.give_orders(&mut battle, &mut rng);
            let forecast = battle.forecast();
            battle.end_turn();

            assert_eq!(forecast.outcome, battle.outcome, "seed {seed}");
            for id in 0..2 * SLOTS {
                let predicted = forecast.find(id).map(|unit| unit.hp);
                let actual = battle.find(id).map(|unit| unit.hp);
                assert_eq!(predicted, actual, "seed {seed}, unit {id}");
            }
            for team in &battle.teams {
                assert!(
                    (0..=battle.tuning.mana_cap).contains(&team.mana),
                    "seed {seed}"
                );
                for unit in team.slots.iter().flatten() {
                    assert!((0..=unit.max_hp).contains(&unit.hp), "seed {seed}");
                }
            }
        }
    }
}

/// Plays a run with the given bot, taking the first option everywhere, until `stop` or the end.
fn play_run(run: &mut Run, bot: Bot, stop: impl Fn(&Run) -> bool) {
    let mut rng = Rng::new(1);
    while !stop(run) {
        match &run.stage {
            Stage::Draft { .. } => run.draft(0),
            Stage::Map { .. } => run.choose(0),
            Stage::Formation { .. } => run.fight(),
            Stage::Battle { .. } => {
                bot.play(run.battle_mut().unwrap(), &mut rng);
                run.conclude();
            }
            Stage::Shop { .. } => {
                run.buy_hero(0);
                run.leave_shop();
            }
            Stage::Shrine => run.shrine(true),
            Stage::Won | Stage::Lost => return,
        }
    }
}

#[test]
fn a_won_fight_pays_gold_and_the_shop_sells_a_hero_at_full_health() {
    let mut run = Run::new(3, Tuning::default());
    let planner = Bot::Planner { depth: 1 };
    play_run(&mut run, planner, |run| {
        matches!(run.stage, Stage::Shop { .. })
    });
    assert!(
        matches!(run.stage, Stage::Shop { .. }),
        "the planner wins the opening fight"
    );
    // Level 1 to 2; 6 starting gold, 3 for a Skirmish, and 2 interest on 6 gold.
    assert_eq!((run.level, run.step, run.gold), (2, 0, 11));

    run.buy_hero(0);
    assert_eq!(run.gold, 7);
    let members: Vec<_> = run.party.iter().flatten().collect();
    assert_eq!(members.len(), 5);
    let recruit = members[4];
    assert_eq!(recruit.hp, run.max_hp(recruit));
    for member in members {
        assert!(member.hp > 0 && member.hp <= run.max_hp(member));
    }

    run.buy_hero(0);
    assert_eq!(run.gold, 7, "a sold offer cannot be bought twice");
    run.buy_hero(1);
    assert_eq!(run.gold, 3);
    run.leave_shop();
    assert_eq!(run.step, 1);
}

#[test]
fn relics_change_damage_and_the_mirror_copies_its_right_neighbour() {
    use zoggers_rules::relics::{Relic, boons};

    // Two Round Table heroes: +0.2 Fury. A Mirror to its left copies it: +0.4.
    assert_eq!(boons(&[Relic::RoundTable], 2, 0).damage_pct, 20);
    let mirrored = [Relic::MerlinsMirror, Relic::RoundTable];
    assert_eq!(boons(&mirrored, 2, 0).damage_pct, 40);
    // To its right there is nothing to copy.
    let wrong_way = [Relic::RoundTable, Relic::MerlinsMirror];
    assert_eq!(boons(&wrong_way, 2, 0).damage_pct, 20);

    // Excalibur doubles only a Valor hero's first hit. Arthur (Valor, ATK 6) against Bran
    // (Valor): 12 on the first hit, then 6.
    let side = |names: [Option<&str>; SLOTS]| names.map(|name| name.map(unit));
    let mut battle = Battle::with_boons(
        side([Some("Arthur"), None, None, None]),
        side([Some("Bran"), None, None, None]),
        without_passives(),
        boons(&[Relic::Excalibur], 1, 0),
    );
    battle.intents.clear();
    assert_eq!(battle.hit_damage(Side::Player, 0, 0, 100, true), 12);
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(battle.hit_damage(Side::Player, 0, 0, 100, true), 6);
}

#[test]
fn every_run_reaches_an_ending() {
    for seed in 0..40 {
        let mut run = Run::new(seed, Tuning::default());
        play_run(&mut run, Bot::Masher, |_| false);
        assert!(matches!(run.stage, Stage::Won | Stage::Lost), "seed {seed}");
    }
}

#[test]
fn an_unbroken_charge_fires_the_round_after_it_starts() {
    let mut battle = battle(
        [Some("Galahad"), None, None, None],
        [Some("Black Knight"), None, Some("Morgana"), None],
    );
    // Morgana starts charging in round 1, so she does not act in it.
    assert!(matches!(battle.intent(2), Some(Intent::Charging { .. })));
    battle.end_turn();
    assert!(!battle.log.iter().any(|line| line.contains("uses Doom")));

    // Round 2: Doom fires. Morgana (Cunning, ATK 6) beats Galahad (Faith):
    // Might 6 x 1.6 = 9.6, shown as 10, then Fury 1.5 gives 15.
    assert!(matches!(battle.intent(2), Some(Intent::Skill { .. })));
    battle.end_turn();
    let doom = battle
        .log
        .iter()
        .position(|line| line == "Morgana uses Doom");
    let doom = doom.expect("Doom fired in round 2");
    assert_eq!(battle.log[doom + 1], "  Galahad takes 15 [10 x 1.5]");
    // After firing she starts charging again at once.
    assert_eq!((battle.charges, battle.breaks), (2, 0));
}

#[test]
fn a_quarter_of_max_hp_in_damage_breaks_a_charge() {
    let mut battle = battle(
        [Some("Oberon"), None, None, None],
        [Some("Black Knight"), None, Some("Morgana"), None],
    );
    // Morgana has 40 HP, so 10 damage breaks her. Wild Hunt reaches the back row:
    // Valor beats Cunning, 7 x 1.5 x 1.5 = 15.75, rounded to 16.
    battle.order(Order::Skill { slot: 0, target: 2 }).unwrap();
    assert_eq!(battle.breaks, 1);
    assert_eq!(battle.intent(2), Some(Intent::Stunned));

    // She rests through round 2 and charges again at the start of round 3.
    battle.end_turn();
    assert_eq!(battle.charges, 1);
    battle.end_turn();
    assert_eq!(battle.charges, 2);
    assert!(!battle.log.iter().any(|line| line.contains("uses Doom")));
}

#[test]
fn a_stun_breaks_a_charge_even_with_little_damage() {
    let mut battle = battle(
        [Some("Bedivere"), None, None, None],
        [Some("Morgana"), None, None, None],
    );
    // Shield Bash deals 70% of ATK 7 = 5, short of the 10 needed, but the stun breaks it.
    battle.order(Order::Skill { slot: 0, target: 0 }).unwrap();
    assert_eq!(battle.breaks, 1);
    battle.end_turn();
    assert!(!battle.log.iter().any(|line| line.contains("uses Doom")));
}

#[test]
fn the_auto_battle_pauses_only_when_a_choice_changes_the_round() {
    // A quiet round: nothing is charging and nobody is about to fall.
    let quiet = battle(
        [Some("Galahad"), None, None, None],
        [Some("Hengist"), None, None, None],
    );
    assert!(zoggers_rules::moments::detect(&quiet).is_none());

    // Morgana is charging. Left alone, Oberon's skill goes to the Black Knight in front of him;
    // aimed at Morgana it breaks the charge, and the pause offers exactly that.
    let charging = battle(
        [Some("Oberon"), None, None, None],
        [Some("Black Knight"), None, Some("Morgana"), None],
    );
    let moment = zoggers_rules::moments::detect(&charging).expect("a charge is a big moment");
    assert_eq!(moment.choices[0].label, "Let it play");
    let breaks = |result: &str| result.to_lowercase().contains("breaks the charge");
    assert!(!breaks(&moment.choices[0].result));
    let breaker = moment
        .choices
        .iter()
        .find(|choice| breaks(&choice.result))
        .expect("breaking the charge is offered");
    assert_eq!(breaker.orders, vec![Order::Skill { slot: 0, target: 2 }]);
}

#[test]
fn a_virtue_scroll_changes_who_the_hero_counters() {
    use zoggers_rules::data::Virtue;
    // Arthur (Valor, ATK 6) against Bran (Valor): no counter, 6 x 1.
    let mut battle = battle(
        [Some("Arthur"), None, None, None],
        [Some("Bran"), None, None, None],
    );
    let hit = battle.hit(Side::Player, 0, 0, 100, true);
    assert_eq!((hit.might, hit.fury_pct, hit.damage), (6, 100, 6));
    // As Faith he beats Valor: 6 x 1.5 = 9.
    let mut arthur = unit("Arthur");
    arthur.virtue = Virtue::Faith;
    battle = Battle::new(
        [Some(arthur), None, None, None],
        [Some(unit("Bran")), None, None, None],
        without_passives(),
    );
    let hit = battle.hit(Side::Player, 0, 0, 100, true);
    assert_eq!((hit.might, hit.fury_pct, hit.damage), (6, 150, 9));
}

#[test]
fn skipping_a_skirmish_gives_its_token_and_champions_show_the_region_curse() {
    use zoggers_rules::run::{NodeKind, Token};
    let mut run = Run::new(5, Tuning::default());
    play_run(&mut run, Bot::Auto, |run| {
        matches!(run.stage, Stage::Map { .. })
    });
    let token = run
        .skip_token()
        .expect("the first stop is a skippable Skirmish");
    let gold = run.gold;
    run.skip();
    assert_eq!(run.step, 1);
    if token == Token::Purse {
        assert_eq!(run.gold, gold + 6);
    } else {
        assert_eq!((run.gold, run.tokens.clone()), (gold, vec![token]));
    }
    assert_eq!(run.skip_token(), None, "only Skirmishes can be skipped");

    // Take a node at step 1, then the Champion waits at step 2 with the first region's curse.
    play_run(&mut run, Bot::Planner { depth: 1 }, |run| run.step == 2);
    let Stage::Map { options, .. } = &run.stage else {
        panic!("expected the map, got {:?}", run.stage);
    };
    assert_eq!(options[0].kind, NodeKind::Champion);
    assert_eq!(options[0].curse, Some(run.curses[0]));
}

#[test]
fn excalibur_goes_to_the_first_killer_draws_every_attack_and_passes_to_whoever_fells_its_holder() {
    // Hengist faces a back-row Merlin in the left lane; Arthur faces Galahad in the right lane.
    let mut battle = battle(
        [Some("Hengist"), Some("Arthur"), None, None],
        [None, Some("Galahad"), Some("Merlin"), None],
    );
    assert_eq!(battle.excalibur, None);
    assert_eq!(battle.basic_target(Side::Enemy, 1), Some(1));

    // Hengist hits Merlin for 11 a round (see above), so Merlin's 22 HP fall in round 2 and
    // Hengist draws the sword. Ids are the starting slots: the player's 0-3, the enemy's 4-7.
    end_turn_without_enemy_skills(&mut battle);
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Enemy, 2), 0);
    assert_eq!(battle.excalibur, Some(0));

    // Galahad now leaves his own lane to attack the holder.
    assert_eq!(battle.basic_target(Side::Enemy, 1), Some(0));

    // Hengist (Valor, ATK 7) into Galahad (Faith): 7 x (0.75 x 2) = 10.5, rounded to 11.
    // Without the sword the same hit is 7 x 0.75 = 5.25, rounded to 5.
    assert_eq!(battle.hit(Side::Player, 0, 1, 100, true).damage, 11);

    // Whoever fells the holder takes the sword.
    battle.teams[0].slots[0].as_mut().unwrap().hp = 1;
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Player, 0), 0);
    assert_eq!(battle.excalibur, Some(5));
    assert_eq!(battle.basic_target(Side::Player, 1), Some(1));
}

#[test]
fn an_enemy_skill_still_fires_when_the_sword_holder_is_out_of_its_reach() {
    // Merlin holds Excalibur in the back row, behind Arthur. Hengist plans Executioner on
    // Galahad, who then swaps away, so the skill needs a new target.
    let mut battle = battle(
        [Some("Arthur"), Some("Galahad"), Some("Merlin"), None],
        [Some("Hengist"), None, None, None],
    );
    battle.excalibur = Some(2);
    battle.intents = vec![Order::Skill { slot: 0, target: 1 }];
    battle.order(Order::Swap { a: 1, b: 3 }).unwrap();

    // Merlin cannot be reached, so Executioner falls back to Arthur instead of being dropped.
    assert!(matches!(
        battle.intent(0),
        Some(Intent::Skill {
            hits: [true, false, false, false]
        })
    ));
}

#[test]
fn a_kill_in_the_middle_of_a_skill_does_not_double_the_rest_of_it() {
    // Merlin's Chain Lightning finishes Hengist first, which draws Excalibur, then hits Arthur.
    let mut battle = battle(
        [Some("Merlin"), None, None, None],
        [Some("Hengist"), Some("Arthur"), None, None],
    );
    battle.teams[1].slots[0].as_mut().unwrap().hp = 1;
    let arthur = hp(&battle, Side::Enemy, 1);
    let expected = battle.hit(Side::Player, 0, 1, 100, false).damage;

    battle.order(Order::Skill { slot: 0, target: 0 }).unwrap();
    assert_eq!(battle.excalibur, Some(0));
    assert_eq!(hp(&battle, Side::Enemy, 1), arthur - expected);
}

/// A battle between the named heroes with every rule on, passives included.
fn battle_with_passives(player: [Option<&str>; SLOTS], enemy: [Option<&str>; SLOTS]) -> Battle {
    let side = |names: [Option<&str>; SLOTS]| names.map(|name| name.map(unit));
    let mut battle = Battle::new(side(player), side(enemy), Tuning::default());
    battle.intents.clear();
    battle
}

#[test]
fn arthur_starts_with_the_sword_and_bedivere_sends_it_back_to_the_stone() {
    // The player's Arthur is crowned before the enemy's.
    let battle = battle_with_passives(
        [None, Some("Arthur"), None, None],
        [Some("Arthur"), None, None, None],
    );
    assert_eq!(battle.excalibur, Some(1));

    // Bedivere fells the enemy Arthur, who holds the sword: it returns to the stone.
    let mut battle = battle_with_passives(
        [Some("Bedivere"), None, None, None],
        [Some("Arthur"), Some("Galahad"), None, None],
    );
    assert_eq!(battle.excalibur, Some(4));
    battle.teams[1].slots[0].as_mut().unwrap().hp = 1;
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(hp(&battle, Side::Enemy, 0), 0);
    assert_eq!(battle.excalibur, None);

    // His next kill leaves it there too.
    battle.teams[1].slots[1].as_mut().unwrap().hp = 1;
    end_turn_without_enemy_skills(&mut battle);
    assert_eq!(battle.outcome, Some(Side::Player));
    assert_eq!(battle.excalibur, None);
}

#[test]
fn hengist_hits_the_holder_harder_and_nimue_shields_her_side_s_holder() {
    // Hengist (Valor, ATK 7) into the sword-holding Arthur (Valor): 7 x 1 = 7 without the
    // passive, 7 x 1.5 = 10.5, rounded to 11, with it.
    let battle = battle_with_passives(
        [Some("Hengist"), None, None, None],
        [Some("Arthur"), None, None, None],
    );
    assert_eq!(battle.excalibur, Some(4));
    assert_eq!(battle.hit(Side::Player, 0, 0, 100, true).damage, 11);

    // With Nimue beside Arthur the holder takes a quarter less: 7 x 1.5 x 0.75 = 7.875, so 8.
    let battle = battle_with_passives(
        [Some("Hengist"), None, None, None],
        [Some("Arthur"), Some("Nimue"), None, None],
    );
    assert_eq!(battle.hit(Side::Player, 0, 0, 100, true).damage, 8);
}
