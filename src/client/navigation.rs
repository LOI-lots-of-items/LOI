//! The open recipe window: the item being viewed, the tab and page, and the history.

use super::*;

/// The maximum number of pages kept for going back.
const HISTORY_MAX: usize = 64;

/// A recipe page: the item, recipes or uses, and the selected tab and page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Focus {
    pub(super) item: ItemKey,
    pub(super) mode: Mode,
    pub(super) tab: usize,
    pub(super) page: usize,
    /// A single recipe (from a bookmark), instead of all of the item's recipes.
    pub(super) recipe: Option<u32>,
}

/// The open recipe window.
pub(super) struct View {
    pub(super) focus: Focus,
    /// The recipes by type, in tab order.
    pub(super) groups: Vec<(u16, Vec<u32>)>,
    /// The layout of every tab, computed on the first draw (text has to be measured): the
    /// window takes the width of the widest one.
    pub(super) layout: Option<Layout>,
}

pub(super) struct Layout {
    pub(super) tabs: Vec<Shapes>,
    pub(super) width: f32,
    pub(super) height: f32,
}

pub(super) struct Shapes {
    pub(super) list: Vec<Shape>,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// One page forward (or back), wrapping around past the last one.
pub(super) fn step(page: usize, pages: usize, forward: bool) -> usize {
    match pages {
        0 => 0,
        _ if forward => (page + 1) % pages,
        _ => (page + pages - 1) % pages,
    }
}

/// What a page shows: the chosen recipe alone, or all of the item's recipes grouped by type.
pub(super) fn groups_of(db: &Db, focus: &Focus) -> Vec<(u16, Vec<u32>)> {
    match focus.recipe {
        Some(recipe) => db.entries.get(recipe as usize).map(|e| vec![(e.kind, vec![recipe])]).unwrap_or_default(),
        None => db.lookup(focus.item, focus.mode),
    }
}

/// Opens an item's recipes (or uses); the previous page goes into the history.
/// False when the item has none.
pub(super) fn open(state: &mut State, item: ItemKey, mode: Mode) -> bool {
    show(state, Focus { item, mode, tab: 0, page: 0, recipe: None })
}

/// Opens a single recipe: a bookmark's.
pub(super) fn open_recipe(state: &mut State, item: ItemKey, recipe: u32) -> bool {
    show(state, Focus { item, mode: Mode::Recipes, tab: 0, page: 0, recipe: Some(recipe) })
}

pub(super) fn show(state: &mut State, focus: Focus) -> bool {
    let same = |v: &View| v.focus.item == focus.item && v.focus.mode == focus.mode && v.focus.recipe == focus.recipe;
    if state.view.as_ref().is_some_and(same) {
        return true;
    }
    let groups = groups_of(&state.db, &focus);
    if groups.is_empty() {
        return false;
    }
    if let Some(previous) = state.view.take() {
        state.history.push(previous.focus);
        if state.history.len() > HISTORY_MAX {
            state.history.remove(0);
        }
    }
    state.view = Some(View { focus, groups, layout: None });
    state.settings_open = false;
    true
}

pub(super) fn back(state: &mut State) {
    state.view = state.history.pop().and_then(|focus| {
        let groups = groups_of(&state.db, &focus);
        (!groups.is_empty()).then_some(View { focus, groups, layout: None })
    });
}

pub(super) fn close_window(state: &mut State) {
    state.view = None;
    state.history.clear();
}

pub(super) fn select_tab(state: &mut State, tab: usize) {
    if let Some(view) = &mut state.view
        && tab < view.groups.len()
        && view.focus.tab != tab
    {
        view.focus.tab = tab;
        view.focus.page = 0;
    }
}

pub(super) fn category(state: &mut State, forward: bool) {
    let Some(view) = &state.view else { return };
    let tab = step(view.focus.tab, view.groups.len(), forward);
    select_tab(state, tab);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_wrap_around_both_ways() {
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }
}
