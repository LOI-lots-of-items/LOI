//! A recipe's "+" button in the open screen: what LOI knows about this workstation, what the
//! "+" would do, its tooltip, and what the server says about it.

use super::*;

/// What LOI knows about the open screen, for the "+" button: its crafting grid, the held item,
/// and the items in the inventory and the grid.
pub(super) fn station_of(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Station<ItemKey> {
    let Some(menu) = host.screen_menu() else { return Station::default() };
    let kinds = menu.slot_kinds(host);
    let grid =
        kinds.as_ref().map(|kinds| match kinds.iter().filter(|k| matches!(k, MenuSlotKind::CraftingGrid)).count() {
            0 => 0,
            1..=3 => 1,
            4..=8 => 2,
            _ => 3,
        });
    let mut items = HashMap::new();
    for (i, kind) in kinds.iter().flatten().enumerate() {
        // The grid and the 36 inventory slots, as the transfer counts them.
        let counted = matches!(kind, MenuSlotKind::CraftingGrid) || matches!(kind, MenuSlotKind::Player(p) if *p < 36);
        if counted && let Some(Some(stack)) = menu.slot(host, i) {
            *items.entry(stack.item()).or_insert(0) += stack.count();
        }
    }
    Station {
        open: true,
        vanilla: screen.menu.is_none_or(|id| id.starts_with("minecraft:")),
        menu: screen.menu.map(str::to_owned),
        grid,
        carried: matches!(menu.carried(host), Some(Some(_))),
        items,
    }
}

/// What this recipe's "+" button would do.
pub(super) fn transfer_of(
    entry: &Entry,
    kind: &Kind,
    station: &Station<ItemKey>,
    server: Option<RecipeTransferResult>,
) -> Transfer {
    let slots: Vec<Vec<(ItemKey, u32)>> =
        entry.view.slots.iter().map(|stacks| stacks.iter().map(|s| (s.item, s.count)).collect()).collect();
    let columns = if entry.view.layout == RecipeLayout::Grid { entry.view.width as usize } else { slots.len().max(1) };
    let recipe = transfer::Recipe {
        crafting: kind.id == "minecraft:crafting",
        menu: kind.menu.as_deref(),
        columns,
        slots: &slots,
    };
    transfer::transfer(&recipe, station, server)
}

/// The tooltip of the "+" button: what it does, or why it is grayed out.
pub(super) fn transfer_tip(host: &dyn ClientHost, state: &Transfer, kind: &Kind, open: &ScreenView<'_>) -> Vec<String> {
    // The workstation needed: the recipe type's first one (the crafting table for crafting).
    let needs = || {
        kind.catalysts.first().map(|item| {
            let name = host.hover_name(&ItemStack::of(*item));
            tr(host, "loi.transfer.needs", "Needs: %s").replace("%s", &name)
        })
    };
    let mut lines = match state {
        Transfer::Ready => {
            return vec![
                tr(host, "loi.transfer", "Move items"),
                tr(host, "loi.transfer.max", "Shift-click: as many as possible"),
            ];
        }
        Transfer::Missing(_) => vec![
            tr(host, "loi.transfer.missing", "Missing items"),
            tr(host, "loi.transfer.missing.hint", "In red: what the inventory lacks"),
        ],
        Transfer::NoRoom => vec![tr(host, "loi.transfer.no_room", "No room in the inventory")],
        Transfer::Carried => vec![tr(host, "loi.transfer.carried", "Put down the item you're holding first")],
        Transfer::NoMenu => vec![tr(host, "loi.transfer.unavailable", "No crafting grid open")],
        Transfer::TooBig => {
            let mut lines = vec![tr(host, "loi.transfer.too_big", "Too big for this grid")];
            lines.extend(needs());
            return lines;
        }
        Transfer::WrongStation => {
            // The right workstation is open (the menu its mod declares, or one named after a
            // vanilla workstation), but nothing knows how to fill it.
            let here = open.menu.is_some_and(|menu| {
                kind.menu.as_deref() == Some(menu) || kind.catalysts.iter().any(|c| c.id(host).starts_with(menu))
            });
            if here {
                return vec![tr(host, "loi.transfer.unsupported", "LOI can't fill this station")];
            }
            vec![tr(host, "loi.transfer.wrong_station", "Not in this station")]
        }
    };
    if matches!(state, Transfer::WrongStation) {
        lines.extend(needs());
    }
    lines
}

/// Asks the server what the "+" button of the shown recipes would do, when it can tell: on a
/// remote server, or in a mod's menu. This needs write access, hence it runs on the tick.
pub(super) fn ask_server_checks(state: &mut State, host: &mut dyn ClientHost) {
    if state.view.is_none() {
        state.server_checks.clear();
        return;
    }
    for recipe in state.visible.clone() {
        let Some(entry) = state.db.entries.get(recipe as usize) else { continue };
        let ids = host.recipe_book_ids(&entry.id);
        match ids.first() {
            Some(&book) => {
                if let Some(check) = host.transfer_recipe_check(book) {
                    state.server_checks.insert(recipe, check.result);
                }
            }
            None => {
                state.server_checks.remove(&recipe);
            }
        }
    }
}
