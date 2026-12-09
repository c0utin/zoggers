//! A run: draft a party, cross three regions, and beat Morgana.
//!
//! This replaces stamina-gated questing. There are no timers; the cost of a fight is the HP your
//! heroes carry into the next one, so the route is a decision.
//!
//! Each region is a Skirmish, which the player may skip for a token, then a choice of Battle,
//! Elite, or Shrine, then a Champion whose curse is shown from the start of the region. Morgana is
//! the last Champion.
//!
//! After each won fight the party earns gold, plus interest on gold saved, and visits a shop that
//! sells heroes, relics, and a scroll.

use crate::battle::{Battle, Boons, SLOTS, Side, Unit, scaled};
use crate::data::{
    BLACK_KNIGHT, FAMILIES, Family, HEROES, HeroId, MORGANA, REVENANT, Reach, Tuning, Virtue,
    recruitable,
};
use crate::relics::{self, RELIC_SLOTS, RELICS, Relic};
use crate::rng::Rng;

/// Gold at the start of a run.
pub const START_GOLD: i32 = 6;
/// Price of a hero in the shop.
pub const HERO_PRICE: i32 = 4;
/// Interest: 1 gold for every this much held after a win, up to `INTEREST_CAP`.
pub const INTEREST_STEP: i32 = 3;
pub const INTEREST_CAP: i32 = 4;
/// The first reroll costs this; each later one in the same shop costs 1 more.
pub const REROLL_PRICE: i32 = 2;
pub const SCROLL_PRICE: i32 = 3;

/// Four fielded heroes plus two on the bench.
pub const PARTY_SIZE: usize = 6;
pub const DRAFT_PICKS: usize = 4;
pub const REGIONS: usize = 3;
/// Stops in a region: Skirmish, then Battle, Elite, or Shrine, then the Champion.
pub const STOPS: usize = 3;
/// Map steps in a run. The last one is Morgana.
pub const STEPS: usize = REGIONS * STOPS;

#[derive(Clone, Debug)]
pub struct Member {
    pub hero: HeroId,
    pub hp: i32,
    /// Virtue, reach, and second family, which scrolls change for the rest of the run.
    pub virtue: Virtue,
    pub reach: Reach,
    pub extra_family: Option<Family>,
}

impl Member {
    /// A hero as recruited, with no HP until the run sets it.
    pub fn new(hero: HeroId) -> Self {
        let def = &HEROES[hero];
        Self {
            hero,
            hp: 0,
            virtue: def.virtue,
            reach: def.reach,
            extra_family: None,
        }
    }

    pub fn counts_as(&self, family: Family) -> bool {
        HEROES[self.hero].family == family || self.extra_family == Some(family)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Skirmish,
    Battle,
    Elite,
    Shrine,
    Champion,
    Boss,
}

impl NodeKind {
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Skirmish => "Skirmish",
            NodeKind::Battle => "Battle",
            NodeKind::Elite => "Elite battle",
            NodeKind::Shrine => "Shrine",
            NodeKind::Champion => "Champion",
            NodeKind::Boss => "Morgana",
        }
    }

    /// What the node gives, shown before the player commits to it.
    pub fn reward_text(self) -> &'static str {
        match self {
            NodeKind::Skirmish => "Win: party +1 level, 3 gold, visit the shop",
            NodeKind::Battle => "Win: party +1 level, 4 gold, visit the shop",
            NodeKind::Elite => "Win: party +2 levels, 7 gold, visit the shop",
            NodeKind::Shrine => "No fight: heal everyone, or party +1 level",
            NodeKind::Champion => "Win: party +1 level, 6 gold, visit the shop",
            NodeKind::Boss => "Win the run",
        }
    }

    fn gold(self) -> i32 {
        match self {
            NodeKind::Skirmish => 3,
            NodeKind::Elite => 7,
            NodeKind::Champion => 6,
            _ => 4,
        }
    }

    fn levels_gained(self) -> u8 {
        match self {
            NodeKind::Elite => 2,
            _ => 1,
        }
    }
}

/// A Champion's curse: a rule that works against the player in that one fight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Curse {
    Weak(Virtue),
    Exposed,
    Tax,
}

pub const CURSES: [Curse; 5] = [
    Curse::Weak(Virtue::Valor),
    Curse::Weak(Virtue::Cunning),
    Curse::Weak(Virtue::Faith),
    Curse::Exposed,
    Curse::Tax,
];

impl Curse {
    pub fn text(self) -> String {
        match self {
            Curse::Weak(virtue) => format!("{} heroes have x0.5 Fury", virtue.name()),
            Curse::Exposed => "Your back row takes +50% damage".to_string(),
            Curse::Tax => "Your skills cost +1 mana".to_string(),
        }
    }

    fn apply(self, boons: &mut Boons) {
        match self {
            Curse::Weak(virtue) => boons.weakened = Some(virtue),
            Curse::Exposed => boons.exposed_pct += 50,
            Curse::Tax => boons.skill_tax += 1,
        }
    }
}

/// What skipping a Skirmish gives, like Balatro's tags.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    /// Next shop: the first two rerolls are free.
    Reroll,
    /// Next shop: one more relic offer.
    Relic,
    /// Next shop: the scroll is free.
    Scroll,
    /// Gold at once.
    Purse,
}

pub const TOKENS: [Token; 4] = [Token::Reroll, Token::Relic, Token::Scroll, Token::Purse];
const PURSE_GOLD: i32 = 6;

impl Token {
    pub fn text(self) -> &'static str {
        match self {
            Token::Reroll => "Next shop: 2 free rerolls",
            Token::Relic => "Next shop: one more relic offer",
            Token::Scroll => "Next shop: the scroll is free",
            Token::Purse => "+6 gold now",
        }
    }
}

/// A shop item that changes one hero for the rest of the run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scroll {
    /// The hero takes this virtue.
    Virtue(Virtue),
    /// The hero also counts toward this family's synergy.
    Family(Family),
    /// Melee becomes ranged, ranged becomes melee.
    Reach,
}

impl Scroll {
    pub fn name(self) -> String {
        match self {
            Scroll::Virtue(virtue) => format!("Scroll of {}", virtue.name()),
            Scroll::Family(family) => format!("Scroll of the {}", family.name()),
            Scroll::Reach => "Scroll of Reach".to_string(),
        }
    }

    pub fn text(self) -> String {
        match self {
            Scroll::Virtue(virtue) => format!("A hero becomes {}", virtue.name()),
            Scroll::Family(family) => format!("A hero also counts as {}", family.name()),
            Scroll::Reach => "A hero swaps melee and ranged".to_string(),
        }
    }

    /// Every scroll the shop can offer.
    fn all() -> Vec<Scroll> {
        let virtues = [Virtue::Valor, Virtue::Cunning, Virtue::Faith].map(Scroll::Virtue);
        let families = FAMILIES
            .into_iter()
            .filter(|&family| family != Family::Shadow)
            .map(Scroll::Family);
        virtues
            .into_iter()
            .chain(families)
            .chain([Scroll::Reach])
            .collect()
    }
}

/// A place on the map. The enemy lineup is known before you choose it.
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub level: u8,
    pub enemies: [Option<HeroId>; SLOTS],
    /// A Champion's curse.
    pub curse: Option<Curse>,
}

#[derive(Clone, Debug)]
pub enum Stage {
    Draft {
        offers: Vec<HeroId>,
        picks_left: usize,
    },
    Map {
        options: Vec<Node>,
        /// At a Skirmish: the token for skipping it.
        skip: Option<Token>,
    },
    /// Arrange the party against a known enemy lineup.
    Formation {
        node: Node,
    },
    Battle {
        node: Node,
        battle: Box<Battle>,
    },
    /// After a won fight. Bought offers become `None`.
    Shop {
        heroes: Vec<Option<HeroId>>,
        relics: Vec<Option<Relic>>,
        reroll_price: i32,
        /// Rerolls left that cost nothing, from a token.
        free_rerolls: i32,
        /// Bought or used becomes `None`.
        scroll: Option<Scroll>,
        scroll_price: i32,
        /// What the last fight paid, for the shop's header.
        earned: Income,
    },
    Shrine,
    Won,
    Lost,
}

#[derive(Clone, Debug)]
pub struct Run {
    rng: Rng,
    pub tuning: Tuning,
    /// One level for the whole party: no per-hero grind, and recruits join at full strength.
    pub level: u8,
    /// Positions 0-3 are the battle slots; 4 and 5 are the bench.
    pub party: [Option<Member>; PARTY_SIZE],
    /// Map steps completed.
    pub step: usize,
    pub stage: Stage,
    pub gold: i32,
    /// Held relics, in order; at most `RELIC_SLOTS`.
    pub relics: Vec<Relic>,
    /// Fights won since taking the Grail Knight's Vow.
    pub vow_wins: i32,
    /// Each region's Champion curse, decided when the run starts. The last is Morgana's.
    pub curses: [Curse; REGIONS],
    /// Tokens waiting for the next shop.
    pub tokens: Vec<Token>,
}

/// The gold a won fight paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income {
    pub reward: i32,
    pub interest: i32,
    pub relics: i32,
}

impl Income {
    pub fn total(self) -> i32 {
        self.reward + self.interest + self.relics
    }
}

/// Share of max HP every hero recovers after a won battle. Fallen heroes get up with this much.
const RECOVERY_PCT: i32 = 40;

impl Run {
    pub fn new(seed: u64, tuning: Tuning) -> Self {
        let mut run = Self {
            rng: Rng::new(seed),
            tuning,
            level: 1,
            party: Default::default(),
            step: 0,
            stage: Stage::Lost,
            gold: START_GOLD,
            relics: Vec::new(),
            vow_wins: 0,
            curses: [Curse::Tax; REGIONS],
            tokens: Vec::new(),
        };
        let mut curses = CURSES;
        run.rng.shuffle(&mut curses);
        run.curses.copy_from_slice(&curses[..REGIONS]);
        run.stage = Stage::Draft {
            offers: run.offers(),
            picks_left: DRAFT_PICKS,
        };
        run
    }

    /// Party level for a boss trial: about where a careful player reaches the boss.
    pub const TRIAL_LEVEL: u8 = 9;

    /// The region the party is in, from 0.
    pub fn region(&self) -> usize {
        (self.step / STOPS).min(REGIONS - 1)
    }

    /// A run that starts at the boss with six random heroes, for testing the boss on its own.
    pub fn boss_trial(seed: u64, tuning: Tuning) -> Self {
        let mut run = Run::new(seed, tuning);
        let mut pool: Vec<HeroId> = recruitable().collect();
        run.rng.shuffle(&mut pool);
        run.level = Self::TRIAL_LEVEL;
        for &hero in &pool[..PARTY_SIZE] {
            run.join(hero);
        }
        run.line_up();
        run.step = STEPS - 1;
        run.enter_map();
        run
    }

    pub fn max_hp(&self, member: &Member) -> i32 {
        scaled(HEROES[member.hero].hp, self.level, &self.tuning)
    }

    pub fn atk(&self, member: &Member) -> i32 {
        scaled(HEROES[member.hero].atk, self.level, &self.tuning)
    }

    /// Three heroes the party does not have yet.
    fn offers(&mut self) -> Vec<HeroId> {
        let mut pool: Vec<HeroId> = recruitable()
            .filter(|&id| !self.party.iter().flatten().any(|m| m.hero == id))
            .collect();
        self.rng.shuffle(&mut pool);
        pool.truncate(3);
        pool
    }

    /// Draft stage: take one of the offered heroes.
    pub fn draft(&mut self, pick: usize) {
        let Stage::Draft { offers, picks_left } = &self.stage else {
            return;
        };
        let Some(&hero) = offers.get(pick) else {
            return;
        };
        let picks_left = picks_left - 1;
        self.join(hero);
        if picks_left == 0 {
            self.line_up();
            self.enter_map();
        } else {
            self.stage = Stage::Draft {
                offers: self.offers(),
                picks_left,
            };
        }
    }

    /// Adds a hero in the first free position, or in place of the last bench hero when full.
    fn join(&mut self, hero: HeroId) {
        let position = self
            .party
            .iter()
            .position(Option::is_none)
            .unwrap_or(PARTY_SIZE - 1);
        let mut member = Member::new(hero);
        member.hp = self.max_hp(&member);
        self.party[position] = Some(member);
    }

    /// The hero a new recruit would replace, when the party is full.
    pub fn recruit_replaces(&self) -> Option<&Member> {
        if self.party.iter().all(Option::is_some) {
            self.party[PARTY_SIZE - 1].as_ref()
        } else {
            None
        }
    }

    fn enter_map(&mut self) {
        let mut skip = None;
        let options = match self.step % STOPS {
            0 => {
                skip = Some(TOKENS[self.rng.below(TOKENS.len())]);
                vec![self.node(NodeKind::Skirmish)]
            }
            1 => {
                // Two different kinds, so the choice is never between two of the same thing.
                let mut kinds = [NodeKind::Battle, NodeKind::Elite, NodeKind::Shrine];
                self.rng.shuffle(&mut kinds);
                vec![self.node(kinds[0]), self.node(kinds[1])]
            }
            _ if self.step + 1 == STEPS => vec![self.node(NodeKind::Boss)],
            _ => vec![self.node(NodeKind::Champion)],
        };
        self.stage = Stage::Map { options, skip };
    }

    /// Enemy level at a node: about one below the party's level if it fought every fight so far,
    /// which is 1 + `step`. Elites and Champions are tougher.
    fn enemy_level(&self, kind: NodeKind) -> u8 {
        let par = self.step as u8 + 1;
        match kind {
            NodeKind::Skirmish | NodeKind::Battle | NodeKind::Shrine => par.saturating_sub(2),
            NodeKind::Elite => par,
            NodeKind::Champion => par.saturating_sub(2),
            NodeKind::Boss => par - 1,
        }
    }

    fn node(&mut self, kind: NodeKind) -> Node {
        let mut pool: Vec<HeroId> = recruitable().collect();
        self.rng.shuffle(&mut pool);
        // Two heroes of one family plus others, so the lineup fields a synergy.
        let kin = |count: usize| {
            let family = HEROES[pool[0]].family;
            let (mut kin, others): (Vec<HeroId>, Vec<HeroId>) =
                pool.iter().partition(|&&id| HEROES[id].family == family);
            kin.truncate(2);
            kin.extend(&others[..count - 2]);
            kin
        };
        let level = self.enemy_level(kind);
        let curse =
            matches!(kind, NodeKind::Champion | NodeKind::Boss).then(|| self.curses[self.region()]);
        let enemies = match kind {
            NodeKind::Shrine => [None; SLOTS],
            // The opening fight is three enemies, to ease the player in.
            NodeKind::Skirmish if self.step == 0 => front_melee(&pool[..3]),
            NodeKind::Skirmish | NodeKind::Battle => front_melee(&pool[..4]),
            NodeKind::Elite => front_melee(&kin(4)),
            NodeKind::Champion => {
                let mut lineup = vec![BLACK_KNIGHT];
                lineup.extend(kin(3));
                front_melee(&lineup)
            }
            NodeKind::Boss => [
                Some(BLACK_KNIGHT),
                Some(REVENANT),
                Some(MORGANA),
                Some(REVENANT),
            ],
        };
        Node {
            kind,
            level,
            enemies,
            curse,
        }
    }

    /// The token for skipping the Skirmish on offer, if one is.
    pub fn skip_token(&self) -> Option<Token> {
        match &self.stage {
            Stage::Map { skip, .. } => *skip,
            _ => None,
        }
    }

    /// Map stage: skip the Skirmish. The party still gains its level and takes a token, but gets
    /// no gold and no shop.
    pub fn skip(&mut self) {
        let Some(token) = self.skip_token() else {
            return;
        };
        self.level_up(1);
        if token == Token::Purse {
            self.gold += PURSE_GOLD;
        } else {
            self.tokens.push(token);
        }
        self.advance();
    }

    /// Map stage: go to one of the offered nodes.
    pub fn choose(&mut self, option: usize) {
        let Stage::Map { options, .. } = &self.stage else {
            return;
        };
        let Some(node) = options.get(option).cloned() else {
            return;
        };
        self.stage = match node.kind {
            NodeKind::Shrine => Stage::Shrine,
            _ => Stage::Formation { node },
        };
    }

    /// Formation stage: two party positions trade places.
    pub fn arrange(&mut self, a: usize, b: usize) {
        if matches!(self.stage, Stage::Formation { .. }) && a < PARTY_SIZE && b < PARTY_SIZE {
            self.party.swap(a, b);
        }
    }

    /// Fields the four healthiest heroes, melee in front. Used by simulations and offered to the
    /// player as a starting point.
    pub fn auto_arrange(&mut self) {
        if matches!(self.stage, Stage::Formation { .. }) {
            self.line_up();
        }
    }

    fn line_up(&mut self) {
        let mut members: Vec<Member> = self.party.iter_mut().filter_map(Option::take).collect();
        members.sort_by_key(|member| -(member.hp * 100 / self.max_hp(member)));
        let bench = members.split_off(members.len().min(SLOTS));
        members.sort_by_key(|member| member.reach == Reach::Ranged);
        for (slot, member) in members.into_iter().enumerate() {
            self.party[slot] = Some(member);
        }
        for (position, member) in bench.into_iter().enumerate() {
            self.party[SLOTS + position] = Some(member);
        }
    }

    /// Whether the fielded heroes can start the fight.
    pub fn can_fight(&self) -> bool {
        self.party[..SLOTS].iter().flatten().any(|m| m.hp > 0)
    }

    /// Formation stage: start the battle.
    pub fn fight(&mut self) {
        if !self.can_fight() {
            return;
        }
        let Some(battle) = self.preview() else {
            return;
        };
        let Stage::Formation { node } = &self.stage else {
            return;
        };
        let node = node.clone();
        self.stage = Stage::Battle {
            node,
            battle: Box::new(battle),
        };
    }

    /// Formation stage: the battle that Fight would start with the party as it stands now.
    pub fn preview(&self) -> Option<Battle> {
        let Stage::Formation { node } = &self.stage else {
            return None;
        };
        let player = std::array::from_fn(|slot| {
            let member = self.party[slot].as_ref()?;
            let mut unit = Unit::new(member.hero, self.level, &self.tuning);
            unit.hp = member.hp;
            unit.virtue = member.virtue;
            unit.reach = member.reach;
            unit.extra_family = member.extra_family;
            Some(unit)
        });
        let enemy = node
            .enemies
            .map(|hero| Some(Unit::new(hero?, node.level, &self.tuning)));
        let round_table = self.party[..SLOTS]
            .iter()
            .flatten()
            .filter(|member| member.counts_as(Family::RoundTable))
            .count() as i32;
        let mut boons = relics::boons(&self.relics, round_table, self.vow_wins);
        if let Some(curse) = node.curse {
            curse.apply(&mut boons);
        }
        Some(Battle::with_boons(
            player,
            enemy,
            self.tuning.clone(),
            boons,
        ))
    }

    pub fn battle(&self) -> Option<&Battle> {
        match &self.stage {
            Stage::Battle { battle, .. } => Some(battle),
            _ => None,
        }
    }

    pub fn battle_mut(&mut self) -> Option<&mut Battle> {
        match &mut self.stage {
            Stage::Battle { battle, .. } => Some(battle),
            _ => None,
        }
    }

    /// Battle stage: once the battle has an outcome, move on to the reward or the end of the run.
    pub fn conclude(&mut self) {
        let Stage::Battle { node, battle } = &self.stage else {
            return;
        };
        let Some(winner) = battle.outcome else {
            return;
        };
        if winner == Side::Enemy {
            self.stage = Stage::Lost;
            return;
        }
        let kind = node.kind;
        let nobody_fell = (0..SLOTS)
            .filter_map(|slot| battle.find(slot))
            .all(|unit| unit.alive());
        // A unit's id is the slot it started in, which is its party position.
        let survivors: Vec<i32> = (0..SLOTS)
            .map(|slot| battle.find(slot).map_or(0, |unit| unit.hp))
            .collect();
        for (slot, hp) in survivors.into_iter().enumerate() {
            if let Some(member) = &mut self.party[slot] {
                member.hp = hp;
            }
        }
        for position in 0..PARTY_SIZE {
            let Some(member) = &self.party[position] else {
                continue;
            };
            let max_hp = self.max_hp(member);
            let hp = (member.hp + max_hp * RECOVERY_PCT / 100).min(max_hp);
            self.party[position].as_mut().unwrap().hp = hp;
        }
        if nobody_fell {
            let cauldrons = relics::count(&self.relics, Relic::Cauldron);
            self.heal_party(30 * cauldrons);
        }
        if self.relics.contains(&Relic::GrailVow) {
            self.vow_wins += 1;
        }
        if kind == NodeKind::Boss {
            self.stage = Stage::Won;
            return;
        }
        self.level_up(kind.levels_gained());
        let earned = Income {
            reward: kind.gold(),
            interest: (self.gold / INTEREST_STEP).min(INTEREST_CAP),
            relics: 2 * relics::count(&self.relics, Relic::Hamper),
        };
        self.gold += earned.total();
        let tokens = std::mem::take(&mut self.tokens);
        let used = |token| tokens.contains(&token);
        self.stage = Stage::Shop {
            heroes: Vec::new(),
            relics: Vec::new(),
            reroll_price: REROLL_PRICE,
            free_rerolls: if used(Token::Reroll) { 2 } else { 0 },
            scroll: None,
            scroll_price: if used(Token::Scroll) { 0 } else { SCROLL_PRICE },
            earned,
        };
        self.stock_shop(if used(Token::Relic) { 3 } else { 2 });
    }

    /// Fills the shop with two heroes the party lacks, relics it does not hold, and a scroll.
    fn stock_shop(&mut self, relic_offers: usize) {
        let mut heroes = self.offers();
        heroes.truncate(2);
        let mut pool: Vec<Relic> = RELICS
            .into_iter()
            .filter(|relic| !self.relics.contains(relic))
            .collect();
        self.rng.shuffle(&mut pool);
        pool.truncate(relic_offers);
        let scrolls = Scroll::all();
        let new_scroll = scrolls[self.rng.below(scrolls.len())];
        if let Stage::Shop {
            heroes: shop_heroes,
            relics: shop_relics,
            scroll,
            ..
        } = &mut self.stage
        {
            *shop_heroes = heroes.into_iter().map(Some).collect();
            *shop_relics = pool.into_iter().map(Some).collect();
            *scroll = Some(new_scroll);
        }
    }

    /// Shop: why the scroll cannot be used on the hero at party `position`, if it cannot.
    pub fn scroll_blocked(&self, position: usize) -> Option<&'static str> {
        let Stage::Shop {
            scroll,
            scroll_price,
            ..
        } = &self.stage
        else {
            return Some("not in a shop");
        };
        let Some(scroll) = scroll else {
            return Some("sold");
        };
        let Some(Some(member)) = self.party.get(position) else {
            return Some("no hero there");
        };
        if self.gold < *scroll_price {
            return Some("not enough gold");
        }
        match *scroll {
            Scroll::Virtue(virtue) if member.virtue == virtue => Some("already that virtue"),
            Scroll::Family(family) if member.counts_as(family) => Some("already that family"),
            _ => None,
        }
    }

    /// Shop: buys the scroll and uses it on the hero at party `position`.
    pub fn buy_scroll(&mut self, position: usize) {
        if self.scroll_blocked(position).is_some() {
            return;
        }
        let Stage::Shop {
            scroll,
            scroll_price,
            ..
        } = &mut self.stage
        else {
            return;
        };
        let scroll = scroll.take().expect("checked above");
        self.gold -= *scroll_price;
        let member = self.party[position].as_mut().expect("checked above");
        match scroll {
            Scroll::Virtue(virtue) => member.virtue = virtue,
            Scroll::Family(family) => member.extra_family = Some(family),
            Scroll::Reach => {
                member.reach = match member.reach {
                    Reach::Melee => Reach::Ranged,
                    Reach::Ranged => Reach::Melee,
                }
            }
        }
    }

    /// Shop: why the hero offer at `index` cannot be bought, if it cannot.
    pub fn hero_blocked(&self, index: usize) -> Option<&'static str> {
        let Stage::Shop { heroes, .. } = &self.stage else {
            return Some("not in a shop");
        };
        match heroes.get(index) {
            Some(Some(_)) if self.gold < HERO_PRICE => Some("not enough gold"),
            Some(Some(_)) => None,
            _ => Some("sold"),
        }
    }

    /// Shop: why the relic offer at `index` cannot be bought, if it cannot.
    pub fn relic_blocked(&self, index: usize) -> Option<&'static str> {
        let Stage::Shop { relics, .. } = &self.stage else {
            return Some("not in a shop");
        };
        match relics.get(index) {
            Some(Some(relic)) if self.gold < relic.price() => Some("not enough gold"),
            Some(Some(_)) if self.relics.len() >= RELIC_SLOTS => Some("relic slots full: sell one"),
            Some(Some(_)) => None,
            _ => Some("sold"),
        }
    }

    pub fn buy_hero(&mut self, index: usize) {
        if self.hero_blocked(index).is_some() {
            return;
        }
        let Stage::Shop { heroes, .. } = &mut self.stage else {
            return;
        };
        let hero = heroes[index].take().expect("checked above");
        self.gold -= HERO_PRICE;
        self.join(hero);
    }

    pub fn buy_relic(&mut self, index: usize) {
        if self.relic_blocked(index).is_some() {
            return;
        }
        let Stage::Shop { relics, .. } = &mut self.stage else {
            return;
        };
        let relic = relics[index].take().expect("checked above");
        self.gold -= relic.price();
        if relic == Relic::GrailVow {
            self.vow_wins = 0;
        }
        self.relics.push(relic);
    }

    /// Sells a held relic for half its price. Allowed in the shop only.
    pub fn sell_relic(&mut self, index: usize) {
        if matches!(self.stage, Stage::Shop { .. }) && index < self.relics.len() {
            let relic = self.relics.remove(index);
            self.gold += relic.sell_price();
        }
    }

    /// Moves a held relic one place to the left, which matters for Merlin's Mirror.
    pub fn move_relic_left(&mut self, index: usize) {
        if (1..self.relics.len()).contains(&index) {
            self.relics.swap(index - 1, index);
        }
    }

    /// Shop: replaces the heroes and relics on offer with new ones. The scroll stays.
    pub fn reroll(&mut self) {
        let Some(price) = self.reroll_price() else {
            return;
        };
        if self.gold < price {
            return;
        }
        let Stage::Shop {
            reroll_price,
            free_rerolls,
            relics,
            scroll,
            ..
        } = &mut self.stage
        else {
            return;
        };
        if *free_rerolls > 0 {
            *free_rerolls -= 1;
        } else {
            self.gold -= price;
            *reroll_price += 1;
        }
        let relic_offers = relics.len();
        let kept = *scroll;
        self.stock_shop(relic_offers);
        if let Stage::Shop { scroll, .. } = &mut self.stage {
            *scroll = kept;
        }
    }

    pub fn reroll_price(&self) -> Option<i32> {
        match &self.stage {
            Stage::Shop { free_rerolls, .. } if *free_rerolls > 0 => Some(0),
            Stage::Shop { reroll_price, .. } => Some(*reroll_price),
            _ => None,
        }
    }

    pub fn leave_shop(&mut self) {
        if matches!(self.stage, Stage::Shop { .. }) {
            self.advance();
        }
    }

    /// Heals every hero by `pct` of max HP.
    fn heal_party(&mut self, pct: i32) {
        if pct <= 0 {
            return;
        }
        for position in 0..PARTY_SIZE {
            if let Some(member) = &self.party[position] {
                let max_hp = self.max_hp(member);
                let hp = (member.hp + max_hp * pct / 100).min(max_hp);
                self.party[position].as_mut().unwrap().hp = hp;
            }
        }
    }

    /// Shrine stage: heal everyone to full, or train for a level.
    pub fn shrine(&mut self, rest: bool) {
        if !matches!(self.stage, Stage::Shrine) {
            return;
        }
        if rest {
            self.heal_party(100);
        } else {
            self.level_up(1);
        }
        self.advance();
    }

    /// Raises the party level. Heroes keep the HP they were missing.
    fn level_up(&mut self, levels: u8) {
        let before: Vec<i32> = self.max_hps();
        self.level += levels;
        let after = self.max_hps();
        for (position, member) in self.party.iter_mut().enumerate() {
            if let Some(member) = member {
                member.hp += after[position] - before[position];
            }
        }
    }

    fn max_hps(&self) -> Vec<i32> {
        self.party
            .iter()
            .map(|member| member.as_ref().map_or(0, |member| self.max_hp(member)))
            .collect()
    }

    fn advance(&mut self) {
        self.step += 1;
        self.enter_map();
    }
}

/// Places heroes in slots with melee heroes first, so they fill the front row.
pub fn front_melee(heroes: &[HeroId]) -> [Option<HeroId>; SLOTS] {
    let mut ordered = heroes.to_vec();
    ordered.sort_by_key(|&id| HEROES[id].reach == Reach::Ranged);
    std::array::from_fn(|slot| ordered.get(slot).copied())
}
