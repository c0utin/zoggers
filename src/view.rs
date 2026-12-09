//! Draws the game with rectangles, text, and hero portraits, and rebuilds the whole screen
//! whenever the game changes. Every screen opens with one line saying what to do now.

use bevy::prelude::*;
use bevy::ui_widgets::Button;
use bevy::window::{PrimaryWindow, WindowResized};
use zoggers_rules::battle::{Battle, Intent, Order, SLOTS, Side, Unit, family_tiers, fury_text};
use zoggers_rules::data::{FAMILIES, Family, HEROES, HeroId, Reach, Virtue};
use zoggers_rules::moments;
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

const HUGE: f32 = 40.0;
const COACH: f32 = 17.0;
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

/// A hero's portrait. [`load_portraits`] gives it the image once it is spawned.
#[derive(Component)]
pub struct Portrait {
    path: String,
    dim: bool,
}

fn portrait_path(hero: Option<HeroId>) -> String {
    let name = hero.map_or("emblem", |hero| HEROES[hero].name);
    format!("portraits/{}.png", name.to_lowercase().replace(' ', "_"))
}

pub fn load_portraits(
    mut commands: Commands,
    added: Query<(Entity, &Portrait), Added<Portrait>>,
    assets: Res<AssetServer>,
) {
    for (entity, portrait) in &added {
        let mut image = ImageNode::new(assets.load(portrait.path.clone()));
        if portrait.dim {
            image.color = Color::srgb(0.25, 0.25, 0.25);
        }
        commands.entity(entity).insert(image);
    }
}

fn portrait(ui: &mut ChildSpawnerCommands, hero: Option<HeroId>, size: f32, dim: bool) {
    ui.spawn((
        Portrait {
            path: portrait_path(hero),
            dim,
        },
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
    ));
}

/// The Excalibur icon, `height` tall.
fn sword_icon(ui: &mut ChildSpawnerCommands, height: f32, node: Node) {
    ui.spawn((
        Portrait {
            path: "portraits/excalibur.png".into(),
            dim: false,
        },
        Node {
            width: px(height * 2.0 / 3.0),
            height: px(height),
            flex_shrink: 0.0,
            ..node
        },
    ));
}

/// Where Excalibur is, and what that means, in one bar above the board.
fn sword_banner(ui: &mut ChildSpawnerCommands, battle: &Battle, holder: Option<usize>) {
    // `holder` is where the sword stood at the shown moment, so the unit may have fallen since.
    let held = holder.and_then(|id| battle.find(id));
    let (text, color) = match held {
        None => (
            "Excalibur is in the stone. The first hero, yours or theirs, to defeat an enemy draws it.".to_string(),
            TEXT,
        ),
        Some(unit) if unit.id < SLOTS => (
            format!(
                "{} holds Excalibur: x2 damage, but every enemy's basic attack now goes at {}. If {} falls, the killer takes it.",
                unit.def().name,
                unit.def().name,
                unit.def().name
            ),
            GOOD,
        ),
        Some(unit) => (
            format!(
                "The enemy {} holds Excalibur: x2 damage, and all your heroes' basic attacks go at it. Defeat it to take the sword.",
                unit.def().name
            ),
            BAD,
        ),
    };
    ui.spawn((
        Node {
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(8), px(4)),
            border_radius: BorderRadius::all(px(6)),
            ..row(8.0)
        },
        BackgroundColor(RELIC),
    ))
    .with_children(|ui| {
        sword_icon(ui, 30.0, Node::default());
        label(ui, text, BODY, color);
    });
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
    let tall = windows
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
            if game.intro {
                return intro(ui, tall);
            }
            header(ui, &game);
            // Landscape puts the controls beside the board; portrait puts them under it.
            ui.spawn(Node {
                flex_grow: 1.0,
                flex_direction: if tall {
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
                    width: if tall { percent(100) } else { px(400) },
                    flex_shrink: 0.0,
                    ..column(6.0, 0.0)
                };
                ui.spawn(side)
                    .with_children(|ui| side_panel(ui, &game, tall));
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

/// The title screen: the goal in one sentence, then how a run goes in four steps.
fn intro(ui: &mut ChildSpawnerCommands, tall: bool) {
    ui.spawn(Node {
        flex_grow: 1.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        overflow: Overflow::scroll_y(),
        ..column(14.0, 1.0)
    })
    .with_children(|ui| {
        ui.spawn(Node {
            align_items: AlignItems::Center,
            ..row(16.0)
        })
        .with_children(|ui| {
            portrait(ui, None, 72.0, false);
            label(ui, "ZOGGERS", HUGE * 1.4, SELECTED);
        });
        label(
            ui,
            "Lead four heroes across three regions and defeat the witch Morgana.",
            TITLE,
            TEXT,
        );
        ui.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            flex_direction: if tall {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            ..row(10.0)
        })
        .with_children(|ui| {
            let steps: [(&str, &str, &[&str]); 5] = [
                (
                    "1. Pick your heroes",
                    "Choose 4 heroes. Each has a colour:",
                    &[
                        "Red beats Green, Green beats Blue, Blue beats Red.",
                        "A hit on the colour you beat does x1.5 damage.",
                    ],
                ),
                (
                    "2. Choose your road",
                    "Each region has 3 stops.",
                    &[
                        "Fights pay gold. A shrine heals you.",
                        "The Champion at the end guards the next region.",
                    ],
                ),
                (
                    "3. Watch the fight",
                    "Your heroes fight on their own.",
                    &[
                        "The front row gets hit first.",
                        "Heroes hit the nearest enemy in their column.",
                    ],
                ),
                (
                    "4. Grab Excalibur",
                    "Every fight starts with the sword in the stone.",
                    &[
                        "The first to defeat an enemy draws it: x2 damage.",
                        "But the whole other side attacks its holder.",
                        "Whoever defeats the holder takes it.",
                    ],
                ),
                (
                    "5. Make the big call",
                    "When the game says YOUR CALL, it stops.",
                    &[
                        "Pick the move that saves your heroes",
                        "or breaks the boss's big attack.",
                    ],
                ),
            ];
            for (title, line, more) in steps {
                ui.spawn((
                    Node {
                        width: if tall { percent(100) } else { px(228) },
                        padding: UiRect::all(px(12)),
                        border_radius: BorderRadius::all(px(8)),
                        ..column(6.0, 0.0)
                    },
                    BackgroundColor(PANEL),
                ))
                .with_children(|ui| {
                    label(ui, title, TITLE, SELECTED);
                    label(ui, line, BODY, TEXT);
                    for line in more {
                        label(ui, *line, BODY, DIM);
                    }
                });
            }
        });
        ui.spawn(Node {
            align_items: AlignItems::Center,
            ..row(6.0)
        })
        .with_children(|ui| {
            for (index, virtue) in [Virtue::Valor, Virtue::Cunning, Virtue::Faith, Virtue::Valor]
                .into_iter()
                .enumerate()
            {
                if index > 0 {
                    label(ui, "beats", BODY, DIM);
                }
                virtue_chip(ui, virtue, BODY);
            }
        });
        ui.spawn(row(10.0)).with_children(|ui| {
            big_button(ui, "Play", Action::Start);
        });
        ui.spawn(row(8.0)).with_children(|ui| {
            button(ui, "New run", BUTTON, Some(Action::NewRun));
            button(ui, "Jump to the boss", BUTTON, Some(Action::BossTrial));
        });
    });
}

fn big_button(ui: &mut ChildSpawnerCommands, text: &str, action: Action) {
    let node = Node {
        padding: UiRect::axes(px(48), px(14)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    tappable(ui, node, PRIMARY, SELECTED, Some(action), |ui| {
        label(ui, text, TITLE + 4.0, TEXT)
    });
}

/// A virtue's colour with its colour word and name, so the triangle reads at a glance.
fn virtue_chip(ui: &mut ChildSpawnerCommands, virtue: Virtue, size: f32) {
    ui.spawn((
        Node {
            padding: UiRect::axes(px(6), px(1)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(virtue_color(virtue)),
    ))
    .with_children(|ui| {
        label(
            ui,
            format!("{} {}", virtue_word(virtue), virtue.name()),
            size,
            BACKGROUND,
        )
    });
}

fn virtue_word(virtue: Virtue) -> &'static str {
    match virtue {
        Virtue::Valor => "Red",
        Virtue::Cunning => "Green",
        Virtue::Faith => "Blue",
    }
}

/// The road to Morgana as nine stops, with the one you are at outlined, then gold and level.
fn header(ui: &mut ChildSpawnerCommands, game: &Game) {
    ui.spawn(Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        flex_wrap: FlexWrap::Wrap,
        ..row(8.0)
    })
    .with_children(|ui| {
        ui.spawn(Node {
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            ..row(4.0)
        })
        .with_children(|ui| {
            label(ui, "ZOGGERS", TITLE, SELECTED);
            label(ui, "  Road:", SMALL, DIM);
            for step in 0..STEPS {
                if step > 0 && step % STOPS == 0 {
                    label(ui, ">", SMALL, DIM);
                }
                let name = match step % STOPS {
                    0 => "Skirmish",
                    1 => "Choice",
                    _ if step + 1 == STEPS => "MORGANA",
                    _ => "Champion",
                };
                let finished = matches!(game.stage(), Stage::Won);
                let (fill, edge, color) = if step < game.run.step || finished {
                    (PRIMARY, EDGE, TEXT)
                } else if step == game.run.step {
                    (BUTTON, SELECTED, SELECTED)
                } else {
                    (EMPTY, EDGE, DIM)
                };
                let node = Node {
                    padding: UiRect::axes(px(6), px(2)),
                    ..default()
                };
                tappable(ui, node, fill, edge, None, |ui| {
                    label(ui, name, SMALL, color)
                });
            }
        });
        ui.spawn(Node {
            align_items: AlignItems::Center,
            ..row(8.0)
        })
        .with_children(|ui| {
            label(ui, format!("Gold {}", game.run.gold), BODY, SELECTED);
            label(ui, format!("Level {}", game.run.level), BODY, TEXT);
            button(ui, "How to play", BUTTON, Some(Action::HowToPlay));
            let mode = if game.auto {
                "Fights: auto"
            } else {
                "Fights: full control"
            };
            button(ui, mode, BUTTON, Some(Action::ToggleMode));
        });
    });
}

/// One line at the top of the main area that says what to do now.
fn coach(ui: &mut ChildSpawnerCommands, text: impl Into<String>) {
    ui.spawn((
        Node {
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::left(px(4)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(SELECTED),
    ))
    .with_children(|ui| label(ui, text, COACH, TEXT));
}

// ---- Cards ----

#[derive(Clone, Copy, PartialEq)]
enum Outline {
    Plain,
    Selected,
    Target,
    /// Auto-battle: the hero acting in this step.
    Acting,
    /// Auto-battle: the hero hit in this step.
    Hit,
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
    /// A big number over the card, such as the damage this step dealt.
    popup: Option<(String, Color)>,
    /// Holds Excalibur.
    sword: bool,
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
        Outline::Acting => SELECTED,
        Outline::Hit => BAD,
    }
}

fn card(ui: &mut ChildSpawnerCommands, card: Card) {
    let def = &HEROES[card.hero];
    let (virtue, reach, families) = card.traits.clone();
    let fallen = card.hp <= 0;
    let fill = match (fallen, card.enemy, card.outline) {
        (true, _, _) => EMPTY,
        (false, _, Outline::Hit) => Color::srgb(0.45, 0.15, 0.13),
        (false, true, _) => ENEMY,
        (false, false, _) => ALLY,
    };
    let node = Node {
        border: UiRect::all(px(if matches!(card.outline, Outline::Plain) {
            2
        } else {
            4
        })),
        ..card_node()
    };
    tappable(
        ui,
        node,
        fill,
        edge_color(card.outline),
        card.action,
        |ui| {
            ui.spawn(Node {
                align_items: AlignItems::Start,
                ..row(8.0)
            })
            .with_children(|ui| {
                portrait(ui, Some(card.hero), 64.0, fallen);
                ui.spawn(column(3.0, 1.0)).with_children(|ui| {
                    ui.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..row(6.0)
                    })
                    .with_children(|ui| {
                        label(ui, def.name, TITLE - 2.0, if fallen { DIM } else { TEXT });
                        virtue_chip(ui, virtue, SMALL);
                    });
                    if fallen {
                        label(ui, "KNOCKED OUT", BODY, BAD);
                        return;
                    }
                    health_bar(ui, card.hp, card.max_hp, card.forecast);
                    label(
                        ui,
                        format!(
                            "ATK {}  {}  {}",
                            card.atk,
                            reach_name(reach),
                            family_names(&families)
                        ),
                        SMALL,
                        DIM,
                    );
                });
            });
            if !fallen {
                for (note, color) in card.notes {
                    label(ui, note, SMALL, color);
                }
            }
            if card.sword && !fallen {
                sword_icon(
                    ui,
                    48.0,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(52),
                        top: px(30),
                        ..default()
                    },
                );
            }
            if let Some((text, color)) = card.popup {
                // Over the portrait, where the eye already is.
                ui.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(6),
                        top: px(6),
                        width: px(64),
                        height: px(64),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                ))
                .with_children(|ui| label(ui, text, HUGE * 0.8, color));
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
                height: px(12),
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
        label(ui, text, BODY, color);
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
        ui.spawn(Node {
            align_items: AlignItems::Center,
            ..row(10.0)
        })
        .with_children(|ui| {
            portrait(ui, Some(hero), 96.0, false);
            ui.spawn(column(4.0, 1.0)).with_children(|ui| {
                label(ui, def.name, TITLE + 4.0, TEXT);
                virtue_chip(ui, def.virtue, BODY);
            });
        });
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
        if let Some(passive) = def.passive {
            label(
                ui,
                format!("{}: {}", passive.name(), passive.text()),
                SMALL,
                SELECTED,
            );
        }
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
    label(ui, "ENEMIES   back row, then front row", SMALL, BAD);
    line(ui, [2, 3], true);
    line(ui, [0, 1], true);
    ui.spawn((
        Node {
            justify_content: JustifyContent::Center,
            padding: UiRect::vertical(px(2)),
            ..row(6.0)
        },
        BackgroundColor(EMPTY),
    ))
    .with_children(|ui| {
        label(
            ui,
            "Heroes hit the nearest enemy in their own column, or the enemy holding Excalibur",
            SMALL,
            DIM,
        );
    });
    line(ui, [0, 1], false);
    line(ui, [2, 3], false);
    label(ui, "YOUR TEAM   front row, then back row", SMALL, GOOD);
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
            coach(
                ui,
                format!(
                    "Pick hero {} of {DRAFT_PICKS} for your party. Tip: mix colours, so you have an answer to every enemy.",
                    DRAFT_PICKS - picks_left + 1
                ),
            );
            offers_row(ui, game, offers, Action::Draft);
        }
        Stage::Map { options, skip } => {
            coach(
                ui,
                format!(
                    "Region {} of {REGIONS}: pick where to go next. Fights pay gold; tougher fights pay more.",
                    game.run.region() + 1
                ),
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
            coach(
                ui,
                "Set your team, then press Fight. The front row gets hit first: put tough heroes there. Tap two heroes to swap them.",
            );
            let picked = match game.pick {
                Pick::Party(position) => Some(position),
                _ => None,
            };
            let outline = |position: usize| match picked {
                Some(first) if first == position => Outline::Selected,
                Some(_) => Outline::Target,
                None => Outline::Plain,
            };
            // The fight as it would start with this line-up, its first round if it plays
            // itself, and who would draw Excalibur first.
            let preview = game.run.preview();
            let round1 = preview.as_ref().and_then(|b| moments::play_out(b, &[]));
            let sword = preview.as_ref().and_then(moments::first_sword);
            let previewed = |side: Side, slot: usize, outline: Outline, action: Option<Action>| {
                let (battle, round1) = (preview.as_ref()?, round1.as_ref()?);
                let unit = battle.team(side).slots[slot].as_ref()?;
                let mut notes = battle_notes(battle, side, slot);
                if side == Side::Player {
                    notes.extend(targeted_by(battle, slot));
                }
                if let Some((_, round)) = sword.filter(|&(id, _)| id == unit.id) {
                    let text = match round {
                        0 => "Holds Excalibur from the start".to_string(),
                        round => format!("Likely draws Excalibur in round {round}"),
                    };
                    notes.push((text, SELECTED));
                }
                Some(Card {
                    hero: unit.hero,
                    traits: unit_traits(unit),
                    enemy: side == Side::Enemy,
                    hp: unit.hp,
                    max_hp: unit.max_hp,
                    atk: unit.attack(),
                    forecast: round1.find(unit.id).map(|after| after.hp.max(0)),
                    notes,
                    outline,
                    action,
                    popup: None,
                    sword: false,
                })
            };
            let member = |ui: &mut ChildSpawnerCommands, position: usize| {
                let action = Some(Action::Party(position));
                if position < SLOTS
                    && let Some(preview) =
                        previewed(Side::Player, position, outline(position), action)
                {
                    return card(ui, preview);
                }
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
                            popup: None,
                            sword: false,
                        },
                    ),
                    None => empty_slot(ui, "empty", outline(position), action),
                }
            };
            board(
                ui,
                |ui, slot| match (
                    node.enemies[slot],
                    previewed(Side::Enemy, slot, Outline::Plain, None),
                ) {
                    (_, Some(preview)) => card(ui, preview),
                    (Some(hero), None) => card(ui, enemy_preview(game, node, hero)),
                    (None, None) => empty_slot(ui, "empty", Outline::Plain, None),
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
        Stage::Battle { battle, .. } if game.auto => auto_board(ui, game, battle),
        Stage::Battle { battle, .. } => {
            coach(
                ui,
                "Full control: tap a hero to use a skill or swap, then End turn. Red on a health bar is what the turn will cost.",
            );
            battle_board(ui, battle, game.pick)
        }
        Stage::Shop {
            heroes,
            relics,
            scroll,
            scroll_price,
            earned,
            ..
        } => {
            coach(
                ui,
                "You won! Spend your gold to get stronger, then leave the shop.",
            );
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
            coach(ui, "A shrine: no fight here. Choose one gift.");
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
            label(ui, "VICTORY", HUGE * 1.5, GOOD);
            label(ui, "Morgana falls. You won the run!", TITLE, TEXT);
            ui.spawn(row(8.0))
                .with_children(|ui| button(ui, "New run", PRIMARY, Some(Action::NewRun)));
        }
        Stage::Lost => {
            label(ui, "DEFEAT", HUGE * 1.5, BAD);
            label(ui, "Your party has fallen.", TITLE, TEXT);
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
        popup: None,
        sword: false,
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
                popup: None,
                sword: battle.excalibur == Some(unit.id),
            },
        );
    };
    sword_banner(ui, battle, battle.excalibur);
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
/// the last revealed log line. The hero acting in this step is outlined yellow, whoever it hit
/// red, with the damage in a big number over the card.
fn auto_board(ui: &mut ChildSpawnerCommands, game: &Game, battle: &Battle) {
    let shown = game.shown;
    let caught_up = shown >= battle.log.len();
    let start = step_start(battle, shown);
    let recent = start..shown;
    coach(ui, narration(game, battle));
    // Where the sword was at the last revealed line.
    let holder = battle
        .sword_moves
        .iter()
        .filter(|&&(line, _)| line < shown)
        .last()
        .and_then(|&(_, holder)| holder);
    sword_banner(ui, battle, holder);
    let unit_card = |ui: &mut ChildSpawnerCommands, side: Side, slot: usize| {
        let Some(unit) = &battle.team(side).slots[slot] else {
            return empty_slot(ui, "empty", Outline::Plain, None);
        };
        let marks = battle.hp_marks.iter().filter(|mark| mark.id == unit.id);
        let hp = marks
            .clone()
            .find(|mark| mark.line >= shown)
            .map_or(unit.hp, |mark| mark.before);
        let change: i32 = marks
            .clone()
            .filter(|mark| recent.contains(&mark.line))
            .map(|mark| mark.after - mark.before)
            .sum();
        let hit = marks.clone().any(|mark| recent.contains(&mark.line));
        let acting = shown > 0
            && battle
                .actors
                .iter()
                .any(|&(line, id)| line == start && id == unit.id);
        let outline = match (acting, hit) {
            (_, true) if change < 0 => Outline::Hit,
            (true, _) => Outline::Acting,
            (_, true) => Outline::Target,
            _ => Outline::Plain,
        };
        let popup = match change {
            0 => None,
            c if c < 0 => Some((format!("-{}", -c), BAD)),
            c => Some((format!("+{c}"), GOOD)),
        };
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
                outline,
                action: None,
                popup,
                sword: holder == Some(unit.id),
            },
        );
    };
    board(
        ui,
        |ui, slot| unit_card(ui, Side::Enemy, slot),
        |ui, slot| unit_card(ui, Side::Player, slot),
    );
}

/// What is happening right now in the auto-battle, in one plain sentence.
fn narration(game: &Game, battle: &Battle) -> String {
    if game.moment.is_some() {
        return "YOUR CALL: the fight is paused. Pick a move on the right.".into();
    }
    let shown = game.shown.min(battle.log.len());
    if shown >= battle.log.len() {
        return match battle.outcome {
            Some(Side::Player) => "You won the fight! Press Continue.".into(),
            Some(Side::Enemy) => "Your team was defeated.".into(),
            None => {
                "Your heroes fight on their own. Watch the yellow hero attack the red one.".into()
            }
        };
    }
    if shown == 0 {
        return "The fight begins. Your heroes act on their own.".into();
    }
    let lines: Vec<&str> = battle.log[step_start(battle, shown)..shown]
        .iter()
        .map(|line| line.trim())
        .collect();
    let first = lines.first().copied().unwrap_or("");
    if first.starts_with("-- Round") {
        return format!(
            "{}: everyone gets ready.",
            first.trim_matches(|c| c == '-' || c == ' ')
        );
    }
    // Drop the Might x Fury maths from the sentence; the log on the right keeps it.
    let rest: Vec<String> = lines[1..]
        .iter()
        .map(|line| match line.find(" [") {
            Some(at) => format!(
                "{}{}",
                &line[..at],
                &line[line.find(']').map_or(line.len(), |e| e + 1)..]
            ),
            None => line.to_string(),
        })
        .collect();
    if rest.is_empty() {
        format!("{}.", first.trim_end_matches('!'))
    } else {
        let rest: Vec<&str> = rest.iter().map(|line| line.trim_end_matches('!')).collect();
        format!("{}: {}.", first.trim_end_matches('!'), rest.join(", "))
    }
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

/// Which enemies aim at the player's hero in `slot` this round, as one note.
fn targeted_by(battle: &Battle, slot: usize) -> Option<(String, Color)> {
    let mut names = Vec::new();
    for enemy in 0..SLOTS {
        let Some(unit) = battle.unit(Side::Enemy, enemy) else {
            continue;
        };
        let name = unit.def().name;
        match battle.intent(enemy) {
            Some(Intent::Basic { target: Some(t) }) if t == slot => names.push(name.to_string()),
            Some(Intent::Skill { hits }) if unit.def().skill.area.hits_enemies() && hits[slot] => {
                names.push(format!("{name}'s {}", unit.def().skill.name))
            }
            Some(Intent::Charging { hits }) if hits[slot] => {
                names.push(format!("{name}'s {} next round", unit.def().skill.name))
            }
            _ => {}
        }
    }
    let text = if names.is_empty() {
        "Nobody targets this hero yet".to_string()
    } else {
        format!("Targeted by {}", names.join(", "))
    };
    let color = if names.is_empty() { GOOD } else { BAD };
    Some((text, color))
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
    if let Some(passive) = unit.def().passive.filter(|_| battle.tuning.passives) {
        notes.push((format!("{}: {}", passive.name(), passive.text()), DIM));
    }
    if battle.excalibur == Some(unit.id) {
        notes.push((
            "EXCALIBUR: x2 damage, every foe's attack goes at it".to_string(),
            SELECTED,
        ));
    }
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
                label(
                    ui,
                    "The cards show round 1 if the fight plays itself: who hits whom, who targets your heroes, and in red on the health bars what the round costs. Swap heroes and watch it change.",
                    SMALL,
                    TEXT,
                );
                if let Some(battle) = game.run.preview() {
                    let text = match moments::first_sword(&battle)
                        .and_then(|(id, round)| Some((battle.find(id)?, round)))
                    {
                        Some((unit, 0)) => format!(
                            "Excalibur: {} holds it from the start, so every basic attack of the other side goes at {}.",
                            unit.def().name,
                            unit.def().name
                        ),
                        Some((unit, round)) if unit.id < SLOTS => format!(
                            "Excalibur: your {} will likely draw it in round {round}, then every enemy's basic attack goes at {}.",
                            unit.def().name,
                            unit.def().name
                        ),
                        Some((unit, round)) => format!(
                            "Excalibur: the enemy {} will likely draw it in round {round}. Can you kill first?",
                            unit.def().name
                        ),
                        None => {
                            "Excalibur: nobody is likely to draw it in the first rounds.".into()
                        }
                    };
                    ui.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(px(6), px(4)),
                            border_radius: BorderRadius::all(px(6)),
                            ..row(8.0)
                        },
                        BackgroundColor(RELIC),
                    ))
                    .with_children(|ui| {
                        sword_icon(ui, 26.0, Node::default());
                        label(ui, text, SMALL, TEXT);
                    });
                }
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
        "Overtime: from round 5, every hit deals 25% more each round.",
        "Excalibur: the first to defeat an enemy draws it. Its holder deals x2 damage, and every foe's basic attack goes at the holder.",
    ] {
        label(ui, line, SMALL, DIM);
    }
}

fn auto_controls(ui: &mut ChildSpawnerCommands, game: &Game, battle: &Battle) {
    let caught_up = game.shown >= battle.log.len();
    if let Some(moment) = &game.moment {
        label(ui, "YOUR CALL", HUGE, SELECTED);
        label(ui, moment.reason.as_str(), COACH, TEXT);
        label(
            ui,
            "The fight is paused. Each choice shows what will happen. The green ones are better than doing nothing.",
            SMALL,
            DIM,
        );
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
                    label(ui, choice.label.as_str(), COACH, TEXT);
                    label(ui, choice.result.as_str(), BODY, TEXT);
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
