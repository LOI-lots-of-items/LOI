//! The settings window, above the wrench.

use super::*;

/// The settings window, above the wrench.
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
    let rows: [(String, Option<u32>, Setting, Setting); 6] = [
        (
            tr(host, "loi.setting.max_columns", "Max columns"),
            Some(config.max_columns),
            Setting::Columns(-1),
            Setting::Columns(1),
        ),
        (tr(host, "loi.setting.max_rows", "Max rows"), Some(config.max_rows), Setting::Rows(-1), Setting::Rows(1)),
        (
            tr(host, "loi.setting.recipes_per_page", "Recipes per page"),
            Some(config.recipes_per_page),
            Setting::PerPage(-1),
            Setting::PerPage(1),
        ),
        (
            tr(host, "loi.setting.centred_search", "Search under the window"),
            None,
            Setting::CentredSearch,
            Setting::CentredSearch,
        ),
        (
            tr(host, "loi.setting.give_items", "Give items (creative or operator)"),
            None,
            Setting::GiveItems,
            Setting::GiveItems,
        ),
        (tr(host, "loi.setting.window", "Recipe window"), None, Setting::ResetWindow, Setting::ResetWindow),
    ];
    let auto = tr(host, "loi.setting.auto", "Auto");
    // Wide enough for the longest label, next to its buttons (64 pixels).
    let widest = rows.iter().map(|(label, ..)| draw.text_width(label)).fold(draw.text_width(&title) - 64.0, f32::max);
    let w = (widest + 14.0 + 70.0).ceil().clamp(150.0, (ctx.size[0] - 2.0 * MARGIN).max(150.0));
    let h = 25.0 + rows.len() as f32 * 17.0;
    let x = (anchor[0] + anchor[2] - w).clamp(MARGIN, (ctx.size[0] - w - MARGIN).max(MARGIN));
    let y = (anchor[1] - h - 2.0).max(MARGIN);
    let rect = [x, y, w, h];
    let frame = &mut state.frame;
    gui::panel(draw, rect);
    frame.settings = Some(rect);
    frame.hit(rect, Target::Block, Tip::None);
    draw.text(&title, [x + 7.0, y + 7.0], gui::TEXT, false);

    for (i, (label, value, less, more)) in rows.into_iter().enumerate() {
        let ly = y + 22.0 + i as f32 * 17.0;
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
