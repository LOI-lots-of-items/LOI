# LOI: Lots of Items

A recipe viewer for Horizon (Minecraft 26.3), in the spirit of JEI: every item in the game beside your inventory, with search, recipes, uses and bookmarks.

LOI is a native (Rust) mod for both the client and the server:

- **on the client**, it is all you need to play;
- **on the server**, it adds the world's data pack recipes and give mode for operators. Without it, the client shows the recipes of vanilla and content mods.

Other mods have nothing to do to be supported: see [Supported mods](#supported-mods).

## Install

In the Horizon launcher, open the Mods page and choose **Add from GitHub** with `https://github.com/LOI-lots-of-items/LOI`, then **Build**. Or from the command line:

```sh
horizon-launcher mods add-github https://github.com/LOI-lots-of-items/LOI --trust-native-code
horizon-launcher native-build --instance <INSTANCE>
```

LOI is a native mod: the launcher compiles it on your computer, and its code runs with your rights. As for any native mod, its source is here to read first.

## Privacy and network

LOI opens no network connection of its own, starts no program and touches no file outside the game folder:

- it writes only `config/loi/` (bookmarks, window position, your notes) and its settings in `horizon-mods/.horizon-mod-data/loi/`;
- between a server and a client that both have LOI, it uses one game payload, `loi:can_give`, by which the server tells each player whether they may give themselves items;
- in give mode outside creative, it sends the `/give` command as the player would type it, and the server checks it.

## In game

### The item list

- On the right of the screen, beside the inventory, chests, workstations, modded machines and the creative inventory.
- Every item in the game: vanilla first, then mods.
- The arrows at the top and the mouse wheel turn the pages.

### Search

Under the list, or under the window if you prefer.

- `word` searches the displayed name or the id;
- `@mod` filters by mod;
- `-word` and `-@mod` exclude.

Case and accents are ignored: "epee" finds "Épée". The text turns red when nothing matches. Right-click clears the field.

### Recipes and uses

Left-click (or **R**) an item: its recipes. Right-click (or **U**): its uses. R and U also work on inventory slots and on workstations (the uses of a furnace: every smelting recipe).

The recipe window takes the place of the open screen, like JEI's:

- one tab per recipe type, with its workstation as the icon, and its workstations in a column on the left;
- the type name and the page between their arrows; the mouse wheel turns pages too;
- the crafting grid is always shown whole, with small recipes placed as JEI places them;
- furnaces show their flame, cooking time and XP; modded machines their chances, fluids, duration and energy;
- a slot that accepts the item you are looking at shows only that item. On hover, a row shows the other items it accepts;
- clicking an ingredient opens its recipes, right-clicking its uses;
- **Backspace** goes back to the previous page; **Escape** or **E** closes the window.

**Drag** the window by its top (the title) to move it. Once moved, the inventory stays visible and usable beside it. The **Recipes per page** setting makes it taller to show more.

### The "+" button

It moves the ingredients into the open grid and returns to the screen. **Shift-click** moves as many as possible.

It is greyed out when it would do nothing, and its tooltip says why:

- wrong workstation ("Needs: Furnace");
- recipe too big for the grid (a chest in the 2 × 2 grid);
- missing items: hovering the "+" turns the empty slots red;
- an item held on the cursor, or no room in the inventory.

The "+" fills crafting grids (inventory, crafting table) and the machines of mods that support it.

### Bookmarks

On the left of the screen, shared by all worlds.

- **Drag** an item to the left to add it; drag a bookmark out to remove it, or onto another one to reorder.
- **A** on an item adds or removes it. That is the A position of a QWERTY keyboard, so **Q** on an AZERTY keyboard, as in JEI.
- **The star** beside the "+" bookmarks a recipe. Such a bookmark carries a small star, shows its recipe on hover, and opens only that recipe when clicked.

### Information

An **Information** tab (a book) tells how to get an item that no recipe makes: the copper golem and its statues, the Nether star, the dragon egg, elytra, the totem…

You can add your own notes in `config/loi/info.json`:

```json
{
  "minecraft:stone": "Found everywhere underground.",
  "minecraft:sponge": ["Found in ocean monuments.", "Dry it in a furnace."]
}
```

### Give mode

Like JEI's: clicking an item in the list or the bookmarks gives it to you. Left-click gives a stack; right-click, a single item.

It works in creative mode, or with operator rights (those of `/give`) on a server that has LOI. Turn it on in the settings, or with **Ctrl + click** on the wrench, which turns red. It is off by default.

It can't give anything the server would refuse: in creative it gives as the creative inventory does, otherwise it sends the server's own `/give` command, which the server checks.

## Keys

All of them can be changed in Options > Controls.

| Key | Action |
| --- | --- |
| R / left click | Recipes of the hovered item |
| U / right click | Uses of the hovered item |
| A (Q on AZERTY) | Add or remove a bookmark |
| Ctrl + F | Focus the search field |
| Ctrl + O | Hide or show LOI |
| Backspace | Previous page |

## Settings

In the **wrench**, right of the search field, and in Options > Mods > LOI:

- max columns and rows of the lists (Shift-click: by 5);
- recipes per page (Auto: the size of the open screen);
- search under the window;
- give items (creative or operator);
- reset the moved recipe window.

## Files

In the instance's `config/loi/` folder:

| File | Contents |
| --- | --- |
| `bookmarks.json` | The bookmarks. |
| `window.json` | Where the recipe window was moved. |
| `info.json` | The player's notes (optional). |

## Supported mods

Without writing anything for LOI, a mod shows in it:

- its items, with the mod's name in their tooltips;
- the recipes of all its types, its machines' included;
- the displays and workstations it declares for Minecraft's recipe book;
- a "+" that fills its machine, when its menu can receive a recipe.

It can also hide items, name its recipe types and add information pages, through data and lang files. Everything is in [docs/mods.md](docs/mods.md).

## Known limits

- Potions, tipped arrows and enchanted books show as their base item.
- The brewing stand has no recipes.
- In the creative inventory, R, U and A only work on LOI's list and bookmarks.
- A key's displayed name follows the keyboard layout only after that key has been pressed once; before, it is the QWERTY name.

## Development

See [docs/dev.md](docs/dev.md).

## License

MIT: see [LICENSE](LICENSE).
