//! The displayed bookmarks: those from the file that exist in this world, and what changes them
//! (A, a recipe's star, a dragged item).

use super::*;

/// A displayed bookmark: the item, its recipe if it has one, and its position in `State::saved`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mark {
    pub(super) item: ItemKey,
    pub(super) recipe: Option<u32>,
    pub(super) saved: usize,
}

/// The bookmarks from the file that exist in this world. A recipe that is gone (a removed mod)
/// leaves its item behind.
pub(super) fn resolve_bookmarks(state: &mut State) {
    let saved = state.saved.as_deref().unwrap_or_default();
    state.bookmarks = saved
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let item = *state.by_id.get(&s.item)?;
            Some(Mark { item, recipe: s.recipe.as_deref().and_then(|r| state.db.find(r)), saved: i })
        })
        .collect();
}

/// Changes the file's bookmarks, saves them and resolves them again.
pub(super) fn edit_bookmarks(state: &mut State, host: &dyn ClientHost, change: impl FnOnce(&mut Vec<Saved>)) {
    let saved = state.saved.get_or_insert_with(Vec::new);
    change(saved);
    bookmarks::save(host, saved);
    resolve_bookmarks(state);
}

/// Puts `entry` at position `at` in the bookmarks (moving it from its old one).
pub(super) fn place_bookmark(state: &mut State, host: &dyn ClientHost, entry: Saved, at: usize) {
    edit_bookmarks(state, host, |saved| {
        saved.retain(|known| *known != entry);
        saved.insert(at.min(saved.len()), entry);
    });
}

pub(super) fn remove_bookmark(state: &mut State, host: &dyn ClientHost, saved_index: usize) {
    edit_bookmarks(state, host, |saved| {
        if saved_index < saved.len() {
            saved.remove(saved_index);
        }
    });
}

/// Adds a bookmark at the front, or removes it if it is already there.
pub(super) fn toggle_saved(state: &mut State, host: &dyn ClientHost, entry: Saved) {
    match state.saved.as_ref().and_then(|saved| saved.iter().position(|known| *known == entry)) {
        Some(i) => remove_bookmark(state, host, i),
        None => place_bookmark(state, host, entry, 0),
    }
}

/// Bookmarks an item (A), or removes it.
pub(super) fn toggle_bookmark(state: &mut State, host: &dyn ClientHost, item: ItemKey) {
    toggle_saved(state, host, Saved::item(item.id(host)));
}

/// The item a recipe makes, together with the recipe, as a bookmark (the star) to add or remove.
pub(super) fn recipe_bookmark(state: &State, host: &dyn ClientHost, recipe: u32) -> Option<Saved> {
    let entry = state.db.entries.get(recipe as usize)?;
    let item = entry.view.results.first()?.stacks.first()?.item;
    Some(Saved { item: item.id(host), recipe: Some(entry.id.clone()) })
}

/// An item dragged and released: in the bookmarks, it takes the place of the one it covers (or
/// goes to the front); a bookmark dropped outside them is removed.
pub(super) fn drop_item(state: &mut State, host: &dyn ClientHost, press: Press, mouse: [f32; 2]) {
    let dragged = press.bookmark.and_then(|i| state.bookmarks.get(i).copied());
    let in_zone = state.frame.bookmark_zone.is_some_and(|zone| gui::inside(mouse, zone));
    if !in_zone {
        if let Some(mark) = dragged {
            remove_bookmark(state, host, mark.saved);
        }
        return;
    }
    let over = match state.frame.target_at(mouse) {
        Some(Target::Bookmark(i)) => state.bookmarks.get(i).map(|mark| mark.saved),
        _ => None,
    };
    let entry = match dragged {
        Some(mark) => match state.saved.as_ref().and_then(|saved| saved.get(mark.saved)) {
            Some(entry) => entry.clone(),
            None => return,
        },
        None => Saved::item(press.item.id(host)),
    };
    if dragged.is_some() && over.is_none() {
        return;
    }
    place_bookmark(state, host, entry, over.unwrap_or(0));
}
