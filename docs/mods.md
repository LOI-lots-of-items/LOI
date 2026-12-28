# LOI and other mods

A mod has nothing to write for LOI: what it already declares for Minecraft and Horizon is enough. It can add a few details through data and lang files, without depending on LOI: when LOI is not installed, those files do no harm.

## What works on its own

### Items

Every registered item is in the list, after vanilla's. Its tooltip ends with the mod's name, taken from its namespace (`my_mod` → "My mod").

### Recipes

LOI reads every recipe type the game knows (`recipe_types`). When the server has LOI, it sends the players the recipes of all types (`datapack_sync`): the world's data packs and the mods' machines included.

A recipe is drawn from, in order:

1. **Its rule**, when the game knows it: stonecutter, smithing, special crafting recipes.
2. **The display its mod declares for the recipe book** (the `recipe_book_categories` hook, `RecipeBookCategory::displays`). LOI takes the first display of each recipe:

   | Display | In LOI |
   | --- | --- |
   | `Shaped` | the grid, at its size |
   | `Shapeless` | one slot for a single input, otherwise three per row |
   | `Furnace` | one input over a flame, the cooking time and XP |
   | `Stonecutter` | one input |
   | `Smithing` | template, base, addition |

   The items, stacks and tags of the slots are read; a wrapper (`WithRemainder`, `Dyed`…) shows the item it wraps; `AnyFuel` shows nothing.
3. **Its ingredients and results**, when the game provides them (crafting table, furnaces).
4. **Its file**, under the field names mods commonly use:

   | What | Keys read |
   | --- | --- |
   | One input | `ingredient`, `input`, `template`, `base`, `addition`, `catalyst`, `item_input`, `input_item`, `itemInput` |
   | Inputs | `ingredients`, `inputs`, `item_inputs`, `itemInputs` |
   | One output | `result`, `output`, `item_output`, `output_item`, `itemOutput` |
   | Outputs | `results`, `outputs`, `item_outputs`, `itemOutputs` |
   | Input fluids | `fluid`, `fluid_input`, `fluidInput`, `input_fluid`, `fluid_ingredient`, `fluids`, `fluid_inputs`… |
   | Output fluids | `fluid_output`, `fluidOutput`, `output_fluid`, `fluid_result`, `fluid_outputs`… |
   | Duration (ticks) | `processingTime`, `processing_time`, `cookingTime`, `cooking_time`, `duration`, `time`, `ticks` |
   | Energy (FE) | `energy`, `energy_required`, `energyRequired`, `power` |

   - An input is read like a game ingredient (`"minecraft:stone"`, `"#minecraft:logs"`, a list), optionally with a count (`{"ingredient": …, "count": 2}`) or in the older forms (`{"item": …}`, `{"tag": …}`).
   - An output is read like a recipe's `result` (`{"id", "count", "components"}`). Its chance comes from `chance` or `probability`, as a fraction (`0.25`) or a percentage (`25`).
   - A fluid is `{"fluid": "minecraft:water", "amount": 250}` (or `"id"`), also among item inputs and outputs. A bare id counts as one bucket (1000 mB). Fluid tags are not read.

   One input gives a "one input → outputs" recipe; several are laid out three per row. At most four outputs, and eight fluids on each side.

### Loot

The loot tables of your mobs (`loot_table/entities/<mob>.json`) and blocks (`loot_table/blocks/<block>.json`) fill the **Mob loot** and **Block drops** tabs; `loot_table/chests/…` and `loot_table/archaeology/…` fill **Chest loot** and **Archaeology**, titled by the lang key `loi.place.<namespace>.<path>` (`/` written as `.`), or by the end of their path. A mob is drawn with its own renderer, and the uses of its egg show its loot when the egg is named `<mob>_spawn_egg`. A block that simply drops itself is left out.

### Workstations

They are a type's tab icon, the column on the left of the recipe window, and a workstation's "uses" (every recipe of its type). For a mod's type, LOI takes:

1. the workstations (`station`) its recipe book displays name;
2. the icon of its recipe book category;
3. an item with the same id as the type (`mymod:crusher` for the type `mymod:crusher`).

### The "+" button

The "+" asks the server to fill the open menu (`transfer_recipe_id`). The server first asks the `menu_transfer` part of a mod's menu. A machine that can receive a recipe is therefore filled from LOI, just as from the recipe book.

The "+" of a mod's recipe type only works in the menu its recipe book category declares (`target_menu`), unless the server answers that another menu takes it.

## What a mod can add

### Hide items

Technical items (internal blocks, debug items) are hidden from the list with the tag shared by recipe viewers, which JEI, EMI and REI also respect:

`data/c/tags/item/hidden_from_recipe_viewers.json`

```json
{
  "values": ["mymod:internal_block", "mymod:debug_tool"]
}
```

A hidden item still shows in recipes and bookmarks.

### Name a recipe type

A tab's name comes from the first of these lang keys that exists (the path's `/` becomes `.`):

1. `loi.kind.<namespace>.<path>`
2. `recipe_type.<namespace>.<path>`
3. `emi.category.<namespace>.<path>`
4. `<namespace>.recipe.<path>`
5. `<namespace>.jei.<path>`
6. `jei.<namespace>.<path>`
7. `gui.<namespace>.category.<path>`
8. `container.<namespace>.<path>`
9. `block.<namespace>.<path>`

A mod that already names its categories for JEI or EMI therefore has nothing to add. Without any of them, the name comes from the id: `mymod:ore_crusher` → "Ore crusher".

```json
{
  "loi.kind.mymod.ore_crusher": "Ore Crusher"
}
```

### Tell how to get an item

An **Information** page, the last tab of an item's recipes, tells how to get it: useful for an item that no recipe makes (found, traded, fished, built in the world). The text is the lang key `loi.info.<namespace>.<item>`, translated like any other; `\n` starts a new line, `\n\n` a new paragraph.

```json
{
  "loi.info.mymod.meteorite_shard": "Falls from the sky during thunderstorms at night.\n\nMine it with an iron pickaxe."
}
```

A resource pack can add some for any mod, and a player in `config/loi/info.json`.
