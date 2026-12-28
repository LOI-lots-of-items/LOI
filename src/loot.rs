//! What mobs drop when killed and blocks when broken, what piglins barter, what is fished, and what
//! chests and suspicious sand hold: read from the loot tables, which only the server has. The
//! server boils each table down to its possible drops (`read`) and sends them to the players
//! (`server`); the client shows them, one tab per kind (`Origin`).
//!
//! A loot table is a small program, not a list. Reading it keeps what a player wants to know (how
//! many and how often, at each level of Looting or Fortune, and what it takes), and names what it
//! cannot sum up `Need::Other` rather than leaving it out. Both ways of writing tables are read:
//! `condition` and `modifier` with a `type` (Minecraft 26.3), `conditions` and `functions` before.

use std::collections::{BTreeMap, HashSet};

use mod_api::PayloadCodec;
use mod_api::serde_json::Value;

/// Tables that refer to other tables stop here.
const DEPTH: usize = 8;
/// Without the enchantment, then its levels I to III.
pub const LEVELS: usize = 4;
/// Properties that only tell the two halves of a block apart, or how it is placed.
const PLACEMENT: &[&str] = &["half", "part", "shape", "type", "facing", "face", "axis", "hinge", "waterlogged"];

/// Where loot comes from: each has its tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PayloadCodec)]
pub enum Origin {
    Mob,
    Block,
    /// Gold thrown to a piglin.
    Barter,
    Fishing,
    /// The chests of a structure, or a vault.
    Chest,
    /// Suspicious sand or gravel, brushed.
    Dig,
}

impl Origin {
    pub const ALL: [Origin; 6] =
        [Origin::Mob, Origin::Block, Origin::Barter, Origin::Fishing, Origin::Chest, Origin::Dig];

    /// The recipe type of its tab.
    pub fn kind(self) -> &'static str {
        match self {
            Origin::Mob => "loi:mob_loot",
            Origin::Block => "loi:block_drops",
            Origin::Barter => "loi:bartering",
            Origin::Fishing => "loi:fishing",
            Origin::Chest => "loi:chest_loot",
            Origin::Dig => "loi:archaeology",
        }
    }

    /// The origin of a table, and what it is about: `minecraft:entities/zombie` is the mob
    /// `minecraft:zombie`, `minecraft:chests/village/village_mason` the chest
    /// `minecraft:village/village_mason`.
    fn of(table: &str) -> Option<(Origin, String)> {
        let (namespace, path) = table.split_once(':')?;
        match path {
            "gameplay/piglin_bartering" => return Some((Origin::Barter, "minecraft:piglin".to_owned())),
            "gameplay/fishing" => return Some((Origin::Fishing, format!("{namespace}:fishing"))),
            _ => {}
        }
        let (folder, name) = path.split_once('/')?;
        let origin = match folder {
            "entities" => Origin::Mob,
            "blocks" => Origin::Block,
            "chests" => Origin::Chest,
            "archaeology" => Origin::Dig,
            _ => return None,
        };
        Some((origin, format!("{namespace}:{name}")))
    }
}

/// What a drop takes, besides killing the mob or breaking the block.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
pub enum Need {
    /// A player's kill.
    Player,
    SilkTouch,
    Shears,
    ShearsOrSilkTouch,
    /// Another tool: a pickaxe for all the shards of an amethyst cluster.
    Tool,
    /// The mob is a baby.
    Baby,
    /// The killer: an entity type, or a tag of them (`#minecraft:skeletons`).
    KilledBy(String),
    /// What the mob rides.
    Riding(String),
    /// The mob was holding the item.
    Holding,
    /// A property of the block or of the mob, and its value: `age` `7`, `size` `2+`.
    State(String, String),
    /// Something else.
    Other,
}

/// The enchantment that gives more of a drop, or gives it more often.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PayloadCodec)]
pub enum Bonus {
    Looting,
    Fortune,
}

/// How many of a drop, and how often, at a level of its enchantment.
#[derive(Clone, Copy, Debug, PartialEq, PayloadCodec)]
pub struct Odds {
    pub min: u16,
    pub max: u16,
    /// From 0 to 1; 0 when this level never gives it.
    pub chance: f32,
}

/// A possible drop.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
pub struct Loot {
    /// One of these items: ids, or tags (`#minecraft:creeper_drop_music_discs`).
    pub items: Vec<String>,
    /// Without the enchantment, then at its levels I to III; only the first without a `bonus`.
    pub odds: Vec<Odds>,
    pub bonus: Option<Bonus>,
    pub needs: Vec<Need>,
    /// It comes out cooked when the mob burns.
    pub cooked: bool,
}

/// A mob, a block, a chest… and what it gives.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
pub struct Source {
    pub origin: Origin,
    /// `minecraft:zombie`, `minecraft:diamond_ore`, `minecraft:ancient_city`.
    pub id: String,
    pub drops: Vec<Loot>,
}

/// Every source whose table says something: blocks that merely drop themselves are left out.
/// `tables` holds all the loot tables by id (`minecraft:entities/zombie`).
pub fn read(tables: &BTreeMap<String, Value>) -> Vec<Source> {
    // `entities/sheep/white` is a part of the sheep's table, `chests/trial_chambers/reward_rare` of
    // the vault's.
    let mut parts = HashSet::new();
    tables.values().for_each(|table| referred(table, &mut parts));
    let mut out = Vec::new();
    for (table_id, table) in tables {
        let Some((origin, id)) = Origin::of(table_id).filter(|_| !parts.contains(table_id.as_str())) else { continue };
        // A chest is drawn from ten times or more: the size of a stack says more than what they
        // would add up to at best.
        let adds_up = matches!(origin, Origin::Mob | Origin::Block);
        let mut reader = Reader { tables, adds_up, pool: 0, found: Vec::new() };
        reader.table(table, &Branch::default(), 0);
        let mut drops = merge(reader.found, adds_up);
        if origin == Origin::Mob {
            drops.extend(coded(&id, &drops));
        }
        match origin {
            // What takes nothing comes first.
            Origin::Mob | Origin::Block => drops.sort_by_key(|drop| !drop.needs.is_empty()),
            // Long lists: the most likely first.
            _ => drops.sort_by(|a, b| b.odds[0].chance.total_cmp(&a.odds[0].chance)),
        }
        if !drops.is_empty() && (origin != Origin::Block || !only_itself(&id, &drops)) {
            out.push(Source { origin, id, drops });
        }
    }
    out
}

/// The tables that a table draws from.
fn referred<'a>(node: &'a Value, out: &mut HashSet<&'a str>) {
    match node {
        Value::Array(values) => values.iter().for_each(|value| referred(value, out)),
        Value::Object(fields) => {
            if kind(node) == "loot_table"
                && let Some(id) = fields.get("value").or(fields.get("name")).and_then(Value::as_str)
            {
                out.insert(id);
            }
            for key in ["pools", "entries", "children", "value"] {
                fields.get(key).into_iter().for_each(|value| referred(value, out));
            }
        }
        _ => {}
    }
}

/// The block always drops itself, whatever the tool: nothing to show.
pub fn only_itself(item: &str, drops: &[Loot]) -> bool {
    drops.iter().all(|d| d.items == [item] && d.odds[0].chance >= 1.0 && d.needs.iter().all(is_state))
}

/// The drops the game's code adds, which no table holds: the Wither's star, and what a drowned
/// spawns holding.
fn coded(mob: &str, known: &[Loot]) -> Vec<Loot> {
    let one = |item: &str, chances: &[f32], needs: Vec<Need>| Loot {
        items: vec![item.to_owned()],
        odds: chances.iter().map(|&chance| Odds { min: 1, max: 1, chance }).collect(),
        bonus: (chances.len() > 1).then_some(Bonus::Looting),
        needs,
        cooked: false,
    };
    let coded = match mob {
        "minecraft:wither" => vec![one("minecraft:nether_star", &[1.0], Vec::new())],
        "minecraft:drowned" => vec![
            one("minecraft:nautilus_shell", &[1.0], vec![Need::Holding]),
            // 8.5%, and one more per level.
            one("minecraft:trident", &[0.085, 0.095, 0.105, 0.115], vec![Need::Holding, Need::Player]),
        ],
        _ => Vec::new(),
    };
    coded.into_iter().filter(|drop| !known.iter().any(|k| k.items == drop.items)).collect()
}

/// A number per enchantment level.
type PerLevel = [f64; LEVELS];

fn per_level(value: impl Fn(f64) -> f64) -> PerLevel {
    std::array::from_fn(|level| value(level as f64))
}

/// What the conditions met on the way to a drop say.
#[derive(Clone)]
struct Branch<'a> {
    chance: PerLevel,
    bonus: Option<Bonus>,
    needs: Vec<Need>,
    /// The states that lead to an earlier alternative instead.
    not: Vec<Need>,
    /// What must not be: the usual case, which is not shown.
    without: Vec<Need>,
    /// A condition that is not shown may fail it.
    unsure: bool,
    /// How many times its pool is drawn.
    rolls: (f64, f64),
    /// The pools and tables around the drop, the innermost first: their modifiers apply to it.
    around: Vec<&'a Value>,
}

impl Default for Branch<'_> {
    fn default() -> Self {
        Self {
            chance: [1.0; LEVELS],
            bonus: None,
            needs: Vec::new(),
            not: Vec::new(),
            without: Vec::new(),
            unsure: false,
            rolls: (1.0, 1.0),
            around: Vec::new(),
        }
    }
}

impl Branch<'_> {
    /// Adds the conditions of a pool or of an entry.
    fn conditions(&mut self, node: &Value) {
        for condition in conditions(node) {
            self.condition(condition);
        }
    }

    fn odds(&mut self, factor: PerLevel) {
        self.chance.iter_mut().zip(factor).for_each(|(chance, factor)| *chance *= factor);
    }

    fn condition(&mut self, condition: &Value) {
        if let Value::String(predicate) = condition {
            return self.tool(predicate);
        }
        match kind(condition) {
            "survives_explosion" => {}
            "inverted" => {
                let mut opposite = Branch::default();
                list(condition.get("term")).into_iter().for_each(|term| opposite.condition(term));
                self.without.extend(opposite.needs);
                self.unsure = true;
            }
            "location_check" => self.unsure = true,
            "all_of" => list(condition.get("terms")).into_iter().for_each(|term| self.condition(term)),
            "any_of" | "alternative" => self.any(&list(condition.get("terms"))),
            "killed_by_player" => self.need(Need::Player),
            "random_chance" => self.odds([number(condition.get("chance")); LEVELS]),
            "random_chance_with_enchanted_bonus" => {
                let bare = number(condition.get("unenchanted_chance"));
                let enchanted = condition.get("enchanted_chance");
                self.odds(per_level(|level| if level < 1.0 { bare } else { leveled(enchanted, level, bare) }));
                self.bonus = Some(Bonus::Looting);
            }
            "random_chance_with_looting" => {
                let bare = number(condition.get("chance"));
                let more = condition.get("looting_multiplier").and_then(Value::as_f64).unwrap_or(0.0);
                self.odds(per_level(|level| bare + level * more));
                self.bonus = Some(Bonus::Looting);
            }
            "table_bonus" => {
                let chances = list(condition.get("chances"));
                let at = |level: f64| number(chances.get(level as usize).or(chances.last()).copied());
                self.odds(per_level(at));
                self.bonus = Some(Bonus::Fortune);
            }
            "match_block" | "block_state_property" => {
                self.states(condition.get("state").or(condition.get("properties")));
            }
            "match_tool" => self.tool(&condition.to_string()),
            "reference" => self.tool(condition.get("name").and_then(Value::as_str).unwrap_or_default()),
            "entity_properties" => {
                let itself = condition.get("entity").and_then(Value::as_str) == Some("this");
                self.entity(condition.get("predicate"), itself);
            }
            "damage_source_properties" => {
                match condition.get("predicate").and_then(|p| p.get("source_entity").or(p.get("direct_entity"))) {
                    Some(killer) => self.entity(Some(killer), false),
                    None => self.need(Need::Other),
                }
            }
            _ => self.need(Need::Other),
        }
    }

    fn need(&mut self, need: Need) {
        if !self.needs.contains(&need) {
            self.needs.push(need);
        }
    }

    /// Any of these conditions is enough.
    fn any(&mut self, terms: &[&Value]) {
        let each: Vec<Vec<Need>> = terms
            .iter()
            .map(|term| {
                let mut own = Branch::default();
                own.condition(term);
                own.needs
            })
            .collect();
        let has = |need: &Need| each.iter().any(|needs| needs.contains(need));
        if has(&Need::Shears) && has(&Need::SilkTouch) {
            self.need(Need::ShearsOrSilkTouch);
        } else if let Some((first, others)) = each.split_first()
            && others.iter().all(|needs| needs == first)
        {
            first.iter().cloned().for_each(|need| self.need(need));
        } else {
            self.need(Need::Other);
        }
    }

    /// A condition on the tool: a predicate's id (`minecraft:tool/can_silk_touch`) or its text.
    fn tool(&mut self, text: &str) {
        self.need(match (text.contains("shear"), text.contains("silk_touch")) {
            (true, true) => Need::ShearsOrSilkTouch,
            (true, false) => Need::Shears,
            (false, true) => Need::SilkTouch,
            (false, false) => Need::Tool,
        });
    }

    fn states(&mut self, properties: Option<&Value>) {
        for (key, value) in fields(properties) {
            let key = key.rsplit('/').next().unwrap_or(key);
            if !PLACEMENT.contains(&key) && value != &Value::Bool(false) {
                self.need(Need::State(bare(key).to_owned(), text(value)));
            }
        }
    }

    /// A condition on the mob (`itself`) or on its killer.
    fn entity(&mut self, predicate: Option<&Value>, itself: bool) {
        for (key, value) in fields(predicate) {
            match bare(key) {
                "flags" => {
                    for (flag, _) in fields(Some(value)).filter(|(_, on)| on.as_bool() == Some(true)) {
                        self.need(if flag == "is_baby" { Need::Baby } else { Need::Other });
                    }
                }
                "entity_type" | "type" if itself => {}
                "entity_type" | "type" => {
                    self.need(first_id(value).map_or(Need::Other, Need::KilledBy));
                }
                "vehicle" => {
                    let kind = value.get("minecraft:entity_type").or(value.get("entity_type")).or(value.get("type"));
                    self.need(kind.and_then(first_id).map_or(Need::Other, Need::Riding));
                }
                "components" => self.states(Some(value)),
                "type_specific" => self.states(Some(value)),
                key if key.starts_with("type_specific/") => self.states(Some(value)),
                _ => self.need(Need::Other),
            }
        }
    }
}

/// A drop as read, with what it takes to merge it with the others.
struct Found {
    loot: Loot,
    pool: usize,
    not: Vec<Need>,
    unsure: bool,
    /// Its items stand for the values of its states: a wool per color.
    varied: bool,
}

struct Reader<'a> {
    tables: &'a BTreeMap<String, Value>,
    /// The counts of several draws add up.
    adds_up: bool,
    /// The number of the pool being read; those of the tables it draws from are parts of it.
    pool: usize,
    found: Vec<Found>,
}

impl<'a> Reader<'a> {
    fn table(&mut self, table: &'a Value, outer: &Branch<'a>, depth: usize) {
        for pool in list(table.get("pools")) {
            self.pool += usize::from(depth == 0);
            let mut inner = outer.clone();
            inner.conditions(pool);
            inner.around.splice(0..0, [pool, table]);
            let rolls = pool.get("rolls").map_or((1.0, 1.0), range);
            inner.rolls = (inner.rolls.0 * rolls.0, inner.rolls.1 * rolls.1);
            let entries = list(pool.get("entries"));
            // An entry whose own condition fails is not drawn: the others do not share with it.
            let shared: f64 = entries.iter().filter(|e| !is_conditional(e)).map(|e| weight(e)).sum();
            for entry in entries {
                let total = if is_conditional(entry) { shared + weight(entry) } else { shared };
                let mut branch = inner.clone();
                branch.odds([weight(entry) / total.max(f64::MIN_POSITIVE); LEVELS]);
                branch.conditions(entry);
                self.entry(entry, branch, depth);
            }
        }
    }

    /// An entry whose own conditions are already in `branch`.
    fn entry(&mut self, entry: &'a Value, mut branch: Branch<'a>, depth: usize) {
        match kind(entry) {
            "item" => {
                if let Some(id) = entry.get("name").and_then(Value::as_str) {
                    self.drop(vec![id.to_owned()], entry, branch);
                }
            }
            // One item of a tag, or of a list of them.
            "tag" => {
                let tag = entry.get("name").and_then(Value::as_str).map(|tag| format!("#{tag}"));
                let ids = list(entry.get("items")).into_iter().filter_map(Value::as_str).map(str::to_owned);
                let items: Vec<String> = ids.chain(tag).collect();
                if !items.is_empty() {
                    self.drop(items, entry, branch);
                }
            }
            "loot_table" if depth < DEPTH => {
                let table = match entry.get("value").or(entry.get("name")) {
                    Some(Value::String(id)) => self.tables.get(id),
                    inline => inline,
                };
                if let Some(table) = table {
                    branch.around.insert(0, entry);
                    self.table(table, &branch, depth + 1);
                }
            }
            // The first child whose conditions hold: the next ones only get what is left.
            "alternatives" => {
                for child in list(entry.get("children")) {
                    let mut own = Branch::default();
                    own.conditions(child);
                    let mut next = branch.clone();
                    next.conditions(child);
                    self.entry(child, next, depth);
                    if own.needs.is_empty() && !own.unsure {
                        branch.odds(own.chance.map(|chance| 1.0 - chance));
                        // Fortune leaves less gravel as it gives more flint.
                        branch.bonus = branch.bonus.or(own.bonus);
                    }
                    if branch.chance.iter().all(|chance| *chance <= 1e-9) {
                        break;
                    }
                    // Past a child for the usual case, the next ones take the unusual one.
                    if own.needs.is_empty() && own.chance[0] >= 1.0 {
                        std::mem::take(&mut own.without).into_iter().for_each(|need| branch.need(need));
                    }
                    branch.not.extend(own.needs.into_iter().filter(is_state));
                }
            }
            "group" | "sequence" => {
                for child in list(entry.get("children")) {
                    let mut next = branch.clone();
                    next.conditions(child);
                    self.entry(child, next, depth);
                }
            }
            // `empty`, `dynamic` (a shulker box's contents).
            _ => {}
        }
    }

    /// `items`: the drop is one of them.
    fn drop(&mut self, items: Vec<String>, entry: &'a Value, branch: Branch<'a>) {
        let Branch { chance, bonus, needs, not, unsure, rolls, around, .. } = branch;
        let mut count = Count { min: [1.0; LEVELS], max: [1.0; LEVELS], below: None, bonus, cooked: false };
        std::iter::once(entry).chain(around).flat_map(modifiers).for_each(|modifier| count.change(modifier));
        let levels = if count.bonus.is_some() { LEVELS } else { 1 };
        let odds: Vec<Odds> = (0..levels).map(|level| count.odds(level, chance[level], rolls, self.adds_up)).collect();
        if odds.iter().all(|odds| odds.chance <= 0.0) {
            return;
        }
        let loot = Loot { items, odds, bonus: count.bonus, needs, cooked: count.cooked };
        self.found.push(Found { loot, pool: self.pool, not, unsure, varied: false });
    }
}

/// A drop's count at each level, as its modifiers change it.
struct Count {
    min: PerLevel,
    max: PerLevel,
    /// The count before Looting when it can be below zero, and what a level adds to it.
    below: Option<[f64; 4]>,
    bonus: Option<Bonus>,
    cooked: bool,
}

impl Count {
    fn change(&mut self, modifier: &Value) {
        let (min, max) = (&mut self.min, &mut self.max);
        match kind(modifier) {
            "sequence" => {
                let inner = modifier.get("modifiers").or(modifier.get("functions"));
                list(inner).into_iter().for_each(|m| self.change(m));
            }
            "set_count" => {
                let (low, high) = modifier.get("count").map_or((1.0, 1.0), range);
                let add = modifier.get("add").and_then(Value::as_bool) == Some(true);
                // It may or may not apply: a double slab gives two.
                let maybe = is_conditional(modifier);
                for level in 0..LEVELS {
                    let (mut a, mut b) = if add { (min[level] + low, max[level] + high) } else { (low, high) };
                    if maybe {
                        (a, b) = (a.min(min[level]), b.max(max[level]));
                    }
                    (min[level], max[level]) = (a, b);
                }
            }
            "limit_count" => {
                let limit = modifier.get("limit");
                let bound = |key: &str| limit.and_then(|l| l.as_f64().or_else(|| l.get(key).map(|n| range(n).1)));
                let (low, high) = (bound("min").unwrap_or(f64::MIN), bound("max").unwrap_or(f64::MAX));
                min.iter_mut().chain(max).for_each(|n| *n = n.max(low).min(high));
            }
            "apply_bonus" => {
                self.bonus = Some(Bonus::Fortune);
                let formula = modifier.get("formula").and_then(Value::as_str).unwrap_or_default();
                let parameter = |key: &str| {
                    modifier.get("parameters").and_then(|p| p.get(key)).and_then(Value::as_f64).unwrap_or(0.0)
                };
                for (level, max) in max.iter_mut().enumerate() {
                    let level = level as f64;
                    match bare(formula) {
                        // Ores: up to twice as many at level I, four times at level III.
                        "ore_drops" => *max *= level + 1.0,
                        "uniform_bonus_count" => *max += level * parameter("bonusMultiplier"),
                        // Crops: a few tries more, even without Fortune.
                        "binomial_with_bonus_count" => *max += level + parameter("extra"),
                        _ => {}
                    }
                }
            }
            "enchanted_count_increase" | "looting_enchant" => {
                self.bonus = Some(Bonus::Looting);
                let (low, high) = modifier.get("count").map_or((0.0, 1.0), range);
                let limit = modifier.get("limit").and_then(Value::as_f64).filter(|limit| *limit > 0.0);
                if min[0] < 0.0 {
                    self.below = Some([min[0], max[0], low, high]);
                }
                for level in 1..LEVELS {
                    min[level] = (min[level] + low * level as f64).min(limit.unwrap_or(f64::MAX));
                    max[level] = (max[level] + high * level as f64).min(limit.unwrap_or(f64::MAX));
                }
            }
            "furnace_smelt" => self.cooked = true,
            _ => {}
        }
    }

    /// The count and the chance at a level, for a drop drawn `rolls` times.
    fn odds(&self, level: usize, mut chance: f64, rolls: (f64, f64), adds_up: bool) -> Odds {
        let (mut min, mut max) = (self.min[level], self.max[level]);
        // A count that goes below zero is a chance in disguise: -1 to 1 is 1, a third of the time.
        if min < 0.0 {
            chance *= match self.below {
                Some(below) => at_least_one(below, level as f64),
                None => (max / (max - min + 1.0)).max(0.0),
            };
            min = 1.0;
        }
        // Drawn several times: at least once is enough.
        let (least, most) = (rolls.0.round().clamp(0.0, 64.0), rolls.1.round().clamp(1.0, 64.0));
        if chance < 1.0 || least < 1.0 {
            let times: Vec<f64> =
                (least as u32..=most as u32).map(|n| 1.0 - (1.0 - chance.max(0.0)).powi(n as i32)).collect();
            chance = times.iter().sum::<f64>() / times.len().max(1) as f64;
        } else if adds_up {
            min *= least;
        }
        if adds_up {
            max *= most;
        }
        if max < 1.0 {
            chance = 0.0;
        }
        let bounded = |n: f64| n.clamp(0.0, 9999.0) as u16;
        Odds { min: bounded(min), max: bounded(max), chance: chance.clamp(0.0, 1.0) as f32 }
    }
}

/// How often a whole number between `low` and `high`, plus what `level` levels of Looting add
/// (`a` to `b` each, rounded), reaches one.
fn at_least_one([low, high, a, b]: [f64; 4], level: f64) -> f64 {
    let (from, to) = (a * level, b * level);
    let reach = |missing: f64| match to - from {
        spread if spread > 0.0 => ((to - (missing - 0.5)) / spread).clamp(0.0, 1.0),
        _ if from >= missing => 1.0,
        _ => 0.0,
    };
    let counts: Vec<f64> =
        (low as i32..=high as i32).map(|n| if n >= 1 { 1.0 } else { reach(1.0 - n as f64) }).collect();
    counts.iter().sum::<f64>() / counts.len().max(1) as f64
}

fn is_state(need: &Need) -> bool {
    matches!(need, Need::State(..))
}

fn states(needs: &[Need]) -> Vec<&Need> {
    needs.iter().filter(|need| is_state(need)).collect()
}

fn stateless(needs: &[Need]) -> Vec<&Need> {
    needs.iter().filter(|need| !is_state(need)).collect()
}

/// One line per drop: the counts of an item that differ only by the block's state (a crop's age,
/// layers of snow) become one range, and items that differ only by it (a wool per color) one slot.
fn merge(found: Vec<Found>, adds_up: bool) -> Vec<Loot> {
    let mut items: Vec<Found> = Vec::new();
    for next in found {
        match items.iter_mut().find(|known| known.same_item(&next)) {
            Some(known) => known.join(&next, adds_up),
            None => items.push(next),
        }
    }
    let mut out: Vec<Found> = Vec::new();
    for next in items {
        match out.iter_mut().find(|known| known.variant(&next)) {
            Some(known) => {
                known.loot.items.extend(next.loot.items);
                known.varied = true;
            }
            None => out.push(next),
        }
    }
    out.into_iter()
        .map(|mut found| {
            if found.varied {
                found.loot.needs.retain(|need| !is_state(need));
            }
            found.loot
        })
        .collect()
}

impl Found {
    /// The same item, for the same needs.
    fn same_item(&self, other: &Found) -> bool {
        self.loot.items == other.loot.items && stateless(&self.loot.needs) == stateless(&other.loot.needs)
    }

    fn join(&mut self, other: &Found, adds_up: bool) {
        let same_states = states(&self.loot.needs) == states(&other.loot.needs);
        let excludes = |a: &Found, b: &Found| states(&b.loot.needs).into_iter().any(|state| a.not.contains(state));
        // The same property at two values: a berry bush is of one age.
        let apart = states(&self.loot.needs).into_iter().any(|a| {
            states(&other.loot.needs).into_iter().any(|b| match (a, b) {
                (Need::State(key, value), Need::State(other_key, other)) => key == other_key && value != other,
                _ => false,
            })
        });
        // The two halves of tall grass say the same thing, each for the other one.
        let twice = self.unsure && other.unsure && self.loot == other.loot;
        let either = twice || apart || excludes(self, other) || excludes(other, self);
        let one_draw = self.pool == other.pool;

        let (a, b) = (&mut self.loot, &other.loot);
        let levels = a.odds.len().max(b.odds.len());
        a.odds = (0..levels)
            .map(|level| {
                let (x, y) = (at(&a.odds, level), at(&b.odds, level));
                let chance = match (either, one_draw) {
                    (true, _) => x.chance.max(y.chance),
                    // Two entries of a pool: one or the other.
                    (_, true) if same_states => (x.chance + y.chance).min(1.0),
                    (_, true) => x.chance.max(y.chance),
                    (_, false) => 1.0 - (1.0 - x.chance) * (1.0 - y.chance),
                };
                let sure = x.chance >= 1.0 && y.chance >= 1.0;
                let apart = either || one_draw || !adds_up;
                let max = if apart { x.max.max(y.max) } else { x.max.saturating_add(y.max) };
                let both = !apart && same_states && sure;
                let min = if both { x.min.saturating_add(y.min) } else { x.min.min(y.min) };
                Odds { min, max, chance }
            })
            .collect();
        if !same_states {
            a.needs.retain(|need| !is_state(need));
        }
        a.bonus = a.bonus.or(b.bonus);
        a.cooked |= b.cooked;
    }

    /// Another item, given in the same way for another value of the same states.
    fn variant(&self, other: &Found) -> bool {
        let keys = |needs: &[Need]| -> Vec<String> {
            let key = |need: &Need| if let Need::State(key, _) = need { Some(key.clone()) } else { None };
            needs.iter().filter_map(key).collect()
        };
        let (a, b) = (&self.loot, &other.loot);
        a.odds == b.odds
            && states(&a.needs) != states(&b.needs)
            && (a.bonus, a.cooked) == (b.bonus, b.cooked)
            && !states(&a.needs).is_empty()
            && keys(&a.needs) == keys(&b.needs)
            && stateless(&a.needs) == stateless(&b.needs)
    }
}

/// The odds at a level: always the same without an enchantment.
pub fn at(odds: &[Odds], level: usize) -> Odds {
    odds.get(level).or(odds.first()).copied().unwrap_or(Odds { min: 0, max: 0, chance: 0.0 })
}

/// `minecraft:item` → `item`, under the three names the type goes by.
fn kind(node: &Value) -> &str {
    let id = ["type", "condition", "function"].into_iter().find_map(|key| node.get(key)?.as_str());
    bare(id.unwrap_or_default())
}

fn bare(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// A list, or a single value written without one.
fn list(value: Option<&Value>) -> Vec<&Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(values)) => values.iter().collect(),
        Some(value) => vec![value],
    }
}

fn fields(value: Option<&Value>) -> impl Iterator<Item = (&str, &Value)> {
    value.and_then(Value::as_object).into_iter().flatten().map(|(key, value)| (key.as_str(), value))
}

fn conditions(node: &Value) -> Vec<&Value> {
    list(node.get("conditions").or(node.get("condition")))
}

/// Fishing's treasure needs open water, which is how one fishes: its share counts as any other.
fn is_conditional(node: &Value) -> bool {
    conditions(node).iter().any(|condition| !condition.to_string().contains("in_open_water"))
}

fn modifiers(node: &Value) -> Vec<&Value> {
    list(node.get("modifier").or(node.get("functions")))
}

fn weight(entry: &Value) -> f64 {
    entry.get("weight").and_then(Value::as_f64).unwrap_or(1.0)
}

/// A number provider's bounds.
fn range(value: &Value) -> (f64, f64) {
    if let Some(n) = value.as_f64() {
        return (n, n);
    }
    match (value.get("min"), value.get("max")) {
        (Some(min), Some(max)) => (range(min).0, range(max).1),
        _ => match value.get("n") {
            Some(n) => (0.0, range(n).1),
            None => value.get("value").map_or((1.0, 1.0), range),
        },
    }
}

/// A number provider's average; 1 without one.
fn number(value: Option<&Value>) -> f64 {
    let (min, max) = value.map_or((1.0, 1.0), range);
    (min + max) / 2.0
}

/// A value that grows with the level of an enchantment, from level 1.
fn leveled(value: Option<&Value>, level: f64, fallback: f64) -> f64 {
    let Some(value) = value else { return fallback };
    if let Some(n) = value.as_f64() {
        return n;
    }
    match value.get("base").and_then(Value::as_f64) {
        Some(base) => base + (level - 1.0) * value.get("per_level_above_first").and_then(Value::as_f64).unwrap_or(0.0),
        None => fallback,
    }
}

/// An id, or the first of a list of them.
fn first_id(value: &Value) -> Option<String> {
    list(Some(value)).first()?.as_str().map(str::to_owned)
}

/// A property's value, to read: `7`, `warm`, `2+`.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => bare(text).to_owned(),
        Value::Object(bounds) => match (bounds.get("min"), bounds.get("max")) {
            (Some(min), Some(max)) => format!("{}-{}", text(min), text(max)),
            (Some(min), None) => format!("{}+", text(min)),
            (None, Some(max)) => format!("0-{}", text(max)),
            (None, None) => "?".to_owned(),
        },
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use mod_api::serde_json::{self, json};

    use super::*;

    fn one(id: &str, table: Value) -> Vec<Loot> {
        let sources = read(&BTreeMap::from([(id.to_owned(), table)]));
        sources.into_iter().next().map(|source| source.drops).unwrap_or_default()
    }

    /// `rotten_flesh 0-2`, `iron_ingot 1 (0.83%)`.
    fn line(loot: &Loot) -> String {
        let items: Vec<&str> = loot.items.iter().map(|id| bare(id)).collect();
        format!("{} {}", items.join("|"), odds(at(&loot.odds, 0)))
    }

    fn odds(Odds { min, max, chance }: Odds) -> String {
        let count = if min == max { min.to_string() } else { format!("{min}-{max}") };
        if chance < 1.0 { format!("{count} ({:.2}%)", chance * 100.0) } else { count }
    }

    /// Without the enchantment, then at each level: `1, 1-2, 1-3, 1-4`.
    fn levels(loot: &Loot) -> String {
        loot.odds.iter().copied().map(odds).collect::<Vec<_>>().join(", ")
    }

    fn lines(drops: &[Loot]) -> Vec<String> {
        drops.iter().map(line).collect()
    }

    fn looting() -> Value {
        json!({"type": "minecraft:enchanted_count_increase", "enchantment": "minecraft:looting",
            "count": {"type": "minecraft:uniform", "min": 0.0, "max": 1.0}})
    }

    fn uniform(min: i32, max: i32) -> Value {
        json!({"type": "minecraft:set_count", "count": {"type": "minecraft:uniform", "min": min, "max": max}})
    }

    #[test]
    fn a_mob_drops_a_count_and_rarely_one_of_several_items() {
        let drops = one(
            "minecraft:entities/zombie",
            json!({"pools": [
                {"rolls": 1, "entries": [
                    {"type": "minecraft:item", "name": "minecraft:rotten_flesh", "modifier": [uniform(0, 2), looting()]}
                ]},
                {"rolls": 1,
                 "condition": {"type": "minecraft:all_of", "terms": [
                     {"type": "minecraft:killed_by_player"},
                     {"type": "minecraft:random_chance_with_enchanted_bonus", "unenchanted_chance": 0.025,
                      "enchanted_chance": {"type": "minecraft:linear", "base": 0.035, "per_level_above_first": 0.01}}
                 ]},
                 "entries": [
                     {"type": "minecraft:item", "name": "minecraft:iron_ingot"},
                     {"type": "minecraft:item", "name": "minecraft:carrot"},
                     {"type": "minecraft:item", "name": "minecraft:potato",
                      "modifier": {"type": "minecraft:furnace_smelt", "condition": {"type": "minecraft:any_of", "terms": []}}}
                 ]}
            ]}),
        );
        let expected = ["rotten_flesh 0-2", "iron_ingot 1 (0.83%)", "carrot 1 (0.83%)", "potato 1 (0.83%)"];
        assert_eq!(lines(&drops), expected);
        assert_eq!((drops[0].bonus, drops[0].needs.len()), (Some(Bonus::Looting), 0));
        assert_eq!(levels(&drops[0]), "0-2, 0-3, 0-4, 0-5");
        assert_eq!(drops[1].needs, [Need::Player]);
        assert_eq!(levels(&drops[1]), "1 (0.83%), 1 (1.17%), 1 (1.50%), 1 (1.83%)");
        assert!(!drops[1].cooked && drops[3].cooked);
    }

    #[test]
    fn a_count_below_zero_is_a_chance() {
        let table = json!({"pools": [{"rolls": 1, "entries": [
            {"type": "minecraft:item", "name": "minecraft:coal", "modifier": [uniform(-1, 1), looting()]}
        ]}]});
        let drops = one("minecraft:entities/wither_skeleton", table);
        // With Looting, whole numbers between 0 and the level join -1, 0 or 1.
        assert_eq!(levels(&drops[0]), "1 (33.33%), 1-2 (50.00%), 1-3 (66.67%), 1-4 (77.78%)");
    }

    #[test]
    fn entries_share_by_weight_and_several_rolls_add_up() {
        let table = json!({"pools": [{"rolls": {"min": 1, "max": 3}, "entries": [
            {"type": "minecraft:item", "name": "minecraft:sugar", "modifier": uniform(0, 2)},
            {"type": "minecraft:item", "name": "minecraft:redstone", "weight": 3}
        ]}]});
        // A quarter of the time per roll: 25%, 43.75%, 57.81%.
        assert_eq!(lines(&one("minecraft:entities/witch", table)), ["sugar 0-6 (42.19%)", "redstone 1-3 (89.06%)"]);
    }

    #[test]
    fn an_ore_drops_itself_with_silk_touch_only() {
        let drops = one(
            "minecraft:blocks/diamond_ore",
            json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:alternatives", "children": [
                {"type": "minecraft:item", "name": "minecraft:diamond_ore", "condition": "minecraft:tool/can_silk_touch"},
                {"type": "minecraft:item", "name": "minecraft:diamond", "modifier": [
                    {"type": "minecraft:apply_bonus", "enchantment": "minecraft:fortune", "formula": "minecraft:ore_drops"},
                    {"type": "minecraft:explosion_decay"}
                ]}
            ]}]}]}),
        );
        assert_eq!(lines(&drops), ["diamond 1", "diamond_ore 1"]);
        assert_eq!((drops[0].bonus, drops[0].needs.len()), (Some(Bonus::Fortune), 0));
        assert_eq!(levels(&drops[0]), "1, 1-2, 1-3, 1-4");
        assert_eq!(drops[1].needs, [Need::SilkTouch]);
    }

    #[test]
    fn an_alternative_gets_what_the_ones_before_leave() {
        let drops = one(
            "minecraft:blocks/gravel",
            json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:alternatives", "children": [
                {"type": "minecraft:item", "name": "minecraft:flint",
                 "condition": {"type": "minecraft:table_bonus", "enchantment": "minecraft:fortune", "chances": [0.1, 0.14, 0.25, 1.0]}},
                {"type": "minecraft:item", "name": "minecraft:gravel"}
            ], "condition": {"type": "minecraft:survives_explosion"}}]}]}),
        );
        assert_eq!(lines(&drops), ["flint 1 (10.00%)", "gravel 1 (90.00%)"]);
        // At Fortune III, always flint.
        assert_eq!(levels(&drops[0]), "1 (10.00%), 1 (14.00%), 1 (25.00%), 1");
        assert_eq!(levels(&drops[1]), "1 (90.00%), 1 (86.00%), 1 (75.00%), 1 (0.00%)");
    }

    #[test]
    fn shears_and_silk_touch() {
        let either =
            json!({"type": "minecraft:any_of", "terms": ["minecraft:tool/can_shear", "minecraft:tool/can_silk_touch"]});
        let drops = one(
            "minecraft:blocks/oak_leaves",
            json!({"pools": [
                {"rolls": 1, "entries": [{"type": "minecraft:alternatives", "children": [
                    {"type": "minecraft:item", "name": "minecraft:oak_leaves", "condition": either},
                    {"type": "minecraft:item", "name": "minecraft:oak_sapling", "condition": {"type": "minecraft:all_of", "terms": [
                        {"type": "minecraft:survives_explosion"},
                        {"type": "minecraft:table_bonus", "enchantment": "minecraft:fortune", "chances": [0.05, 0.06]}
                    ]}}
                ]}]},
                {"rolls": 1, "condition": {"type": "minecraft:inverted", "term": either}, "entries": [
                    {"type": "minecraft:item", "name": "minecraft:stick", "modifier": uniform(1, 2),
                     "condition": {"type": "minecraft:table_bonus", "enchantment": "minecraft:fortune", "chances": [0.02]}}
                ]}
            ]}),
        );
        assert_eq!(lines(&drops), ["oak_sapling 1 (5.00%)", "stick 1-2 (2.00%)", "oak_leaves 1"]);
        assert_eq!(drops[2].needs, [Need::ShearsOrSilkTouch]);
        assert!(drops[1].needs.is_empty(), "without the tool is the usual case: nothing to say");
    }

    #[test]
    fn a_crop_gives_one_range_per_item() {
        let ripe = json!({"type": "minecraft:match_block", "blocks": "minecraft:wheat", "state": {"age": "7"}});
        let bonus = json!({"type": "minecraft:apply_bonus", "enchantment": "minecraft:fortune",
            "formula": "minecraft:binomial_with_bonus_count", "parameters": {"extra": 3, "probability": 0.57}});
        let drops = one(
            "minecraft:blocks/wheat",
            json!({"modifier": {"type": "minecraft:explosion_decay"}, "pools": [
                {"rolls": 1, "entries": [{"type": "minecraft:alternatives", "children": [
                    {"type": "minecraft:item", "name": "minecraft:wheat", "condition": ripe},
                    {"type": "minecraft:item", "name": "minecraft:wheat_seeds"}
                ]}]},
                {"rolls": 1, "condition": ripe, "entries": [
                    {"type": "minecraft:item", "name": "minecraft:wheat_seeds", "modifier": bonus}
                ]}
            ]}),
        );
        assert_eq!(lines(&drops), ["wheat_seeds 1-4", "wheat 1"]);
        assert_eq!(drops[1].needs, [Need::State("age".into(), "7".into())]);

        // Carrots: one always, up to four more when ripe.
        let drops = one(
            "minecraft:blocks/carrots",
            json!({"pools": [
                {"rolls": 1, "entries": [{"type": "minecraft:item", "name": "minecraft:carrot"}]},
                {"rolls": 1, "condition": ripe, "entries": [
                    {"type": "minecraft:item", "name": "minecraft:carrot", "modifier": bonus}
                ]}
            ]}),
        );
        assert_eq!(lines(&drops), ["carrot 1-5"]);
    }

    #[test]
    fn what_excludes_itself_does_not_add_up() {
        let berries = |age: &str, min: i32, max: i32| {
            json!({"rolls": 1, "condition": {"type": "minecraft:match_block", "state": {"age": age}}, "modifier": uniform(min, max),
                "entries": [{"type": "minecraft:item", "name": "minecraft:sweet_berries"}]})
        };
        let bush = json!({"pools": [berries("3", 2, 3), berries("2", 1, 2)]});
        assert_eq!(lines(&one("minecraft:blocks/sweet_berry_bush", bush)), ["sweet_berries 1-3"]);

        // Each half of tall grass looks for the other one.
        let half = json!({"rolls": 1, "condition": {"type": "minecraft:location_check"}, "entries": [
            {"type": "minecraft:item", "name": "minecraft:wheat_seeds", "condition": {"type": "minecraft:random_chance", "chance": 0.125}}
        ]});
        let grass = json!({"pools": [half, half]});
        assert_eq!(lines(&one("minecraft:blocks/tall_grass", grass)), ["wheat_seeds 1 (12.50%)"]);

        // Snow: balls without Silk Touch, so layers with it.
        let silk = "minecraft:tool/can_silk_touch";
        let snow = json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:alternatives", "children": [
            {"type": "minecraft:item", "name": "minecraft:snowball", "condition": {"type": "minecraft:inverted", "term": silk}},
            {"type": "minecraft:item", "name": "minecraft:snow"}
        ]}]}]});
        let drops = one("minecraft:blocks/snow", snow);
        assert_eq!(lines(&drops), ["snowball 1", "snow 1"]);
        assert_eq!((drops[0].needs.len(), &drops[1].needs[..]), (0, &[Need::SilkTouch][..]));
    }

    #[test]
    fn a_wool_per_color_shares_one_slot() {
        let color = |color: &str| {
            json!({"type": "minecraft:loot_table", "value": format!("minecraft:entities/sheep/{color}"),
            "condition": {"type": "minecraft:entity_properties", "entity": "this", "predicate": {
                "minecraft:components": {"minecraft:sheep/color": color},
                "minecraft:type_specific/sheep": {"sheared": false}
            }}})
        };
        let wool = |color: &str| json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": format!("minecraft:{color}_wool")}]}]});
        let sheep = json!({"pools": [{"rolls": 1, "entries": [
            {"type": "minecraft:alternatives", "children": [color("white"), color("black")]}
        ]}]});
        let sources = read(&BTreeMap::from([
            ("minecraft:entities/sheep".to_owned(), sheep),
            ("minecraft:entities/sheep/white".to_owned(), wool("white")),
            ("minecraft:entities/sheep/black".to_owned(), wool("black")),
        ]));
        assert_eq!(
            (sources.len(), sources[0].origin),
            (1, Origin::Mob),
            "the tables of the colors are parts of the sheep's"
        );
        assert_eq!(lines(&sources[0].drops), ["white_wool|black_wool 1"]);
        assert!(sources[0].drops[0].needs.is_empty());
    }

    #[test]
    fn killers_and_mounts() {
        let frog = |variant: &str| {
            json!({"type": "minecraft:damage_source_properties", "predicate": {"source_entity": {
                "minecraft:entity_type": "minecraft:frog", "minecraft:components": {"minecraft:frog/variant": variant}
            }}})
        };
        let drops = one(
            "minecraft:entities/magma_cube",
            json!({"pools": [{"rolls": 1, "entries": [
                {"type": "minecraft:item", "name": "minecraft:pearlescent_froglight", "condition": frog("minecraft:warm")},
                {"type": "minecraft:item", "name": "minecraft:verdant_froglight", "condition": frog("minecraft:cold")},
                {"type": "minecraft:item", "name": "minecraft:red_mushroom", "condition": {
                    "type": "minecraft:entity_properties", "entity": "this",
                    "predicate": {"minecraft:vehicle": {"minecraft:entity_type": "minecraft:zombie_horse"}}
                }}
            ]}]}),
        );
        assert_eq!(lines(&drops), ["pearlescent_froglight|verdant_froglight 1", "red_mushroom 1"]);
        assert_eq!(drops[0].needs, [Need::KilledBy("minecraft:frog".into())]);
        assert_eq!(drops[1].needs, [Need::Riding("minecraft:zombie_horse".into())]);
    }

    #[test]
    fn a_tag_or_a_list_is_one_drop() {
        let disc =
            |entry: Value| one("minecraft:entities/creeper", json!({"pools": [{"rolls": 1, "entries": [entry]}]}));
        let tag =
            disc(json!({"type": "minecraft:tag", "expand": true, "items": "#minecraft:creeper_drop_music_discs"}));
        assert_eq!(tag[0].items, ["#minecraft:creeper_drop_music_discs"]);
        let old = disc(json!({"type": "minecraft:tag", "expand": true, "name": "minecraft:creeper_drop_music_discs"}));
        assert_eq!(old, tag);
        let list = disc(
            json!({"type": "minecraft:tag", "expand": true, "items": ["minecraft:music_disc_13", "minecraft:music_disc_cat"]}),
        );
        assert_eq!(lines(&list), ["music_disc_13|music_disc_cat 1"]);
    }

    #[test]
    fn a_table_written_the_old_way() {
        let drops = one(
            "mymod:entities/golem",
            json!({"pools": [{"rolls": 1,
            "conditions": [{"condition": "minecraft:killed_by_player"},
                {"condition": "minecraft:random_chance_with_looting", "chance": 0.5, "looting_multiplier": 0.1}],
            "entries": [{"type": "minecraft:item", "name": "mymod:gear", "functions": [
                {"function": "minecraft:set_count", "count": {"min": 1, "max": 3}},
                {"function": "minecraft:looting_enchant", "count": 1}
            ]}]}]}),
        );
        assert_eq!(lines(&drops), ["mymod:gear 1-3 (50.00%)"]);
        assert_eq!(drops[0].needs, [Need::Player]);
        assert_eq!(levels(&drops[0]), "1-3 (50.00%), 2-4 (60.00%), 3-5 (70.00%), 4-6 (80.00%)");
    }

    #[test]
    fn an_item_in_two_pools_of_a_chest() {
        let pool = |weight: u32, max: i32| {
            json!({"rolls": 1, "entries": [
                {"type": "minecraft:item", "name": "minecraft:emerald", "weight": weight, "modifier": uniform(1, max)},
                {"type": "minecraft:empty", "weight": 4 - weight}
            ]})
        };
        let sources = read(&BTreeMap::from([
            ("minecraft:chests/ancient_city".to_owned(), json!({"pools": [pool(2, 3), pool(1, 2)]})),
            ("minecraft:gameplay/piglin_bartering".to_owned(), json!({"pools": [pool(1, 4)]})),
        ]));
        // Half the time in one, a quarter in the other: 1 - 1/2 × 3/4. In stacks of 1 to 3.
        assert_eq!(sources[0].id, "minecraft:ancient_city");
        assert_eq!(lines(&sources[0].drops), ["emerald 1-3 (62.50%)"]);
        assert_eq!((sources[1].origin, sources[1].id.as_str()), (Origin::Barter, "minecraft:piglin"));
        assert_eq!(lines(&sources[1].drops), ["emerald 1-4 (25.00%)"]);
    }

    #[test]
    fn fishing_draws_from_one_table_or_the_other() {
        let share = |table: &str, weight: u32| json!({"type": "minecraft:loot_table", "value": format!("minecraft:gameplay/fishing/{table}"), "weight": weight});
        let mut treasure = share("treasure", 5);
        treasure["condition"] = json!({"type": "minecraft:entity_properties", "entity": "this",
            "predicate": {"minecraft:type_specific/fishing_hook": {"in_open_water": true}}});
        let items = |names: &[&str]| {
            let entries: Vec<Value> =
                names.iter().map(|n| json!({"type": "minecraft:item", "name": format!("minecraft:{n}")})).collect();
            json!({"pools": [{"rolls": 1, "entries": entries}]})
        };
        let sources = read(&BTreeMap::from([
            (
                "minecraft:gameplay/fishing".to_owned(),
                json!({"pools": [{"rolls": 1, "entries": [share("fish", 95), treasure]}]}),
            ),
            ("minecraft:gameplay/fishing/fish".to_owned(), items(&["cod", "fishing_rod"])),
            ("minecraft:gameplay/fishing/treasure".to_owned(), items(&["name_tag", "saddle", "bow", "book"])),
        ]));
        assert_eq!((sources.len(), sources[0].origin), (1, Origin::Fishing));
        let expected = ["cod 1 (47.50%)", "fishing_rod 1 (47.50%)", "name_tag 1 (1.25%)", "saddle 1 (1.25%)"];
        assert_eq!(lines(&sources[0].drops)[..4], expected);
    }

    #[test]
    fn blocks_that_drop_themselves_are_left_out() {
        let itself = |id: &str| {
            json!({"pools": [{"rolls": 1, "condition": {"type": "minecraft:survives_explosion"},
                "entries": [{"type": "minecraft:item", "name": id, "condition":
                    {"type": "minecraft:match_block", "blocks": id, "state": {"half": "lower"}}}]}]})
        };
        assert!(one("minecraft:blocks/oak_door", itself("minecraft:oak_door")).is_empty());
        assert_eq!(lines(&one("minecraft:blocks/wall_torch", itself("minecraft:torch"))), ["torch 1"]);
        assert!(one("minecraft:gameplay/cat_morning_gift", itself("minecraft:string")).is_empty());
        assert!(one("minecraft:entities/bat", json!({"type": "minecraft:entity"})).is_empty());
    }

    #[test]
    fn what_the_game_itself_drops() {
        let empty = json!({"type": "minecraft:entity"});
        assert_eq!(lines(&one("minecraft:entities/wither", empty.clone())), ["nether_star 1"]);
        let drowned = one("minecraft:entities/drowned", empty);
        assert_eq!(lines(&drowned), ["nautilus_shell 1", "trident 1 (8.50%)"]);
        assert_eq!(drowned[1].needs, [Need::Holding, Need::Player]);
    }

    /// Prints what the game's own tables become:
    /// `LOI_LOOT=<folder with loot_table/> cargo test survey -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads the game's files"]
    fn survey() {
        let root = std::path::PathBuf::from(std::env::var("LOI_LOOT").expect("LOI_LOOT"));
        let mut tables = BTreeMap::new();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(&root).unwrap().with_extension("");
                    let table = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
                    tables.insert(format!("minecraft:{}", name.display()), table);
                }
            }
        }
        let sources = read(&tables);
        for source in &sources {
            println!("{:?} {}", source.origin, source.id);
            for drop in &source.drops {
                let items: Vec<&str> = drop.items.iter().map(|id| bare(id)).collect();
                println!("        {} {} {:?} {:?}", items.join("|"), levels(drop), drop.bonus, drop.needs);
            }
        }
        println!("{} tables, {} sources", tables.len(), sources.len());
    }
}
