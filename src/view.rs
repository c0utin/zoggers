//! Draws the game with rectangles and text only, and rebuilds the whole screen whenever the game
//! changes. There are no sprites and no animation: this is a board to test rules on.

use bevy::prelude::*;
use bevy::ui_widgets::Button;
use bevy::window::{PrimaryWindow, WindowResized};
use zoggers_rules::battle::{Battle, Intent, Order, SLOTS, Side, Unit, family_tiers, fury_text};
use zoggers_rules::data::{FAMILIES, Family, HEROES, HeroId, Reach, Virtue};
use zoggers_rules::relics::{RELIC_SLOTS, Relic};
use zoggers_rules::run::{
    DRAFT_PICKS, HERO_PRICE, INTEREST_CAP, INTEREST_STEP, Member, Node as MapNode, NodeKind,
    PARTY_SIZE, REGIONS, STEPS, STOPS, Stage,
};

use crate::game::{Action, Game, Pick};

const BACKGROUND: Color = Color::srgb(0.08, 0.09, 0.11);
const PANEL: Color = Color::srgb(0.13, 0.14, 0.17);
const ALLY: Color = Color::srgb(0.16, 0.21, 0.29);
const ENEMY: Color = Color::srgb(0.29, 0.17, 0.17);
const EMPTY: Color = Color::srgb(0.11, 0.12, 0.14);
const BUTTON: Color = Color::srgb(0.22, 0.25, 0.33);
const PRIMARY: Color = Color::srgb(0.20, 0.45, 0.30);
const DISABLED: Color = Color::srgb(0.15, 0.16, 0.18);
const EDGE: Color = Color::srgb(0.27, 0.29, 0.34);
const SELECTED: Color = Color::srgb(1.0, 0.82, 0.25);
const TARGET: Color = Color::srgb(0.98, 0.98, 0.98);
const TEXT: Color = Color::srgb(0.93, 0.93, 0.93);
const DIM: Color = Color::srgb(0.62, 0.65, 0.70);
const GOOD: Color = Color::srgb(0.38, 0.78, 0.45);
const BAD: Color = Color::srgb(0.95, 0.47, 0.35);
const RELIC: Color = Color::srgb(0.30, 0.22, 0.38);
const MANA: Color = Color::srgb(0.35, 0.62, 0.98);

const TITLE: f32 = 20.0;
const BODY: f32 = 14.0;
const SMALL: f32 = 12.0;

fn virtue_color(virtue: Virtue) -> Color {
    match virtue {
        Virtue::Valor => Color::srgb(0.90, 0.36, 0.30),
        Virtue::Cunning => Color::srgb(0.36, 0.74, 0.44),
        Virtue::Faith => Color::srgb(0.38, 0.62, 0.95),
    }
}

/// The root of the drawn screen. Everything under it is replaced on each redraw.
#[derive(Component)]
pub struct Screen;

/// Rebuilds the screen when the game changed or the window was resized.
pub fn redraw(
    mut commands: Commands,
    game: Res<Game>,
    screens: Query<Entity, With<Screen>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut resized: MessageReader<WindowResized>,
) {
    let resized = resized.read().count() > 0;
    if !game.is_changed() && !resized {
        return;
    }
    for screen in &screens {
        commands.entity(screen).despawn();
    }
    let portrait = windows
        .single()
        .is_ok_and(|window| window.width() < window.height());
    commands
        .spawn((
            Screen,
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(8)),
                row_gap: px(6),
                ..default()
            },
            BackgroundColor(BACKGROUND),
        ))
        .with_children(|ui| {
            header(ui, &game);
            // Landscape puts the controls beside the board; portrait puts them under it.
            ui.spawn(Node {
                flex_grow: 1.0,
                flex_direction: if portrait {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                },
                column_gap: px(8),
                row_gap: px(6),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|ui| {
                ui.spawn(column(6.0, 1.0))
                    .with_children(|ui| main(ui, &game));
                let side = Node {
                    width: if portrait { percent(100) } else { px(400) },
                    flex_shrink: 0.0,
                    ..column(6.0, 0.0)
                };
                ui.spawn(side)
                    .with_children(|ui| side_panel(ui, &game, portrait));
            });
        });
}

// ---- Building blocks ----

/// A column. With `grow` above zero it shares its parent's free space evenly with its siblings.
fn column(gap: f32, grow: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        flex_grow: grow,
        flex_basis: if grow > 0.0 { px(0) } else { auto() },
        ..default()
    }
}

fn row(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        column_gap: px(gap),
        row_gap: px(gap),
        ..default()
    }
}

fn label(ui: &mut ChildSpawnerCommands, text: impl Into<String>, size: f32, color: Color) {
    ui.spawn((
        Text::new(text),
        TextFont::from_font_size(size),
        TextColor(color),
    ));
}

/// A box that is a button when it has an action, and inert when it does not.
fn tappable(
    ui: &mut ChildSpawnerCommands,
    node: Node,
    fill: Color,
    edge: Color,
    action: Option<Action>,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let node = Node {
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(6)),
        ..node
    };
    let mut entity = ui.spawn((node, BackgroundColor(fill), BorderColor::all(edge)));
    if let Some(action) = action {
        entity.insert((Button, action));
    }
    entity.with_children(content);
}

fn button(
    ui: &mut ChildSpawnerCommands,
    text: impl Into<String>,
    fill: Color,
    action: Option<Action>,
) {
    let node = Node {
        padding: UiRect::axes(px(14), px(9)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    let (fill, color) = match action {
        Some(_) => (fill, TEXT),
        None => (DISABLED, DIM),
    };
    tappable(ui, node, fill, EDGE, action, |ui| {
        label(ui, text, BODY, color)
    });
}

fn panel(ui: &mut ChildSpawnerCommands, content: impl FnOnce(&mut ChildSpawnerCommands)) {
    ui.spawn((
        Node {
            padding: UiRect::all(px(8)),
            border_radius: BorderRadius::all(px(6)),
            ..column(4.0, 0.0)
        },
        BackgroundColor(PANEL),
    ))
    .with_children(content);
}

fn header(ui: &mut ChildSpawnerCommands, game: &Game) {
    ui.spawn(Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..row(8.0)
    })
    .with_children(|ui| {
        let stop = (game.run.step % STOPS + 1).min(STOPS);
        label(
            ui,
            format!(
                "ZOGGERS   region {}/{REGIONS}, stop {stop}/{STOPS}   party level {}   gold {}   seed {}",
                game.run.region() + 1,
                game.run.level,
                game.run.gold,
                game.seed
            ),
            SMALL,
            DIM,
        );
        ui.spawn(row(8.0)).with_children(|ui| {
            let mode = if game.auto {
                "Battle: auto + big moments"
            } else {
                "Battle: full control"
            };
            button(ui, mode, BUTTON, Some(Action::ToggleMode));
            button(ui, "Boss trial", BUTTON, Some(Action::BossTrial));
            button(ui, "New run", BUTTON, Some(Action::NewRun));
        });
    });
}

// ---- Cards ----

#[derive(Clone, Copy, PartialEq)]
enum Outline {
    Plain,
    Selected,
    Target,
}

/// One hero on a board: who it is, how healthy, and what it is about to do.
struct Card {
    hero: HeroId,
    /// Virtue, reach, and families, as scrolls may have changed them.
    traits: Traits,
    enemy: bool,
    hp: i32,
    max_hp: i32,
    atk: i32,
    /// HP at the end of the round if the turn ended now.
    forecast: Option<i32>,
    notes: Vec<(String, Color)>,
    outline: Outline,
    action: Option<Action>,
}

fn card_node() -> Node {
    Node {
        min_height: px(92),
        padding: UiRect::all(px(6)),
        ..column(2.0, 1.0)
    }
}

fn edge_color(outline: Outline) -> Color {
    match outline {
        Outline::Plain => EDGE,
        Outline::Selected => SELECTED,
        Outline::Target => TARGET,
    }
}

fn card(ui: &mut ChildSpawnerCommands, card: Card) {
    let def = &HEROES[card.hero];
    let (virtue, reach, families) = card.traits.clone();
    let fallen = card.hp <= 0;
    let fill = match (fallen, card.enemy) {
        (true, _) => EMPTY,
        (false, true) => ENEMY,
        (false, false) => ALLY,
    };
    tappable(
        ui,
        card_node(),
        fill,
        edge_color(card.outline),
        card.action,
        |ui| {
            ui.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..row(6.0)
            })
            .with_children(|ui| {
                label(ui, def.name, BODY, if fallen { DIM } else { TEXT });
                // The virtue chip: colour and name carry the counter triangle.
                ui.spawn((
                    Node {
                        padding: UiRect::axes(px(6), px(1)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(virtue_color(virtue)),
                ))
                .with_children(|ui| label(ui, virtue.name(), SMALL, BACKGROUND));
            });
            label(
                ui,
                format!(
                    "{} - {} - ATK {}",
                    family_names(&families),
                    reach_name(reach),
                    card.atk
                ),
                SMALL,
                DIM,
            );
            if fallen {
                label(ui, "fallen", SMALL, BAD);
                return;
            }
            health_bar(ui, card.hp, card.max_hp, card.forecast);
            for (note, color) in card.notes {
                label(ui, note, SMALL, color);
            }
        },
    );
}

fn reach_name(reach: Reach) -> &'static str {
    match reach {
        Reach::Melee => "melee",
        Reach::Ranged => "ranged",
    }
}

fn family_names(families: &[Family]) -> String {
    let names: Vec<&str> = families.iter().map(|family| family.name()).collect();
    names.join(" + ")
}

type Traits = (Virtue, Reach, Vec<Family>);

/// A party member's traits, with its scrolls applied.
fn member_traits(member: &Member) -> Traits {
    let mut families = vec![HEROES[member.hero].family];
    families.extend(
        member
            .extra_family
            .filter(|&f| f != HEROES[member.hero].family),
    );
    (member.virtue, member.reach, families)
}

fn unit_traits(unit: &Unit) -> Traits {
    (unit.virtue, unit.reach, unit.families().collect())
}

/// A hero's traits as recruited.
fn hero_traits(hero: HeroId) -> Traits {
    member_traits(&Member::new(hero))
}

fn hero_family(hero: HeroId) -> Family {
    HEROES[hero].family
}

fn health_bar(ui: &mut ChildSpawnerCommands, hp: i32, max_hp: i32, forecast: Option<i32>) {
    let after = forecast.unwrap_or(hp).clamp(0, max_hp);
    let kept = after.min(hp);
    let share = |amount: i32| percent(100.0 * amount as f32 / max_hp.max(1) as f32);
    ui.spawn(Node {
        align_items: AlignItems::Center,
        ..row(6.0)
    })
    .with_children(|ui| {
        ui.spawn((
            Node {
                height: px(8),
                flex_grow: 1.0,
                ..default()
            },
            BackgroundColor(BACKGROUND),
        ))
        .with_children(|ui| {
            // Green is what the hero keeps this round; red is what it is about to lose.
            ui.spawn((
                Node {
                    width: share(kept),
                    ..default()
                },
                BackgroundColor(GOOD),
            ));
            ui.spawn((
                Node {
                    width: share(hp - kept),
                    ..default()
                },
                BackgroundColor(BAD),
            ));
        });
        let text = match forecast {
            Some(0) => format!("{hp}/{max_hp} > falls"),
            Some(after) if after != hp => format!("{hp}/{max_hp} > {after}"),
            _ => format!("{hp}/{max_hp}"),
        };
        let color = match forecast {
            Some(after) if after < hp => BAD,
            Some(after) if after > hp => GOOD,
            _ => TEXT,
        };
        label(ui, text, SMALL, color);
    });
}

fn empty_slot(ui: &mut ChildSpawnerCommands, text: &str, outline: Outline, action: Option<Action>) {
    tappable(ui, card_node(), EMPTY, edge_color(outline), action, |ui| {
        label(ui, text, SMALL, DIM);
    });
}

/// A full description of a hero, for drafting and recruiting.
fn sold_slot(ui: &mut ChildSpawnerCommands) {
    let node = Node {
        padding: UiRect::all(px(10)),
        min_width: px(200),
        ..column(4.0, 1.0)
    };
    tappable(ui, node, EMPTY, EDGE, None, |ui| {
        label(ui, "sold", BODY, DIM)
    });
}

/// A relic for sale. Tapping it buys it, unless `blocked` says why not.
fn relic_offer(
    ui: &mut ChildSpawnerCommands,
    relic: Relic,
    blocked: Option<&'static str>,
    action: Action,
) {
    let node = Node {
        padding: UiRect::all(px(10)),
        min_width: px(200),
        ..column(4.0, 1.0)
    };
    let action = blocked.is_none().then_some(action);
    let fill = if action.is_some() { RELIC } else { DISABLED };
    tappable(ui, node, fill, EDGE, action, |ui| {
        label(ui, relic.name(), TITLE, TEXT);
        label(ui, relic.text(), BODY, TEXT);
        match blocked {
            Some(reason) => label(ui, format!("{} gold: {reason}", relic.price()), SMALL, BAD),
            None => label(
                ui,
                format!("{} gold: tap to buy", relic.price()),
                SMALL,
                SELECTED,
            ),
        }
    });
}

/// The relics the party holds, in order. In the shop each can be sold or moved left.
fn held_relics(ui: &mut ChildSpawnerCommands, game: &Game) {
    let in_shop = matches!(game.stage(), Stage::Shop { .. });
    label(
        ui,
        format!("Relics {}/{RELIC_SLOTS}", game.run.relics.len()),
        BODY,
        TEXT,
    );
    if game.run.relics.is_empty() {
        label(ui, "none yet: buy them in the shop after a win", SMALL, DIM);
    }
    for token in &game.run.tokens {
        label(ui, format!("Token: {}", token.text()), SMALL, GOOD);
    }
    for (index, relic) in game.run.relics.iter().enumerate() {
        label(
            ui,
            format!("{}. {}", index + 1, relic.name()),
            SMALL,
            SELECTED,
        );
        label(ui, relic.text(), SMALL, DIM);
        if in_shop {
            ui.spawn(row(6.0)).with_children(|ui| {
                let left = (index > 0).then_some(Action::MoveRelic(index));
                button(ui, "Move left", BUTTON, left);
                let sell = format!("Sell (+{})", relic.sell_price());
                button(ui, sell, BUTTON, Some(Action::SellRelic(index)));
            });
        }
    }
}

fn hero_offer(ui: &mut ChildSpawnerCommands, game: &Game, hero: HeroId, action: Option<Action>) {
    let def = &HEROES[hero];
    let node = Node {
        padding: UiRect::all(px(10)),
        min_width: px(200),
        ..column(4.0, 1.0)
    };
    let fill = if action.is_some() { ALLY } else { DISABLED };
    tappable(ui, node, fill, EDGE, action, |ui| {
        label(ui, def.name, TITLE, TEXT);
        label(ui, def.virtue.name(), BODY, virtue_color(def.virtue));
        let reach = match def.reach {
            Reach::Melee => "melee (half damage from the back row)",
            Reach::Ranged => "ranged (full damage from any row)",
        };
        label(ui, format!("{} - {reach}", def.family.name()), SMALL, DIM);
        let stats = Member::new(hero);
        label(
            ui,
            format!(
                "HP {}   ATK {}",
                game.run.max_hp(&stats),
                game.run.atk(&stats)
            ),
            BODY,
            TEXT,
        );
        label(
            ui,
            format!(
                "{} ({} mana): {}",
                def.skill.name, def.skill.cost, def.skill.text
            ),
            SMALL,
            TEXT,
        );
        let [two, three] = def.family.synergy_text();
        label(
            ui,
            format!("{} x2: {two}; x3: {three}", def.family.name()),
            SMALL,
            DIM,
        );
    });
}

/// Lays out both sides: enemy back row at the top, then the two front rows facing each other.
fn board(
    ui: &mut ChildSpawnerCommands,
    mut enemy: impl FnMut(&mut ChildSpawnerCommands, usize),
    mut player: impl FnMut(&mut ChildSpawnerCommands, usize),
) {
    let mut line = |ui: &mut ChildSpawnerCommands, slots: [usize; 2], enemy_side: bool| {
        ui.spawn(row(6.0)).with_children(|ui| {
            for slot in slots {
                if enemy_side {
                    enemy(ui, slot);
                } else {
                    player(ui, slot);
                }
            }
        });
    };
    line(ui, [2, 3], true);
    line(ui, [0, 1], true);
    ui.spawn(Node {
        justify_content: JustifyContent::SpaceAround,
        ..row(6.0)
    })
    .with_children(|ui| {
        label(ui, "left lane: front rows meet here", SMALL, DIM);
        label(ui, "right lane", SMALL, DIM);
    });
    line(ui, [0, 1], false);
    line(ui, [2, 3], false);
}

fn synergy_lines(families: impl Iterator<Item = Family>) -> Vec<String> {
    let tiers = family_tiers(families);
    FAMILIES
        .iter()
        .filter(|family| tiers[**family as usize] > 0)
        .map(|family| {
            let tier = tiers[*family as usize];
            let text = family.synergy_text()[usize::from(tier) - 1];
            format!("{} x{}: {text}", family.name(), tier + 1)
        })
        .collect()
}

fn synergies(
    ui: &mut ChildSpawnerCommands,
    title: &str,
    color: Color,
    families: impl Iterator<Item = Family>,
) {
    let lines = synergy_lines(families);
    if lines.is_empty() {
        label(ui, format!("{title}: no synergy"), SMALL, DIM);
    }
    for line in lines {
        label(ui, format!("{title}: {line}"), SMALL, color);
    }
}

// ---- Stages ----

fn main(ui: &mut ChildSpawnerCommands, game: &Game) {
    match game.stage() {
        Stage::Draft { offers, picks_left } => {
            label(
                ui,
                format!(
                    "Draft your party: pick {} of {DRAFT_PICKS}",
                    DRAFT_PICKS - picks_left + 1
                ),
                TITLE,
                TEXT,
            );
            offers_row(ui, game, offers, Action::Draft);
        }
        Stage::Map { options, skip } => {
            label(
                ui,
                format!("Region {}: choose your path", game.run.region() + 1),
                TITLE,
                TEXT,
            );
            region_track(ui, game);
            ui.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                ..row(8.0)
            })
            .with_children(|ui| {
                for (option, node) in options.iter().enumerate() {
                    map_option(ui, game, node, Action::Choose(option));
                }
                if let Some(token) = skip {
                    let style = Node {
                        padding: UiRect::all(px(10)),
                        min_width: px(240),
                        ..column(4.0, 1.0)
                    };
                    tappable(ui, style, RELIC, EDGE, Some(Action::Skip), |ui| {
                        label(ui, "Skip the Skirmish", TITLE, TEXT);
                        label(ui, format!("Token: {}", token.text()), BODY, SELECTED);
                        label(
                            ui,
                            "You still gain the level and keep your HP, but get no gold and no shop.",
                            SMALL,
                            DIM,
                        );
                    });
                }
            });
        }
        Stage::Formation { node } => {
            let picked = match game.pick {
                Pick::Party(position) => Some(position),
                _ => None,
            };
            let outline = |position: usize| match picked {
                Some(first) if first == position => Outline::Selected,
                Some(_) => Outline::Target,
                None => Outline::Plain,
            };
            let member = |ui: &mut ChildSpawnerCommands, position: usize| {
                let action = Some(Action::Party(position));
                match &game.run.party[position] {
                    Some(member) => card(
                        ui,
                        Card {
                            hero: member.hero,
                            traits: member_traits(member),
                            enemy: false,
                            hp: member.hp,
                            max_hp: game.run.max_hp(member),
                            atk: game.run.atk(member),
                            forecast: None,
                            notes: vec![(HEROES[member.hero].skill.text.into(), DIM)],
                            outline: outline(position),
                            action,
                        },
                    ),
                    None => empty_slot(ui, "empty", outline(position), action),
                }
            };
            board(
                ui,
                |ui, slot| match node.enemies[slot] {
                    Some(hero) => card(ui, enemy_preview(game, node, hero)),
                    None => empty_slot(ui, "empty", Outline::Plain, None),
                },
                member,
            );
            label(ui, "Bench", SMALL, DIM);
            ui.spawn(row(6.0)).with_children(|ui| {
                for position in SLOTS..PARTY_SIZE {
                    member(ui, position);
                }
            });
        }
        Stage::Battle { battle, .. } if game.auto => auto_board(ui, battle, game.shown),
        Stage::Battle { battle, .. } => battle_board(ui, battle, game.pick),
        Stage::Shop {
            heroes,
            relics,
            scroll,
            scroll_price,
            earned,
            ..
        } => {
            label(ui, "The shop", TITLE, TEXT);
            let mut income = format!("Victory pays {} gold", earned.reward);
            if earned.interest > 0 {
                income += &format!(", +{} interest", earned.interest);
            }
            if earned.relics > 0 {
                income += &format!(", +{} from relics", earned.relics);
            }
            label(
                ui,
                format!(
                    "{income}. You have {} gold. Saving pays 1 gold of interest per {INTEREST_STEP} held, up to {INTEREST_CAP}.",
                    game.run.gold
                ),
                BODY,
                SELECTED,
            );
            label(ui, "Relics", BODY, TEXT);
            ui.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                ..row(8.0)
            })
            .with_children(|ui| {
                for (index, relic) in relics.iter().enumerate() {
                    match relic {
                        Some(relic) => {
                            let blocked = game.run.relic_blocked(index);
                            relic_offer(ui, *relic, blocked, Action::BuyRelic(index));
                        }
                        None => sold_slot(ui),
                    }
                }
            });
            label(ui, format!("Heroes: {HERO_PRICE} gold each"), BODY, TEXT);
            ui.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                ..row(8.0)
            })
            .with_children(|ui| {
                for (index, hero) in heroes.iter().enumerate() {
                    match hero {
                        Some(hero) => {
                            let action = game
                                .run
                                .hero_blocked(index)
                                .is_none()
                                .then_some(Action::BuyHero(index));
                            hero_offer(ui, game, *hero, action);
                        }
                        None => sold_slot(ui),
                    }
                }
            });
            match scroll {
                Some(scroll) => {
                    label(
                        ui,
                        format!(
                            "{} ({scroll_price} gold): {}. Tap a hero to use it; it lasts the run.",
                            scroll.name(),
                            scroll.text()
                        ),
                        BODY,
                        TEXT,
                    );
                    ui.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        ..row(6.0)
                    })
                    .with_children(|ui| {
                        for (position, member) in game.run.party.iter().enumerate() {
                            let Some(member) = member else { continue };
                            let action = game
                                .run
                                .scroll_blocked(position)
                                .is_none()
                                .then_some(Action::BuyScroll(position));
                            button(ui, HEROES[member.hero].name, RELIC, action);
                        }
                    });
                }
                None => label(ui, "Scroll: sold", BODY, DIM),
            }
            if let Some(member) = game.run.recruit_replaces() {
                label(
                    ui,
                    format!(
                        "The party is full: a recruit replaces {}, the last hero on the bench.",
                        HEROES[member.hero].name
                    ),
                    BODY,
                    BAD,
                );
            }
            ui.spawn(row(8.0)).with_children(|ui| {
                let price = game.run.reroll_price().unwrap_or(0);
                let reroll = (game.run.gold >= price).then_some(Action::Reroll);
                let text = if price == 0 {
                    "Reroll (free)".to_string()
                } else {
                    format!("Reroll ({price} gold)")
                };
                button(ui, text, BUTTON, reroll);
                button(ui, "Leave the shop", PRIMARY, Some(Action::LeaveShop));
            });
        }
        Stage::Shrine => {
            label(ui, "A shrine", TITLE, TEXT);
            label(ui, "No fight here. Choose one:", BODY, DIM);
            ui.spawn(row(8.0)).with_children(|ui| {
                button(
                    ui,
                    "Rest: heal everyone to full",
                    PRIMARY,
                    Some(Action::Shrine { rest: true }),
                );
                button(
                    ui,
                    "Train: party +1 level",
                    PRIMARY,
                    Some(Action::Shrine { rest: false }),
                );
            });
        }
        Stage::Won => {
            label(ui, "Morgana falls. You won the run!", TITLE, GOOD);
            ui.spawn(row(8.0))
                .with_children(|ui| button(ui, "New run", PRIMARY, Some(Action::NewRun)));
        }
        Stage::Lost => {
            label(ui, "Your party has fallen.", TITLE, BAD);
            label(
                ui,
                format!(
                    "You fell in region {} after {} of {STEPS} stops.",
                    game.run.region() + 1,
                    game.run.step
                ),
                BODY,
                DIM,
            );
            ui.spawn(row(8.0))
                .with_children(|ui| button(ui, "New run", PRIMARY, Some(Action::NewRun)));
        }
    }
}

fn offers_row(
    ui: &mut ChildSpawnerCommands,
    game: &Game,
    offers: &[HeroId],
    action: impl Fn(usize) -> Action,
) {
    ui.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        ..row(8.0)
    })
    .with_children(|ui| {
        for (pick, &hero) in offers.iter().enumerate() {
            hero_offer(ui, game, hero, Some(action(pick)));
        }
    });
}

fn enemy_preview(game: &Game, node: &MapNode, hero: HeroId) -> Card {
    let unit = zoggers_rules::battle::Unit::new(hero, node.level, &game.run.tuning);
    Card {
        hero,
        traits: hero_traits(hero),
        enemy: true,
        hp: unit.hp,
        max_hp: unit.max_hp,
        atk: unit.atk,
        forecast: None,
        notes: vec![(HEROES[hero].skill.text.into(), DIM)],
        outline: Outline::Plain,
        action: None,
    }
}

fn map_option(ui: &mut ChildSpawnerCommands, game: &Game, node: &MapNode, action: Action) {
    let fill = match node.kind {
        NodeKind::Shrine => ALLY,
        _ => ENEMY,
    };
    let style = Node {
        padding: UiRect::all(px(10)),
        min_width: px(240),
        ..column(4.0, 1.0)
    };
    tappable(ui, style, fill, EDGE, Some(action), |ui| {
        label(ui, node.kind.name(), TITLE, TEXT);
        label(ui, node.kind.reward_text(), BODY, GOOD);
        if let Some(curse) = node.curse {
            label(ui, format!("Curse: {}", curse.text()), BODY, BAD);
        }
        if node.kind == NodeKind::Shrine {
            return;
        }
        let ahead = i32::from(node.level) - i32::from(game.run.level);
        label(
            ui,
            format!("Enemy level {} ({ahead:+} against your party)", node.level),
            SMALL,
            if ahead > 0 { BAD } else { DIM },
        );
        for hero in node.enemies.iter().flatten() {
            let def = &HEROES[*hero];
            ui.spawn(row(6.0)).with_children(|ui| {
                label(ui, def.name, BODY, TEXT);
                label(ui, def.virtue.name(), BODY, virtue_color(def.virtue));
                label(ui, def.family.name(), SMALL, DIM);
            });
        }
        synergies(
            ui,
            "They field",
            BAD,
            node.enemies.iter().flatten().copied().map(hero_family),
        );
    });
}

/// The three regions, each with its Champion's curse, so the player can plan the party ahead.
fn region_track(ui: &mut ChildSpawnerCommands, game: &Game) {
    ui.spawn(row(8.0)).with_children(|ui| {
        for (region, curse) in game.run.curses.iter().enumerate() {
            let here = region == game.run.region();
            let done = region < game.run.region();
            let champion = if region + 1 == REGIONS {
                "Morgana"
            } else {
                "Champion"
            };
            let style = Node {
                padding: UiRect::all(px(6)),
                ..column(2.0, 1.0)
            };
            let edge = if here { SELECTED } else { EDGE };
            tappable(ui, style, PANEL, edge, None, |ui| {
                let color = if done { DIM } else { TEXT };
                label(
                    ui,
                    format!("Region {}: {champion}", region + 1),
                    BODY,
                    color,
                );
                label(ui, curse.text(), SMALL, if done { DIM } else { BAD });
            });
        }
    });
}

fn battle_board(ui: &mut ChildSpawnerCommands, battle: &Battle, pick: Pick) {
    let forecast = battle.forecast();
    let over = battle.outcome.is_some();
    let unit_card = |ui: &mut ChildSpawnerCommands, side: Side, slot: usize| {
        let outline = battle_outline(battle, pick, side, slot);
        let action = (!over).then_some(Action::Unit(side, slot));
        let Some(unit) = &battle.team(side).slots[slot] else {
            return empty_slot(ui, "empty", outline, action);
        };
        card(
            ui,
            Card {
                hero: unit.hero,
                traits: unit_traits(unit),
                enemy: side == Side::Enemy,
                hp: unit.hp,
                max_hp: unit.max_hp,
                atk: unit.attack(),
                forecast: (!over)
                    .then(|| forecast.find(unit.id).map(|after| after.hp))
                    .flatten(),
                notes: battle_notes(battle, side, slot),
                outline,
                action,
            },
        );
    };
    board(
        ui,
        |ui, slot| unit_card(ui, Side::Enemy, slot),
        |ui, slot| unit_card(ui, Side::Player, slot),
    );
}

/// Where the last playback step starts: the action line before the lines indented under it.
fn step_start(battle: &Battle, shown: usize) -> usize {
    (0..shown)
        .rev()
        .find(|&line| !battle.log[line].starts_with("  "))
        .unwrap_or(0)
}

/// The auto-battle board. The battle has already resolved the round; HP is shown as it stood at
/// the last revealed log line, and whoever that step hit is outlined.
fn auto_board(ui: &mut ChildSpawnerCommands, battle: &Battle, shown: usize) {
    let caught_up = shown >= battle.log.len();
    let recent = step_start(battle, shown)..shown;
    let unit_card = |ui: &mut ChildSpawnerCommands, side: Side, slot: usize| {
        let Some(unit) = &battle.team(side).slots[slot] else {
            return empty_slot(ui, "empty", Outline::Plain, None);
        };
        let marks = battle.hp_marks.iter().filter(|mark| mark.id == unit.id);
        let hp = marks
            .clone()
            .find(|mark| mark.line >= shown)
            .map_or(unit.hp, |mark| mark.before);
        let hit = marks.clone().any(|mark| recent.contains(&mark.line));
        let notes = if caught_up {
            battle_notes(battle, side, slot)
        } else {
            Vec::new()
        };
        card(
            ui,
            Card {
                hero: unit.hero,
                traits: unit_traits(unit),
                enemy: side == Side::Enemy,
                hp,
                max_hp: unit.max_hp,
                atk: unit.attack(),
                forecast: None,
                notes,
                outline: if hit { Outline::Target } else { Outline::Plain },
                action: None,
            },
        );
    };
    board(
        ui,
        |ui, slot| unit_card(ui, Side::Enemy, slot),
        |ui, slot| unit_card(ui, Side::Player, slot),
    );
}

fn battle_outline(battle: &Battle, pick: Pick, side: Side, slot: usize) -> Outline {
    let mine = side == Side::Player;
    match pick {
        Pick::Hero(selected) | Pick::SkillTarget(selected) | Pick::SwapWith(selected)
            if mine && selected == slot =>
        {
            Outline::Selected
        }
        Pick::SwapWith(_) if mine => Outline::Target,
        Pick::SkillTarget(caster) => {
            let aims_at_enemies = battle
                .unit(Side::Player, caster)
                .is_some_and(|unit| unit.def().skill.area.hits_enemies());
            if aims_at_enemies != mine && battle.skill_targets(Side::Player, caster)[slot] {
                Outline::Target
            } else {
                Outline::Plain
            }
        }
        _ => Outline::Plain,
    }
}

/// Status effects, then what the unit will do when the turn ends.
fn battle_notes(battle: &Battle, side: Side, slot: usize) -> Vec<(String, Color)> {
    let Some(unit) = battle.unit(side, slot) else {
        return Vec::new();
    };
    let foe = |target: usize| {
        battle.team(side.other()).slots[target]
            .as_ref()
            .map_or("nobody", |unit| unit.def().name)
    };
    let mut status = Vec::new();
    if unit.shield > 0 {
        status.push(format!("shield {}", unit.shield));
    }
    if unit.burn_rounds > 0 {
        status.push(format!("burning {} x{}", unit.burn, unit.burn_rounds));
    }
    if unit.buff_rounds > 0 {
        status.push(format!("ATK +{}%", unit.buff_pct));
    }
    let mut notes = Vec::new();
    if !status.is_empty() {
        notes.push((status.join(", "), SELECTED));
    }
    let attack = |target: Option<usize>| match target {
        Some(target) => {
            let hit = battle.hit(side, slot, target, 100, true);
            format!(
                "attacks {} for {} ({} x {})",
                foe(target),
                hit.damage,
                hit.might,
                fury_text(hit.fury_pct)
            )
        }
        None => "has no target".into(),
    };
    let skill = unit.def().skill;
    let skill_targets = |hits: [bool; SLOTS]| {
        let receiving = if skill.area.hits_enemies() {
            side.other()
        } else {
            side
        };
        let names: Vec<&str> = (0..SLOTS)
            .filter(|&s| hits[s])
            .filter_map(|s| battle.unit(receiving, s))
            .map(|unit| unit.def().name)
            .collect();
        names.join(", ")
    };
    let plan = match side {
        Side::Player if unit.stunned => ("STUNNED: cannot act this turn".into(), BAD),
        Side::Player if unit.acted => ("done for this round".into(), DIM),
        Side::Player => (attack(battle.basic_target(side, slot)), DIM),
        Side::Enemy => match battle.intent(slot) {
            Some(Intent::Stunned) | None => ("STUNNED: skips its turn".into(), GOOD),
            Some(Intent::Basic { target }) => (attack(target), TEXT),
            Some(Intent::Charging { hits }) => (
                format!(
                    "CHARGING {}: fires next round at {}",
                    skill.name,
                    skill_targets(hits)
                ),
                SELECTED,
            ),
            Some(Intent::Skill { hits }) if unit.charging => (
                format!(
                    "{} FIRES this round: {}",
                    skill.name.to_uppercase(),
                    skill_targets(hits)
                ),
                BAD,
            ),
            Some(Intent::Skill { hits }) => (
                format!("SKILL {}: {}", skill.name, skill_targets(hits)),
                BAD,
            ),
        },
    };
    notes.push(plan);
    if let Some(left) = unit.break_left(&battle.tuning) {
        notes.push((format!("Break it: {left} more damage, or a stun"), GOOD));
    }
    notes
}

// ---- Side panel ----

fn side_panel(ui: &mut ChildSpawnerCommands, game: &Game, portrait: bool) {
    match game.stage() {
        Stage::Battle { battle, .. } if game.auto => {
            panel(ui, |ui| auto_controls(ui, game, battle));
            let lines = if portrait { 6 } else { 14 };
            let start = game.shown.saturating_sub(lines);
            let recent = step_start(battle, game.shown);
            panel(ui, |ui| {
                for (index, line) in battle.log[start..game.shown].iter().enumerate() {
                    let color = if start + index >= recent { TEXT } else { DIM };
                    label(ui, line.as_str(), SMALL, color);
                }
            });
        }
        Stage::Battle { battle, .. } => {
            panel(ui, |ui| battle_controls(ui, battle, game.pick));
            panel(ui, |ui| {
                let heroes = |side: Side| {
                    battle
                        .team(side)
                        .slots
                        .iter()
                        .flatten()
                        .flat_map(Unit::families)
                };
                synergies(ui, "You", GOOD, heroes(Side::Player));
                synergies(ui, "Enemy", BAD, heroes(Side::Enemy));
            });
            panel(ui, |ui| {
                let lines = if portrait { 6 } else { 14 };
                let start = battle.log.len().saturating_sub(lines);
                for line in &battle.log[start..] {
                    label(ui, line.as_str(), SMALL, DIM);
                }
            });
        }
        Stage::Formation { node } => {
            panel(ui, |ui| {
                label(
                    ui,
                    format!("{}: set your formation", node.kind.name()),
                    TITLE,
                    TEXT,
                );
                if let Some(curse) = node.curse {
                    label(ui, format!("Curse: {}", curse.text()), BODY, BAD);
                }
                label(
                    ui,
                    "Tap two of your positions to swap them. The top four fight; the bench waits.",
                    SMALL,
                    DIM,
                );
                ui.spawn(row(8.0)).with_children(|ui| {
                    button(ui, "Auto-arrange", BUTTON, Some(Action::AutoArrange));
                    let fight = game.run.can_fight().then_some(Action::Fight);
                    button(ui, "Fight", PRIMARY, fight);
                });
            });
            panel(ui, |ui| {
                let fielded = game.run.party[..SLOTS]
                    .iter()
                    .flatten()
                    .flat_map(|member| member_traits(member).2);
                synergies(ui, "You", GOOD, fielded);
                let enemies = node.enemies.iter().flatten().copied().map(hero_family);
                synergies(ui, "Enemy", BAD, enemies);
            });
            panel(ui, rules_summary);
        }
        _ => {
            panel(ui, |ui| party_summary(ui, game));
            panel(ui, |ui| held_relics(ui, game));
            panel(ui, rules_summary);
        }
    }
}

fn party_summary(ui: &mut ChildSpawnerCommands, game: &Game) {
    label(ui, "Your party", BODY, TEXT);
    let members: Vec<_> = game.run.party.iter().flatten().collect();
    if members.is_empty() {
        label(ui, "nobody yet", SMALL, DIM);
    }
    for member in &members {
        let def = &HEROES[member.hero];
        let (virtue, reach, families) = member_traits(member);
        ui.spawn(row(6.0)).with_children(|ui| {
            label(ui, def.name, SMALL, TEXT);
            label(ui, virtue.name(), SMALL, virtue_color(virtue));
            label(
                ui,
                format!(
                    "{} {}  HP {}/{}",
                    family_names(&families),
                    reach_name(reach),
                    member.hp,
                    game.run.max_hp(member)
                ),
                SMALL,
                DIM,
            );
        });
    }
    synergies(
        ui,
        "Whole party",
        GOOD,
        members.iter().flat_map(|member| member_traits(member).2),
    );
}

fn rules_summary(ui: &mut ChildSpawnerCommands) {
    label(ui, "How it works", BODY, TEXT);
    ui.spawn(row(4.0)).with_children(|ui| {
        for (index, virtue) in [Virtue::Valor, Virtue::Cunning, Virtue::Faith, Virtue::Valor]
            .into_iter()
            .enumerate()
        {
            if index > 0 {
                label(ui, "beats", SMALL, DIM);
            }
            label(ui, virtue.name(), SMALL, virtue_color(virtue));
        }
    });
    for line in [
        "Every hit is Might x Fury. Might: ATK times the skill, plus relics. Fury: everything else multiplied.",
        "Beating a virtue: x1.5 Fury. Being beaten: x0.75.",
        "Heroes attack on their own, at the first enemy in their lane.",
        "Melee heroes deal half damage from the back row.",
        "Battles play themselves and pause when a decision matters: a boss attack, or a hero about to fall.",
        "Heroes use their skills when the team has the mana: 3 a round, 6 at most.",
        "Two heroes of a family switch on its synergy; three make it stronger.",
        "A charging enemy fires next round. Damage it by a quarter of its HP, or stun it, to break the charge.",
    ] {
        label(ui, line, SMALL, DIM);
    }
}

fn auto_controls(ui: &mut ChildSpawnerCommands, game: &Game, battle: &Battle) {
    let caught_up = game.shown >= battle.log.len();
    if let Some(moment) = &game.moment {
        label(ui, "Your call", TITLE, SELECTED);
        label(ui, moment.reason.as_str(), BODY, TEXT);
        for (index, choice) in moment.choices.iter().enumerate() {
            let node = Node {
                padding: UiRect::all(px(8)),
                ..column(2.0, 0.0)
            };
            let fill = if index == 0 { BUTTON } else { PRIMARY };
            tappable(
                ui,
                node,
                fill,
                EDGE,
                Some(Action::TakeChoice(index)),
                |ui| {
                    label(ui, choice.label.as_str(), BODY, TEXT);
                    label(ui, choice.result.as_str(), SMALL, TEXT);
                },
            );
        }
        return;
    }
    if battle.outcome.is_some() && caught_up {
        return battle_controls(ui, battle, Pick::None);
    }
    // The round being replayed, which trails the battle's own round during playback.
    let round = battle.log[..game.shown.min(battle.log.len())]
        .iter()
        .filter(|line| line.starts_with("-- Round"))
        .count()
        .max(1);
    label(
        ui,
        format!("Round {round}: the battle plays itself"),
        BODY,
        TEXT,
    );
    label(
        ui,
        "It pauses when a decision matters: a boss attack, or a hero about to fall.",
        SMALL,
        DIM,
    );
    let skip = (!caught_up).then_some(Action::SkipPlayback);
    ui.spawn(row(8.0))
        .with_children(|ui| button(ui, "Skip to end of round", BUTTON, skip));
}

fn battle_controls(ui: &mut ChildSpawnerCommands, battle: &Battle, pick: Pick) {
    if let Some(winner) = battle.outcome {
        let (text, color) = match winner {
            Side::Player => ("Victory!", GOOD),
            Side::Enemy => ("Defeat.", BAD),
        };
        label(ui, text, TITLE, color);
        ui.spawn(row(8.0))
            .with_children(|ui| button(ui, "Continue", PRIMARY, Some(Action::Continue)));
        return;
    }
    let team = battle.team(Side::Player);
    ui.spawn(Node {
        align_items: AlignItems::Center,
        ..row(4.0)
    })
    .with_children(|ui| {
        label(ui, format!("Round {}   Mana", battle.round), BODY, TEXT);
        for pip in 0..battle.tuning.mana_cap {
            let fill = if pip < team.mana { MANA } else { BACKGROUND };
            ui.spawn((
                Node {
                    width: px(14),
                    height: px(14),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(fill),
            ));
        }
        label(
            ui,
            format!(
                "{}/{}   enemy mana {}",
                team.mana,
                battle.tuning.mana_cap,
                battle.team(Side::Enemy).mana
            ),
            SMALL,
            DIM,
        );
    });

    let selected = match pick {
        Pick::Hero(slot) | Pick::SkillTarget(slot) | Pick::SwapWith(slot) => {
            battle.unit(Side::Player, slot).map(|unit| (slot, unit))
        }
        _ => None,
    };
    match selected {
        None => label(
            ui,
            "Tap one of your heroes to give an order, or end the turn.",
            SMALL,
            DIM,
        ),
        Some((slot, unit)) => {
            let skill = unit.def().skill;
            label(
                ui,
                format!("{}: {} ({} mana)", unit.def().name, skill.name, skill.cost),
                BODY,
                TEXT,
            );
            label(ui, skill.text, SMALL, DIM);
            match pick {
                Pick::SkillTarget(_) => label(ui, "Tap a highlighted target.", SMALL, SELECTED),
                Pick::SwapWith(_) => label(ui, "Tap the slot to swap with.", SMALL, SELECTED),
                _ => {}
            }
            let blocked = skill_blocked(battle, slot);
            if let Some(reason) = blocked {
                label(ui, format!("Skill unavailable: {reason}."), SMALL, BAD);
            }
            let swap_cost = battle.swap_cost(Side::Player);
            ui.spawn(row(8.0)).with_children(|ui| {
                let idle = pick == Pick::Hero(slot);
                let skill_action = (idle && blocked.is_none()).then_some(Action::UseSkill);
                button(ui, "Use skill", PRIMARY, skill_action);
                let swap_action = (idle && swap_cost <= team.mana).then_some(Action::StartSwap);
                button(ui, format!("Swap ({swap_cost} mana)"), BUTTON, swap_action);
                button(ui, "Cancel", BUTTON, Some(Action::Cancel));
            });
        }
    }
    ui.spawn(row(8.0))
        .with_children(|ui| button(ui, "End turn", PRIMARY, Some(Action::EndTurn)));
}

/// Why the hero in `slot` cannot use its skill right now, if it cannot.
fn skill_blocked(battle: &Battle, slot: usize) -> Option<&'static str> {
    let usable = battle
        .legal_orders(Side::Player, false)
        .iter()
        .any(|order| matches!(order, Order::Skill { slot: caster, .. } if *caster == slot));
    if usable {
        return None;
    }
    // Any target gives the reason: the rules check the caster and the mana before the target.
    battle
        .check(Side::Player, Order::Skill { slot, target: slot })
        .err()
        .or(Some("no valid target"))
}
