# Developing LOI

## Build and test

Like Nexus (see `../nexus/docs/dev.md`): a developer build of Horizon from `~/Dev/modMC/horizon`, commit `8c402229`.

```sh
# Tests (fast, without the game)
cargo +1.99.1 test

# Lint and formatting (src/rustfmt.toml: 120 columns; the launcher refuses a .toml at the root)
cargo clippy --all-targets
cargo fmt

# Build for the "Codex dev" instance
HORIZON_LAUNCHER_DEVELOPER_SDK=~/Dev/modMC/horizon/.local/sdk-client \
  ~/Dev/modMC/horizon/launcher/target/release/horizon-launcher native-build . \
  --instance codex-dev \
  --version developer-4a16c4c14d54e07ae8e4c1677b920fa0c0326ebd1556b87a3cc568a0e78b264e \
  --trust-native-code
```

- `.horizon/sdk/api` (ignored by git) is a copy of `~/Dev/modMC/horizon/.local/api-source`.
- **`Cargo.lock` must follow the game's versions.** The launcher refuses a different dependency graph, for example: `proc-macro2 … unicode-ident 1.0.26 -> 1.0.27`. To rebuild it:

  ```sh
  cp ~/Dev/modMC/horizon/.local/sdk-client/Cargo.lock Cargo.lock
  cargo +1.99.1 check --offline
  ```

  Do not run `cargo update`.
- The launcher only packages `src/`, `assets/`, `data/`, the Cargo files, the manifest and top-level `README*`/`LICENSE*` files. Other files (`docs/`, `CHANGELOG.md`) are skipped, but a `.rs` or `.toml` outside `src/` is refused.

## Test in game

Launch the instance with the control socket, then drive the game with `horizon-ctl`, as in Nexus's docs:

```sh
HORIZON_LAUNCHER_DEVELOPER_OFFLINE=1 ~/Dev/modMC/horizon/launcher/target/release/horizon-launcher play \
  --instance codex-dev --world CodexTest --arg --control --arg --control-socket --arg <socket>
```

- Do not test while a game is running in "Codex dev": building is enough, the new version is used at the next launch.
- Before a test, keep a copy of `config/loi/` and `horizon-mods/.horizon-mod-data/loi/`; put them back afterwards.
- The CodexTest world is in creative mode. Do not leave it in survival when quitting: on the next launch, at night, the player died there and dropped their items (recovered with `/tp @e[type=minecraft:item,distance=..32] @s`).
- LOI's panel is not in `ui`: aim at GUI coordinates (`click-at`, `drag-at`, `scroll-at X Y 0` to hover). A slot is 18 GUI pixels.
- The search field takes every key while it has focus: Escape or a click elsewhere takes it back.
- `key` sends no character and `type` sends no key; neither teaches the game the keyboard layout.
- `drag-at` sends its whole drag between two frames: a good test for code that assumes a frame between two events.

## How it works

LOI draws its own panel over the open screen, like JEI:

- drawing goes through `screen_render_post`;
- clicks, the mouse wheel, keys and typing go through the `screen_*_pre` hooks.

Each frame keeps its clickable areas (`Frame`): the next frame's clicks refer to them. A click on an item acts on release, as in JEI; pressing then moving drags it.

A key that LOI takes leaves no character behind: Ctrl + F focuses the search without typing an "f".

Whatever writes to the game (the "+", cheat mode, questions to the server) waits for the next tick (`Pending`), the only time the client can write.

The drawings use the JEI images the game ships (`horizon/jei/…`: buttons, arrows, wrench), otherwise Minecraft's. Windows and slots are drawn like Minecraft's.

On the server:

- `datapack_sync` asks for **every** recipe type to be sent to the player: the client sees the world's data packs and the mods' machines;
- the server rereads the players' operator rights every second and sends them when they change, through an optional payload (`loi:can_give`). A server without LOI accepts the client, which then gives items in creative mode only.

The client rebuilds its database when joining a world, when the server's recipes arrive (`recipes_received`), when resources reload and when the language changes.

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
| `src/displays.rs` | The displays mods declare for the recipe book (pure code, tested). |
| `src/layout.rs` | Reading recipe files: a `pattern`'s grid, the inputs, outputs and fluids of a mod's recipe (pure code, tested). |
| `src/shape.rs` | Where a recipe's slots, arrow and results go (pure code, tested). |
| `src/transfer.rs` | What the "+" would do: workstation, menu, grid size, items (pure code, tested). |
| `src/kinds.rs` | Tab order, vanilla workstations, recipe type names. |
| `src/gui.rs` | Basic drawing: windows, slots, buttons, arrow, tooltips. |
| `src/search.rs` | The search query (pure code, tested). |
| `src/info.rs` | Item information: lang keys and player notes. |
| `src/bookmarks.rs` | Reading and writing the bookmarks. |
| `src/window.rs` | Where the player moved the recipe window. |
| `src/keys.rs` | Rebindable keys. |
| `src/settings.rs` | Settings. |
| `src/server.rs` | The server side of cheat mode. |

The submodules of `client` share its state and types (`use super::*`).

## Verified in game

On December 3, 2026, in "Codex dev" (GUI scale 4, 640 × 360 GUI pixels):

| Feature | Result |
| --- | --- |
| List | 9 columns on the right, pages "1/8", tooltip with the mod name in blue; mouse wheel, next page. |
| Search | Live filtering ("cobblestone", "pierre"), clearing, Escape. |
| Recipes and uses | Left click, R and U, on the list, the bookmarks and an inventory slot. |
| Recipe window | Crafting, furnace and stonecutter tabs; workstations on the left; type and page arrows; furnace with flame and "10 s · 0,1 XP"; exactly 176 × 166 over the survival inventory, 195 × 166 over the creative inventory; a single recipe centred. |
| Whole grid | Crafting table at the top left, sticky stick in the middle column, brewing stand in the two bottom rows, two shapeless stones at the top left. |
| "+" button | Four planks go into the 2 × 2 grid, the crafting table comes out, the window closes. |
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

Not tried in game yet:

- the displays declared for the recipe book, a type's declared menu, and fluids: no machine mod in the instance, unit tests only;
- the "+" in a crafting table, on a remote server, and in a mod's menu;
- the notes of `config/loi/info.json`;
- a recipe bookmark dragged or removed with A, and a bookmarked recipe that disappeared;
- Shift + "+", the mouse wheel over the recipe window and over the tabs;
- the "Give items" row greyed out without rights, and a server without LOI;
- the bookmark key's name on a real AZERTY keyboard ("Q" expected).

## Known limits

- Stacks are sent without their components: potions, tipped arrows and enchanted books show as their base item. The NBT patch would have to be converted to item syntax. Cheat mode also gives the base item.
- The brewing stand is not covered: vanilla does not describe it as data recipes.
- In the creative inventory, R, U and A only work on LOI's items: the creative inventory has its own search, which these keys would disturb.
- Bookmarks and the list share the same max columns and rows.
- The JEI images come from the game (`horizon/jei/…`), not from a guaranteed API: without them, LOI falls back to Minecraft's buttons.
- A key's displayed name follows the keyboard layout only once the game has learned it, after that key has been pressed.
- Fluid tags are not read in mods' recipe files.
