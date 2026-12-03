//! A drawn recipe: its slots, its arrow, its results, and the tooltips of its slots.

use super::*;

/// Subdued text on the light background of a window.
const TEXT_SOFT: u32 = 0xFF70_7070;

/// A recipe slot: the item it displays, and on hover the other items it accepts.
pub(super) fn slot_cell(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    stack: &mod_api::Stack,
    stacks: &[mod_api::Stack],
    at: [f32; 2],
    cell: Rect,
    mouse: [f32; 2],
) {
    gui::item(draw, stack.item, stack.count, at[0], at[1]);
    if gui::inside(mouse, cell) {
        gui::hover(draw, at[0], at[1]);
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
        shape::shape(&entry.view, &measure)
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
    draw_recipe(
        draw,
        &mut Frame::default(),
        &entry.view,
        &shape,
        [x + ((w - shape.width) / 2.0).floor(), top],
        ctx,
        item,
    );
    let below = top + shape.height + 4.0;
    draw.text(&kind, [x + 7.0, below], TEXT_SOFT, false);
    draw.text(&hint, [x + 7.0, below + LINE_H], TEXT_SOFT, false);
}

/// A recipe, with its top-left corner at `at`. A slot that accepts the item being looked up
/// (`focus`) shows only that item; the others cycle through their items, one per second.
pub(super) fn draw_recipe(
    draw: &mut dyn DrawContext,
    frame: &mut Frame,
    view: &RecipeView,
    shape: &Shape,
    [x, y]: [f32; 2],
    ctx: &Ctx,
    focus: Option<ItemKey>,
) {
    let host = ctx.host;
    let tick = (ctx.now / 1000) as usize;
    let shown = |stacks: &[mod_api::Stack]| {
        let focused = focus.and_then(|item| stacks.iter().find(|s| s.item == item));
        focused.or_else(|| (!stacks.is_empty()).then(|| &stacks[tick % stacks.len()])).cloned()
    };
    for (stacks, &[sx, sy]) in view.slots.iter().zip(&shape.inputs) {
        gui::slot(draw, x + sx, y + sy, SLOT);
        if let Some(stack) = shown(stacks) {
            let at = [x + sx + 1.0, y + sy + 1.0];
            slot_cell(draw, frame, &stack, stacks, at, [x + sx, y + sy, SLOT, SLOT], ctx.mouse);
        }
    }
    if let Some([fx, fy]) = shape.flame {
        gui::flame(draw, x + fx, y + fy);
    }
    let progress = (view.layout == RecipeLayout::Cooking).then(|| (ctx.now % 2000) as f32 / 2000.0);
    gui::arrow(draw, x + shape.arrow[0], y + shape.arrow[1], progress);
    let size = if shape.big { shape::BIG } else { SLOT };
    let pad = ((size - 16.0) / 2.0).floor();
    for ((result, &[rx, ry]), chance) in view.results.iter().zip(&shape.results).zip(&shape.chances) {
        gui::slot(draw, x + rx, y + ry, size);
        if let Some(stack) = shown(&result.stacks) {
            let at = [x + rx + pad, y + ry + pad];
            slot_cell(draw, frame, &stack, &result.stacks, at, [x + rx, y + ry, size, size], ctx.mouse);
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
