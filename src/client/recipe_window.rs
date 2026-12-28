//! The recipe window: its placement, tabs, workstations and pages.

use super::*;

/// A recipe's "+" button, and the gap before it.
const PLUS: f32 = 12.0;
/// A tab, above the window.
const TAB: f32 = 24.0;
/// The smallest recipe window: the survival inventory (two crafting recipes fit in it).
const WINDOW_MIN: [f32; 2] = [176.0, 166.0];
/// The smallest height a number of recipes per page can give it.
const WINDOW_SMALLEST: f32 = 80.0;
/// The window header (recipe type, page), its bottom edge, and the spacing around recipes.
const HEADER: f32 = 36.0;
const FOOTER: f32 = 6.0;
const SPACING: f32 = 4.0;
/// The star and the "+" button, side by side at the bottom right of a recipe.
const BUTTONS: f32 = 2.0 * PLUS + 2.0;
/// The gap between a recipe and its buttons.
const BESIDE: f32 = 4.0;
/// The button for the level of Looting or Fortune.
const LEVEL: f32 = 30.0;
/// The workstation panel, to the left of the window.
const CATALYSTS: f32 = 26.0;
/// The top of an Information page's text, below the item slot.
const INFO_TOP: f32 = 34.0;

/// The recipe window, over a dark overlay, on top of the open screen (`screen`), which it covers
/// entirely. Its size does not change from one tab or page to another. Returns the horizontal
/// span it occupies, from left to right (workstations included).
pub(super) fn draw_window(
    state: &mut State,
    draw: &mut dyn DrawContext,
    ctx: &Ctx,
    open: &ScreenView<'_>,
    station: &Station<ItemKey>,
) -> Option<[f32; 2]> {
    let host = ctx.host;
    let screen = open.rect;
    let centred_search = state.config.centred_search;
    let wanted = state.config.recipes_per_page;
    let moved = moved(state);
    let offset = state.window_offset.unwrap_or([0.0; 2]);
    let level = state.level;
    let State { view, db, frame, bookmarks, visible, server_checks, window_offset, window_settle, .. } = state;
    let view = view.as_mut()?;
    let tab = view.focus.tab.min(view.groups.len().checked_sub(1)?);
    view.focus.tab = tab;
    let (kind_index, recipes) = &view.groups[tab];
    let kind = &db.kinds[*kind_index as usize];
    if view.layout.is_none() {
        let measure = |text: &str| draw.text_width(text);
        let focus = view.focus.item();
        let tabs: Vec<Shapes> = view
            .groups
            .iter()
            .map(|(kind, recipes)| {
                // Information text does not count toward the width: it wraps.
                let id = &db.kinds[*kind as usize].id;
                let is_info = id == info::KIND;
                let buttons = if kinds::is_by_hand(id) { PLUS } else { BUTTONS } + BESIDE;
                let list: Vec<Shape> = recipes
                    .iter()
                    .map(|&r| {
                        let entry = &db.entries[r as usize];
                        if is_info {
                            let mut bare = entry.view.clone();
                            bare.note.clear();
                            shape::shape(&bare, &measure)
                        } else {
                            shape_of(entry, level, focus, &measure)
                        }
                    })
                    .collect();
                let width = list.iter().map(|s| s.width).fold(0.0, f32::max);
                let height = list.iter().map(|s| s.height).fold(0.0, f32::max);
                let bonus =
                    recipes.iter().find_map(|&r| db.entries[r as usize].loot.as_ref().and_then(|page| page.bonus));
                Shapes { list, width, buttons, height, bonus }
            })
            .collect();
        let width = tabs.iter().map(|s| s.width + s.buttons).fold(0.0, f32::max);
        let height = tabs.iter().map(|s| s.height).fold(0.0, f32::max);
        let made = view.groups.iter().zip(&tabs).filter(|((kind, _), _)| {
            let id = &db.kinds[*kind as usize].id;
            id != info::KIND && !kinds::is_by_hand(id)
        });
        let unit = made.map(|(_, shapes)| shapes.height).reduce(f32::max).unwrap_or(3.0 * SLOT);
        view.layout = Some(Layout { tabs, width, height, unit });
    }
    let layout = view.layout.as_ref()?;
    let shapes = layout.tabs.get(tab)?;

    let [sw, sh] = ctx.size;
    let box_w = shapes.width + shapes.buttons;
    let box_h = shapes.height;
    let widest = layout.width + 12.0;
    let tallest = HEADER + FOOTER + 2.0 * SPACING + layout.height;
    // The "recipes per page" setting: the height needed for that many recipes.
    let height =
        (wanted > 0).then_some((HEADER + FOOTER + SPACING + wanted as f32 * (layout.unit + SPACING)).max(tallest));
    let ([x, y, w, h], home) = window_rect(ctx.size, screen, [widest, tallest], centred_search, height, offset);
    frame.window_home = Some(home);
    if std::mem::take(window_settle) {
        // The saved offset is the one actually applied: dragged past the screen edge, it keeps
        // no excess that would have to be dragged back before the window visibly moves.
        let settled = [x - home[0], y - home[1]];
        *window_offset = Some(settled);
        if settled != offset {
            window::save(host, settled);
        }
    }
    let (header, footer, spacing) = (HEADER, FOOTER, SPACING);
    let per_page = (((h - header - footer - spacing) / (box_h + spacing)).floor() as usize).max(1);
    // The "Information" tab: the item, then its text, page after page.
    let info_per_page = ((h - header - footer - INFO_TOP) / LINE_H).floor().max(1.0) as usize;
    // Each item's lines, page after page; a single item, unless the whole tab is shown.
    let info_pages: Option<Vec<(ItemKey, Vec<String>)>> = (kind.id == info::KIND).then(|| {
        let mut pages = Vec::new();
        for entry in recipes.iter().map(|&r| &db.entries[r as usize]) {
            let Some(item) = entry.view.slots.first().and_then(|slot| slot.first()).map(|s| s.item) else { continue };
            let lines = wrap(host, &entry.view.note, w - 16.0);
            pages.extend(lines.chunks(info_per_page).map(|lines| (item, lines.to_vec())));
        }
        pages
    });
    let pages = match &info_pages {
        Some(pages) => pages.len().max(1),
        None => recipes.len().div_ceil(per_page).max(1),
    };
    view.focus.page = view.focus.page.min(pages - 1);
    frame.recipe_pages = pages;
    let rows = if pages > 1 { per_page } else { recipes.len() };
    let area_top = y + header;
    let area_h = h - header - footer;

    if !moved {
        draw.fill_gradient([0.0, 0.0, sw, sh], 0xC010_1010, 0xD010_1010);
    }

    // The workstations, in a panel attached to the left side.
    let mut left = x;
    let catalysts = (((h - 10.0) / SLOT).floor().max(0.0) as usize).min(kind.catalysts.len());
    if catalysts > 0 {
        let panel = [x - 26.0, y, 30.0, catalysts as f32 * SLOT + 10.0];
        gui::panel(draw, panel);
        frame.hit(panel, Target::Block, Tip::None);
        for (i, &catalyst) in kind.catalysts.iter().take(catalysts).enumerate() {
            let (sx, sy) = (x - 21.0, y + 5.0 + i as f32 * SLOT);
            gui::slot(draw, sx, sy, SLOT);
            item_cell(draw, frame, catalyst, 1, [sx + 1.0, sy + 1.0], [sx, sy, SLOT, SLOT], ctx.mouse);
        }
        left = panel[0];
    }

    // The tabs: those that fit, around the selected one.
    let total = view.groups.len();
    let fits = ((w / TAB).floor() as usize).max(1);
    let first = if total <= fits { 0 } else { tab.saturating_sub(fits / 2).min(total - fits) };
    frame.tabs = Some([x, y - TAB, w, TAB]);
    let tab_rect = |i: usize| x + (i - first) as f32 * TAB;
    let tab_tip = |i: usize| -> Tip { Tip::Lines(vec![kind_name(host, &db.kinds[view.groups[i].0 as usize].id)]) };
    let icon_of = |i: usize| db.kinds[view.groups[i].0 as usize].icon.or(view.focus.item());
    for i in (first..total.min(first + fits)).filter(|&i| i != tab) {
        let rect = [tab_rect(i), y - TAB + 3.0, TAB, TAB - 2.0];
        gui::tab(draw, rect, false);
        if let Some(icon) = icon_of(i) {
            gui::item(draw, icon, 1, rect[0] + 4.0, rect[1] + 4.0);
        }
        let tip = tab_tip(i);
        frame.hit(rect, Target::Tab(i), tip);
    }
    let window = [x, y, w, h];
    gui::panel(draw, window);
    frame.window = Some(window);
    frame.hit(window, Target::Block, Tip::None);
    // Dragging the top of the window moves it; its arrows, drawn afterwards, stay buttons.
    frame.hit([x, y, w, HEADER - 4.0], Target::MoveWindow, Tip::None);
    if (first..first + fits).contains(&tab) {
        let rect = [tab_rect(tab), y - TAB, TAB, TAB + 3.0];
        gui::tab(draw, rect, true);
        if let Some(icon) = icon_of(tab) {
            gui::item(draw, icon, 1, rect[0] + 4.0, rect[1] + 5.0);
        }
        let tip = tab_tip(tab);
        frame.hit([rect[0], rect[1], TAB, TAB], Target::Tab(tab), tip);
    }

    // The header: the recipe type between its arrows, the page between its own.
    let small = 13.0;
    let arrows = |draw: &mut dyn DrawContext, frame: &mut Frame, ty: f32, target: fn(bool) -> Target| {
        let previous = [x + 5.0, ty, small, small];
        let next = [x + w - 5.0 - small, ty, small, small];
        gui::icon_button(draw, ctx.skin, previous, Icon::Previous, gui::inside(ctx.mouse, previous));
        gui::icon_button(draw, ctx.skin, next, Icon::Next, gui::inside(ctx.mouse, next));
        frame.hit(previous, target(false), Tip::None);
        frame.hit(next, target(true), Tip::None);
    };
    let title = gui::fit(draw, &kind_name(host, &kind.id), w - 2.0 * (small + 8.0));
    // The title, a button as in JEI: everything this tab holds.
    let whole = matches!(view.focus.subject, Subject::Kind(_));
    let title_w = draw.text_width(&title) + 8.0;
    let title_rect = [(x + (w - title_w) / 2.0).floor(), y + 5.0, title_w, 13.0];
    if !whole {
        if gui::inside(ctx.mouse, title_rect) {
            draw.fill(title_rect, 0x40FF_FFFF);
        }
        let tip = tr(host, "loi.kind.all", "Click: everything in this tab");
        frame.hit(title_rect, Target::Title, Tip::Lines(vec![tip]));
    }
    gui::centred(draw, &title, x + w / 2.0, y + 8.0, gui::TEXT, false);
    if total > 1 {
        arrows(draw, frame, y + 5.0, Target::Category);
    }
    let page = format!("{}/{}", view.focus.page + 1, pages);
    gui::centred(draw, &page, x + w / 2.0, y + 23.0, gui::TEXT, false);
    if pages > 1 {
        arrows(draw, frame, y + 20.0, Target::RecipePage);
    }

    // The level of Looting or Fortune the drops are shown at: its book, and a number.
    if let Some(bonus) = shapes.bonus {
        let button = [x + w - 5.0 - small - 2.0 - LEVEL, y + 20.0, LEVEL, small];
        gui::text_button(draw, ctx.skin, button, "", true, gui::inside(ctx.mouse, button));
        if let Some(book) = ctx.book {
            draw.item(book, [button[0] + 2.0, button[1] + 1.0], 11.0);
        }
        gui::centred(draw, recipes::roman(level), button[0] + 21.0, button[1] + 3.0, gui::WHITE, true);
        let tip = vec![
            recipes::bonus_name(host, bonus, level),
            tr(host, "loi.loot.level", "Click: next level, right click: previous"),
        ];
        frame.hit(button, Target::Level, Tip::Lines(tip));
    }

    if let Some(pages) = &info_pages {
        if let Some((item, lines)) = pages.get(view.focus.page) {
            draw_info(draw, frame, ctx, *item, lines, [x, area_top, w]);
        }
        return Some([left, x + w]);
    }

    // The recipes on the page, evenly spaced.
    let gap = ((area_h - rows as f32 * box_h) / (rows as f32 + 1.0)).floor().max(0.0);
    let bx = x + ((w - box_w) / 2.0).floor();
    let start = view.focus.page * per_page;
    for (i, &recipe) in recipes.iter().enumerate().skip(start).take(per_page) {
        let by = area_top + gap + (i - start) as f32 * (box_h + gap);
        let shape = &shapes.list[i];
        let cx = bx + ((shapes.width - shape.width) / 2.0).floor();
        let cy = by + ((box_h - shape.height) / 2.0).floor();
        let entry = &db.entries[recipe as usize];
        draw_recipe(draw, frame, entry, shape, [cx, cy], ctx, view.focus.item());
        visible.push(recipe);
        // The "+" is grayed out when it would do nothing: wrong workstation, grid too small,
        // missing items (in red under the cursor, as in JEI). What no menu makes has none.
        let plus = [bx + box_w - PLUS, cy + shape.height - PLUS, PLUS, PLUS];
        let by_hand = kinds::is_by_hand(&kind.id);
        if !by_hand {
            let hovered = gui::inside(ctx.mouse, plus);
            let state = transfer_of(entry, kind, station, server_checks.get(&recipe).copied());
            let ready = state == Transfer::Ready;
            gui::text_button(draw, ctx.skin, plus, "+", ready, hovered);
            if let Transfer::Missing(cells) = &state
                && hovered
            {
                for &[sx, sy] in cells.iter().filter_map(|&i| shape.inputs.get(i)) {
                    draw.fill([cx + sx + 1.0, cy + sy + 1.0, 16.0, 16.0], 0x80FF_0000);
                }
            }
            let target = if ready { Target::Transfer(recipe) } else { Target::Block };
            frame.hit(plus, target, Tip::Lines(transfer_tip(host, &state, kind, open)));
        }
        // The star: bookmarks the recipe, to come back to it in one click.
        let star = if by_hand { plus } else { [plus[0] - PLUS - 2.0, plus[1], PLUS, PLUS] };
        let marked = bookmarks.iter().any(|mark| mark.recipe == Some(recipe));
        gui::button(draw, ctx.skin, star, true, gui::inside(ctx.mouse, star));
        gui::star(draw, star[0] + 2.0, star[1] + 2.0, if marked { gui::GOLD } else { gui::WHITE });
        let tip = if marked {
            vec![tr(host, "loi.bookmark_recipe.remove", "Remove this recipe from bookmarks")]
        } else {
            vec![
                tr(host, "loi.bookmark_recipe", "Bookmark this recipe"),
                tr(host, "loi.bookmark_recipe.hint", "Its bookmark opens this recipe only"),
            ]
        };
        frame.hit(star, Target::BookmarkRecipe(recipe), Tip::Lines(tip));
    }
    Some([left, x + w])
}

/// An Information page: the item in a large slot in the middle, then the lines of its text.
pub(super) fn draw_info(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    ctx: &Ctx,
    item: ItemKey,
    lines: &[String],
    [x, y, w]: [f32; 3],
) {
    let size = shape::BIG;
    let sx = x + ((w - size) / 2.0).floor();
    gui::slot(draw, sx, y + 2.0, size);
    let pad = ((size - 16.0) / 2.0).floor();
    item_cell(draw, frame, item, 1, [sx + pad, y + 2.0 + pad], [sx, y + 2.0, size, size], ctx.mouse);
    for (i, line) in lines.iter().enumerate() {
        draw.text(line, [x + 8.0, y + INFO_TOP + i as f32 * LINE_H], gui::TEXT, false);
    }
}

/// A text wrapped to `width` pixels, keeping its line breaks.
pub(super) fn wrap(host: &dyn ClientHost, text: &str, width: f32) -> Vec<String> {
    match host.text_split(&Text::literal(text.to_owned()), width as i32) {
        Ok(lines) => lines.iter().map(|line| host.text_string(line).unwrap_or_default()).collect(),
        Err(_) => text.lines().map(str::to_owned).collect(),
    }
}

/// The placement of the recipe window within the game screen (`size`), for an open screen
/// (`screen`) and the largest recipe on the page (`[width, height]`, margins included).
/// The tabs sit above it, and the search field below it when it is placed under the window
/// (`centred_search`).
///
/// The window takes the place of the open screen, covering it exactly, and only grows for a
/// recipe larger than that screen: its size depends on neither the tab nor the page, and a
/// single recipe fills it.
///
/// `height`, when the player has chosen a number of recipes per page, replaces the height of
/// the open screen. `offset` moves the window, without letting it leave the game screen.
/// Returns the rect it takes and its home position (the top-left corner, without `offset`).
pub(super) fn window_rect(
    [sw, sh]: [f32; 2],
    screen: Rect,
    [widest, tallest]: [f32; 2],
    centred_search: bool,
    height: Option<f32>,
    offset: [f32; 2],
) -> (Rect, [f32; 2]) {
    let w = screen[2].max(widest).max(WINDOW_MIN[0]).min(sw - 2.0 * (MARGIN + CATALYSTS)).floor();
    let room_top = MARGIN + TAB;
    let room_bottom = sh - MARGIN - if centred_search { NAV + 2.0 } else { 0.0 };
    let room = (room_bottom - room_top).max(WINDOW_MIN[1]);
    let h = match height {
        Some(h) => h.max(WINDOW_SMALLEST),
        None => screen[3].max(tallest).max(WINDOW_MIN[1]),
    }
    .min(room)
    .floor();
    let within = |at: f32, low: f32, high: f32| at.min(high).max(low).floor();
    let (x_range, y_range) = ((MARGIN + CATALYSTS, sw - MARGIN - w), (room_top, room_bottom - h));
    let home = [
        within(screen[0] + (screen[2] - w) / 2.0, x_range.0, x_range.1),
        within(screen[1] + (screen[3] - h) / 2.0, y_range.0, y_range.1),
    ];
    let x = within(home[0] + offset[0], x_range.0, x_range.1);
    let y = within(home[1] + offset[1], y_range.0, y_range.1);
    ([x, y, w, h], home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recipe_window_covers_the_inventory_whatever_its_recipes() {
        // The inventory (176 × 166) in the middle of a 640 × 360 screen (GUI scale 3 at 1080p).
        let size = [640.0, 360.0];
        let inventory = [232.0, 97.0, 176.0, 166.0];
        // A crafting recipe (114 × 54, with buttons and margins): the window is the inventory.
        let crafting = [114.0 + BUTTONS + 20.0, HEADER + FOOTER + 2.0 * SPACING + 54.0];
        let place = |screen: Rect, content: [f32; 2], centred: bool| {
            window_rect(size, screen, content, centred, None, [0.0; 2]).0
        };
        assert_eq!(place(inventory, crafting, true), inventory);
        assert_eq!(place(inventory, [60.0, 70.0], false), inventory);
        // The creative inventory is wider and shorter: the window covers it, as tall as the
        // survival one.
        let creative = [222.0, 112.0, 195.0, 136.0];
        assert_eq!(place(creative, crafting, true), [222.0, 97.0, 195.0, 166.0]);
        // A large recipe widens it around the inventory, without leaving the screen.
        let [x, _, w, _] = place(inventory, [240.0, 100.0], true);
        assert_eq!((x, w), (200.0, 240.0));
        let [_, y, _, h] = place(inventory, [100.0, 400.0], true);
        assert!(y >= MARGIN + TAB && y + h <= size[1] - MARGIN - NAV - 2.0);
    }

    #[test]
    fn the_recipe_window_moves_and_takes_the_chosen_height() {
        let size = [640.0, 360.0];
        let inventory = [232.0, 97.0, 176.0, 166.0];
        let content = [160.0, 104.0];
        // Moved 200 to the left: the inventory is uncovered; its home position does not change.
        let (rect, home) = window_rect(size, inventory, content, false, None, [-200.0, 0.0]);
        assert_eq!(home, [232.0, 97.0]);
        assert_eq!(rect, [32.0, 97.0, 176.0, 166.0]);
        assert!(rect[0] + rect[2] <= inventory[0]);
        // Too far: it stays on screen, workstations included.
        assert_eq!(
            window_rect(size, inventory, content, false, None, [-900.0, 900.0]).0[..2],
            [MARGIN + CATALYSTS, size[1] - MARGIN - 166.0]
        );
        // Four crafting recipes per page: taller than the inventory, within the screen's limits.
        let four = HEADER + FOOTER + SPACING + 4.0 * (54.0 + SPACING);
        assert_eq!(window_rect(size, inventory, content, false, Some(four), [0.0; 2]).0[3], four);
        assert_eq!(
            window_rect(size, inventory, content, false, Some(900.0), [0.0; 2]).0[3],
            size[1] - MARGIN - (MARGIN + TAB)
        );
        // Just one: smaller than the inventory.
        assert_eq!(window_rect(size, inventory, content, false, Some(30.0), [0.0; 2]).0[3], WINDOW_SMALLEST);
    }
}
