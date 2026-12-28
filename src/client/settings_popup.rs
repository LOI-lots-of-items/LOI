//! The settings window, above the wrench.

use super::*;

/// A line of the settings window: a number between - and +, or a single button.
struct Row {
    label: String,
    value: Option<u32>,
    less: Setting,
    more: Setting,
}

impl Row {
    fn number(host: &dyn ClientHost, key: &str, fallback: &str, value: u32, change: fn(i32) -> Setting) -> Self {
        let label = tr(host, &format!("loi.setting.{key}"), fallback);
        Self { label, value: Some(value), less: change(-1), more: change(1) }
    }

    fn button(host: &dyn ClientHost, key: &str, fallback: &str, setting: Setting) -> Self {
        Self { label: tr(host, &format!("loi.setting.{key}"), fallback), value: None, less: setting, more: setting }
    }
}

/// The settings window, above the wrench, in tabs.
pub(super) fn draw_settings(state: &mut State, draw: &mut dyn DrawContext, ctx: &Ctx) {
    let host = ctx.host;
    let Some(anchor) = state.frame.config else {
        state.settings_open = false;
        return;
    };
    let config = state.config;
    let moved = moved(state);
    let title = tr(host, "loi.settings.title", "LOI settings");
    let shift = tr(host, "loi.settings.shift", "Shift: by 5");
    let tabs: [(String, Vec<Row>); 3] = [
        (
            tr(host, "loi.settings.lists", "Lists"),
            vec![
                Row::number(host, "max_columns", "Max columns", config.max_columns, Setting::Columns),
                Row::number(host, "max_rows", "Max rows", config.max_rows, Setting::Rows),
                Row::button(host, "bookmark_hint", "Bookmark help", Setting::BookmarkHint),
                Row::button(host, "give_items", "Give items (creative or operator)", Setting::GiveItems),
            ],
        ),
        (
            tr(host, "loi.settings.recipes", "Recipes"),
            vec![
                Row::number(host, "recipes_per_page", "Recipes per page", config.recipes_per_page, Setting::PerPage),
                Row::button(host, "keep_history", "Keep the recipes seen", Setting::KeepHistory),
                Row::button(host, "window", "Recipe window", Setting::ResetWindow),
            ],
        ),
        (
            tr(host, "loi.settings.search", "Search"),
            vec![
                Row::button(host, "centred_search", "Search under the window", Setting::CentredSearch),
                Row::button(host, "smart_search", "Smart past searches", Setting::SmartSearch),
            ],
        ),
    ];
    let auto = tr(host, "loi.setting.auto", "Auto");
    let key = |action: Action| state.keys.label(host, action);
    let past_pages = [Action::PreviousRecipe, Action::NextRecipe].map(key).join(" / ");
    let past_searches = [Action::OlderSearch, Action::NewerSearch].map(key).join(" / ");
    // Wide enough for the longest label of all tabs, next to its buttons (64 pixels), and tall
    // enough for the longest tab: the window does not change with the tab.
    let labels = tabs.iter().flat_map(|(_, rows)| rows).map(|row| draw.text_width(&row.label));
    let widest = labels.fold(draw.text_width(&title) - 64.0, f32::max);
    let w = (widest + 14.0 + 70.0).ceil().clamp(170.0, (ctx.size[0] - 2.0 * MARGIN).max(170.0));
    let h = 43.0 + tabs.iter().map(|(_, rows)| rows.len()).max().unwrap_or(0) as f32 * 17.0;
    let x = (anchor[0] + anchor[2] - w).clamp(MARGIN, (ctx.size[0] - w - MARGIN).max(MARGIN));
    let y = (anchor[1] - h - 2.0).max(MARGIN);
    let rect = [x, y, w, h];
    let selected = state.settings_tab.min(tabs.len() - 1);
    let frame = &mut state.frame;
    gui::panel(draw, rect);
    frame.settings = Some(rect);
    frame.hit(rect, Target::Block, Tip::None);
    draw.text(&title, [x + 7.0, y + 7.0], gui::TEXT, false);

    // One button per tab, the selected one lit.
    let tab_w = ((w - 14.0 - 2.0 * (tabs.len() - 1) as f32) / tabs.len() as f32).floor();
    for (i, (name, _)) in tabs.iter().enumerate() {
        let button = [x + 7.0 + i as f32 * (tab_w + 2.0), y + 19.0, tab_w, 15.0];
        let name = gui::fit(draw, name, tab_w - 6.0);
        gui::text_button(draw, ctx.skin, button, &name, true, i == selected || gui::inside(ctx.mouse, button));
        if i == selected {
            draw.fill([button[0] + 2.0, button[1] + button[3], tab_w - 4.0, 1.0], gui::GOLD);
        }
        frame.hit(button, Target::SettingsTab(i), Tip::None);
    }

    let rows = tabs.into_iter().nth(selected).map(|(_, rows)| rows).unwrap_or_default();
    for (i, Row { label, value, less, more }) in rows.into_iter().enumerate() {
        let ly = y + 40.0 + i as f32 * 17.0;
        let label = gui::fit(draw, &label, w - 14.0 - 66.0);
        draw.text(&label, [x + 7.0, ly + 3.0], gui::TEXT, false);
        match value {
            Some(value) => {
                let minus = [x + w - 64.0, ly, 14.0, 14.0];
                let plus = [x + w - 21.0, ly, 14.0, 14.0];
                gui::text_button(draw, ctx.skin, minus, "-", true, gui::inside(ctx.mouse, minus));
                gui::text_button(draw, ctx.skin, plus, "+", true, gui::inside(ctx.mouse, plus));
                // 0 recipes per page: as many as the open screen holds.
                let shown =
                    if matches!(less, Setting::PerPage(_)) && value == 0 { auto.clone() } else { value.to_string() };
                gui::centred(draw, &shown, x + w - 35.5, ly + 3.0, gui::TEXT, false);
                let mut tip = vec![shift.clone()];
                if matches!(less, Setting::PerPage(_)) {
                    tip.insert(
                        0,
                        tr(host, "loi.setting.recipes_per_page.hint", "Auto: the window covers the open screen"),
                    );
                }
                frame.hit(minus, Target::Setting(less), Tip::Lines(tip.clone()));
                frame.hit(plus, Target::Setting(more), Tip::Lines(tip));
            }
            None if less == Setting::ResetWindow => {
                // The window moves by dragging its top; this button puts it back in place.
                let button = [x + w - 64.0, ly, 57.0, 14.0];
                let label = tr(host, "loi.setting.window.reset", "Reset");
                gui::text_button(draw, ctx.skin, button, &label, moved, moved && gui::inside(ctx.mouse, button));
                let target = if moved { Target::Setting(less) } else { Target::Block };
                frame.hit(
                    button,
                    target,
                    Tip::Lines(vec![tr(host, "loi.setting.window.hint", "Drag its top to move it")]),
                );
            }
            None => {
                let toggle = [x + w - 64.0, ly, 57.0, 14.0];
                let (on, enabled, tip) = match less {
                    Setting::GiveItems if ctx.can_give => (
                        config.give_items,
                        true,
                        vec![
                            tr(host, "loi.give.clicks", "Left click: a stack, right click: one"),
                            tr(host, "loi.give.toggle", "Ctrl-click the wrench: on or off"),
                        ],
                    ),
                    Setting::GiveItems => {
                        (false, false, vec![tr(host, "loi.give.unavailable", "Creative mode or operator rights only")])
                    }
                    Setting::BookmarkHint => (
                        config.bookmark_hint,
                        true,
                        vec![tr(
                            host,
                            "loi.setting.bookmark_hint.hint",
                            "The help on the left while there are no bookmarks",
                        )],
                    ),
                    Setting::KeepHistory => (
                        config.keep_history,
                        true,
                        vec![
                            tr(host, "loi.setting.keep_history.keys", "%s: the recipe seen before, after")
                                .replace("%s", &past_pages),
                            tr(host, "loi.setting.keep_history.hint", "OFF: forgotten when the window closes"),
                        ],
                    ),
                    Setting::SmartSearch => (
                        config.smart_search,
                        true,
                        vec![
                            tr(host, "loi.setting.smart_search.keys", "%s: past searches, Tab: complete")
                                .replace("%s", &past_searches),
                            tr(host, "loi.setting.smart_search.hint", "OFF: only the last one"),
                        ],
                    ),
                    _ => (config.centred_search, true, Vec::new()),
                };
                let (key, fallback) = if on { ("options.on", "ON") } else { ("options.off", "OFF") };
                gui::text_button(
                    draw,
                    ctx.skin,
                    toggle,
                    &tr(host, key, fallback),
                    enabled,
                    enabled && gui::inside(ctx.mouse, toggle),
                );
                frame.hit(toggle, Target::Setting(less), if tip.is_empty() { Tip::None } else { Tip::Lines(tip) });
            }
        }
    }
}
