//! The open recipe window: the item being viewed, the tab and page, and the history.

use super::*;

/// The maximum number of pages kept for going back.
const HISTORY_MAX: usize = 64;

/// What a recipe page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    /// An item's recipes, or its uses.
    Item(ItemKey, Mode),
    /// A single recipe (from a bookmark), and the item it was bookmarked for.
    Recipe(ItemKey, u32),
    /// Everything a tab holds (index into `Db::kinds`).
    Kind(u16),
}

/// A recipe page: its subject, and the selected tab and page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Focus {
    pub(super) subject: Subject,
    pub(super) tab: usize,
    pub(super) page: usize,
}

impl Focus {
    /// The item being looked up: the slots that accept it show only it.
    pub(super) fn item(&self) -> Option<ItemKey> {
        match self.subject {
            Subject::Item(item, _) | Subject::Recipe(item, _) => Some(item),
            Subject::Kind(_) => None,
        }
    }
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
    /// The height one recipe counts for in the "recipes per page" setting: the tallest one made in
    /// a menu, so that a mob's long list of drops does not stretch the window.
    pub(super) unit: f32,
}

pub(super) struct Shapes {
    pub(super) list: Vec<Shape>,
    /// The widest recipe, and the width of the buttons to its right.
    pub(super) width: f32,
    pub(super) buttons: f32,
    pub(super) height: f32,
    /// The enchantment that gives more of some of its drops.
    pub(super) bonus: Option<Bonus>,
}

/// One page forward (or back), wrapping around past the last one.
pub(super) fn step(page: usize, pages: usize, forward: bool) -> usize {
    match pages {
        0 => 0,
        _ if forward => (page + 1) % pages,
        _ => (page + pages - 1) % pages,
    }
}

/// What a page shows: recipes, grouped by type.
pub(super) fn groups_of(db: &Db, subject: Subject) -> Vec<(u16, Vec<u32>)> {
    match subject {
        Subject::Item(item, mode) => db.lookup(item, mode),
        Subject::Recipe(_, recipe) => {
            db.entries.get(recipe as usize).map(|e| vec![(e.kind, vec![recipe])]).unwrap_or_default()
        }
        Subject::Kind(kind) => db.kinds.get(kind as usize).map(|k| vec![(kind, k.recipes.clone())]).unwrap_or_default(),
    }
}

/// Opens an item's recipes (or uses); the previous page goes into the history.
/// False when the item has none.
pub(super) fn open(state: &mut State, item: ItemKey, mode: Mode) -> bool {
    show(state, Subject::Item(item, mode))
}

pub(super) fn show(state: &mut State, subject: Subject) -> bool {
    if state.view.as_ref().is_some_and(|view| view.focus.subject == subject) {
        return true;
    }
    let groups = groups_of(&state.db, subject);
    if groups.is_empty() {
        return false;
    }
    match state.view.take() {
        Some(previous) => push(&mut state.history, previous.focus),
        // Backspace closes the window where it was opened, whatever was seen before.
        None => state.opened_at = state.history.len(),
    }
    state.future.clear();
    state.view = Some(View { focus: Focus { subject, tab: 0, page: 0 }, groups, layout: None });
    state.settings_open = false;
    true
}

fn push(pages: &mut Vec<Focus>, focus: Focus) {
    pages.push(focus);
    if pages.len() > HISTORY_MAX {
        pages.remove(0);
    }
}

/// Shows the page seen before this one, or the one after it; with the window closed, the last page
/// seen. False when there is none.
pub(super) fn travel(state: &mut State, older: bool) -> bool {
    let State { history, future, .. } = state;
    let (from, to) = if older { (history, future) } else { (future, history) };
    let Some(focus) = from.pop() else { return false };
    if let Some(view) = state.view.take() {
        push(to, view.focus);
    }
    let groups = groups_of(&state.db, focus.subject);
    state.view = (!groups.is_empty()).then_some(View { focus, groups, layout: None });
    state.opened_at = state.opened_at.min(state.history.len());
    state.settings_open = false;
    true
}

/// Backspace: the page before this one, up to the one the window was opened on; then closes it.
pub(super) fn back(state: &mut State) {
    if state.history.len() <= state.opened_at || !travel(state, true) {
        close_window(state);
    }
}

/// Closes the window; the pages seen stay within reach if the player wants them to.
pub(super) fn close_window(state: &mut State) {
    let closed = state.view.take();
    if !state.config.keep_history {
        state.history.clear();
        state.future.clear();
    } else if let Some(view) = closed {
        push(&mut state.history, view.focus);
    }
    state.opened_at = state.history.len();
}

/// Forgets every page: the recipes they point to have changed.
pub(super) fn forget_pages(state: &mut State) {
    state.view = None;
    state.history.clear();
    state.future.clear();
    state.opened_at = 0;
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
    use mod_api::RecipeView;

    use super::*;

    #[test]
    fn pages_wrap_around_both_ways() {
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }

    /// A state with three tabs of one recipe, to open one after the other.
    fn state(keep_history: bool) -> State {
        let view = || RecipeView::new(RecipeLayout::Single, Vec::new(), Vec::new());
        let entry = |kind: u16| Entry { id: format!("test:{kind}"), view: view(), kind, loot: None };
        let kind =
            |i: u32| Kind { id: format!("test:{i}"), icon: None, catalysts: Vec::new(), menu: None, recipes: vec![i] };
        let mut db = Db::default();
        db.entries = (0..3).map(entry).collect();
        db.kinds = (0..3).map(kind).collect();
        State { db, config: Config { keep_history, ..Config::default() }, ..State::default() }
    }

    fn shown(state: &State) -> Option<u16> {
        state.view.as_ref().map(|view| match view.focus.subject {
            Subject::Kind(kind) => kind,
            subject => panic!("{subject:?}"),
        })
    }

    #[test]
    fn the_pages_seen_come_back_both_ways() {
        let mut state = state(true);
        (0..3).for_each(|kind| assert!(show(&mut state, Subject::Kind(kind))));
        assert!(travel(&mut state, true) && travel(&mut state, true));
        assert_eq!(shown(&state), Some(0));
        assert!(!travel(&mut state, true), "nothing before the first one, which stays");
        assert_eq!(shown(&state), Some(0));
        assert!(travel(&mut state, false));
        assert_eq!(shown(&state), Some(1));
        // Another page from here: what came after is forgotten.
        show(&mut state, Subject::Kind(0));
        assert!(!travel(&mut state, false));
    }

    #[test]
    fn a_closed_window_comes_back_if_the_player_wants_it() {
        let mut kept = state(true);
        show(&mut kept, Subject::Kind(0));
        show(&mut kept, Subject::Kind(1));
        close_window(&mut kept);
        assert_eq!(shown(&kept), None);
        assert!(travel(&mut kept, true));
        assert_eq!(shown(&kept), Some(1));

        let mut forgotten = state(false);
        show(&mut forgotten, Subject::Kind(0));
        close_window(&mut forgotten);
        assert!(!travel(&mut forgotten, true));
    }

    #[test]
    fn backspace_closes_the_window_where_it_was_opened() {
        let mut state = state(true);
        show(&mut state, Subject::Kind(0));
        close_window(&mut state);
        show(&mut state, Subject::Kind(1));
        show(&mut state, Subject::Kind(2));
        back(&mut state);
        assert_eq!(shown(&state), Some(1));
        back(&mut state);
        assert_eq!(shown(&state), None, "not the page of the window before");
    }
}
