//! The tabs LOI fills itself, for what no recipe describes: what mobs, blocks, piglins, chests…
//! give (`loot`), what using an item on a block does (`interactions`), and the information pages
//! (`info`).

use mod_api::{HostBlockStates, Identifier};

use super::*;
use crate::interactions::{self, Tool};
use crate::loot::{self, Bonus, LEVELS, Loot, Need, Odds, Origin, Source};
use crate::mobs::{self, Seen};

/// The tools a block may need to drop anything.
const TOOL_TAGS: &[&str] =
    &["minecraft:pickaxes", "minecraft:axes", "minecraft:shovels", "minecraft:hoes", "minecraft:swords"];

/// Where loot comes from and what it is, ready to show beside the slots of its entry's view.
pub struct LootPage {
    /// The mob to draw.
    pub mob: Option<Mob>,
    /// Its name, or the structure's; empty for a block, which its slot names.
    pub title: String,
    /// A way to break a block: the view's slots are the block and the tool, before an arrow.
    pub block: bool,
    /// The tool needs this enchantment: `Silk Touch`.
    pub silk: Option<String>,
    /// What gives something else instead, and must not be used: `Without Silk Touch`.
    pub bans: Vec<Ban>,
    /// One per result.
    pub rows: Vec<LootRow>,
    /// The enchantment that gives more, for at least one of the drops, and its name at each level:
    /// `Without Fortune`, `Fortune I`…
    pub bonus: Option<Bonus>,
    pub levels: Vec<String>,
}

pub struct Ban {
    pub text: String,
    /// Shears, rather than an enchantment.
    pub shears: bool,
}

impl LootPage {
    /// The enchantment that gives more, by its name at this level; none without it.
    pub fn bonus_at(&self, level: usize) -> Option<&str> {
        self.levels.get(level).filter(|_| level > 0).map(String::as_str)
    }

    /// The enchantment of the tool that breaks the block, at this level.
    pub fn enchantment(&self, level: usize) -> Option<&str> {
        self.silk.as_deref().or(self.bonus_at(level)).filter(|_| self.block)
    }
}

pub struct Mob {
    /// `minecraft:zombie`
    pub kind: String,
    /// Its hitbox's height, in blocks, and what it takes in a picture.
    pub height: f32,
    pub seen: Seen,
}

/// The text beside a drop.
pub struct LootRow {
    /// The count and the chance (`0-2`, `2.5%`; none when it always drops) at each level of the
    /// enchantment; a single one without.
    pub odds: Vec<(String, Option<String>)>,
    /// What it takes, besides the tool: `By a player`.
    pub needs: Vec<String>,
    /// The other lines of its tooltip: `Fortune II: 1-3`.
    pub notes: Vec<String>,
}

impl LootRow {
    /// The count and the chance at a level.
    pub fn at(&self, level: usize) -> (&str, Option<&str>) {
        let odds = self.odds.get(level).or(self.odds.first());
        odds.map_or(("", None), |(count, chance)| (count.as_str(), chance.as_deref()))
    }
}

/// The tool a drop takes, from none to the least common.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Any,
    Tool,
    Shears,
    SilkTouch,
}

impl Hand {
    /// Each with the end of its entry's id.
    const ALL: [(Hand, &'static str); 4] =
        [(Hand::Any, ""), (Hand::Tool, "/tool"), (Hand::Shears, "/shears"), (Hand::SilkTouch, "/silk_touch")];

    /// This tool gives the drop.
    fn gives(self, drop: &Loot) -> bool {
        let special = drop.needs.iter().find_map(|need| match need {
            Need::Tool => Some(self == Hand::Tool),
            Need::Shears => Some(self == Hand::Shears),
            Need::ShearsOrSilkTouch => Some(matches!(self, Hand::Shears | Hand::SilkTouch)),
            Need::SilkTouch => Some(self == Hand::SilkTouch),
            _ => None,
        });
        special.unwrap_or(self == Hand::Any)
    }
}

/// A tab being filled.
struct Tab {
    kind: Kind,
    index: u16,
}

impl Db {
    fn tab(&self, id: &str, icon: Option<ItemKey>) -> Tab {
        let kind = Kind { id: id.to_owned(), icon, catalysts: Vec::new(), menu: None, recipes: Vec::new() };
        Tab { kind, index: self.kinds.len() as u16 }
    }

    /// Adds an entry to a tab: a recipe that makes `outputs` and uses `inputs`.
    fn add(&mut self, tab: &mut Tab, id: String, view: RecipeView, inputs: &[ItemKey], outputs: &[ItemKey]) -> u32 {
        let index = self.entries.len() as u32;
        for (items, by_item) in [(outputs, &mut self.by_output), (inputs, &mut self.by_input)] {
            for item in items {
                let list = by_item.entry(*item).or_default();
                if list.last() != Some(&(tab.index, index)) {
                    list.push((tab.index, index));
                }
            }
        }
        tab.kind.recipes.push(index);
        self.by_id.insert(id.clone(), index);
        self.entries.push(Entry { id, view, kind: tab.index, loot: None });
        index
    }

    fn close(&mut self, tab: Tab) {
        if !tab.kind.recipes.is_empty() {
            self.kinds.push(tab.kind);
        }
    }

    /// The loot tabs, one per origin, from what the server sent.
    pub(super) fn add_loot(&mut self, host: &dyn ClientHost, ids: &Ids, sources: &[Source]) {
        let words = Words { host, ids };
        let tools: Vec<ItemStack> = TOOL_TAGS
            .iter()
            .flat_map(|tag| tag_items(host, tag))
            .chain(["minecraft:shears".to_owned()])
            .filter_map(|id| ids.key(&id))
            .map(ItemStack::of)
            .collect();
        for origin in Origin::ALL {
            let icon = match origin {
                Origin::Mob => "minecraft:iron_sword",
                Origin::Block => "minecraft:iron_pickaxe",
                Origin::Barter => "minecraft:gold_ingot",
                Origin::Fishing => "minecraft:fishing_rod",
                Origin::Chest => "minecraft:chest",
                Origin::Dig => "minecraft:brush",
            };
            let mut tab = self.tab(origin.kind(), ids.key(icon));
            let mut sources: Vec<(String, &Source)> =
                sources.iter().filter(|s| s.origin == origin).map(|s| (words.title(s), s)).collect();
            sources.sort_by(|a, b| a.0.cmp(&b.0));
            for (title, source) in sources {
                match origin {
                    Origin::Block => self.add_block(&mut tab, &words, &tools, source),
                    _ => self.add_source(&mut tab, &words, title, source),
                }
            }
            self.close(tab);
        }
    }

    /// A mob, a chest, fishing… in one page.
    fn add_source(&mut self, tab: &mut Tab, words: &Words<'_>, title: String, source: &Source) {
        let Words { host, ids } = *words;
        let (results, rows, outputs) = words.drops(source.drops.iter());
        if rows.is_empty() {
            return;
        }
        // The uses of a mob's egg show its loot, those of gold what piglins give for it.
        let egg = format!("{}_spawn_egg", source.id);
        let shown: &[&str] = match source.origin {
            Origin::Mob | Origin::Block => &[],
            Origin::Barter => &["minecraft:gold_ingot"],
            Origin::Fishing => &["minecraft:fishing_rod"],
            Origin::Chest => &[container(&source.id)],
            Origin::Dig => &[suspicious(&source.id), "minecraft:brush"],
        };
        let slots: Vec<Vec<Stack>> = shown.iter().filter_map(|id| ids.key(id)).map(|key| vec![stack(key, 1)]).collect();
        let inputs: Vec<ItemKey> = slots
            .iter()
            .flatten()
            .map(|s| s.item)
            .chain(ids.key(&egg).filter(|_| source.origin == Origin::Mob))
            .collect();
        let size = host.entity_type_dimensions(&source.id).map_or([0.6, 1.8], |d| [d.width, d.height]);
        let mob = matches!(source.origin, Origin::Mob | Origin::Barter).then(|| Mob {
            kind: source.id.clone(),
            height: size[1],
            seen: mobs::seen(&source.id, size),
        });
        let view = RecipeView::new(RecipeLayout::Single, slots, results);
        let index = self.add(tab, format!("{}/{}", source.origin.kind(), source.id), view, &inputs, &outputs);
        let bonus = source.drops.iter().find_map(|drop| drop.bonus);
        self.entries[index as usize].loot = Some(LootPage {
            mob,
            title,
            block: false,
            silk: None,
            bans: Vec::new(),
            rows,
            bonus,
            levels: words.levels(bonus),
        });
    }

    /// A block: an entry per tool to break it with, each like a small recipe. The recipes of a drop
    /// only show the tools that give it; the uses of the block, all of them.
    fn add_block(&mut self, tab: &mut Tab, words: &Words<'_>, tools: &[ItemStack], source: &Source) {
        let Words { host, ids } = *words;
        let Some(block) = host.block_key(&source.id) else { return };
        // A block without an item (a candle cake) has nothing to show it with; a torch on a wall
        // merely drops its own item.
        let Some(item) = host.block_item(block).filter(|item| item.id(host) != "minecraft:air") else { return };
        if loot::only_itself(&item.id(host), &source.drops) {
            return;
        }
        let state = host.block_state_default(block);
        let needs_tool = state.is_some_and(|state| host.block_states().requires_correct_tool(state) == Some(true));
        let fitting = || -> Vec<Stack> {
            let Some(state) = state else { return Vec::new() };
            let fits = |tool: &&ItemStack| host.block_states().is_correct_tool_for_drops(state, tool) == Some(true);
            tools.iter().filter(fits).take(CYCLE).map(stack_of).collect()
        };
        let named = |id: &str| -> Vec<Stack> { ids.key(id).map(|key| stack(key, 1)).into_iter().collect() };
        let silk_touch = words.tr("enchantment.minecraft.silk_touch", "Silk Touch");
        for (hand, suffix) in Hand::ALL {
            let drops: Vec<&Loot> = source.drops.iter().filter(|drop| hand.gives(drop)).collect();
            let (results, rows, mut outputs) = words.drops(drops.iter().copied());
            if rows.is_empty() {
                continue;
            }
            let tool = match hand {
                Hand::Any | Hand::SilkTouch if needs_tool => fitting(),
                Hand::Any => Vec::new(),
                Hand::Tool => fitting(),
                Hand::Shears => named("minecraft:shears"),
                Hand::SilkTouch => named("minecraft:enchanted_book"),
            };
            let bonus = drops.iter().find_map(|drop| drop.bonus);
            let silk = (hand == Hand::SilkTouch).then(|| silk_touch.clone());
            // Without a word, one would mine lapis with Silk Touch and get its ore.
            let without = |name: &str| words.tr("loi.loot.without", "Without %s").replace("%s", name);
            let mut bans = Vec::new();
            if !matches!(hand, Hand::SilkTouch | Hand::Shears) {
                let gives = |hand: Hand| source.drops.iter().any(|drop| hand.gives(drop));
                if gives(Hand::SilkTouch) {
                    bans.push(Ban { text: without(&silk_touch), shears: false });
                }
                if gives(Hand::Shears) {
                    let shears = words.tr("item.minecraft.shears", "Shears");
                    bans.push(Ban { text: without(&shears), shears: true });
                }
            }
            // Silk Touch is how to get the block itself; not another one (infested stone gives
            // stone).
            outputs.retain(|output| hand != Hand::SilkTouch || *output == item);
            let view = RecipeView::new(RecipeLayout::Single, vec![vec![stack(item, 1)], tool], results);
            let id = format!("{}/{}{suffix}", source.origin.kind(), source.id);
            let index = self.add(tab, id, view, &[item], &outputs);
            self.entries[index as usize].loot = Some(LootPage {
                mob: None,
                title: String::new(),
                block: true,
                silk,
                bans,
                rows,
                bonus,
                levels: words.levels(bonus),
            });
        }
    }

    /// The "World interaction" tab (`interactions`): what a block becomes when an item is used on
    /// it, or with time. The "uses" of honeycomb or of an axe list them.
    pub(super) fn add_interactions(&mut self, host: &dyn ClientHost, ids: &Ids) {
        let mut tab = self.tab(interactions::KIND, ids.key("minecraft:honeycomb"));
        let mut tags: HashMap<&str, Vec<Stack>> = HashMap::new();
        for interaction in interactions::all(ids.keys.keys().map(String::as_str)) {
            let Some(block) = ids.key(&interaction.block) else { continue };
            let tool = match interaction.how.tool() {
                Tool::Item(id) => Some(ids.key(id).map(|key| vec![stack(key, 1)]).unwrap_or_default()),
                Tool::Tag { tag, suffix } => {
                    Some(tags.entry(tag).or_insert_with(|| tool_stacks(host, ids, tag, suffix)).clone())
                }
                Tool::Time => None,
            };
            if tool.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let results: Vec<RecipeResult> =
                interaction.results.iter().filter_map(|(id, n)| Some(result(vec![stack(ids.key(id)?, *n)]))).collect();
            if results.len() != interaction.results.len() {
                continue;
            }
            let mut slots = vec![vec![stack(block, 1)]];
            slots.extend(tool);
            let inputs: Vec<ItemKey> = slots.iter().flatten().map(|s| s.item).collect();
            let outputs: Vec<ItemKey> = results.iter().flat_map(|r| &r.stacks).map(|s| s.item).collect();
            let mut view = RecipeView::new(RecipeLayout::Single, slots, results);
            let (key, fallback) = interaction.how.note();
            view.note = host.translate(key).unwrap_or_else(|| fallback.to_owned());
            self.add(&mut tab, interaction.id(), view, &inputs, &outputs);
        }
        self.close(tab);
    }

    /// The "Information" tab: how to obtain the items that have such text (`info`). Each one
    /// gets an entry: a single slot, with its text as the note. It is the last tab of its recipes.
    pub(super) fn add_information(&mut self, host: &dyn ClientHost, ids: &Ids) {
        let notes = info::notes(host);
        let pictured: HashSet<u16> =
            (0..self.kinds.len()).filter(|i| kinds::is_by_hand(&self.kinds[*i].id)).map(|i| i as u16).collect();
        let mut tab = self.tab(info::KIND, ids.key("minecraft:book"));
        let mut items: Vec<(String, ItemKey)> = ids.keys.iter().map(|(id, key)| (id.clone(), *key)).collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, key) in items {
            // A picture says it better than "Dropped by blazes".
            let shown = info::PICTURED.contains(&id.as_str())
                && self.by_output.get(&key).is_some_and(|list| list.iter().any(|(kind, _)| pictured.contains(kind)));
            let translated = if shown { None } else { host.translate(&info::lang_key(&id)) };
            let Some(text) = info::text(translated, notes.get(&id)) else { continue };
            let mut view = RecipeView::new(RecipeLayout::Single, vec![vec![stack(key, 1)]], Vec::new());
            view.note = text;
            self.add(&mut tab, format!("{}/{id}", info::KIND), view, &[], &[key]);
        }
        self.close(tab);
    }
}

/// The items of a tool's tag; by the end of their ids when the game cannot list it.
fn tool_stacks(host: &dyn ClientHost, ids: &Ids, tag: &str, suffix: &str) -> Vec<Stack> {
    let mut items = tag_items(host, tag);
    if items.is_empty() {
        let known = ids.keys.keys().map(String::as_str);
        items = interactions::by_suffix(known, suffix).into_iter().map(str::to_owned).collect();
        items.sort();
    }
    items.iter().filter_map(|id| ids.key(id)).take(CYCLE).map(|key| stack(key, 1)).collect()
}

/// `Without Fortune`, `Fortune II`.
pub fn bonus_name(host: &dyn ClientHost, bonus: Bonus, level: usize) -> String {
    let (key, fallback) = match bonus {
        Bonus::Looting => ("enchantment.minecraft.looting", "Looting"),
        Bonus::Fortune => ("enchantment.minecraft.fortune", "Fortune"),
    };
    let name = host.translate(key).unwrap_or_else(|| fallback.to_owned());
    match level {
        0 => host.translate("loi.loot.without").unwrap_or_else(|| "Without %s".to_owned()).replace("%s", &name),
        _ => format!("{name} {}", roman(level)),
    }
}

pub fn roman(level: usize) -> &'static str {
    ["0", "I", "II", "III"].get(level).copied().unwrap_or("?")
}

/// `0.025` → `2.5%`: as many digits as it takes to tell rare drops apart.
pub fn percent(chance: f32) -> String {
    let value = f64::from(chance) * 100.0;
    let digits = match value {
        v if v >= 20.0 => 0,
        v if v >= 1.0 => 1,
        _ => 2,
    };
    let text = format!("{value:.digits$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    format!("{text}%")
}

/// What holds the loot of a `chests` table.
fn container(table: &str) -> &'static str {
    match table {
        t if t.contains("reward") => "minecraft:vault",
        t if t.contains("dispenser") => "minecraft:dispenser",
        t if t.contains("barrel") || t.contains("fisher") => "minecraft:barrel",
        _ => "minecraft:chest",
    }
}

/// What is brushed for an `archaeology` table.
fn suspicious(table: &str) -> &'static str {
    match table {
        t if t.contains("desert") || t.contains("warm") => "minecraft:suspicious_sand",
        _ => "minecraft:suspicious_gravel",
    }
}

/// Puts drops into words, in the player's language.
#[derive(Clone, Copy)]
struct Words<'a> {
    host: &'a dyn ClientHost,
    ids: &'a Ids,
}

impl Words<'_> {
    /// The mob's name, or the structure's: `Ancient city`.
    fn title(&self, source: &Source) -> String {
        match source.origin {
            Origin::Mob | Origin::Barter => self.entity(&source.id),
            Origin::Block => source.id.clone(),
            Origin::Fishing => String::new(),
            Origin::Chest | Origin::Dig => {
                let (namespace, path) = source.id.split_once(':').unwrap_or(("minecraft", &source.id));
                // `village/village_mason` → "Village mason", when nothing names it.
                let last = path.rsplit('/').next().unwrap_or(path);
                self.tr(&format!("loi.place.{namespace}.{}", path.replace('/', ".")), &kinds::pretty(last))
            }
        }
    }

    fn tr(&self, key: &str, fallback: &str) -> String {
        self.host.translate(key).unwrap_or_else(|| fallback.to_owned())
    }

    /// An entity type's name, or a tag's (`#minecraft:skeletons`: "Skeletons").
    fn entity(&self, id: &str) -> String {
        let id = match id.strip_prefix('#') {
            Some(tag) => {
                return self.tr(&format!("loi.loot.tag.{}", tag.replace([':', '/'], ".")), &kinds::pretty(tag));
            }
            None if id.contains(':') => id.to_owned(),
            None => format!("minecraft:{id}"),
        };
        let key = Identifier::parse(&id).ok().map(|id| id.to_string()).unwrap_or(id);
        self.tr(&format!("entity.{}", key.replace([':', '/'], ".")), &kinds::pretty(&key))
    }

    /// The results, their texts, and every item they give. A drop this game has no item for is
    /// left out.
    fn drops<'b>(&self, drops: impl Iterator<Item = &'b Loot>) -> (Vec<RecipeResult>, Vec<LootRow>, Vec<ItemKey>) {
        let (mut results, mut rows, mut outputs) = (Vec::new(), Vec::new(), Vec::new());
        for drop in drops {
            let mut keys: Vec<ItemKey> = Vec::new();
            for id in &drop.items {
                match id.strip_prefix('#') {
                    Some(tag) => keys.extend(tag_items(self.host, tag).iter().filter_map(|id| self.ids.key(id))),
                    None => keys.extend(self.ids.key(id)),
                }
            }
            keys.truncate(CYCLE);
            if keys.is_empty() {
                continue;
            }
            results.push(result(keys.iter().map(|&key| stack(key, 1)).collect()));
            rows.push(self.row(drop));
            outputs.extend(keys);
        }
        (results, rows, outputs)
    }

    /// The name of an enchantment at each level.
    fn levels(&self, bonus: Option<Bonus>) -> Vec<String> {
        let name = |bonus| (0..LEVELS).map(|level| bonus_name(self.host, bonus, level)).collect();
        bonus.map(name).unwrap_or_default()
    }

    /// A count, and its chance when it is not certain.
    fn odds(&self, Odds { min, max, chance }: Odds) -> (String, Option<String>) {
        if chance <= 0.0 || !chance.is_finite() {
            return ("0".to_owned(), None);
        }
        let count = if min == max { min.to_string() } else { format!("{min}-{max}") };
        (count, (chance < 1.0).then(|| self.ids.number(percent(chance))))
    }

    fn row(&self, drop: &Loot) -> LootRow {
        let odds: Vec<(String, Option<String>)> =
            (0..LEVELS.min(drop.odds.len())).map(|level| self.odds(loot::at(&drop.odds, level))).collect();
        let mut notes = Vec::new();
        if drop.cooked {
            notes.push(self.tr("loi.loot.cooked", "Cooked if the mob burns"));
        }
        if let Some(bonus) = drop.bonus {
            for (level, (count, chance)) in odds.iter().enumerate() {
                let chance = chance.as_ref().map(|chance| format!("  {chance}")).unwrap_or_default();
                notes.push(format!("{}: {count}{chance}", bonus_name(self.host, bonus, level)));
            }
        }
        // The tool is in its slot.
        let needs = drop
            .needs
            .iter()
            .filter(|need| !matches!(need, Need::SilkTouch | Need::Shears | Need::ShearsOrSilkTouch | Need::Tool));
        LootRow { odds, needs: needs.map(|need| self.need(need)).collect(), notes }
    }

    fn need(&self, need: &Need) -> String {
        match need {
            Need::Player => self.tr("loi.loot.player", "By a player"),
            Need::SilkTouch | Need::Shears | Need::ShearsOrSilkTouch | Need::Tool => String::new(),
            Need::Baby => self.tr("loi.loot.baby", "Baby"),
            Need::KilledBy(id) => self.tr("loi.loot.killed_by", "By: %s").replace("%s", &self.entity(id)),
            Need::Riding(id) => self.tr("loi.loot.riding", "Riding: %s").replace("%s", &self.entity(id)),
            Need::Holding => self.tr("loi.loot.holding", "If it holds one"),
            Need::State(key, _) if key == "age" => self.tr("loi.loot.grown", "Fully grown"),
            Need::State(key, value) => {
                let name = self.tr(&format!("loi.loot.state.{key}"), &kinds::pretty(key));
                if value == "true" { name } else { format!("{name}: {value}") }
            }
            Need::Other => self.tr("loi.loot.other", "Special condition"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_keep_the_digits_that_matter() {
        let shown = [1.0 / 3.0, 0.5, 0.125, 0.11, 0.025, 0.00833, 0.005, 0.1].map(percent);
        assert_eq!(shown, ["33%", "50%", "12.5%", "11%", "2.5%", "0.83%", "0.5%", "10%"]);
    }
}
