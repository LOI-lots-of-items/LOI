# Changelog

## Unreleased

- **Join servers without LOI**: LOI is now declared a client mod, so a Horizon server that doesn't have it no longer refuses the player. A server that still runs LOI 1.0.0 must update too: it refuses players with the new version.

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
