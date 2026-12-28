//! Clicks and key presses on the panel.

use super::*;

/// An item under a held-down mouse button.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub(super) item: ItemKey,
    pub(super) button: i32,
    pub(super) start: [f32; 2],
    /// In the item list or bookmarks: there, give mode gives the item.
    pub(super) in_lists: bool,
    /// The pressed bookmark (index into `State::bookmarks`).
    pub(super) bookmark: Option<usize>,
    pub(super) dragging: bool,
}

pub(super) fn change_setting(state: &mut State, host: &dyn ClientHost, setting: Setting, shift: bool) {
    let by = if shift { 5 } else { 1 };
    let config = &mut state.config;
    let bounded = |value: u32, delta: i32, (min, max, _): (u32, u32, u32)| {
        (value as i32 + delta * by).clamp(min as i32, max as i32) as u32
    };
    match setting {
        Setting::Columns(delta) => config.max_columns = bounded(config.max_columns, delta, settings::COLUMNS),
        Setting::Rows(delta) => config.max_rows = bounded(config.max_rows, delta, settings::ROWS),
        Setting::CentredSearch => config.centred_search = !config.centred_search,
        Setting::GiveItems => config.give_items = !config.give_items,
        Setting::BookmarkHint => config.bookmark_hint = !config.bookmark_hint,
        Setting::KeepHistory => config.keep_history = !config.keep_history,
        Setting::SmartSearch => config.smart_search = !config.smart_search,
        Setting::PerPage(delta) => {
            config.recipes_per_page = bounded(config.recipes_per_page, delta, settings::PER_PAGE)
        }
        Setting::ResetWindow => {
            state.window_offset = Some([0.0; 2]);
            window::save(host, [0.0; 2]);
            return;
        }
    }
    config.save(host);
}

pub(super) fn press(
    state: &mut State,
    host: &dyn ClientHost,
    mouse: [f32; 2],
    button: i32,
    modifiers: u32,
    can_give: bool,
) -> bool {
    state.swallow_char = None;
    if let Some(rect) = state.frame.search
        && let Some(search) = &mut state.search
    {
        if button == 1 && gui::inside(mouse, rect) {
            // Right click on the search field clears it, like JEI.
            search.field().set_value("");
            search.widgets.set_focus(host, Some(search.id));
            set_query(state, String::new());
            return true;
        }
        if search.widgets.mouse_pressed(host, mouse, button, modifiers).handled() {
            return true;
        }
    }
    let target = state.frame.at(mouse).map(|h| h.target);
    let in_settings = state.frame.settings.is_some_and(|r| gui::inside(mouse, r));
    if state.settings_open && !in_settings && target != Some(Target::Config) {
        state.settings_open = false;
        if target.is_none() {
            return true;
        }
    }
    let Some(target) = target else { return covers(state, mouse) };
    let shift = modifiers & keys::SHIFT != 0;
    let frame = &state.frame;
    match target {
        Target::Block => {}
        // The click acts on release (`Client::mouse_released`), or becomes a drag.
        Target::Item(item) if button == 0 || button == 1 => {
            let in_lists = frame.items.is_some_and(|r| gui::inside(mouse, r));
            state.press = Some(Press { item, button, start: mouse, in_lists, bookmark: None, dragging: false });
        }
        Target::Bookmark(i) if button == 0 || button == 1 => {
            if let Some(mark) = state.bookmarks.get(i) {
                let item = mark.item;
                state.press =
                    Some(Press { item, button, start: mouse, in_lists: true, bookmark: Some(i), dragging: false });
            }
        }
        Target::Item(_) | Target::Bookmark(_) => {}
        Target::BookmarkRecipe(recipe) if button == 0 => {
            click_sound(host);
            if let Some(entry) = recipe_bookmark(state, host, recipe) {
                toggle_saved(state, host, entry);
            }
        }
        Target::ItemsPage(forward) => {
            click_sound(host);
            state.items_page = step(state.items_page, frame.item_pages, forward);
        }
        Target::BookmarksPage(forward) => {
            click_sound(host);
            state.bookmarks_page = step(state.bookmarks_page, frame.bookmark_pages, forward);
        }
        Target::RecipePage(forward) => {
            click_sound(host);
            let pages = frame.recipe_pages;
            if let Some(view) = &mut state.view {
                view.focus.page = step(view.focus.page, pages, forward);
            }
        }
        Target::Category(forward) => {
            click_sound(host);
            category(state, forward);
        }
        Target::Tab(tab) => {
            click_sound(host);
            select_tab(state, tab);
        }
        Target::Transfer(recipe) if button == 0 => {
            click_sound(host);
            // Like JEI: the items go into the crafting grid, and the screen comes back.
            state.pending.push(Pending::Transfer(state.db.entries[recipe as usize].id.clone(), shift));
            close_window(state);
        }
        // The title acts on release, or becomes a drag of the window.
        Target::MoveWindow | Target::Title if button == 0 => {
            let from = state.window_offset.unwrap_or([0.0; 2]);
            state.window_drag = Some((mouse, from));
            state.title_pressed = target == Target::Title;
        }
        Target::Level if button == 0 || button == 1 => {
            click_sound(host);
            state.level = step(state.level, LEVELS, button == 0);
            if let Some(view) = &mut state.view {
                view.layout = None;
            }
        }
        Target::SettingsTab(tab) if button == 0 => {
            click_sound(host);
            state.settings_tab = tab;
        }
        // Ctrl + click on the wrench toggles give mode, as in JEI.
        Target::Config if button == 0 && modifiers & keys::CONTROL != 0 => {
            if can_give {
                click_sound(host);
                change_setting(state, host, Setting::GiveItems, false);
            }
        }
        Target::Config if button == 0 => {
            click_sound(host);
            state.settings_open = !state.settings_open;
        }
        Target::Setting(Setting::GiveItems) if !can_give => {}
        Target::Setting(setting) if button == 0 => {
            click_sound(host);
            change_setting(state, host, setting, shift);
        }
        Target::Transfer(_)
        | Target::BookmarkRecipe(_)
        | Target::Config
        | Target::Setting(_)
        | Target::SettingsTab(_)
        | Target::MoveWindow
        | Target::Title
        | Target::Level => {}
    }
    true
}

/// The arrows are free on this screen: no text field of its own needs them (the creative
/// inventory's search, the anvil's name, perhaps a mod's menu).
fn takes_arrows(screen: &ScreenView<'_>) -> bool {
    screen.id == "inventory"
        && screen.menu.is_none_or(|menu| menu.starts_with("minecraft:") && menu != "minecraft:anvil")
}

pub(super) fn key_press(
    state: &mut State,
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    key: &str,
    modifiers: u32,
    repeat: bool,
) -> bool {
    // The search field has focus: every key goes to it (E does not close the inventory).
    let action = state.keys.action(key, modifiers);
    if let Some(search) = state.search.as_mut().filter(|s| s.focused()) {
        let typed = search.value();
        let smart = state.config.smart_search;
        // An older search (Up), a newer one (Down), or the end of the one shown in gray (Tab, or
        // Right at the end of the text).
        let accepts = key == "key.keyboard.tab" || (key == "key.keyboard.right" && search.at_end());
        let recalled = match action {
            Some(Action::OlderSearch) => Some(state.searches.recall(&typed, true, smart)),
            Some(Action::NewerSearch) => Some(state.searches.recall(&typed, false, smart)),
            _ if accepts => state.searches.completion(&typed, smart).map(|end| Some(typed + &end)),
            _ => None,
        };
        if let Some(recalled) = recalled {
            if let Some(text) = recalled {
                search.field().set_value(&text);
                set_query(state, text);
            }
        } else if matches!(key, "key.keyboard.escape" | "key.keyboard.enter" | "key.keyboard.keypad.enter") {
            search.widgets.set_focus(host, None);
        } else if let Outcome::Changed(_) = search.widgets.key_pressed(host, key, modifiers) {
            let query = search.value();
            state.searches.typed();
            set_query(state, query);
        }
        return true;
    }
    let window_open = state.view.is_some();
    if action == Some(Action::Toggle) {
        if !repeat {
            state.hidden = !state.hidden;
            state.settings_open = false;
        }
        return true;
    }
    if state.settings_open && key == "key.keyboard.escape" {
        state.settings_open = false;
        return true;
    }
    if window_open {
        if key == "key.keyboard.escape" || state.keys.is_inventory(key) {
            close_window(state);
            return true;
        }
        if action == Some(Action::Back) {
            back(state);
            return true;
        }
        if matches!(action, Some(Action::PreviousRecipe | Action::NextRecipe)) {
            travel(state, action == Some(Action::PreviousRecipe));
            return true;
        }
    } else if action == Some(Action::PreviousRecipe) && !state.hidden && takes_arrows(screen) && travel(state, true) {
        // The window closed by mistake, or after a "+", comes back.
        return true;
    }
    match action {
        Some(Action::FocusSearch) if !state.hidden && state.frame.search.is_some() => {
            if let Some(search) = &mut state.search {
                search.widgets.set_focus(host, Some(search.id));
            }
            true
        }
        Some(action @ (Action::ShowRecipes | Action::ShowUses | Action::Bookmark)) => {
            // The item under the cursor: LOI's own, otherwise the screen's slot (not under the
            // recipe window, nor in the creative inventory, which has its own search).
            let hovered = state.frame.target_at(screen.mouse);
            let mark = match hovered {
                Some(Target::Bookmark(i)) => state.bookmarks.get(i).copied(),
                _ => None,
            };
            let item = match hovered {
                Some(Target::Item(item)) => Some(item),
                _ => mark.map(|m| m.item),
            };
            let item = item.or_else(|| {
                (!covers(state, screen.mouse) && screen.id != "creative").then(|| host.screen_hovered_item()).flatten()
            });
            let Some(item) = item else { return covers(state, screen.mouse) };
            if !repeat {
                match (action, mark) {
                    // On a recipe bookmark, R opens that recipe; A removes any bookmark.
                    (Action::ShowRecipes, Some(Mark { recipe: Some(recipe), .. })) => {
                        show(state, Subject::Recipe(item, recipe));
                    }
                    (Action::ShowRecipes, _) => {
                        open(state, item, Mode::Recipes);
                    }
                    (Action::ShowUses, _) => {
                        open(state, item, Mode::Uses);
                    }
                    (_, Some(mark)) => remove_bookmark(state, host, mark.saved),
                    _ => toggle_bookmark(state, host, item),
                }
            }
            true
        }
        // Under the recipe window, the screen takes no keys (Q would drop an item).
        _ => covers(state, screen.mouse),
    }
}
