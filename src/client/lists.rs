//! The two lists, on either side of the screen: the items on the right, with the search field and
//! the wrench, and the bookmarks on the left.

use super::*;

/// The search text colors: normal, and when nothing matches.
const TEXT_FIELD: u32 = 0xFFE0_E0E0;
const TEXT_NOT_FOUND: u32 = 0xFFFF_5555;

/// The search field.
pub(super) struct Search {
    pub(super) widgets: Widgets,
    pub(super) id: WidgetId,
}

impl Search {
    pub(super) fn new() -> Self {
        let mut widgets = Widgets::new();
        let id = widgets.add_text_field(TextField::new([0.0; 4], 50));
        Self { widgets, id }
    }

    pub(super) fn field(&mut self) -> &mut TextField {
        self.widgets.text_field_mut(self.id).expect("the search field is the only widget")
    }

    pub(super) fn value(&self) -> String {
        self.widgets.text_field(self.id).map(|f| f.value().to_owned()).unwrap_or_default()
    }

    pub(super) fn focused(&self) -> bool {
        self.widgets.focused() == Some(self.id)
    }

    /// The cursor is at the end of the text, with nothing selected.
    pub(super) fn at_end(&self) -> bool {
        self.widgets.text_field(self.id).is_some_and(|field| {
            field.edit.cursor == field.edit.highlight && field.edit.cursor == field.value().chars().count()
        })
    }
}

/// An item slot: the item, the highlight under the cursor, and its click area (`cell`).
pub(super) fn item_cell(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    item: ItemKey,
    count: u32,
    at: [f32; 2],
    cell: Rect,
    mouse: [f32; 2],
) {
    gui::item(draw, item, count, at[0], at[1]);
    if gui::inside(mouse, cell) {
        gui::hover(draw, at[0], at[1]);
    }
    frame.hit(cell, Target::Item(item), Tip::Item(item));
}

/// The slots of a grid, minus those covering what the screen draws outside its window (the
/// recipe book, status effects) or other mods' panels.
pub(super) fn grid_cells(x: f32, y: f32, columns: u32, rows: u32, exclusions: &[Rect]) -> Vec<Rect> {
    let mut cells = Vec::with_capacity((columns * rows) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let cell = [x + column as f32 * SLOT, y + row as f32 * SLOT, SLOT, SLOT];
            if !exclusions.iter().any(|e| gui::overlaps(*e, cell)) {
                cells.push(cell);
            }
        }
    }
    cells
}

/// The page buttons, with "3/12" between them.
pub(super) fn nav_row(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    ctx: &Ctx,
    [x, y, w, h]: Rect,
    page: usize,
    pages: usize,
    target: fn(bool) -> Target,
) {
    let previous = [x, y, NAV, h];
    let next = [x + w - NAV, y, NAV, h];
    gui::icon_button(draw, ctx.skin, previous, Icon::Previous, gui::inside(ctx.mouse, previous));
    gui::icon_button(draw, ctx.skin, next, Icon::Next, gui::inside(ctx.mouse, next));
    frame.hit(previous, target(false), Tip::None);
    frame.hit(next, target(true), Tip::None);
    let text = format!("{}/{}", page + 1, pages);
    if draw.text_width(&text) <= w - 2.0 * NAV - 4.0 {
        gui::centred(draw, &text, x + w / 2.0, y + ((h - 8.0) / 2.0).floor(), gui::WHITE, true);
    }
}

/// How many columns and rows fit, within the limits set in the settings.
pub(super) fn fit(width: f32, height: f32, config: &Config) -> (u32, u32) {
    let count = |room: f32| (room / SLOT).floor().max(0.0) as u32;
    (count(width).min(config.max_columns), count(height).min(config.max_rows))
}

/// The item list, to the right of the window, with the search field and the wrench.
pub(super) fn draw_items(
    state: &mut State,
    draw: &mut dyn DrawContext,
    ctx: &Ctx,
    window: Rect,
    right: f32,
    exclusions: &[Rect],
) {
    let host = ctx.host;
    let [sw, sh] = ctx.size;
    let x0 = right + MARGIN;
    let x1 = sw - MARGIN;
    let field = NAV + 2.0;
    let centred = state.config.centred_search && sh - (window[1] + window[3]) >= field + MARGIN;
    let top = MARGIN + NAV + 2.0;
    let bottom = sh - MARGIN - if centred { 0.0 } else { field };
    let (columns, rows) = fit(x1 - x0, bottom - top, &state.config);
    if columns < 3 || rows < 1 {
        return;
    }
    let gw = columns as f32 * SLOT;
    let gx = x1 - gw;
    let cells = grid_cells(gx, top, columns, rows, exclusions);
    let per_page = cells.len().max(1);
    let pages = state.filtered.len().div_ceil(per_page).max(1);
    state.items_page = state.items_page.min(pages - 1);

    let completion = state.searches.completion(&state.query, state.config.smart_search);
    let State { frame, items, filtered, search, query, .. } = state;
    let area = [gx, MARGIN, gw, top - MARGIN + rows as f32 * SLOT];
    frame.items = Some(area);
    frame.item_pages = pages;
    frame.hit(area, Target::Block, Tip::None);
    nav_row(draw, frame, ctx, [gx, MARGIN, gw, NAV], state.items_page, pages, Target::ItemsPage);
    for (cell, &index) in cells.iter().zip(filtered.iter().skip(state.items_page * per_page)) {
        item_cell(draw, frame, items[index].key, 1, [cell[0] + 1.0, cell[1] + 1.0], *cell, ctx.mouse);
    }

    let y = sh - MARGIN - NAV;
    let (search_rect, config_rect) = if centred {
        let w = window[2].max(120.0);
        let x = window[0] + ((window[2] - w) / 2.0).floor();
        ([x, y, w - NAV - 2.0, NAV], [x + w - NAV, y, NAV, NAV])
    } else {
        ([gx, y, gw - NAV - 2.0, NAV], [gx + gw - NAV, y, NAV, NAV])
    };
    let search = search.get_or_insert_with(Search::new);
    let focused = search.focused();
    let hint = tr(host, "loi.search.hint", "Search...");
    let not_found = filtered.is_empty() && !query.is_empty();
    let field = search.field();
    field.rect = search_rect;
    field.text_color = if not_found { TEXT_NOT_FOUND } else { TEXT_FIELD };
    // In gray: what the field is for, or the past search that what is typed seems to begin.
    field.suggestion = if focused { completion } else { field.value().is_empty().then_some(hint) };
    field.message = tr(host, "loi.search", "Search");
    let _ = search.widgets.draw(draw, host, ctx.mouse);
    frame.search = Some(search_rect);
    frame.hit(search_rect, Target::Block, Tip::None);

    gui::icon_button(draw, ctx.skin, config_rect, Icon::Config, gui::inside(ctx.mouse, config_rect));
    let mut tip = vec![tr(host, "loi.settings", "Settings")];
    if ctx.give {
        // Give mode tints the wrench red, as JEI does.
        let [x, y, w, h] = config_rect;
        draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], 0x60FF_0000);
        tip.push(tr(host, "loi.give.active", "Give mode: clicking an item gives it"));
    }
    frame.config = Some(config_rect);
    frame.hit(config_rect, Target::Config, Tip::Lines(tip));
}

/// The bookmarks, to the left of the window. When empty, their area explains how to add some.
pub(super) fn draw_bookmarks(state: &mut State, draw: &mut dyn DrawContext, ctx: &Ctx, left: f32, exclusions: &[Rect]) {
    let top = MARGIN + NAV + 2.0;
    let (columns, rows) = fit(left - 2.0 * MARGIN, ctx.size[1] - MARGIN - top, &state.config);
    if columns < 1 || rows < 1 {
        return;
    }
    let gx = MARGIN;
    let gw = columns as f32 * SLOT;
    let zone = [gx, MARGIN, gw, top - MARGIN + rows as f32 * SLOT];
    state.frame.bookmark_zone = Some(zone);
    if state.press.is_some_and(|p| p.dragging && p.bookmark.is_none()) {
        let color = if gui::inside(ctx.mouse, zone) { 0x50FF_FFFF } else { 0x28FF_FFFF };
        draw.fill(zone, color);
    }
    if state.bookmarks.is_empty() {
        if state.config.bookmark_hint {
            draw_bookmark_hint(state, ctx.host, draw, [gx, top, gw]);
        }
        return;
    }
    let cells = grid_cells(gx, top, columns, rows, exclusions);
    let per_page = cells.len().max(1);
    let pages = state.bookmarks.len().div_ceil(per_page).max(1);
    state.bookmarks_page = state.bookmarks_page.min(pages - 1);
    let start = state.bookmarks_page * per_page;
    let shown = (state.bookmarks.len() - start).min(per_page);

    let State { frame, bookmarks, .. } = state;
    let used_rows = cells.get(shown.saturating_sub(1)).map_or(0.0, |c| c[1] + SLOT - top);
    let area = [gx, MARGIN, gw, top - MARGIN + used_rows];
    frame.bookmarks = Some(area);
    frame.bookmark_pages = pages;
    frame.hit(area, Target::Block, Tip::None);
    if pages > 1 && columns >= 3 {
        nav_row(draw, frame, ctx, [gx, MARGIN, gw, NAV], state.bookmarks_page, pages, Target::BookmarksPage);
    }
    for (j, (cell, mark)) in cells.iter().zip(bookmarks.iter().skip(start)).enumerate() {
        let i = start + j;
        let [x, y, ..] = *cell;
        gui::item(draw, mark.item, 1, x + 1.0, y + 1.0);
        if gui::inside(ctx.mouse, *cell) {
            gui::hover(draw, x + 1.0, y + 1.0);
        }
        // A recipe bookmark carries a small star, and shows its recipe on hover.
        let tip = match mark.recipe {
            Some(recipe) => {
                gui::small_star(draw, x, y);
                Tip::Recipe(recipe)
            }
            None => Tip::Item(mark.item),
        };
        frame.hit(*cell, Target::Bookmark(i), tip);
    }
}

/// The empty bookmarks: their title, and how to add some, with the key the player has bound.
pub(super) fn draw_bookmark_hint(
    state: &State,
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    [x, y, w]: [f32; 3],
) {
    if w < 4.0 * SLOT {
        return;
    }
    draw.text(&tr(host, "loi.bookmarks", "Bookmarks"), [x, y], gui::WHITE, true);
    let key = state.keys.label(host, Action::Bookmark);
    let hint = tr(host, "loi.bookmarks.hint", "Drag an item here, or hover it and press %s, to bookmark it.")
        .replace("%s", &key);
    let lines = host.text_split(&Text::literal(hint.clone()), w as i32).unwrap_or_default();
    let lines: Vec<String> = lines.iter().filter_map(|line| host.text_string(line).ok()).collect();
    let lines = if lines.is_empty() { vec![hint] } else { lines };
    for (i, line) in lines.iter().enumerate() {
        draw.text(line, [x, y + 14.0 + i as f32 * 10.0], TEXT_HINT, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_under_an_exclusion_are_skipped() {
        let cells = grid_cells(0.0, 0.0, 3, 2, &[[18.0, 18.0, 10.0, 10.0]]);
        assert_eq!(cells.len(), 5);
        assert!(!cells.contains(&[18.0, 18.0, SLOT, SLOT]));
    }

    #[test]
    fn the_settings_bound_what_fits() {
        let config = Config { max_rows: 4, ..Config::default() };
        assert_eq!(fit(400.0, 400.0, &config), (9, 4));
        assert_eq!(fit(60.0, 400.0, &config), (3, 4));
    }
}
