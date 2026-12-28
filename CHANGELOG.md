# Changelog

## 1.1.0

For Minecraft 26.4.1 (Horizon Nightly 2026-12-28, a397cae).

- **Join servers without LOI**: LOI is now declared a client mod, so a Horizon server that doesn't have it no longer refuses the player. Found and fixed by **Cosmic** ([@Online5277](https://github.com/Online5277)) in [#2](https://github.com/LOI-lots-of-items/LOI/pull/2): thank you! A server that still runs LOI 1.0.0 must update too: it refuses players with the new version.
- **Loot tabs**, with pictures instead of information pages: mob loot (the mob is drawn), block drops (each tool and what it gives), piglin bartering, fishing, chest loot by structure, archaeology. How many, how often, what it takes, and the numbers at each level of Looting and Fortune. They need LOI on the server; single player has it.
- **World interaction** tab: waxing copper with honeycomb, scraping wax and oxidation with an axe, copper oxidizing over time, stripping logs, paths, farmland, carved pumpkins, honeycomb and honey bottles.
- **Whole tabs**: clicking the title of the recipe window shows everything the tab holds.
- **Recipes seen**: the left and right arrows go back and forth between them, even after closing the window (setting).
- **Past searches**: the up and down arrows bring back the last 100, kept from one session to the next, and what you type completes with them (setting).
- **Settings** in three tabs, with a new one that hides the bookmark help. All the new keys can be changed in Options > Controls.
- A recipe and the text under it are centred on each other; long lists of drops no longer stretch the window.

## 1.0.0

First release of LOI (Lots of Items).

- **Item list** beside the inventory, chests, workstations, modded machines and the creative inventory, with search (`word`, `@mod`, `-word`, ignoring case and accents).
- **Recipes and uses** (click, R, U) in a JEI-style window: one tab per type, workstations, the whole crafting grid, furnace flame, cooking time and XP, and the chances, fluids, duration and energy of modded machines.
- **"+" button** to fill the open grid, greyed out with the reason when it would do nothing; missing items turn red.
- **Bookmarks** for items and recipes, by drag and drop, with A or with the star.
- **Information** on how to get items that no recipe makes (copper golem, Nether star…), and player notes.
- **Give mode** in creative or with operator rights: clicking an item gives it, through the server's own `/give` check.
- **Movable recipe window**, and a recipes-per-page setting.
- **Mods supported without writing anything**: their recipes, the displays and workstations they declare for the recipe book, the "+" in their machines, the `c:hidden_from_recipe_viewers` tag, and the names of their recipe types for JEI or EMI.
- English and French.

Pinned to Horizon Nightly 2026-12-20 (`c666da0`) and Horizon Mixins `e59da90`; native build proof in [docs/VALIDATION.md](docs/VALIDATION.md).
