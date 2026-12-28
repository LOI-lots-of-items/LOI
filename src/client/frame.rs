//! What the last frame drew: its clickable areas, what a click on each one does, and the
//! tooltip each one shows.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Setting {
    Columns(i32),
    Rows(i32),
    CentredSearch,
    GiveItems,
    BookmarkHint,
    KeepHistory,
    SmartSearch,
    PerPage(i32),
    /// Moves the recipe window back to its home position.
    ResetWindow,
}

/// What a click at a given spot does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    /// A panel's background: the click stops there.
    Block,
    /// An item (list, bookmark, recipe slot, workstation): left click shows its recipes, right
    /// click its uses; in give mode, in the item list and bookmarks, gives a stack or just one.
    Item(ItemKey),
    ItemsPage(bool),
    BookmarksPage(bool),
    RecipePage(bool),
    Category(bool),
    Tab(usize),
    /// A recipe's "+" button (index into `Db::entries`).
    Transfer(u32),
    /// A recipe's star: adds the recipe to the bookmarks, or removes it.
    BookmarkRecipe(u32),
    /// A bookmark (index into `State::bookmarks`).
    Bookmark(usize),
    Config,
    Setting(Setting),
    /// A tab of the settings window.
    SettingsTab(usize),
    /// The top of the recipe window: dragging it moves the window.
    MoveWindow,
    /// The name of the recipe type: it moves the window too, and a click shows the whole type.
    Title,
    /// The level of Looting or Fortune the drops are shown at: the next one, or the one before
    /// with a right click.
    Level,
}

#[derive(Clone)]
pub(super) enum Tip {
    None,
    Item(ItemKey),
    Lines(Vec<String>),
    /// A recipe bookmark: the recipe itself.
    Recipe(u32),
    /// A recipe slot that accepts several items: the one shown, and the others.
    Slot(ItemKey, Vec<ItemKey>),
    /// An item, and lines of ours under its own: how a mob or a block gives it.
    Drop(ItemKey, Vec<String>),
}

pub(super) struct Hit {
    pub(super) rect: Rect,
    pub(super) target: Target,
    pub(super) tip: Tip,
}

/// What the last frame drew.
#[derive(Default)]
pub(super) struct Frame {
    pub(super) hits: Vec<Hit>,
    pub(super) items: Option<Rect>,
    pub(super) bookmarks: Option<Rect>,
    /// The bookmark column, full or empty: items are dropped onto it.
    pub(super) bookmark_zone: Option<Rect>,
    pub(super) tabs: Option<Rect>,
    pub(super) window: Option<Rect>,
    /// The recipe window's home position (its top-left corner).
    pub(super) window_home: Option<[f32; 2]>,
    pub(super) search: Option<Rect>,
    pub(super) config: Option<Rect>,
    pub(super) settings: Option<Rect>,
    pub(super) item_pages: usize,
    pub(super) bookmark_pages: usize,
    pub(super) recipe_pages: usize,
}

impl Frame {
    pub(super) fn hit(&mut self, rect: Rect, target: Target, tip: Tip) {
        self.hits.push(Hit { rect, target, tip });
    }

    /// What is under the cursor: the last one drawn, hence the topmost.
    pub(super) fn at(&self, p: [f32; 2]) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| gui::inside(p, h.rect))
    }

    pub(super) fn target_at(&self, p: [f32; 2]) -> Option<Target> {
        self.at(p).map(|h| h.target)
    }
}
