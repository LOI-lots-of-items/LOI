//! A drawn recipe: its slots, its arrow, its results, and the tooltips of its slots.

use super::*;

/// Subdued text on the light background of a window.
const TEXT_SOFT: u32 = 0xFF70_7070;
/// What must not be used.
const TEXT_WARNING: u32 = 0xFFA0_1818;

/// A recipe slot: the item it displays, and on hover the other items it accepts.
pub(super) fn slot_cell(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    stack: &mod_api::Stack,
    stacks: &[mod_api::Stack],
    cell: Rect,
    mouse: [f32; 2],
    row: Option<&LootRow>,
) {
    let pad = ((cell[2] - 16.0) / 2.0).floor();
    let at = [cell[0] + pad, cell[1] + pad];
    gui::item(draw, stack.item, stack.count, at[0], at[1]);
    if gui::inside(mouse, cell) {
        gui::hover(draw, at[0], at[1]);
    }
    if let Some(row) = row {
        // The levels of an enchantment say it all; without one, a single line does.
        let (count, chance) = row.at(0);
        let odds = [Some(count), chance].into_iter().flatten().collect::<Vec<_>>().join("  ");
        let odds = (row.odds.len() == 1).then_some(odds);
        let lines = odds.into_iter().chain(row.needs.iter().chain(&row.notes).cloned()).collect();
        frame.hit(cell, Target::Item(stack.item), Tip::Drop(stack.item, lines));
        return;
    }
    let mut others: Vec<ItemKey> = Vec::new();
    for s in stacks {
        if s.item != stack.item && !others.contains(&s.item) {
            others.push(s.item);
        }
    }
    let tip = if others.is_empty() { Tip::Item(stack.item) } else { Tip::Slot(stack.item, others) };
    frame.hit(cell, Target::Item(stack.item), tip);
}

/// The tooltip of a slot that accepts several items: the displayed item's tooltip, then below it
/// a row of the others, which cycles when they do not all fit.
pub(super) fn draw_slot_tooltip(draw: &mut dyn DrawContext, ctx: &Ctx, item: ItemKey, others: &[ItemKey]) {
    let host = ctx.host;
    const PER_ROW: usize = 9;
    let mut lines = gui::item_tooltip_lines(host, item, &[]);
    lines.push(gui::styled(&tr(host, "loi.slot.also", "Also accepts:"), "gray", false));
    let _ = draw.gui_tooltip(&lines, ctx.mouse);
    let [tx, ty, _, th] = gui::tooltip_rect(host, &lines, ctx.mouse, ctx.size);
    let pages = others.len().div_ceil(PER_ROW);
    let page = ((ctx.now / 1500) as usize) % pages.max(1);
    let shown: Vec<ItemKey> = others.iter().skip(page * PER_ROW).take(PER_ROW).copied().collect();
    let w = (shown.len().max(1) as f32 * SLOT + 6.0).max(if pages > 1 { 40.0 } else { 0.0 });
    let h = SLOT + 6.0 + if pages > 1 { LINE_H } else { 0.0 };
    // Below the tooltip, or above it when there is no room.
    let x = tx.min(ctx.size[0] - w - 2.0).max(2.0);
    let y = if ty + th + 2.0 + h <= ctx.size[1] { ty + th + 2.0 } else { (ty - 2.0 - h).max(2.0) };
    gui::tooltip_frame(draw, [x, y, w, h]);
    for (i, &other) in shown.iter().enumerate() {
        gui::item(draw, other, 1, x + 4.0 + i as f32 * SLOT, y + 4.0);
    }
    if pages > 1 {
        let text = format!("{}/{}", page + 1, pages);
        draw.text(&text, [x + 4.0, y + SLOT + 4.0], TEXT_HINT, true);
    }
}

/// The preview of a recipe bookmark, next to the cursor: the item, its recipe, and what a click
/// does.
pub(super) fn draw_preview(state: &State, draw: &mut dyn DrawContext, ctx: &Ctx, recipe: u32) {
    let host = ctx.host;
    let Some(entry) = state.db.entries.get(recipe as usize) else { return };
    let shape = {
        let measure = |text: &str| draw.text_width(text);
        shape_of(entry, ctx.level, entry.view.results.first().and_then(|r| r.stacks.first()).map(|s| s.item), &measure)
    };
    let item = entry.view.results.first().and_then(|r| r.stacks.first()).map(|s| s.item);
    let title = item.map(|item| host.hover_name(&ItemStack::of(item))).unwrap_or_default();
    let hint = tr(host, "loi.bookmark_recipe.open", "Click: open this recipe");
    let kind = state.db.kinds.get(entry.kind as usize).map(|k| kind_name(host, &k.id)).unwrap_or_default();
    let w = (shape.width.max(draw.text_width(&title)).max(draw.text_width(&hint)).max(draw.text_width(&kind)) + 14.0)
        .ceil();
    let h = 7.0 + LINE_H + 4.0 + shape.height + 4.0 + 2.0 * LINE_H + 5.0;
    let [mx, my] = ctx.mouse;
    let [sw, sh] = ctx.size;
    let x = if mx + 12.0 + w <= sw - MARGIN { mx + 12.0 } else { (mx - 12.0 - w).max(MARGIN) };
    let y = (my - 12.0).clamp(MARGIN, (sh - MARGIN - h).max(MARGIN));
    gui::panel(draw, [x, y, w, h]);
    draw.text(&title, [x + 7.0, y + 7.0], gui::TEXT, false);
    let top = y + 7.0 + LINE_H + 4.0;
    // The preview is not clickable: its hit areas go into a separate frame.
    draw_recipe(draw, &mut Frame::default(), entry, &shape, [x + ((w - shape.width) / 2.0).floor(), top], ctx, item);
    let below = top + shape.height + 4.0;
    draw.text(&kind, [x + 7.0, below], TEXT_SOFT, false);
    draw.text(&hint, [x + 7.0, below + LINE_H], TEXT_SOFT, false);
}

/// The layout of a recipe, or of what a mob or a block drops.
/// `level` is the one of Looting or Fortune, `focus` the item being looked up.
pub(super) fn shape_of(entry: &Entry, level: usize, focus: Option<ItemKey>, text_width: &dyn Fn(&str) -> f32) -> Shape {
    match &entry.loot {
        Some(page) => {
            let gives = |item| entry.view.results.iter().position(|r| r.stacks.iter().any(|s| s.item == item));
            shape::loot(&entry.view, page, level, focus.and_then(gives), text_width)
        }
        None => shape::shape(&entry.view, text_width),
    }
}

/// A mob in its frame, which looks at the cursor like the player in the inventory.
fn draw_mob(draw: &mut dyn DrawContext, frame: &mut Frame, mob: &Mob, name: &str, rect: Rect, mouse: [f32; 2]) {
    let [x, y, w, h] = rect;
    gui::well(draw, rect);
    // A ghast is shrunk to fit; a silverfish keeps the size of the inventory's player.
    let (size, down) = mob.seen.fit(mob.height, [w - 4.0, h - 4.0], 30.0);
    // It follows the cursor, but never turns so much that it would leave its frame.
    let centre = [x + w / 2.0, y + h / 2.0];
    let look =
        [centre[0] + (mouse[0] - centre[0]).clamp(-60.0, 60.0), centre[1] + (mouse[1] - centre[1]).clamp(-30.0, 30.0)];
    let inside = [x + 1.0, y + 1.0, x + w - 1.0, y + h - 1.0];
    let view = GuiEntityView::new(inside, size, down, GuiEntityLook::At(look));
    if draw.entity(&GuiEntity::kind(mob.kind.as_str()), view).is_err() {
        gui::centred(draw, "?", x + w / 2.0, y + h / 2.0 - 4.0, gui::TEXT, false);
    }
    frame.hit(rect, Target::Block, Tip::Lines(vec![name.to_owned()]));
}

/// A recipe, with its top-left corner at `at`. A slot that accepts the item being looked up
/// (`focus`) shows only that item; the others cycle through their items, one per second.
pub(super) fn draw_recipe(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    entry: &Entry,
    shape: &Shape,
    [x, y]: [f32; 2],
    ctx: &Ctx,
    focus: Option<ItemKey>,
) {
    let host = ctx.host;
    let view = &entry.view;
    let rows = entry.loot.as_ref().map(|page| page.rows.as_slice()).unwrap_or_default();
    if let (Some([px, py, w, h]), Some(page)) = (shape.picture, &entry.loot)
        && let Some(mob) = &page.mob
    {
        draw_mob(draw, frame, mob, &page.title, [x + px, y + py, w, h], ctx.mouse);
    }
    for label in &shape.labels {
        let color = match label.tone {
            Tone::Plain => gui::TEXT,
            Tone::Soft => TEXT_SOFT,
            Tone::Warning => TEXT_WARNING,
        };
        draw.text(&label.text, [x + label.at[0], y + label.at[1]], color, false);
    }
    for mark in &shape.marks {
        let at = [x + mark.at[0], y + mark.at[1]];
        if let Some(item) = if mark.shears { ctx.shears } else { ctx.book } {
            draw.item(item, at, shape::MARK);
        }
        if mark.banned {
            gui::cross(draw, at, shape::MARK);
        }
    }
    let tick = (ctx.now / 1000) as usize;
    let shown = |stacks: &[mod_api::Stack]| {
        let focused = focus.and_then(|item| stacks.iter().find(|s| s.item == item));
        focused.or_else(|| (!stacks.is_empty()).then(|| &stacks[tick % stacks.len()])).cloned()
    };
    for (i, (stacks, &[sx, sy])) in view.slots.iter().zip(&shape.inputs).enumerate() {
        gui::slot(draw, x + sx, y + sy, SLOT);
        let cell = [x + sx, y + sy, SLOT, SLOT];
        // The tool of a block: any, or an enchanted one, with its book in the corner.
        let tool = entry.loot.as_ref().filter(|page| page.block && i == 1);
        let enchanted = tool.and_then(|page| page.enchantment(ctx.level));
        let stack = shown(stacks);
        if let Some(stack) = &stack {
            slot_cell(draw, frame, stack, stacks, cell, ctx.mouse, None);
        }
        if let Some(name) = enchanted {
            if let Some(book) = ctx.book.filter(|book| stack.as_ref().is_none_or(|stack| stack.item != *book)) {
                draw.item(book, [cell[0] + 8.0, cell[1] + 8.0], 10.0);
            }
            let tip = match stack {
                Some(stack) => (Target::Item(stack.item), Tip::Drop(stack.item, vec![name.to_owned()])),
                None => (Target::Block, Tip::Lines(vec![name.to_owned()])),
            };
            frame.hit(cell, tip.0, tip.1);
        } else if tool.is_some() && stack.is_none() {
            let any = tr(host, "loi.loot.any_tool", "Any tool, or bare hands");
            frame.hit(cell, Target::Block, Tip::Lines(vec![any]));
        }
    }
    if let Some([fx, fy]) = shape.flame {
        gui::flame(draw, x + fx, y + fy);
    }
    let progress = (view.layout == RecipeLayout::Cooking).then(|| (ctx.now % 2000) as f32 / 2000.0);
    for &[ax, ay] in &shape.arrows {
        gui::arrow(draw, x + ax, y + ay, progress);
    }
    let size = if shape.big { shape::BIG } else { SLOT };
    for (i, ((result, &[rx, ry]), chance)) in view.results.iter().zip(&shape.results).zip(&shape.chances).enumerate() {
        gui::slot(draw, x + rx, y + ry, size);
        if let Some(stack) = shown(&result.stacks) {
            slot_cell(draw, frame, &stack, &result.stacks, [x + rx, y + ry, size, size], ctx.mouse, rows.get(i));
        }
        if shape.marked == Some(i) {
            gui::outline(draw, [x + rx, y + ry, size, size], gui::GOLD);
        }
        if let Some(text) = chance {
            gui::centred(draw, text, x + rx + size / 2.0, y + ry + size + 1.0, gui::TEXT, false);
        }
    }
    let wells = view.fluid_inputs.iter().zip(&shape.fluids_in).chain(view.fluid_outputs.iter().zip(&shape.fluids_out));
    for (fluid, &[fx, fy]) in wells {
        let cell = [x + fx, y + fy, SLOT, SLOT];
        gui::slot(draw, cell[0], cell[1], SLOT);
        let id = match fluid.fluid {
            mod_api::FluidIdentity::Resolved(key) => key.id(host),
            mod_api::FluidIdentity::Unresolved(unresolved) => unresolved.id(host),
            _ => String::new(),
        };
        draw.fluid(&id, [cell[0] + 1.0, cell[1] + 1.0], 16.0);
        frame.hit(cell, Target::Block, Tip::Lines(vec![host.fluid_name(&id), format!("{} mB", fluid.amount)]));
    }
    if let Some([nx, ny]) = shape.note {
        draw.text(&view.note, [x + nx, y + ny], gui::TEXT, false);
    }
}
