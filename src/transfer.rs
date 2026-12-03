//! What a recipe's "+" button would do in the open screen, to gray it out when it can do nothing,
//! like JEI: the recipe does not fit this workstation, or items are missing.
//!
//! Horizon's transfer only fills crafting grids: the inventory's (2 × 2), the crafting table's
//! (3 × 3), and mods' menus, which decide for themselves. When the server can answer
//! (`transfer_recipe_check`, on a remote server or in a mod's menu), its answer wins; otherwise
//! LOI counts what the player has by itself.
//!
//! A mod's recipe type is made in the menu its mod declares for the recipe book: anywhere else,
//! the "+" button is grayed out.

use std::collections::HashMap;
use std::hash::Hash;

use mod_api::RecipeTransferResult;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transfer {
    /// The "+" button puts the ingredients into the grid.
    Ready,
    /// Items are missing: the recipe slots that nothing fills.
    Missing(Vec<usize>),
    /// The items in the grid have no room in the inventory.
    NoRoom,
    /// The recipe is larger than the open grid (a 3 × 3 one in the inventory).
    TooBig,
    /// The open workstation does not take this recipe.
    WrongStation,
    /// An item is held on the cursor.
    Carried,
    /// No screen that takes a recipe (the creative inventory).
    NoMenu,
}

/// What LOI knows about the open screen.
#[derive(Clone, Debug)]
pub struct Station<K> {
    /// A menu is open (not the creative inventory).
    pub open: bool,
    /// The menu is a Minecraft one (not a mod's, which decides alone).
    pub vanilla: bool,
    /// Its id (`minecraft:crafting`, `nexus:terminal`), `None` for the player's inventory.
    pub menu: Option<String>,
    /// The side of its crafting grid (2 in the inventory, 3 at the crafting table), 0 without a
    /// grid; `None` when the game cannot tell which slots make up the grid.
    pub grid: Option<usize>,
    pub carried: bool,
    /// The items in the inventory and the grid, by kind.
    pub items: HashMap<K, u32>,
}

impl<K> Default for Station<K> {
    /// No screen that takes a recipe.
    fn default() -> Self {
        Self { open: false, vanilla: true, menu: None, grid: None, carried: false, items: HashMap::new() }
    }
}

/// A recipe as the "+" button sees it.
pub struct Recipe<'a, K> {
    /// A crafting table recipe (`minecraft:crafting`).
    pub crafting: bool,
    /// The menu its mod declares for its type, when it declares one.
    pub menu: Option<&'a str>,
    /// The columns of its grid.
    pub columns: usize,
    /// For each slot, the items that go there and how many; empty for an empty slot.
    pub slots: &'a [Vec<(K, u32)>],
}

/// What the "+" button would do, with the server's answer when it gave one.
///
/// In a Minecraft menu, LOI judges the workstation itself: the server's dry run accepts a
/// furnace recipe in the inventory grid. The server then judges the items, which it sees better
/// (the chests a mod lends to the grid). A mod's menu decides alone, and it can take its items
/// from elsewhere (a storage network): without an answer from the server, the "+" button stays
/// enabled there.
pub fn transfer<K: Hash + Eq + Copy>(
    recipe: &Recipe<'_, K>,
    station: &Station<K>,
    server: Option<RecipeTransferResult>,
) -> Transfer {
    if !station.open {
        return Transfer::NoMenu;
    }
    if station.carried {
        return Transfer::Carried;
    }
    // In a menu other than the one of its type, only the server can say yes.
    if let Some(menu) = recipe.menu
        && station.menu.as_deref() != Some(menu)
        && server != Some(RecipeTransferResult::Moves)
    {
        return Transfer::WrongStation;
    }
    let grid = station.grid.filter(|_| station.vanilla);
    if let Some(grid) = grid {
        if !recipe.crafting || grid == 0 {
            return Transfer::WrongStation;
        }
        if too_big(recipe, station) {
            return Transfer::TooBig;
        }
    }
    let missing = || missing_slots(recipe.slots, &station.items);
    match server {
        Some(RecipeTransferResult::Moves) => Transfer::Ready,
        Some(RecipeTransferResult::Missing) => Transfer::Missing(missing()),
        Some(RecipeTransferResult::NoRoom) => Transfer::NoRoom,
        Some(RecipeTransferResult::NotIntoMenu) => Transfer::WrongStation,
        None if grid.is_some() => {
            let missing = missing();
            if missing.is_empty() { Transfer::Ready } else { Transfer::Missing(missing) }
        }
        None => Transfer::Ready,
    }
}

fn too_big<K>(recipe: &Recipe<'_, K>, station: &Station<K>) -> bool {
    let [width, height] = used_size(recipe.slots, recipe.columns);
    station.grid.is_some_and(|grid| grid > 0 && (width > grid || height > grid))
}

/// The space taken by the filled slots of a grid: `[width, height]`.
pub fn used_size<T>(slots: &[Vec<T>], columns: usize) -> [usize; 2] {
    let columns = columns.max(1);
    let filled = slots.iter().enumerate().filter(|(_, s)| !s.is_empty()).map(|(i, _)| (i % columns, i / columns));
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    let mut any = false;
    for (x, y) in filled {
        any = true;
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if any { [x1 - x0 + 1, y1 - y0 + 1] } else { [0, 0] }
}

/// The slots that no item from `items` fills. The slots that accept the fewest items choose
/// first, so that a lenient slot does not take the item of a strict one.
pub fn missing_slots<K: Hash + Eq + Copy>(slots: &[Vec<(K, u32)>], items: &HashMap<K, u32>) -> Vec<usize> {
    let mut left = items.clone();
    let mut order: Vec<usize> = (0..slots.len()).filter(|&i| !slots[i].is_empty()).collect();
    order.sort_by_key(|&i| slots[i].len());
    let mut missing = Vec::new();
    for i in order {
        let found = slots[i].iter().find(|(item, count)| left.get(item).copied().unwrap_or(0) >= (*count).max(1));
        match found {
            Some((item, count)) => {
                if let Some(have) = left.get_mut(item) {
                    *have -= (*count).max(1);
                }
            }
            None => missing.push(i),
        }
    }
    missing.sort_unstable();
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANKS: u32 = 1;
    const OTHER_PLANKS: u32 = 2;
    const STICK: u32 = 3;

    /// A crafting table: 2 × 2 planks, in the top-left corner of the full grid.
    fn crafting_table() -> Vec<Vec<(u32, u32)>> {
        let planks = vec![(PLANKS, 1), (OTHER_PLANKS, 1)];
        vec![planks.clone(), planks.clone(), vec![], planks.clone(), planks, vec![], vec![], vec![], vec![]]
    }

    fn station(grid: usize, items: &[(u32, u32)]) -> Station<u32> {
        Station {
            open: true,
            vanilla: true,
            menu: None,
            grid: Some(grid),
            carried: false,
            items: items.iter().copied().collect(),
        }
    }

    #[test]
    fn the_button_works_only_with_the_items_and_a_big_enough_grid() {
        let slots = crafting_table();
        let recipe = Recipe { crafting: true, menu: None, columns: 3, slots: &slots };
        assert_eq!(used_size(&slots, 3), [2, 2]);
        // Two kinds of planks are enough.
        assert_eq!(transfer(&recipe, &station(2, &[(PLANKS, 3), (OTHER_PLANKS, 1)]), None), Transfer::Ready);
        assert_eq!(transfer(&recipe, &station(2, &[(PLANKS, 3)]), None), Transfer::Missing(vec![4]));
        // A held item, no menu, another workstation.
        let mut carried = station(2, &[(PLANKS, 4)]);
        carried.carried = true;
        assert_eq!(transfer(&recipe, &carried, None), Transfer::Carried);
        assert_eq!(transfer(&recipe, &Station::default(), None), Transfer::NoMenu);
        assert_eq!(transfer(&recipe, &station(0, &[(PLANKS, 4)]), None), Transfer::WrongStation);
        let furnace = Recipe { crafting: false, menu: None, columns: 1, slots: &slots[..1] };
        assert_eq!(transfer(&furnace, &station(3, &[(PLANKS, 4)]), None), Transfer::WrongStation);
    }

    #[test]
    fn a_three_wide_recipe_needs_the_crafting_table() {
        // A slab: three planks on the middle row.
        let p = vec![(PLANKS, 1)];
        let slots = vec![vec![], vec![], vec![], p.clone(), p.clone(), p, vec![], vec![], vec![]];
        let recipe = Recipe { crafting: true, menu: None, columns: 3, slots: &slots };
        assert_eq!(used_size(&slots, 3), [3, 1]);
        assert_eq!(transfer(&recipe, &station(2, &[(PLANKS, 3)]), None), Transfer::TooBig);
        assert_eq!(transfer(&recipe, &station(3, &[(PLANKS, 3)]), None), Transfer::Ready);
    }

    #[test]
    fn a_strict_slot_chooses_before_a_lenient_one() {
        // Slot 0: planks or a stick; slot 1: a stick only; just one stick and one plank.
        let slots = vec![vec![(STICK, 1), (PLANKS, 1)], vec![(STICK, 1)]];
        let items: HashMap<u32, u32> = [(STICK, 1), (PLANKS, 1)].into_iter().collect();
        assert!(missing_slots(&slots, &items).is_empty());
        assert_eq!(missing_slots(&slots, &HashMap::from([(STICK, 1)])), [0]);
    }

    #[test]
    fn the_server_answer_wins_and_a_mod_menu_decides_alone() {
        let slots = crafting_table();
        let recipe = Recipe { crafting: true, menu: None, columns: 3, slots: &slots };
        let empty = station(3, &[]);
        assert_eq!(transfer(&recipe, &empty, Some(RecipeTransferResult::Moves)), Transfer::Ready);
        assert_eq!(transfer(&recipe, &station(2, &[]), Some(RecipeTransferResult::NoRoom)), Transfer::NoRoom);
        let mut nexus = station(0, &[]);
        nexus.vanilla = false;
        assert_eq!(transfer(&recipe, &nexus, None), Transfer::Ready);
        assert_eq!(transfer(&recipe, &nexus, Some(RecipeTransferResult::NotIntoMenu)), Transfer::WrongStation);
        // A furnace recipe in the inventory: the server thinks it is possible, LOI does not.
        let log = [vec![(PLANKS, 1)]];
        let furnace = Recipe { crafting: false, menu: None, columns: 1, slots: &log };
        assert_eq!(transfer(&furnace, &station(2, &[]), Some(RecipeTransferResult::Missing)), Transfer::WrongStation);
    }

    #[test]
    fn a_mod_recipe_goes_into_the_menu_its_mod_declares() {
        let ore = [vec![(PLANKS, 1)]];
        let crushing = Recipe { crafting: false, menu: Some("a:crusher"), columns: 1, slots: &ore };
        let menu = |id: &str| Station { vanilla: false, menu: Some(id.to_owned()), grid: Some(0), ..station(0, &[]) };
        assert_eq!(transfer(&crushing, &menu("a:crusher"), None), Transfer::Ready);
        assert_eq!(transfer(&crushing, &menu("b:terminal"), None), Transfer::WrongStation);
        // The server knows better: another menu that takes the recipe.
        assert_eq!(transfer(&crushing, &menu("b:terminal"), Some(RecipeTransferResult::Moves)), Transfer::Ready);
        assert_eq!(transfer(&crushing, &station(2, &[]), None), Transfer::WrongStation);
    }
}
