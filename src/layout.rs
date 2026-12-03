//! Reading a recipe's shape from its file, with no dependency on the game.
//!
//! The game gives a shaped recipe's ingredients as "non-empty slots, row by row": the grid is
//! rebuilt from the file's `pattern`. For another mod's recipe type, the game only gives the
//! file: we look there for inputs and outputs under their usual key names (`ingredients`,
//! `input`, `result`, `outputs`…), then the game reads each one (`recipe_ingredient`,
//! `recipe_result`).

use mod_api::serde_json::{Map, Value, json};

/// A crafting table grid: its size and, for each slot (row by row), the index of the ingredient
/// it shows, or `None` for an empty slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<Option<usize>>,
}

/// A shaped recipe's grid, from its file's `pattern`, if it does have exactly `ingredients`
/// filled slots.
pub fn shaped_grid(recipe: &Value, ingredients: usize) -> Option<Grid> {
    let rows: Vec<&str> = recipe.get("pattern")?.as_array()?.iter().filter_map(Value::as_str).collect();
    let height = rows.len();
    let width = rows.iter().map(|row| row.chars().count()).max()?;
    if height == 0 || height > 3 || width == 0 || width > 3 {
        return None;
    }
    let mut next = 0;
    let mut cells = Vec::with_capacity(width * height);
    for row in &rows {
        let mut chars = row.chars();
        for _ in 0..width {
            match chars.next() {
                Some(c) if c != ' ' => {
                    cells.push(Some(next));
                    next += 1;
                }
                _ => cells.push(None),
            }
        }
    }
    (next == ingredients).then_some(Grid { width: width as u32, height: height as u32, cells })
}

/// The grid of a shapeless recipe with `count` ingredients: the smallest one that fits them
/// (1 × 1, 2 × 1, 2 × 2, 3 × 2, 3 × 3), filled row by row. Beyond 9, the game adds rows
/// below the grid.
pub fn shapeless_grid(count: usize) -> Grid {
    let (width, height) = match count {
        0 | 1 => (1, 1),
        2 => (2, 1),
        3 | 4 => (2, 2),
        5 | 6 => (3, 2),
        _ => (3, 3),
    };
    Grid { width, height, cells: (0..count).map(Some).collect() }
}

/// The grid of a shapeless crafting table recipe, filled the way JEI does: 1 × 1 for one
/// ingredient, 2 × 2 up to four, 3 × 3 beyond. More than 9 ingredients do not fit the crafting
/// table: they get the grid of [`shapeless_grid`].
pub fn shapeless_square(count: usize) -> Grid {
    let size = match count {
        0 | 1 => 1,
        2..=4 => 2,
        5..=9 => 3,
        _ => return shapeless_grid(count),
    };
    let mut cells: Vec<Option<usize>> = (0..count).map(Some).collect();
    cells.resize(size * size, None);
    Grid { width: size as u32, height: size as u32, cells }
}

/// The crafting table's 3 × 3 grid, always in full, with a smaller recipe placed where JEI puts
/// it (`CraftingGridHelper.getCraftingIndex`): one column in the middle, one row in the middle,
/// two columns on the left, two rows at the bottom, a single slot in the center.
pub fn on_crafting_grid(grid: &Grid) -> Grid {
    let (width, height) = (grid.width as usize, grid.height as usize);
    if width > 3 || height > 3 || grid.cells.len() > 9 || (width, height) == (3, 3) {
        return grid.clone();
    }
    let mut cells = vec![None; 9];
    for (i, cell) in grid.cells.iter().enumerate() {
        let index = match (width, height) {
            (1, 1) => 4,
            (1, _) => i * 3 + 1,
            (_, 1) => i + 3,
            (2, _) => i + i / 2,
            _ => i + 3,
        };
        if let Some(slot) = cells.get_mut(index) {
            *slot = *cell;
        }
    }
    Grid { width: 3, height: 3, cells }
}

/// An input found in a mod recipe's file: the ingredient as JSON, the way the game reads it,
/// and the amount required.
#[derive(Clone, Debug, PartialEq)]
pub struct GenericInput {
    pub json: Value,
    pub count: u32,
}

/// An output found in the file: the stack in the game's `result` format (`id`, `count`,
/// `components`), and its chance as a percentage when it is not guaranteed.
#[derive(Clone, Debug, PartialEq)]
pub struct GenericOutput {
    pub json: Value,
    pub chance: Option<f32>,
}

/// A fluid found in the file: its id and its amount in millibuckets.
#[derive(Clone, Debug, PartialEq)]
pub struct GenericFluid {
    pub id: String,
    pub amount: u32,
}

/// What we can read from the file of another mod's recipe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generic {
    pub inputs: Vec<GenericInput>,
    pub outputs: Vec<GenericOutput>,
    pub fluid_inputs: Vec<GenericFluid>,
    pub fluid_outputs: Vec<GenericFluid>,
    /// Duration in ticks.
    pub ticks: Option<u64>,
    /// Energy consumed (FE).
    pub energy: Option<u64>,
}

/// Keys for a single input: the value is one ingredient (a list there is a choice).
const SINGLE_INPUTS: &[&str] =
    &["ingredient", "input", "template", "base", "addition", "catalyst", "item_input", "input_item", "itemInput"];
/// Keys for a list of inputs: each element is an ingredient.
const LIST_INPUTS: &[&str] = &["ingredients", "inputs", "item_inputs", "itemInputs"];
const SINGLE_OUTPUTS: &[&str] = &["result", "output", "item_output", "output_item", "itemOutput"];
const LIST_OUTPUTS: &[&str] = &["results", "outputs", "item_outputs", "itemOutputs"];
/// Fluid keys, inputs then outputs: one fluid, or a list. A fluid can also appear among the item
/// inputs and outputs (`{"fluid": "minecraft:water", "amount": 250}`).
const FLUID_INPUTS: &[&str] = &[
    "fluid",
    "fluid_input",
    "fluidInput",
    "input_fluid",
    "inputFluid",
    "fluid_ingredient",
    "fluidIngredient",
    "fluids",
    "fluid_inputs",
    "fluidInputs",
    "input_fluids",
    "inputFluids",
];
const FLUID_OUTPUTS: &[&str] = &[
    "fluid_output",
    "fluidOutput",
    "output_fluid",
    "outputFluid",
    "fluid_result",
    "fluidResult",
    "fluid_outputs",
    "fluidOutputs",
    "output_fluids",
    "outputFluids",
];
const TIME_KEYS: &[&str] = &[
    "processingtime",
    "processing_time",
    "processingTime",
    "cookingtime",
    "cooking_time",
    "cookingTime",
    "duration",
    "time",
    "ticks",
];
const ENERGY_KEYS: &[&str] = &["energy", "energy_required", "energyRequired", "power"];

pub fn generic(recipe: &Value) -> Generic {
    let Some(object) = recipe.as_object() else { return Generic::default() };
    let mut parts = Generic::default();
    let listed = |key: &str| -> Vec<&Value> {
        match object.get(key) {
            Some(Value::Array(items)) if LIST_INPUTS.contains(&key) || LIST_OUTPUTS.contains(&key) => {
                items.iter().collect()
            }
            Some(value) => vec![value],
            None => Vec::new(),
        }
    };
    for value in SINGLE_INPUTS.iter().chain(LIST_INPUTS).flat_map(|key| listed(key)) {
        if is_fluid(value) {
            parts.fluid_inputs.extend(fluids(value));
        } else {
            parts.inputs.extend(input(value));
        }
    }
    for value in SINGLE_OUTPUTS.iter().chain(LIST_OUTPUTS).flat_map(|key| listed(key)) {
        if is_fluid(value) {
            parts.fluid_outputs.extend(fluids(value));
        } else {
            parts.outputs.extend(output(value, None));
        }
    }
    for key in FLUID_INPUTS {
        parts.fluid_inputs.extend(object.get(*key).map(fluids).unwrap_or_default());
    }
    for key in FLUID_OUTPUTS {
        parts.fluid_outputs.extend(object.get(*key).map(fluids).unwrap_or_default());
    }
    parts.ticks = TIME_KEYS.iter().find_map(|key| object.get(*key).and_then(Value::as_u64));
    parts.energy = ENERGY_KEYS.iter().find_map(|key| object.get(*key).and_then(Value::as_u64));
    parts
}

fn count_of(object: &Map<String, Value>) -> u32 {
    ["count", "amount"]
        .iter()
        .find_map(|key| object.get(*key).and_then(Value::as_u64))
        .map_or(1, |n| n.clamp(1, 9999) as u32)
}

/// An ingredient, possibly with an amount (`{"ingredient": …, "count": 2}`), or old-style
/// (`{"item": "minecraft:stone"}`, `{"tag": "minecraft:logs"}`), turned into what the game reads.
fn input(value: &Value) -> Option<GenericInput> {
    match value {
        Value::String(_) | Value::Array(_) => Some(GenericInput { json: value.clone(), count: 1 }),
        Value::Object(object) => {
            let count = count_of(object);
            for inner in ["ingredient", "basePredicate", "base_ingredient"] {
                if let Some(inner) = object.get(inner) {
                    return input(inner).map(|i| GenericInput { count, ..i });
                }
            }
            if let Some(Value::String(item)) = object.get("item") {
                return Some(GenericInput { json: Value::String(item.clone()), count });
            }
            if let Some(Value::String(tag)) = object.get("tag") {
                let tag = tag.trim_start_matches('#');
                return Some(GenericInput { json: Value::String(format!("#{tag}")), count });
            }
            // An ingredient of its own kind (`type`): the game may know how to read it.
            object.contains_key("type").then(|| GenericInput { json: value.clone(), count })
        }
        _ => None,
    }
}

/// An output, turned into the game's `result` format: `"minecraft:stone"`, `{"id", "count"}`,
/// old-style `{"item": "…", "count"}`, or wrapped with a chance
/// (`{"item": {…}, "chance": 0.5}`, `{"output": {…}, "chance": 25}`).
fn output(value: &Value, chance: Option<f32>) -> Option<GenericOutput> {
    match value {
        Value::String(id) => Some(GenericOutput { json: json!({ "id": id }), chance }),
        Value::Object(object) => {
            let chance = chance.or_else(|| {
                ["chance", "probability"].iter().find_map(|key| object.get(*key).and_then(Value::as_f64)).map(percent)
            });
            for inner in ["item", "stack", "output", "result"] {
                if let Some(inner @ Value::Object(_)) = object.get(inner) {
                    return output(inner, chance);
                }
            }
            let id = match (object.get("id"), object.get("item")) {
                (Some(Value::String(id)), _) | (None, Some(Value::String(id))) => id.clone(),
                _ => return None,
            };
            let mut stack = Map::new();
            stack.insert("id".into(), Value::String(id));
            let count = count_of(object);
            if count > 1 {
                stack.insert("count".into(), json!(count.min(99)));
            }
            if let Some(components) = object.get("components") {
                stack.insert("components".into(), components.clone());
            }
            Some(GenericOutput { json: Value::Object(stack), chance })
        }
        _ => None,
    }
}

/// An input or output that is a fluid: `{"fluid": …}`, with no item.
fn is_fluid(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("fluid").is_some_and(|fluid| fluid.is_string() || fluid.is_object())
            && !object.contains_key("item")
            && !object.contains_key("id")
    })
}

/// Fluids: `{"fluid": "minecraft:water", "amount": 250}` (or `"id"`), wrapped
/// (`{"fluid": {"id": …}, "amount": 250}`), a bare id (one bucket: 1000 mB) or a list. Fluid
/// tags are not read.
fn fluids(value: &Value) -> Vec<GenericFluid> {
    match value {
        Value::String(id) => vec![GenericFluid { id: id.clone(), amount: 1000 }],
        Value::Array(list) => list.iter().flat_map(fluids).collect(),
        Value::Object(object) => {
            let amount = ["amount", "count"].iter().find_map(|key| object.get(*key).and_then(Value::as_u64));
            let with_amount = |fluid: GenericFluid| GenericFluid {
                amount: amount.map_or(fluid.amount, |n| n.min(u64::from(u32::MAX)) as u32),
                ..fluid
            };
            match ["fluid", "id", "FluidName"].iter().find_map(|key| object.get(*key)) {
                Some(Value::String(id)) => vec![with_amount(GenericFluid { id: id.clone(), amount: 1000 })],
                Some(inner @ Value::Object(_)) => fluids(inner).into_iter().map(with_amount).collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// A chance as a fraction (0.25) or already as a percentage (25), as a percentage.
fn percent(chance: f64) -> f32 {
    let p = if chance <= 1.0 { chance * 100.0 } else { chance };
    p.clamp(0.0, 100.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaped_pattern_places_ingredients_in_their_cells() {
        // A pickaxe: 5 filled slots.
        let recipe = json!({ "pattern": ["XXX", " # ", " # "] });
        let grid = shaped_grid(&recipe, 5).unwrap();
        assert_eq!((grid.width, grid.height), (3, 3));
        assert_eq!(grid.cells, vec![Some(0), Some(1), Some(2), None, Some(3), None, None, Some(4), None]);
    }

    #[test]
    fn short_rows_are_padded_and_wrong_counts_refused() {
        let recipe = json!({ "pattern": ["#", "##"] });
        let grid = shaped_grid(&recipe, 3).unwrap();
        assert_eq!((grid.width, grid.height), (2, 2));
        assert_eq!(grid.cells, vec![Some(0), None, Some(1), Some(2)]);
        assert!(shaped_grid(&recipe, 4).is_none());
        assert!(shaped_grid(&json!({}), 1).is_none());
    }

    #[test]
    fn shapeless_picks_the_smallest_grid() {
        assert_eq!((shapeless_grid(1).width, shapeless_grid(1).height), (1, 1));
        assert_eq!((shapeless_grid(2).width, shapeless_grid(2).height), (2, 1));
        assert_eq!((shapeless_grid(4).width, shapeless_grid(4).height), (2, 2));
        assert_eq!((shapeless_grid(9).width, shapeless_grid(9).height), (3, 3));
        assert_eq!(shapeless_grid(9).cells.len(), 9);
    }

    #[test]
    fn a_small_recipe_sits_in_the_full_crafting_grid_as_jei_places_it() {
        let place = |width, height, filled: usize| {
            let grid = Grid { width, height, cells: (0..filled).map(Some).collect() };
            let full = on_crafting_grid(&grid);
            assert_eq!((full.width, full.height, full.cells.len()), (3, 3, 9));
            full.cells.iter().enumerate().filter(|(_, c)| c.is_some()).map(|(i, _)| i).collect::<Vec<_>>()
        };
        // Planks: in the center. A stick (1 × 2): the middle column.
        assert_eq!(place(1, 1, 1), [4]);
        assert_eq!(place(1, 2, 2), [1, 4]);
        // A crafting table (2 × 2): top left. A door (2 × 3): the two left columns.
        assert_eq!(place(2, 2, 4), [0, 1, 3, 4]);
        assert_eq!(place(2, 3, 6), [0, 1, 3, 4, 6, 7]);
        // A slab (3 × 1): the middle row. A bed (3 × 2): the two bottom rows.
        assert_eq!(place(3, 1, 3), [3, 4, 5]);
        assert_eq!(place(3, 2, 6), [3, 4, 5, 6, 7, 8]);
        // Shapeless: two ingredients at the top left, as in JEI.
        assert_eq!(
            on_crafting_grid(&shapeless_square(2)).cells,
            [Some(0), Some(1), None, None, None, None, None, None, None]
        );
        assert_eq!(shapeless_square(12), shapeless_grid(12));
    }

    #[test]
    fn generic_reads_common_machine_files() {
        // Create-style: a list of ingredients, outputs with a chance, a duration.
        let recipe = json!({
            "type": "create:crushing",
            "ingredients": [{ "item": "minecraft:cobblestone" }, { "tag": "#c:ores", "count": 2 }],
            "results": [{ "item": "minecraft:gravel" }, { "item": "minecraft:flint", "chance": 0.25 }],
            "processingTime": 250
        });
        let parts = generic(&recipe);
        assert_eq!(
            parts.inputs,
            vec![
                GenericInput { json: json!("minecraft:cobblestone"), count: 1 },
                GenericInput { json: json!("#c:ores"), count: 2 },
            ]
        );
        assert_eq!(parts.outputs[0], GenericOutput { json: json!({ "id": "minecraft:gravel" }), chance: None });
        assert_eq!(parts.outputs[1].chance, Some(25.0));
        assert_eq!(parts.ticks, Some(250));
    }

    #[test]
    fn generic_reads_sized_and_wrapped_forms() {
        let recipe = json!({
            "input": { "ingredient": "#minecraft:logs", "count": 4 },
            "output": { "id": "minecraft:charcoal", "count": 3 },
            "energy": 4000
        });
        let parts = generic(&recipe);
        assert_eq!(parts.inputs, vec![GenericInput { json: json!("#minecraft:logs"), count: 4 }]);
        assert_eq!(parts.outputs[0].json, json!({ "id": "minecraft:charcoal", "count": 3 }));
        assert_eq!(parts.energy, Some(4000));

        let wrapped = json!({ "result": { "output": { "item": "minecraft:diamond" }, "chance": 10 } });
        let parts = generic(&wrapped);
        assert_eq!(
            parts.outputs,
            vec![GenericOutput { json: json!({ "id": "minecraft:diamond" }), chance: Some(10.0) }]
        );
    }

    #[test]
    fn generic_reads_fluids_beside_items_or_on_their_own() {
        // Create-style: a fluid among the ingredients and the results.
        let mixing = json!({
            "ingredients": [{ "item": "minecraft:sugar" }, { "fluid": "minecraft:water", "amount": 250 }],
            "results": [{ "fluid": "create:tea", "amount": 250 }]
        });
        let parts = generic(&mixing);
        assert_eq!(parts.inputs.len(), 1);
        assert_eq!(parts.fluid_inputs, vec![GenericFluid { id: "minecraft:water".into(), amount: 250 }]);
        assert_eq!(parts.fluid_outputs, vec![GenericFluid { id: "create:tea".into(), amount: 250 }]);
        assert!(parts.outputs.is_empty());

        // Custom keys, a wrapped fluid, one bucket by default.
        let melting = json!({
            "input": "minecraft:cobblestone",
            "fluidOutput": { "fluid": { "id": "minecraft:lava" }, "amount": 100 },
            "fluid_input": "minecraft:water"
        });
        let parts = generic(&melting);
        assert_eq!(parts.fluid_outputs, vec![GenericFluid { id: "minecraft:lava".into(), amount: 100 }]);
        assert_eq!(parts.fluid_inputs, vec![GenericFluid { id: "minecraft:water".into(), amount: 1000 }]);
    }

    #[test]
    fn generic_ignores_unknown_files() {
        assert_eq!(generic(&json!({ "type": "x:y", "foo": 1 })), Generic::default());
        assert_eq!(generic(&json!([1, 2])), Generic::default());
    }
}
