//! The LOI panel, drawn by the mod itself like JEI: the item list on the right of the screen,
//! the bookmarks on the left, the recipe window in the middle, and the settings window.
//!
//! Each drawn frame keeps its clickable areas (`Frame`): clicks, scrolling and key presses that
//! come before the next frame are resolved against them. A click on an item acts on release, as
//! in JEI: pressing then moving drags the item (into the bookmarks, or out of them).

mod frame;
mod input;
mod lists;
mod marks;
mod navigation;
mod recipe;
mod recipe_window;
mod settings_popup;
mod station;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use mod_api::client::widgets::{Outcome, TextField, WidgetId, Widgets};
use mod_api::{
    ClientHost, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView, ItemKey, ItemStack, MenuSlotKind, RecipeLayout,
    RecipeTransferResult, ScreenView, SoundPlay, Text,
};

use crate::bookmarks::{self, Saved};
use crate::gui::{self, Icon, Rect, SLOT, Skin};
use crate::info;
use crate::keys::{self, Action, Keys};
use crate::kinds;
use crate::loot::{Bonus, LEVELS, Source};
use crate::recipes::{self, Db, Entry, Kind, LootRow, Mob, Mode};
use crate::search::{Query, Searchable};
use crate::searches::Searches;
use crate::settings::{self, Config};
use crate::shape::{self, Shape, Tone};
use crate::transfer::{self, Station, Transfer};
use crate::window;

use self::frame::*;
use self::input::*;
use self::lists::*;
use self::marks::*;
use self::navigation::*;
use self::recipe::*;
use self::recipe_window::*;
use self::settings_popup::*;
use self::station::*;

/// Gap from the edge of the screen.
const MARGIN: f32 = 4.0;
/// The row of page buttons above the lists.
const NAV: f32 = 20.0;
/// One line of text.
const LINE_H: f32 = 10.0;
/// Hint text, on the game's dark background.
const TEXT_HINT: u32 = 0xFFA0_A0A0;
/// How far the cursor must move for a click to become a drag.
const DRAG: f32 = 4.0;
/// The most mobs, blocks and chests taken from a server.
const LOOT_MAX: usize = 65_536;
/// A key's character arrives right after the key itself.
const SWALLOW_MS: u64 = 100;

/// An entry of the item list.
struct Item {
    key: ItemKey,
    search: Searchable,
}

/// Actions waiting for the next tick, where writing is allowed.
enum Pending {
    /// A recipe's "+" button (its id), with Shift.
    Transfer(String, bool),
    Give(ItemKey, u32),
}

#[derive(Default)]
struct State {
    /// Whether to rebuild everything on the next tick (joined a world, recipes received).
    dirty: bool,
    items: Vec<Item>,
    by_id: HashMap<String, ItemKey>,
    /// What mobs and blocks drop, from the server; the parts received so far.
    loot: Vec<Source>,
    loot_parts: Vec<Source>,
    db: Db,
    query: String,
    /// The filtered list (indices into `items`).
    filtered: Vec<usize>,
    items_page: usize,
    /// The bookmarks from the file, read once; kept from one world to the next.
    saved: Option<Vec<Saved>>,
    /// The ones that exist in this world, in order.
    bookmarks: Vec<Mark>,
    bookmarks_page: usize,
    view: Option<View>,
    /// The pages seen before this one, and after it (once gone back).
    history: Vec<Focus>,
    future: Vec<Focus>,
    /// The length of the history when the window opened: Backspace stops there.
    opened_at: usize,
    /// The level of Looting or Fortune the drops are shown at.
    level: usize,
    /// The panel is hidden (Ctrl + O).
    hidden: bool,
    settings_open: bool,
    settings_tab: usize,
    /// The language of the indexed names (`language.code`): the index is rebuilt when it changes.
    language: Option<String>,
    config: Config,
    keys: Keys,
    ticks: u32,
    search: Option<Search>,
    /// The search field had focus on the last frame.
    typing: bool,
    searches: Searches,
    frame: Frame,
    pending: Vec<Pending>,
    press: Option<Press>,
    /// The recipe window's offset from its home position (`window`), read once.
    window_offset: Option<[f32; 2]>,
    /// The window drag: where it started, and the offset at that time.
    window_drag: Option<([f32; 2], [f32; 2])>,
    /// It started on the title, and has not moved yet: a click.
    title_pressed: bool,
    /// A drag just ended: the next frame brings the offset back to where the window actually
    /// sits on screen (it never leaves the screen) and saves it.
    window_settle: bool,
    /// The recipes on the shown page, and what the server says about their "+" when it knows.
    visible: Vec<u32>,
    server_checks: HashMap<u32, RecipeTransferResult>,
    /// When LOI took a key (in milliseconds): its character, which follows right after, is not
    /// typed anywhere (Ctrl + F used to type an "f" into the search field).
    swallow_char: Option<u64>,
}

#[derive(Default)]
pub struct Client {
    state: Mutex<State>,
    /// The recipe window is open: the screen underneath does not show its tooltips.
    window_open: AtomicBool,
    /// LOI is drawing its own tooltip.
    own_tooltip: AtomicBool,
    /// The server says the player has the rights to use `/give`.
    server_gives: AtomicBool,
    /// The recipe window hides what is under the cursor (at its home position it covers the
    /// whole screen; once moved, only itself).
    covers_pointer: AtomicBool,
}

/// The player is in creative mode: they take whatever they want, as in the creative inventory.
fn creative(host: &dyn ClientHost) -> bool {
    host.local_player().and_then(|player| player.is_creative(host)).unwrap_or(false)
}

/// The screens the panel shows on: container screens (the inventory, chests, workstations,
/// modded machines) and the creative inventory.
fn shows_on(screen: &ScreenView<'_>) -> bool {
    matches!(screen.id, "inventory" | "creative")
}

impl Client {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    fn sync(&self, state: &State) {
        self.window_open.store(state.view.is_some(), Ordering::Relaxed);
    }

    /// Rebuild on the next tick: a new world, or recipes from the server.
    pub fn invalidate(&self) {
        self.state().dirty = true;
    }

    /// Leaving the world: forget everything except the bookmarks and the past searches.
    pub fn clear(&self) {
        let mut state = self.state();
        let saved = state.saved.take();
        let window_offset = state.window_offset;
        let searches = std::mem::take(&mut state.searches);
        *state = State { saved, window_offset, searches, ..State::default() };
        self.server_gives.store(false, Ordering::Relaxed);
        self.sync(&state);
    }

    /// What the server says about the player's rights (`server`).
    pub fn set_server_gives(&self, allowed: bool) {
        self.server_gives.store(allowed, Ordering::Relaxed);
    }

    /// What mobs and blocks drop, in parts (`server`).
    pub fn receive_loot(&self, first: bool, last: bool, sources: Vec<Source>) {
        let mut state = self.state();
        if first {
            state.loot_parts.clear();
        }
        // Far more than any set of mods has: a server that never stops sending is not followed.
        if state.loot_parts.len() + sources.len() > LOOT_MAX {
            state.loot_parts.clear();
            return;
        }
        state.loot_parts.extend(sources);
        if last {
            state.loot = std::mem::take(&mut state.loot_parts);
            state.dirty = true;
        }
    }

    /// The player can give themselves items: in creative mode, or with the rights to `/give`.
    fn can_give(&self, host: &dyn ClientHost) -> bool {
        creative(host) || self.server_gives.load(Ordering::Relaxed)
    }

    /// Gives an item to the player: the way the creative inventory does in creative mode,
    /// otherwise through `/give`, which the server checks.
    fn give(&self, host: &mut dyn ClientHost, item: ItemKey, count: u32) {
        if creative(&*host) {
            if host.give(item, count).is_ok() {
                host.play_local_sound(&SoundPlay::ui("minecraft:entity.item.pickup"), 0);
            }
        } else if self.server_gives.load(Ordering::Relaxed) {
            let id = item.id(&*host);
            let _ = host.send_chat(&format!("/give @s {id} {count}"));
        }
    }

    pub fn reconfigure(&self, host: &dyn ClientHost) {
        self.state().config = Config::read(host);
    }

    /// The screen is closing: the recipe window closes with it.
    pub fn screen_closed(&self, host: &dyn ClientHost) {
        let mut state = self.state();
        close_window(&mut state);
        state.settings_open = false;
        state.press = None;
        state.frame = Frame::default();
        if let Some(search) = &mut state.search {
            search.widgets.set_focus(host, None);
        }
        remember_search(&mut state, host);
        self.sync(&state);
    }

    /// The screen's tooltips are muted under the recipe window.
    pub fn mutes_tooltip(&self) -> bool {
        self.covers_pointer.load(Ordering::Relaxed) && !self.own_tooltip.load(Ordering::Relaxed)
    }

    /// Once per tick: the requested "+" transfers, the settings and key bindings, and the
    /// database when it needs rebuilding.
    pub fn tick(&self, host: &mut dyn ClientHost) {
        let mut state = self.state();
        for pending in std::mem::take(&mut state.pending) {
            match pending {
                Pending::Transfer(recipe, max) => {
                    host.transfer_recipe_id(&recipe, max);
                }
                Pending::Give(item, count) => self.give(host, item, count),
            }
        }
        if state.ticks.is_multiple_of(20) {
            state.keys = Keys::read(&*host);
            state.config = Config::read(&*host);
        }
        if state.ticks.is_multiple_of(10) {
            ask_server_checks(&mut state, host);
        }
        state.ticks = state.ticks.wrapping_add(1);
        let language = host.translate("language.code");
        if state.language != language {
            state.language = language;
            state.dirty = true;
        }
        if !state.dirty {
            return;
        }
        state.dirty = false;
        let (items, by_id) = index_items(&*host);
        state.items = items;
        state.by_id = by_id;
        state.db = Db::build(host, &state.loot);
        forget_pages(&mut state);
        refilter(&mut state);
        if state.saved.is_none() {
            state.saved = Some(bookmarks::load(&*host));
        }
        if state.window_offset.is_none() {
            state.window_offset = Some(window::load(&*host));
        }
        state.searches.load(&*host);
        resolve_bookmarks(&mut state);
        self.sync(&state);
    }

    /// Draws the panel on the screen, then the tooltip for whatever is under the cursor.
    pub fn draw(&self, host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
        if !shows_on(screen) {
            return;
        }
        let mut guard = self.state();
        let state = &mut *guard;
        state.frame = Frame::default();
        if state.items.is_empty() {
            return;
        }
        let can_give = self.can_give(host);
        let ctx = Ctx {
            host,
            size: draw.size(),
            mouse: screen.mouse,
            skin: Skin::probe(draw),
            now: host.millis(),
            can_give,
            give: can_give && state.config.give_items,
            level: state.level,
            book: state.by_id.get("minecraft:enchanted_book").copied(),
            shears: state.by_id.get("minecraft:shears").copied(),
        };
        let exclusions = host.screen_exclusion();
        let window = screen.rect;
        let (mut left, mut right) = (window[0], window[0] + window[2]);
        let station = if state.view.is_some() { station_of(host, screen) } else { Station::default() };
        state.visible.clear();
        // At its home position the recipe window covers the screen and the lists move aside for
        // it; once moved, the lists stay put and the window is drawn over them.
        let moved = moved(state);
        if !moved && let Some([l, r]) = draw_window(state, draw, &ctx, screen, &station) {
            left = left.min(l);
            right = right.max(r);
        }
        if !state.hidden {
            draw_bookmarks(state, draw, &ctx, left, &exclusions);
            draw_items(state, draw, &ctx, window, right, &exclusions);
        }
        if moved {
            draw_window(state, draw, &ctx, screen, &station);
        }
        remember_search(state, host);
        if !state.hidden && state.settings_open {
            draw_settings(state, draw, &ctx);
        }
        self.covers_pointer.store(covers(state, ctx.mouse), Ordering::Relaxed);
        // The dragged item follows the cursor, with no tooltip.
        if let Some(press) = state.press.filter(|p| p.dragging) {
            gui::item(draw, press.item, 1, ctx.mouse[0] - 8.0, ctx.mouse[1] - 8.0);
            return;
        }
        let tip = state.frame.at(ctx.mouse).map(|h| h.tip.clone()).unwrap_or(Tip::None);
        self.own_tooltip.store(true, Ordering::Relaxed);
        match tip {
            Tip::None => {}
            Tip::Item(item) => gui::item_tooltip(draw, host, item, &[], ctx.mouse),
            Tip::Lines(lines) => gui::text_tooltip(draw, &lines, ctx.mouse),
            Tip::Recipe(recipe) => draw_preview(state, draw, &ctx, recipe),
            Tip::Slot(item, others) => draw_slot_tooltip(draw, &ctx, item, &others),
            Tip::Drop(item, lines) => {
                let lines: Vec<Text> = lines.iter().map(|line| gui::styled(line, "gray", false)).collect();
                gui::item_tooltip(draw, host, item, &lines, ctx.mouse);
            }
        }
        self.own_tooltip.store(false, Ordering::Relaxed);
    }

    /// A mouse button press: true when LOI takes it.
    pub fn mouse_pressed(&self, host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32, modifiers: u32) -> bool {
        if !shows_on(screen) {
            return false;
        }
        let mut state = self.state();
        let taken = press(&mut state, host, screen.mouse, button, modifiers, self.can_give(host));
        self.sync(&state);
        taken
    }

    /// A button release: a click on an item acts now, or the dragged item is dropped.
    pub fn mouse_released(&self, host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
        let mut state = self.state();
        let released = state.search.as_mut().is_some_and(|s| s.widgets.mouse_released(button).handled());
        if button == 0 && state.window_drag.take().is_some() {
            // The release may come before the frame that shows the last movement: the offset is
            // the drag's own, and the next frame brings it back on screen.
            if std::mem::take(&mut state.title_pressed) {
                let kind = state.view.as_ref().and_then(|view| view.groups.get(view.focus.tab)).map(|(kind, _)| *kind);
                if let Some(kind) = kind {
                    click_sound(host);
                    show(&mut state, Subject::Kind(kind));
                }
                self.sync(&state);
                return true;
            }
            if let Some(offset) = state.window_offset {
                window::save(host, offset);
            }
            state.window_settle = true;
            return true;
        }
        let Some(press) = state.press.take_if(|p| p.button == button) else { return released };
        let recipe = press.bookmark.and_then(|i| state.bookmarks.get(i)?.recipe);
        if press.dragging {
            drop_item(&mut state, host, press, screen.mouse);
        } else if press.in_lists && state.config.give_items && self.can_give(host) {
            // Give mode, as in JEI: left click gives a full stack, right click a single item.
            let count = if button == 0 { host.max_stack_size(press.item).unwrap_or(64).max(1) } else { 1 };
            state.pending.push(Pending::Give(press.item, count));
        } else if let Some(recipe) = recipe.filter(|_| button == 0) {
            // A recipe bookmark opens just that recipe.
            show(&mut state, Subject::Recipe(press.item, recipe));
        } else {
            open(&mut state, press.item, if button == 0 { Mode::Recipes } else { Mode::Uses });
        }
        self.sync(&state);
        true
    }

    pub fn mouse_dragged(&self, host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
        let mut state = self.state();
        if let Some(press) = state.press.as_mut().filter(|p| p.button == button) {
            let [dx, dy] = [screen.mouse[0] - press.start[0], screen.mouse[1] - press.start[1]];
            press.dragging |= dx * dx + dy * dy > DRAG * DRAG;
            return true;
        }
        if let Some((start, from)) = state.window_drag.filter(|_| button == 0) {
            let [dx, dy] = [screen.mouse[0] - start[0], screen.mouse[1] - start[1]];
            state.title_pressed &= dx * dx + dy * dy <= DRAG * DRAG;
            if state.title_pressed {
                return true;
            }
            let offset = [from[0] + screen.mouse[0] - start[0], from[1] + screen.mouse[1] - start[1]];
            state.window_offset = Some(offset.map(f32::round));
            return true;
        }
        let dragged =
            state.search.as_mut().is_some_and(|s| s.widgets.mouse_dragged(host, screen.mouse, button).handled());
        dragged || (covers(&state, screen.mouse) && shows_on(screen))
    }

    /// The scroll wheel: turns the pages of whatever is under the cursor.
    pub fn mouse_scrolled(&self, screen: &ScreenView<'_>, scroll: [f64; 2]) -> bool {
        if !shows_on(screen) {
            return false;
        }
        let mut guard = self.state();
        let state = &mut *guard;
        let covered = covers(state, screen.mouse);
        if scroll[1] == 0.0 {
            return covered;
        }
        let forward = scroll[1] < 0.0;
        let over = |r: Option<Rect>| r.is_some_and(|r| gui::inside(screen.mouse, r));
        let frame = &state.frame;
        if over(frame.items) {
            state.items_page = step(state.items_page, frame.item_pages, forward);
        } else if over(frame.bookmarks) {
            state.bookmarks_page = step(state.bookmarks_page, frame.bookmark_pages, forward);
        } else if over(frame.tabs) {
            category(state, forward);
        } else if over(frame.window) {
            let pages = frame.recipe_pages;
            if let Some(view) = &mut state.view {
                view.focus.page = step(view.focus.page, pages, forward);
            }
        } else {
            return covered;
        }
        true
    }

    /// A key press: true when LOI takes it.
    pub fn key_pressed(
        &self,
        host: &dyn ClientHost,
        screen: &ScreenView<'_>,
        key: &str,
        modifiers: u32,
        repeat: bool,
    ) -> bool {
        if !shows_on(screen) {
            return false;
        }
        let mut state = self.state();
        let typing = state.search.as_ref().is_some_and(Search::focused);
        let taken = key_press(&mut state, host, screen, key, modifiers, repeat);
        // The character of a key taken by LOI, or typed with Ctrl, is swallowed.
        let swallow = (taken && !typing) || (typing && modifiers & keys::CONTROL != 0);
        state.swallow_char = swallow.then(|| host.millis());
        self.sync(&state);
        taken
    }

    /// A typed character: goes to the search field when it has focus.
    pub fn char_typed(&self, host: &dyn ClientHost, screen: &ScreenView<'_>, c: char) -> bool {
        if !shows_on(screen) {
            return false;
        }
        let mut guard = self.state();
        let state = &mut *guard;
        if state.swallow_char.take().is_some_and(|at| host.millis().saturating_sub(at) <= SWALLOW_MS) {
            return true;
        }
        let covered = covers(state, screen.mouse);
        let Some(search) = state.search.as_mut().filter(|s| s.focused()) else { return covered };
        if let Outcome::Changed(_) = search.widgets.char_typed(host, c) {
            let query = search.value();
            state.searches.typed();
            set_query(state, query);
        }
        true
    }
}

/// What all the drawing functions share.
struct Ctx<'a> {
    host: &'a dyn ClientHost,
    size: [f32; 2],
    mouse: [f32; 2],
    skin: Skin,
    now: u64,
    /// The player may give themselves items (creative mode or operator rights).
    can_give: bool,
    /// They may, and give mode is on: a click on a listed item gives it.
    give: bool,
    /// The level of Looting or Fortune the drops are shown at.
    level: usize,
    /// The enchanted book, which stands for an enchantment, and the shears, to say not to use them.
    book: Option<ItemKey>,
    shears: Option<ItemKey>,
}

/// The tag for items that recipe viewers do not list (technical items), a convention shared by
/// JEI, EMI and REI: a mod hides items from all of them by adding them to it.
const HIDDEN_TAG: &str = "c:hidden_from_recipe_viewers";

/// Every item in the game, in registry order (vanilla, then mods), with its name in the
/// player's language, except those in the `HIDDEN_TAG` tag. `by_id` keeps them all: a bookmark
/// or a recipe can still show them.
fn index_items(host: &dyn ClientHost) -> (Vec<Item>, HashMap<String, ItemKey>) {
    let keys = host.item_keys();
    let hidden: HashSet<String> = recipes::tag_items(host, HIDDEN_TAG).into_iter().collect();
    let mut items = Vec::with_capacity(keys.len());
    let mut by_id = HashMap::with_capacity(keys.len());
    for key in keys {
        let id = key.id(host);
        if id == "minecraft:air" {
            continue;
        }
        if !hidden.contains(&id) {
            let name = host.hover_name(&ItemStack::of(key));
            items.push(Item { key, search: Searchable::new(&name, &id) });
        }
        by_id.insert(id, key);
    }
    (items, by_id)
}

fn refilter(state: &mut State) {
    let query = Query::parse(&state.query);
    state.filtered = if query.is_empty() {
        (0..state.items.len()).collect()
    } else {
        state.items.iter().enumerate().filter(|(_, item)| query.matches(&item.search)).map(|(i, _)| i).collect()
    };
}

/// Once the search field is left, its search joins the past ones, if it found something.
fn remember_search(state: &mut State, host: &dyn ClientHost) {
    let typing = state.search.as_ref().is_some_and(Search::focused);
    if state.typing && !typing && !state.filtered.is_empty() && state.searches.remember(&state.query) {
        state.searches.save(host);
    }
    state.typing = typing;
}

fn set_query(state: &mut State, query: String) {
    if query != state.query {
        state.query = query;
        state.items_page = 0;
        refilter(state);
    }
}

/// The recipe window takes whatever is under the cursor: at its home position it covers the
/// whole screen; once moved, only what it draws (including its tabs and workstations).
fn covers(state: &State, mouse: [f32; 2]) -> bool {
    state.view.is_some() && (!moved(state) || state.frame.at(mouse).is_some())
}

fn moved(state: &State) -> bool {
    state.window_offset.is_some_and(|offset| offset != [0.0; 2])
}

fn click_sound(host: &dyn ClientHost) {
    host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click"), 0);
}

fn tr(host: &dyn ClientHost, key: &str, fallback: &str) -> String {
    host.translate(key).unwrap_or_else(|| fallback.to_owned())
}

/// A recipe type's name: our own translations, then those its mod provides, otherwise its id
/// made readable.
fn kind_name(host: &dyn ClientHost, kind: &str) -> String {
    kinds::name_keys(kind).iter().find_map(|key| host.translate(key)).unwrap_or_else(|| kinds::pretty(kind))
}
