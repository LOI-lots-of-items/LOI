# Developing LOI

LOI is a flat native mod project: `horizon-mod.toml`, `Cargo.toml`, `Cargo.lock`, `src/` and `assets/`. The Horizon modding docs cover the tools used here, in particular *Native mods: building and shipping*.

## Build and test

The mod pins its Horizon build in `horizon-mod.toml` (`[native]`). The launcher compiles it against that build, with its own Rust toolchain.

```sh
# Unit tests (fast, without the game)
cargo test

# Check the mod against its pinned SDK (fetched into .horizon/sdk/) and the package rules
cargo horizon-mod check

# Lint and formatting (src/rustfmt.toml: 120 columns)
cargo clippy --all-targets
cargo fmt

# Build the mod into an instance; the instance plays the result at its next launch
horizon-launcher native-build . --instance <INSTANCE> --trust-native-code
```

- `.horizon/` holds the pinned SDK and is ignored by git.
- `Cargo.lock` is the mod's registry dependency lock: the launcher refuses a dependency graph that differs from it. Regenerate it with `horizon-launcher native-lock .` (add `--update-lock` to pick new versions), never with `cargo update`.
- The launcher packages `src/`, `assets/`, `data/`, the Cargo files, the manifest and top-level `README*`/`LICENSE*` files. Other files (`docs/`, `CHANGELOG.md`) are skipped, but a `.rs` or `.toml` outside `src/` is refused: that is why `rustfmt.toml` lives in `src/`.
- On a local developer build of Horizon, point the launcher at its SDK and base version: `HORIZON_LAUNCHER_DEVELOPER_SDK=<sdk folder> horizon-launcher native-build . --version <developer tag> --instance <INSTANCE> --trust-native-code`.
- To use LOI beside another mod you are developing, build both into the same instance from a folder that holds both mod folders: `native-build` takes a mod folder or a folder of them.

## Test in game

Use a dedicated test instance and world rather than one you play in. Launch it with the control socket, then drive the game with `horizon-ctl` (it sits beside the game program of the installed version):

```sh
horizon-launcher play --instance <INSTANCE> --world <WORLD> --arg --control --arg --control-socket --arg <SOCKET>
horizon-ctl --socket <SOCKET> wait-ready
horizon-ctl --socket <SOCKET> open-inventory
horizon-ctl --socket <SOCKET> screenshot shot.png
```

- LOI keeps its data in the instance: `config/loi/` (bookmarks, past searches, window position, player notes) and `horizon-mods/.horizon-mod-data/loi/` (settings). Back them up before a test and put them back after.
- Prefer a creative world, and leave it in creative: a survival world left at night may kill the player before the next test.
- LOI's panel is not in `ui`: aim at GUI coordinates (`click-at`, `drag-at`, `scroll-at X Y 0` to hover). A slot is 18 GUI pixels.
- The search field takes every key while it has focus: Escape or a click elsewhere takes it back.
- `key` sends no character and `type` sends no key; neither teaches the game the keyboard layout.
- `drag-at` sends its whole drag between two frames: a good test for code that assumes a frame between two events.
- Renaming the mod id makes Horizon ask, at the next opening of a world saved with the old id, whether to back it up and open it.

## How it works

LOI draws its own panel over the open screen, like JEI:

- drawing goes through `screen_render_post`;
- clicks, the mouse wheel, keys and typing go through the `screen_*_pre` hooks.

Each frame keeps its clickable areas (`Frame`): the next frame's clicks refer to them. A click on an item acts on release, as in JEI; pressing then moving drags it.

A key that LOI takes leaves no character behind: Ctrl + F focuses the search without typing an "f".

Whatever writes to the game (the "+", give mode, questions to the server) waits for the next tick (`Pending`), the only time the client can write.

The drawings use the JEI images the game ships (`horizon/jei/…`: buttons, arrows, wrench), otherwise Minecraft's. Windows and slots are drawn like Minecraft's.

On the server:

- `datapack_sync` asks for **every** recipe type to be sent to the player: the client sees the world's data packs and the mods' machines;
- the server rereads the players' operator rights every second and sends them when they change, through an optional payload (`loi:can_give`). A server without LOI accepts the client, which then gives items in creative mode only;
- `loot_table_load` hears every loot table with the changes of data packs and of the mods before LOI; once they are all loaded, `loot::read` boils them down to what each mob, block, chest… gives at each level of Looting or Fortune, sent to each player in parts (`loi:loot`), and again after `/reload`. The client never has loot tables: on a server without LOI, these tabs do not exist.

The client rebuilds its database when joining a world, when the server's recipes arrive (`recipes_received`) or its loot, when resources reload and when the language changes.

| File | Role |
| --- | --- |
| `src/lib.rs` | The hooks. |
| `src/client/mod.rs` | The client's state and entry points: tick, drawing, mouse, keyboard. |
| `src/client/frame.rs` | A frame's clickable areas, what a click there does, their tooltips. |
| `src/client/input.rs` | Clicks and keys. |
| `src/client/lists.rs` | The item list, the search field, the bookmarks. |
| `src/client/marks.rs` | The shown bookmarks and what changes them. |
| `src/client/navigation.rs` | The open recipe page and the history. |
| `src/client/recipe_window.rs` | The recipe window: placement, tabs, workstations, pages. |
| `src/client/recipe.rs` | A drawn recipe and its slots' tooltips. |
| `src/client/settings_popup.rs` | The settings popup. |
| `src/client/station.rs` | The "+" in the open screen. |
| `src/recipes.rs` | The recipe database: each recipe laid out once, "makes X", "uses X" and "by type" indexes. |
| `src/recipes/world.rs` | The tabs LOI fills itself: loot, world interactions, information. |
| `src/displays.rs` | The displays mods declare for the recipe book (pure code, tested). |
| `src/layout.rs` | Reading recipe files: a `pattern`'s grid, the inputs, outputs and fluids of a mod's recipe (pure code, tested). |
| `src/shape.rs` | Where a recipe's slots, arrow and results go (pure code, tested). |
| `src/transfer.rs` | What the "+" would do: workstation, menu, grid size, items (pure code, tested). |
| `src/kinds.rs` | Tab order, vanilla workstations, recipe type names. |
| `src/gui.rs` | Basic drawing: windows, slots, buttons, arrow, tooltips. |
| `src/search.rs` | The search query (pure code, tested). |
| `src/searches.rs` | The past searches: recall and completion (pure code, tested). |
| `src/info.rs` | Item information: lang keys and player notes. |
| `src/loot.rs` | Reading loot tables: how many, how often, what it takes (pure code, tested; `survey` prints what the game's own tables become). |
| `src/mobs.rs` | How large each mob looks, to frame its picture (pure code, tested). |
| `src/lang_tests.rs` | Tests: every text exists in every language, every key of the code has a text. |
| `src/interactions.rs` | Interactions in the world: waxing, scraping, oxidation, stripping, paths, farmland (pure code, tested). |
| `src/bookmarks.rs` | Reading and writing the bookmarks. |
| `src/window.rs` | Where the player moved the recipe window. |
| `src/keys.rs` | Rebindable keys. |
| `src/settings.rs` | Settings. |
| `src/server.rs` | The server side: operator rights and loot, sent to the players. |

The submodules of `client` share its state and types (`use super::*`).

## Verified in game

For 1.0.0, at GUI scale 4 (640 × 360 GUI pixels):

| Feature | Result |
| --- | --- |
| List | 9 columns on the right, pages "1/8", tooltip with the mod name in blue; mouse wheel, next page. |
| Search | Live filtering, clearing, Escape. |
| Recipes and uses | Left click, R and U, on the list, the bookmarks and an inventory slot. |
| Recipe window | Crafting, furnace and stonecutter tabs; workstations on the left; type and page arrows; furnace with flame, cooking time and XP; exactly 176 × 166 over the survival inventory, 195 × 166 over the creative inventory; a single recipe centred. |
| Whole grid | Crafting table at the top left, sticky stick in the middle column, brewing stand in the two bottom rows, two shapeless stones at the top left. |
| "+" button | Four planks go into the 2 × 2 grid, the crafting table comes out, the window closes. On Nightly 2026-12-20, in a crafting table: 4 oak planks in its grid, a crafting table as the result. |
| Greyed "+" (2 × 2 inventory) | Chest minecart: "Missing items", both slots in red. Chest: "Too big for this grid / Needs: Crafting Table". Charcoal: "Not in this station / Needs: Furnace". Crafting table with 8 oak planks: enabled. |
| Focused item | Uses of oak planks: the plank slots show only them; on hover, "Also accepts:" and the other planks, on two rotating pages. |
| Furnace arrow | Grey, then white as cooking progresses. |
| Bookmarks | A adds; dragging to the left adds (first), dragging out removes; kept after a restart; the hint shows when there are none. |
| Recipe bookmarks | The star adds (`{"item", "recipe"}`) and turns gold; on hover, the preview; a click opens "1/1" with that recipe; old bookmarks (a list of ids) still load. |
| Information | R on the copper golem statue: the book tab and its text. |
| Moving the window | Dragged by its top: the creative inventory beside it, no overlay, its tooltips work; dragged past the edge, it stops there and keeps the edge's offset. |
| Recipes per page | At 4: the window grows; uses of stone, 4 per page. At 6 with a single recipe bookmark: "1/1". |
| Reset | The window returns over the inventory, the overlay returns, the button greys out. |
| Hidden items | With a test build hiding the `minecraft:logs` tag, searching "log" finds nothing; the logs still show in the campfire recipe. |
| Settings | Columns 9 → 5 applied immediately and kept after a restart. |
| Keys | Backspace, E and Escape, Ctrl + O, Ctrl + F (without typing an "f"). |
| Give items | Creative: left click, 64 stone; right click, one stair. Survival with op rights: "Gave 64 [Dirt]" through `/give`. Red wrench. |
| Creative inventory | The list, bookmarks and giving work there. |
| French | Titles, settings, tooltips, bookmark hint. |

For 1.1.0, on Nightly 2026-12-28 (builds 0ee5716, then a397cae):

| Feature | Result |
| --- | --- |
| Server without LOI | `play.playhorizon.dev` accepts the player; give mode gives nothing there, without operator rights. |
| World interaction | Copper and honeycomb: the recipe over its note. |
| Mob loot | The mobs drawn, turned to the cursor, whole in their frames; counts, chances, needs. |
| Block drops | Leaves and lapis ore: the tool, the arrow, the enchantment to use or to avoid; the book button through the levels of Fortune. |
| Whole tab | A click on "Mob loot": all the mobs, page after page. |
| Past searches | Kept after quitting the game. |

Not tried in game yet:

- the loot tabs on a dedicated server that has LOI, and the loot tables of mods;

- the displays declared for the recipe book, a type's declared menu, and fluids: no machine mod in the test instance, unit tests only;
- the "+" on a remote server and in a mod's menu;
- the notes of `config/loi/info.json`;
- a recipe bookmark dragged or removed with A, and a bookmarked recipe that disappeared;
- Shift + "+", the mouse wheel over the recipe window and over the tabs;
- the "Give items" row greyed out without rights, and a server without LOI;
- the bookmark key's name on a real AZERTY keyboard ("Q" expected).

## Known limits

- Stacks are sent without their components: potions, tipped arrows and enchanted books show as their base item. The NBT patch would have to be converted to item syntax. Give mode also gives the base item.
- The brewing stand is not covered: vanilla does not describe it as data recipes.
- In the creative inventory, R, U and A only work on LOI's items: the creative inventory has its own search, which these keys would disturb.
- Bookmarks and the list share the same max columns and rows.
- The JEI images come from the game (`horizon/jei/…`), not from a guaranteed API: without them, LOI falls back to Minecraft's buttons.
- A key's displayed name follows the keyboard layout only once the game has learned it, after that key has been pressed.
- Fluid tags are not read in mods' recipe files.
- The most a drop can give is exact, the average is not shown; for chests, the count is that of a stack, not of the whole chest. What a condition says beyond the known ones shows as "Special condition". A table that a mod changes after LOI heard it, or drops added in code (`loot_drops`), are not seen. The Wither's star and what a drowned holds, which the game drops without a table, are written in `loot::coded`.
