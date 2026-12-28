//! LOI's settings: in Options > Mods > LOI, and in the wrench window, below the search bar.

use mod_api::{ClientHost, Registrar, SettingSpec};

use crate::MOD_ID;

/// The maximum number of columns of the lists (items and bookmarks).
pub const MAX_COLUMNS: &str = "max_columns";
/// The maximum number of rows of the lists.
pub const MAX_ROWS: &str = "max_rows";
/// The search bar below the window when there is room.
pub const CENTRED_SEARCH: &str = "centred_search";
/// Give mode: clicking an item in the list gives it, in creative or with operator
/// rights.
pub const GIVE_ITEMS: &str = "give_items";
/// Recipes per page in the recipe window; 0: as many as the open screen can fit.
pub const RECIPES_PER_PAGE: &str = "recipes_per_page";
/// The bookmarks' title and help text, while there are none.
pub const BOOKMARK_HINT: &str = "bookmark_hint";
/// The recipes seen are kept when the window closes, until the player leaves the world.
pub const KEEP_HISTORY: &str = "keep_history";
/// The search field completes with every past search that starts the same way, not only recalls
/// the last one.
pub const SMART_SEARCH: &str = "smart_search";

/// The bounds of the columns and rows, and their default values.
pub const COLUMNS: (u32, u32, u32) = (2, 30, 9);
pub const ROWS: (u32, u32, u32) = (2, 50, 50);
pub const PER_PAGE: (u32, u32, u32) = (0, 10, 0);

pub fn register(r: &mut dyn Registrar) {
    let specs = [
        SettingSpec::range(
            MAX_COLUMNS,
            "loi.setting.max_columns",
            COLUMNS.0.into(),
            COLUMNS.1.into(),
            1.0,
            COLUMNS.2.into(),
        ),
        SettingSpec::range(MAX_ROWS, "loi.setting.max_rows", ROWS.0.into(), ROWS.1.into(), 1.0, ROWS.2.into()),
        SettingSpec::toggle(CENTRED_SEARCH, "loi.setting.centred_search", false),
        SettingSpec::toggle(GIVE_ITEMS, "loi.setting.give_items", false),
        SettingSpec::range(
            RECIPES_PER_PAGE,
            "loi.setting.recipes_per_page",
            PER_PAGE.0.into(),
            PER_PAGE.1.into(),
            1.0,
            PER_PAGE.2.into(),
        ),
        SettingSpec::toggle(BOOKMARK_HINT, "loi.setting.bookmark_hint", true),
        SettingSpec::toggle(KEEP_HISTORY, "loi.setting.keep_history", true),
        SettingSpec::toggle(SMART_SEARCH, "loi.setting.smart_search", true),
    ];
    for spec in specs {
        // A refusal can only come from a typo here: the setting is missing, the mod still works.
        let _ = r.register_setting(spec);
    }
}

/// The settings, read once per tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub max_columns: u32,
    pub max_rows: u32,
    pub centred_search: bool,
    pub give_items: bool,
    /// 0: as many as the open screen can fit.
    pub recipes_per_page: u32,
    /// The bookmarks' title and help text, while there are none.
    pub bookmark_hint: bool,
    pub keep_history: bool,
    pub smart_search: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_columns: COLUMNS.2,
            max_rows: ROWS.2,
            centred_search: false,
            give_items: false,
            recipes_per_page: PER_PAGE.2,
            bookmark_hint: true,
            keep_history: true,
            smart_search: true,
        }
    }
}

impl Config {
    pub fn read(host: &dyn ClientHost) -> Self {
        let number = |key, (min, max, default): (u32, u32, u32)| {
            host.setting_f64(key).map_or(default, |v| (v.round() as u32).clamp(min, max))
        };
        Self {
            max_columns: number(MAX_COLUMNS, COLUMNS),
            max_rows: number(MAX_ROWS, ROWS),
            centred_search: host.setting_bool(CENTRED_SEARCH).unwrap_or(false),
            give_items: host.setting_bool(GIVE_ITEMS).unwrap_or(false),
            recipes_per_page: number(RECIPES_PER_PAGE, PER_PAGE),
            bookmark_hint: host.setting_bool(BOOKMARK_HINT).unwrap_or(true),
            keep_history: host.setting_bool(KEEP_HISTORY).unwrap_or(true),
            smart_search: host.setting_bool(SMART_SEARCH).unwrap_or(true),
        }
    }

    /// Saves a setting changed in the wrench window.
    pub fn save(&self, host: &dyn ClientHost) {
        host.set_setting(MOD_ID, MAX_COLUMNS, &self.max_columns.to_string());
        host.set_setting(MOD_ID, MAX_ROWS, &self.max_rows.to_string());
        let flag = |on: bool| if on { "true" } else { "false" };
        host.set_setting(MOD_ID, CENTRED_SEARCH, flag(self.centred_search));
        host.set_setting(MOD_ID, GIVE_ITEMS, flag(self.give_items));
        host.set_setting(MOD_ID, RECIPES_PER_PAGE, &self.recipes_per_page.to_string());
        host.set_setting(MOD_ID, BOOKMARK_HINT, flag(self.bookmark_hint));
        host.set_setting(MOD_ID, KEEP_HISTORY, flag(self.keep_history));
        host.set_setting(MOD_ID, SMART_SEARCH, flag(self.smart_search));
    }
}
