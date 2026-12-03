//! The client-side recipe database: every recipe in effect, laid out once (`RecipeView`), plus
//! the "what makes X", "what uses X" and "by type" indexes.
//!
//! It is rebuilt when the server sends its recipes (`recipes_received`) and on joining a world.
//! On a server without LOI, the client only has the recipes of vanilla and content mods, not
//! those of the world's data packs.
//!
//! A recipe is read from, in order:
//! - its rule, when the game knows it (stonecutter, smithing, special crafting table recipes);
//! - the display its mod declares for the recipe book (`displays`);
//! - its ingredients and results, when the game provides them (crafting table, furnaces);
//! - otherwise its file, under the key names mods usually use (`layout::generic`).

use std::collections::{HashMap, HashSet};

use mod_api::serde_json::Value;
use mod_api::{
    ClientHost, FluidStack, Ingredient, ItemKey, ItemStack, Recipe, RecipeBookCategory, RecipeBookDisplay,
    RecipeLayout, RecipeResult, RecipeRule, RecipeSlotDisplay, RecipeTemplate, RecipeView, Stack,
};

use crate::displays::{self, Leaf};
use crate::info;
use crate::kinds;
use crate::layout::{self, Grid};

/// The most stacks a slot cycles through (the game's limit).
const CYCLE: usize = 64;

/// The registry's item ids, to read recipes without going back through the game.
/// Plus the decimal separator of the player's language, for notes.
pub struct Ids {
    keys: HashMap<String, ItemKey>,
    decimal: String,
}

impl Ids {
    pub fn new(host: &dyn ClientHost, decimal: String) -> Self {
        Self { keys: host.item_keys().into_iter().map(|key| (key.id(host), key)).collect(), decimal }
    }

    fn number(&self, text: String) -> String {
        text.replace('.', &self.decimal)
    }

    pub fn key(&self, id: &str) -> Option<ItemKey> {
        if id == "minecraft:air" {
            return None;
        }
        let id = if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") };
        self.keys.get(&id).copied()
    }
}

/// A recipe ready to show.
pub struct Entry {
    /// `minecraft:oak_planks`, for the "+" button (`transfer_recipe_id`).
    pub id: String,
    pub view: RecipeView,
    /// Its recipe type (index into `Db::kinds`).
    pub kind: u16,
}

/// A recipe type and its recipes.
pub struct Kind {
    pub id: String,
    /// The tab icon: the first workstation, or the result of the first recipe.
    pub icon: Option<ItemKey>,
    /// The workstations: the "uses" of any one of them show the whole type.
    pub catalysts: Vec<ItemKey>,
    /// The menu that crafts a mod recipe type, when its mod declares one (its recipe book
    /// category): the "+" button only works in that menu.
    pub menu: Option<String>,
    /// Indices into `Db::entries`.
    pub recipes: Vec<u32>,
}

#[derive(Default)]
pub struct Db {
    pub entries: Vec<Entry>,
    /// The recipe types, in tab order.
    pub kinds: Vec<Kind>,
    /// What makes an item: (type, recipe).
    by_output: HashMap<ItemKey, Vec<(u16, u32)>>,
    /// What uses an item: (type, recipe).
    by_input: HashMap<ItemKey, Vec<(u16, u32)>>,
    /// The recipe types an item is a workstation for.
    by_catalyst: HashMap<ItemKey, Vec<u16>>,
    /// Every recipe by its id.
    by_id: HashMap<String, u32>,
}

/// An item's recipes, or its uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Recipes,
    Uses,
}

impl Db {
    pub fn build(host: &mut dyn ClientHost) -> Self {
        // "0,1 XP" in French, "0.1 XP" in English.
        let decimal = host.translate("loi.decimal").unwrap_or_else(|| ".".to_owned());
        let mut kinds_ids: Vec<String> = host.recipe_types().iter().cloned().collect();
        kinds_ids.sort_by(|a, b| kinds::rank(a).cmp(&kinds::rank(b)));
        kinds_ids.dedup();

        let ids = Ids::new(host, decimal);
        // What mods declare for the recipe book, type by type.
        let categories: HashMap<String, RecipeBookCategory> = kinds_ids
            .iter()
            .filter(|kind| !kind.starts_with("minecraft:"))
            .filter_map(|kind| Some((kind.clone(), host.recipe_book_category(kind)?)))
            .collect();
        let host: &dyn ClientHost = host;
        let mut slots = Slots { host, ids: &ids, tags: HashMap::new() };
        let mut db = Db::default();
        for kind_id in kinds_ids {
            let recipes = host.recipes_of_type(&kind_id);
            if recipes.is_empty() {
                continue;
            }
            let category = categories.get(&kind_id);
            let declared: HashMap<&str, &RecipeBookDisplay> = category
                .map(|c| c.displays.iter().filter_map(|e| Some((e.recipe.as_str(), e.displays.first()?))).collect())
                .unwrap_or_default();
            let kind_index = db.kinds.len() as u16;
            let menu = category.map(|c| c.target_menu.clone()).filter(|menu| !menu.is_empty());
            let mut kind = Kind { id: kind_id.clone(), icon: None, catalysts: Vec::new(), menu, recipes: Vec::new() };
            for recipe in recipes.iter() {
                let view = match declared.get(recipe.id.as_str()) {
                    Some(display) if recipe.rule.is_none() => display_view(&mut slots, display),
                    _ => view_of(host, &ids, recipe),
                };
                let Some(view) = view else { continue };
                let index = db.entries.len() as u32;
                let mut outputs = HashSet::new();
                for result in &view.results {
                    outputs.extend(result.stacks.iter().map(|s| s.item));
                }
                let mut inputs = HashSet::new();
                for slot in &view.slots {
                    inputs.extend(slot.iter().map(|s| s.item));
                }
                for item in outputs {
                    db.by_output.entry(item).or_default().push((kind_index, index));
                }
                for item in inputs {
                    db.by_input.entry(item).or_default().push((kind_index, index));
                }
                kind.recipes.push(index);
                db.by_id.insert(recipe.id.clone(), index);
                db.entries.push(Entry { id: recipe.id.clone(), view, kind: kind_index });
            }
            if kind.recipes.is_empty() {
                continue;
            }
            kind.catalysts = catalysts(&mut slots, &kind_id, category);
            kind.icon =
                kind.catalysts.first().copied().or_else(|| {
                    db.entries[kind.recipes[0] as usize].view.results.first()?.stacks.first().map(|s| s.item)
                });
            for item in &kind.catalysts {
                db.by_catalyst.entry(*item).or_default().push(kind_index);
            }
            db.kinds.push(kind);
        }
        db.add_information(host, &ids);
        db
    }

    /// The "Information" tab: how to obtain the items that have such text (`info`). Each one
    /// gets an entry: a single slot, with its text as the note. It is the last tab of its recipes.
    fn add_information(&mut self, host: &dyn ClientHost, ids: &Ids) {
        let notes = info::notes(host);
        let kind_index = self.kinds.len() as u16;
        let mut kind = Kind {
            id: info::KIND.to_owned(),
            icon: ids.key("minecraft:book"),
            catalysts: Vec::new(),
            menu: None,
            recipes: Vec::new(),
        };
        let mut items: Vec<(String, ItemKey)> = ids.keys.iter().map(|(id, key)| (id.clone(), *key)).collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, key) in items {
            let Some(text) = info::text(host.translate(&info::lang_key(&id)), notes.get(&id)) else { continue };
            let index = self.entries.len() as u32;
            let mut view = RecipeView::new(RecipeLayout::Single, vec![vec![stack(key, 1)]], Vec::new());
            view.note = text;
            self.by_output.entry(key).or_default().push((kind_index, index));
            kind.recipes.push(index);
            self.entries.push(Entry { id: format!("{}/{id}", info::KIND), view, kind: kind_index });
        }
        if !kind.recipes.is_empty() {
            self.kinds.push(kind);
        }
    }

    /// The recipe with this id, if this world has one.
    pub fn find(&self, id: &str) -> Option<u32> {
        self.by_id.get(id).copied()
    }

    /// The recipes that make `item` (or use it), grouped by type in tab order. For the uses of
    /// a workstation, its whole recipe type comes first.
    pub fn lookup(&self, item: ItemKey, mode: Mode) -> Vec<(u16, Vec<u32>)> {
        let mut groups: Vec<(u16, Vec<u32>)> = Vec::new();
        let mut push = |kind: u16, recipe: u32| match groups.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, list)) => list.push(recipe),
            None => groups.push((kind, vec![recipe])),
        };
        if mode == Mode::Uses {
            for &kind in self.by_catalyst.get(&item).into_iter().flatten() {
                for &recipe in &self.kinds[kind as usize].recipes {
                    push(kind, recipe);
                }
            }
        }
        let index = match mode {
            Mode::Recipes => &self.by_output,
            Mode::Uses => &self.by_input,
        };
        for &(kind, recipe) in index.get(&item).into_iter().flatten() {
            push(kind, recipe);
        }
        for (_, list) in &mut groups {
            list.dedup();
        }
        // Workstation types first (already at the front), then the type order.
        let catalyst_kinds: Vec<u16> =
            if mode == Mode::Uses { self.by_catalyst.get(&item).cloned().unwrap_or_default() } else { Vec::new() };
        groups.sort_by_key(|(kind, _)| (!catalyst_kinds.contains(kind), *kind));
        groups
    }
}

/// A recipe type's workstations: vanilla's own; for a mod type, those named by its recipe book
/// displays, its category icon, and an item with the same name as the type (`mymod:crusher`).
fn catalysts(slots: &mut Slots<'_>, kind: &str, category: Option<&RecipeBookCategory>) -> Vec<ItemKey> {
    let ids = slots.ids;
    let mut keys: Vec<ItemKey> = Vec::new();
    let mut add = |key: ItemKey| {
        if !keys.contains(&key) {
            keys.push(key);
        }
    };
    kinds::vanilla_catalysts(kind).iter().filter_map(|id| ids.key(id)).for_each(&mut add);
    if kinds::vanilla_catalysts(kind).is_empty() {
        if let Some(category) = category {
            let stations = category.displays.iter().flat_map(|entry| &entry.displays);
            for display in stations {
                slots.stacks(displays::parts(display).station).iter().for_each(|s| add(s.item));
            }
            ids.key(&category.icon).into_iter().for_each(&mut add);
        }
        ids.key(kind).into_iter().for_each(&mut add);
    }
    keys
}

/// The items in the slots mods declare: an item, a stack or a tag, each read once.
struct Slots<'a> {
    host: &'a dyn ClientHost,
    ids: &'a Ids,
    tags: HashMap<String, Vec<ItemKey>>,
}

impl Slots<'_> {
    fn stacks(&mut self, slot: &RecipeSlotDisplay) -> Vec<Stack> {
        let Self { host, ids, tags } = self;
        let mut out: Vec<Stack> = Vec::new();
        for leaf in displays::leaves(slot) {
            let found: Vec<Stack> = match leaf {
                Leaf::Item(id) => ids.key(id).map(|key| stack(key, 1)).into_iter().collect(),
                Leaf::Stack(item) => vec![stack_of(item)],
                Leaf::Tag(tag) => tags
                    .entry(tag.to_owned())
                    .or_insert_with(|| tag_items(*host, tag).iter().filter_map(|id| ids.key(id)).collect())
                    .iter()
                    .map(|&key| stack(key, 1))
                    .collect(),
            };
            for stack in found {
                if !out.iter().any(|known| known.item == stack.item) {
                    out.push(stack);
                }
            }
        }
        out.truncate(CYCLE);
        out
    }
}

/// A tag's items (`c:hidden_from_recipe_viewers`, without `#`), by id, in the game's order.
pub fn tag_items(host: &dyn ClientHost, tag: &str) -> Vec<String> {
    let json = Value::String(format!("#{tag}")).to_string();
    let Ok(Some(ingredient)) = host.recipe_ingredient(&json) else { return Vec::new() };
    if !ingredient.order.is_empty() {
        return ingredient.order;
    }
    let mut ids: Vec<String> = ingredient.items.into_iter().collect();
    ids.sort();
    ids
}

/// A recipe as its mod displays it for the recipe book.
fn display_view(slots: &mut Slots<'_>, display: &RecipeBookDisplay) -> Option<RecipeView> {
    let parts = displays::parts(display);
    let inputs: Vec<Vec<Stack>> = parts.inputs.iter().map(|slot| slots.stacks(slot)).collect();
    let made = slots.stacks(parts.result);
    if made.is_empty() {
        return None;
    }
    let mut view = RecipeView::new(parts.layout, inputs, vec![result(made)]);
    [view.width, view.height] = parts.size;
    if let Some((ticks, xp)) = parts.cooking {
        view.note = cooking_note(slots.ids, Some(u64::from(ticks)), Some(xp));
    }
    Some(view)
}

/// A cooking note: "10 s · 0.1 XP", with the player's decimal separator.
fn cooking_note(ids: &Ids, ticks: Option<u64>, xp: Option<f32>) -> String {
    let time = ticks.map(seconds);
    let xp = xp.filter(|xp| *xp > 0.0).map(|xp| format!("{xp} XP"));
    ids.number([time, xp].into_iter().flatten().collect::<Vec<_>>().join(" · "))
}

pub fn stack(item: ItemKey, count: u32) -> Stack {
    Stack { item, count: count.max(1), components: String::new() }
}

fn stack_of(item: &ItemStack) -> Stack {
    stack(item.item(), item.count())
}

/// An ingredient's items, in the game's display order.
fn stacks_of(ids: &Ids, ingredient: &Ingredient, count: u32) -> Vec<Stack> {
    let mut order: Vec<&String> = ingredient.order.iter().collect();
    if order.is_empty() {
        order = ingredient.items.iter().collect();
        order.sort();
    }
    order.into_iter().filter_map(|id| ids.key(id)).take(CYCLE).map(|key| stack(key, count)).collect()
}

fn template_stacks(ids: &Ids, template: &RecipeTemplate, input: &Ingredient) -> Vec<Stack> {
    match template.item.as_deref().and_then(|id| ids.key(id)) {
        Some(key) => vec![stack(key, template.count)],
        None => stacks_of(ids, input, template.count),
    }
}

fn result(stacks: Vec<Stack>) -> RecipeResult {
    RecipeResult::new(stacks)
}

fn grid_view(grid: &Grid, slots: Vec<Vec<Stack>>, results: Vec<RecipeResult>) -> RecipeView {
    let cells = grid.cells.iter().map(|cell| cell.and_then(|i| slots.get(i).cloned()).unwrap_or_default()).collect();
    let mut view = RecipeView::new(RecipeLayout::Grid, cells, results);
    view.width = grid.width;
    view.height = grid.height;
    view
}

/// A shapeless crafting table recipe, on the full grid.
fn shapeless(slots: Vec<Vec<Stack>>, results: Vec<RecipeResult>) -> RecipeView {
    grid_view(&layout::on_crafting_grid(&layout::shapeless_square(slots.len())), slots, results)
}

/// A duration in ticks, as readable seconds: "10 s", "12.5 s".
pub fn seconds(ticks: u64) -> String {
    if ticks.is_multiple_of(20) { format!("{} s", ticks / 20) } else { format!("{:.1} s", ticks as f64 / 20.0) }
}

fn view_of(host: &dyn ClientHost, ids: &Ids, recipe: &Recipe) -> Option<RecipeView> {
    let kind = recipe.kind.as_str();
    if let Some(rule) = &recipe.rule {
        return rule_view(ids, rule);
    }
    if !recipe.ingredients.is_empty() || !recipe.results.is_empty() {
        let slots: Vec<Vec<Stack>> = recipe.ingredients.iter().map(|i| stacks_of(ids, i, 1)).collect();
        let results = vec![result(recipe.results.iter().map(stack_of).collect())];
        if kinds::is_cooking(kind) {
            let mut view = RecipeView::new(RecipeLayout::Cooking, slots, results);
            view.note = cooking_note(ids, recipe.cooking_time.map(u64::from), recipe.experience);
            return Some(view);
        }
        if kind == "minecraft:crafting" || recipe.json.get("pattern").is_some() {
            // The crafting table grid is always shown in full, as in JEI.
            return Some(match layout::shaped_grid(&recipe.json, slots.len()) {
                Some(grid) => grid_view(&layout::on_crafting_grid(&grid), slots, results),
                None => shapeless(slots, results),
            });
        }
        return Some(grid_view(&layout::shapeless_grid(slots.len()), slots, results));
    }
    generic_view(host, ids, &recipe.json)
}

fn rule_view(ids: &Ids, rule: &RecipeRule) -> Option<RecipeView> {
    let one = |i: &Ingredient| stacks_of(ids, i, 1);
    let made = |t: &RecipeTemplate, i: &Ingredient| template_stacks(ids, t, i);
    Some(match rule {
        RecipeRule::Stonecutting { input, result: out } => {
            RecipeView::new(RecipeLayout::Single, vec![one(input)], vec![result(vec![stack_of(out)])])
        }
        RecipeRule::SmithingTransform { template, base, addition, result: out } => RecipeView::new(
            RecipeLayout::Smithing,
            vec![
                template.as_ref().map(one).unwrap_or_default(),
                one(base),
                addition.as_ref().map(one).unwrap_or_default(),
            ],
            vec![result(made(out, base))],
        ),
        RecipeRule::SmithingTrim { template, base, addition, .. } => RecipeView::new(
            RecipeLayout::Smithing,
            vec![one(template), one(base), one(addition)],
            vec![result(stacks_of(ids, base, 1))],
        ),
        RecipeRule::Transmute { input, material, min, result: out, .. } => {
            let mut slots = vec![one(input)];
            slots.extend(std::iter::repeat_n(one(material), (*min).max(1)));
            shapeless(slots, vec![result(made(out, input))])
        }
        RecipeRule::Dye { target, dye, result: out } => {
            shapeless(vec![one(target), one(dye)], vec![result(made(out, target))])
        }
        RecipeRule::Imbue { source, material, result: out } => {
            let m = one(material);
            let slots =
                vec![m.clone(), m.clone(), m.clone(), m.clone(), one(source), m.clone(), m.clone(), m.clone(), m];
            let grid = Grid { width: 3, height: 3, cells: (0..9).map(Some).collect() };
            grid_view(&grid, slots, vec![result(made(out, material))])
        }
        RecipeRule::ShieldDecoration { banner, target, result: out } => {
            shapeless(vec![one(banner), one(target)], vec![result(made(out, target))])
        }
        RecipeRule::BannerDuplicate { banner, result: out } => {
            shapeless(vec![one(banner), one(banner)], vec![result(made(out, banner))])
        }
        RecipeRule::BookCloning { source, material, result: out, .. } => {
            shapeless(vec![one(source), one(material)], vec![result(made(out, source))])
        }
        RecipeRule::MapExtending { map, material, result: out } => {
            let m = one(material);
            let slots = vec![m.clone(), m.clone(), m.clone(), m.clone(), one(map), m.clone(), m.clone(), m.clone(), m];
            let grid = Grid { width: 3, height: 3, cells: (0..9).map(Some).collect() };
            grid_view(&grid, slots, vec![result(made(out, map))])
        }
        RecipeRule::DecoratedPot { back, left, right, front, result: out } => {
            let grid = Grid {
                width: 3,
                height: 3,
                cells: vec![None, Some(0), None, Some(1), None, Some(2), None, Some(3), None],
            };
            grid_view(&grid, vec![one(back), one(left), one(right), one(front)], vec![result(made(out, back))])
        }
        RecipeRule::FireworkRocket { shell, fuel, result: out, .. } => {
            shapeless(vec![one(shell), one(fuel)], vec![result(made(out, shell))])
        }
        RecipeRule::FireworkStar { dye, fuel, result: out, .. } => {
            shapeless(vec![one(fuel), one(dye)], vec![result(made(out, fuel))])
        }
        RecipeRule::FireworkStarFade { dye, target, result: out } => {
            shapeless(vec![one(target), one(dye)], vec![result(made(out, target))])
        }
        // Repairing depends on the items put in, and rules yet to come are unknown: nothing
        // fixed to show.
        _ => return None,
    })
}

/// A recipe of another mod's recipe type, read from its file.
fn generic_view(host: &dyn ClientHost, ids: &Ids, json: &Value) -> Option<RecipeView> {
    let parts = layout::generic(json);
    let mut slots = Vec::new();
    for input in &parts.inputs {
        let text = input.json.to_string();
        let Ok(Some(ingredient)) = host.recipe_ingredient(&text) else { continue };
        let stacks = stacks_of(ids, &ingredient, input.count);
        if !stacks.is_empty() {
            slots.push(stacks);
        }
    }
    let mut results = Vec::new();
    for output in parts.outputs.iter().take(4) {
        let text = output.json.to_string();
        let Ok(Some(item)) = host.recipe_result(&text) else { continue };
        let mut r = result(vec![stack_of(&item)]);
        r.chance = output.chance;
        results.push(r);
    }
    // The fluids the game knows, at most eight on each side.
    let fluid = |f: &layout::GenericFluid| host.fluid_key(&f.id).map(|key| FluidStack::new(key, f.amount));
    let fluid_inputs: Vec<FluidStack> = parts.fluid_inputs.iter().filter_map(fluid).take(8).collect();
    let fluid_outputs: Vec<FluidStack> = parts.fluid_outputs.iter().filter_map(fluid).take(8).collect();
    if (slots.is_empty() && fluid_inputs.is_empty()) || (results.is_empty() && fluid_outputs.is_empty()) {
        return None;
    }
    let mut view = if slots.len() <= 1 {
        RecipeView::new(RecipeLayout::Single, slots, results)
    } else {
        shapeless_wide(slots, results)
    };
    view.fluid_inputs = fluid_inputs;
    view.fluid_outputs = fluid_outputs;
    let time = parts.ticks.filter(|t| *t > 0).map(seconds);
    let energy = parts.energy.filter(|e| *e > 0).map(|e| format!("{e} FE"));
    view.note = ids.number([time, energy].into_iter().flatten().collect::<Vec<_>>().join(" · "));
    Some(view)
}

/// A machine's inputs: three per row, as many rows as needed (27 at most).
fn shapeless_wide(mut slots: Vec<Vec<Stack>>, results: Vec<RecipeResult>) -> RecipeView {
    slots.truncate(27);
    let width = slots.len().min(3) as u32;
    let height = slots.len().div_ceil(3).min(3) as u32;
    let mut view = RecipeView::new(RecipeLayout::Grid, slots, results);
    view.width = width;
    view.height = height;
    view
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn seconds_read_well() {
        assert_eq!(seconds(200), "10 s");
        assert_eq!(seconds(250), "12.5 s");
    }
}
