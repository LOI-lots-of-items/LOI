//! Basic drawing: Minecraft-style windows and slots, JEI buttons and icons (the game bundles
//! them under `horizon/jei/…`), text and tooltips.

use mod_api::text::TextStyle;
use mod_api::{ClientHost, DrawContext, ItemKey, ItemResource, ItemStack, Text, TooltipElement};

pub type Rect = [f32; 4];

/// An inventory slot.
pub const SLOT: f32 = 18.0;
/// Window text (chest titles).
pub const TEXT: u32 = 0xFF40_4040;
pub const WHITE: u32 = 0xFFFF_FFFF;
pub const GOLD: u32 = 0xFFFF_D23C;
/// The light overlay on a hovered slot.
const HOVER: u32 = 0x80FF_FFFF;
const BLACK: u32 = 0xFF00_0000;
const BODY: u32 = 0xFFC6_C6C6;
const LIGHT: u32 = 0xFFFF_FFFF;
const SHADOW: u32 = 0xFF55_5555;
const SLOT_BODY: u32 = 0xFF8B_8B8B;
const SLOT_SHADOW: u32 = 0xFF37_3737;

pub fn inside([x, y]: [f32; 2], [rx, ry, rw, rh]: Rect) -> bool {
    x >= rx && y >= ry && x < rx + rw && y < ry + rh
}

pub fn overlaps(a: Rect, b: Rect) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// What the game can draw: the JEI images it bundles, or only its own.
#[derive(Clone, Copy)]
pub struct Skin {
    jei: bool,
}

impl Skin {
    pub fn probe(draw: &mut dyn DrawContext) -> Self {
        // An empty draw, to find out whether the image exists.
        let jei = draw.sprite("horizon/jei/icons/config_button", [0.0; 4], [0.0; 4], None);
        Self { jei }
    }
}

/// A Minecraft window: black border with rounded corners, white and gray bevels, light gray
/// background. `open_bottom` leaves the bottom open (a tab sitting on the window).
pub fn window(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, body: u32, open_bottom: bool) {
    let bottom = if open_bottom { 0.0 } else { 1.0 };
    draw.fill([x + 2.0, y, w - 4.0, 1.0], BLACK);
    draw.fill([x, y + 2.0, 1.0, h - 2.0 - 2.0 * bottom], BLACK);
    draw.fill([x + w - 1.0, y + 2.0, 1.0, h - 2.0 - 2.0 * bottom], BLACK);
    draw.fill([x + 1.0, y + 1.0, 1.0, 1.0], BLACK);
    draw.fill([x + w - 2.0, y + 1.0, 1.0, 1.0], BLACK);
    if !open_bottom {
        draw.fill([x + 2.0, y + h - 1.0, w - 4.0, 1.0], BLACK);
        draw.fill([x + 1.0, y + h - 2.0, 1.0, 1.0], BLACK);
        draw.fill([x + w - 2.0, y + h - 2.0, 1.0, 1.0], BLACK);
    }
    draw.fill([x + 1.0, y + 2.0, w - 2.0, h - 2.0 - 2.0 * bottom], body);
    draw.fill([x + 2.0, y + 1.0, w - 4.0, h - 1.0 - bottom], body);
    // The bevel: white at the top and left, gray at the bottom and right.
    draw.fill([x + 2.0, y + 1.0, w - 5.0, 2.0], LIGHT);
    draw.fill([x + 1.0, y + 2.0, 2.0, h - 4.0 - bottom], LIGHT);
    draw.fill([x + w - 3.0, y + 3.0, 2.0, h - 4.0 - 2.0 * bottom], SHADOW);
    if !open_bottom {
        draw.fill([x + 3.0, y + h - 3.0, w - 5.0, 2.0], SHADOW);
    }
}

pub fn panel(draw: &mut dyn DrawContext, rect: Rect) {
    window(draw, rect, BODY, false);
}

/// A tab above the window: the selected one has the window's color and blends into it.
pub fn tab(draw: &mut dyn DrawContext, rect: Rect, selected: bool) {
    window(draw, rect, if selected { BODY } else { 0xFFA0_A0A0 }, selected);
}

/// A sunken slot of `size` pixels (18 for a slot, 26 for a result).
pub fn slot(draw: &mut dyn DrawContext, x: f32, y: f32, size: f32) {
    well(draw, [x, y, size, size]);
}

/// A sunken frame, like a slot of any size.
pub fn well(draw: &mut dyn DrawContext, [x, y, w, h]: Rect) {
    draw.fill([x, y, w, h], SLOT_BODY);
    draw.fill([x, y, w - 1.0, 1.0], SLOT_SHADOW);
    draw.fill([x, y, 1.0, h - 1.0], SLOT_SHADOW);
    draw.fill([x + 1.0, y + h - 1.0, w - 1.0, 1.0], LIGHT);
    draw.fill([x + w - 1.0, y + 1.0, 1.0, h - 1.0], LIGHT);
}

/// A one-pixel frame around `rect`, inside it.
pub fn outline(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, color: u32) {
    draw.fill([x, y, w, 1.0], color);
    draw.fill([x, y + h - 1.0, w, 1.0], color);
    draw.fill([x, y + 1.0, 1.0, h - 2.0], color);
    draw.fill([x + w - 1.0, y + 1.0, 1.0, h - 2.0], color);
}

/// A red cross over a picture of `size` pixels.
pub fn cross(draw: &mut dyn DrawContext, [x, y]: [f32; 2], size: f32) {
    const RED: u32 = 0xFFD0_1818;
    let last = size - 2.0;
    for i in 0..size as i32 {
        let i = i as f32;
        draw.fill([x + i.min(last), y + i, 2.0, 1.0], RED);
        draw.fill([x + (last - i).max(0.0), y + i, 2.0, 1.0], RED);
    }
}

/// The overlay of a hovered slot, drawn over the item.
pub fn hover(draw: &mut dyn DrawContext, x: f32, y: f32) {
    draw.fill([x, y, 16.0, 16.0], HOVER);
}

/// A 16-pixel item, with its count when above 1.
pub fn item(draw: &mut dyn DrawContext, item: ItemKey, count: u32, x: f32, y: f32) {
    if count > 1
        && let Some(stack) = ItemStack::new(item, count)
    {
        draw.gui_draw_item_with(&stack, [x, y], None);
    } else {
        draw.item(item, [x, y], 16.0);
    }
}

/// A JEI button (or the game's), enabled, hovered or grayed out.
pub fn button(draw: &mut dyn DrawContext, skin: Skin, rect: Rect, enabled: bool, hovered: bool) {
    let sprite = match (skin.jei, enabled, hovered) {
        (true, false, _) => "horizon/jei/button_disabled_v2",
        (true, true, true) => "horizon/jei/button_highlight_v2",
        (true, true, false) => "horizon/jei/button_enabled_v2",
        (false, false, _) => "gui/sprites/widget/button_disabled",
        (false, true, true) => "gui/sprites/widget/button_highlighted",
        (false, true, false) => "gui/sprites/widget/button",
    };
    draw.gui_nine_slice(sprite, rect, WHITE);
}

#[derive(Clone, Copy)]
pub enum Icon {
    Previous,
    Next,
    Config,
}

/// A button with its icon in the middle.
pub fn icon_button(draw: &mut dyn DrawContext, skin: Skin, rect @ [x, y, w, h]: Rect, icon: Icon, hovered: bool) {
    button(draw, skin, rect, true, hovered);
    let (sprite, size, fallback) = match icon {
        Icon::Previous => ("horizon/jei/icons/arrow_previous_v2", [9.0, 7.0], "<"),
        Icon::Next => ("horizon/jei/icons/arrow_next_v2", [9.0, 7.0], ">"),
        Icon::Config => ("horizon/jei/icons/config_button", [16.0, 16.0], "*"),
    };
    let size = if size[0] > w - 2.0 { [w - 4.0, (w - 4.0) * size[1] / size[0]] } else { size };
    let at = [x + ((w - size[0]) / 2.0).floor(), y + ((h - size[1]) / 2.0).floor()];
    if !(skin.jei && draw.sprite(sprite, [0.0, 0.0, size[0], size[1]], [at[0], at[1], size[0], size[1]], None)) {
        centred(draw, fallback, x + w / 2.0, y + (h - 8.0) / 2.0, WHITE, true);
    }
}

/// A button with a text label (the recipes' "+" button).
pub fn text_button(
    draw: &mut dyn DrawContext,
    skin: Skin,
    rect @ [x, y, w, h]: Rect,
    label: &str,
    enabled: bool,
    hovered: bool,
) {
    button(draw, skin, rect, enabled, hovered);
    let color = if enabled { WHITE } else { 0xFFA0_A0A0 };
    centred(draw, label, x + w / 2.0, y + ((h - 8.0) / 2.0).floor(), color, true);
}

/// The recipe arrow, in gray; `progress` (0 to 1) fills it with white, like the furnace's.
pub fn arrow(draw: &mut dyn DrawContext, x: f32, y: f32, progress: Option<f32>) {
    // The arrow is drawn here, not with the furnace image: the game's is not transparent around
    // the tip, and its progress showed up as a growing rectangle.
    arrow_shape(draw, x, y, SLOT_BODY);
    if let Some(p) = progress {
        let w = (24.0 * p.clamp(0.0, 1.0)).floor();
        if w > 0.0 && draw.push_clip([x, y, w, 16.0]).is_ok() {
            arrow_shape(draw, x, y, WHITE);
            let _ = draw.pop_clip();
        }
    }
}

/// The furnace arrow (22 × 15): a shaft, then a stepped tip, pixel by pixel.
fn arrow_shape(draw: &mut dyn DrawContext, x: f32, y: f32, color: u32) {
    draw.fill([x, y + 6.0, 15.0, 4.0], color);
    for i in 0..8 {
        let i = i as f32;
        draw.fill([x + 15.0 + i, y + 1.0 + i, 1.0, 14.0 - 2.0 * i], color);
    }
}

/// The furnace flame.
pub fn flame(draw: &mut dyn DrawContext, x: f32, y: f32) {
    draw.sprite("gui/sprites/container/furnace/lit_progress", [0.0, 0.0, 14.0, 14.0], [x, y, 14.0, 14.0], None);
}

pub fn centred(draw: &mut dyn DrawContext, text: &str, cx: f32, y: f32, color: u32, shadow: bool) {
    let w = draw.text_width(text);
    draw.text(text, [(cx - w / 2.0).floor(), y], color, shadow);
}

/// `text` cut with "..." to fit in `width` pixels.
pub fn fit(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    if draw.text_width(text) <= width {
        return text.to_owned();
    }
    let mut cut: String = text.to_owned();
    while !cut.is_empty() && draw.text_width(&format!("{cut}...")) > width {
        cut.pop();
    }
    format!("{}...", cut.trim_end())
}

/// An item's tooltip, as in the inventory, with its mod's name in blue at the bottom (like JEI)
/// and the `extra` lines just above it.
pub fn item_tooltip(draw: &mut dyn DrawContext, host: &dyn ClientHost, item: ItemKey, extra: &[Text], at: [f32; 2]) {
    let lines = item_tooltip_lines(host, item, extra);
    let _ = draw.gui_tooltip(&lines, at);
}

/// The lines of an item's tooltip: the game's, then `extra`, then its mod's name.
pub fn item_tooltip_lines(host: &dyn ClientHost, item: ItemKey, extra: &[Text]) -> Vec<Text> {
    let stack = ItemStack::of(item);
    let mut lines: Vec<Text> = ItemResource::of(&stack)
        .tooltip(host, false, false)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|element| match element {
            TooltipElement::Text(text, _) => Some(text),
            _ => None,
        })
        .collect();
    if lines.is_empty() {
        lines.push(Text::literal(host.hover_name(&stack)));
    }
    lines.extend(extra.iter().cloned());
    let id = item.id(host);
    let namespace = id.split_once(':').map_or("minecraft", |(ns, _)| ns);
    lines.push(styled(&mod_name(namespace), "blue", true));
    lines
}

/// Where the game places a tooltip with these lines for the pointer at `at`, background included,
/// on a screen of size `size` (vanilla's `DefaultTooltipPositioner`).
pub fn tooltip_rect(host: &dyn ClientHost, lines: &[Text], [mx, my]: [f32; 2], [sw, sh]: [f32; 2]) -> Rect {
    let w = lines.iter().filter_map(|line| host.text_width(line).ok()).max().unwrap_or(0) as f32;
    let h = lines.len() as f32 * 10.0 + if lines.len() > 1 { 2.0 } else { 0.0 } - 2.0;
    let mut x = mx + 12.0;
    let mut y = my - 12.0;
    if x + w > sw {
        x = (mx - 24.0 - w).max(4.0);
    }
    if y + h + 3.0 > sh {
        y = sh - h - 3.0;
    }
    [x - 3.0, y - 3.0, w + 6.0, h + 6.0]
}

/// A frame in the colors of a vanilla tooltip.
pub fn tooltip_frame(draw: &mut dyn DrawContext, [x, y, w, h]: Rect) {
    const BACK: u32 = 0xF010_0010;
    draw.fill([x + 1.0, y, w - 2.0, h], BACK);
    draw.fill([x, y + 1.0, w, h - 2.0], BACK);
    draw.fill_gradient([x + 1.0, y + 1.0, 1.0, h - 2.0], 0x5050_00FF, 0x5028_007F);
    draw.fill_gradient([x + w - 2.0, y + 1.0, 1.0, h - 2.0], 0x5050_00FF, 0x5028_007F);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, 1.0], 0x5050_00FF);
    draw.fill([x + 1.0, y + h - 2.0, w - 2.0, 1.0], 0x5028_007F);
}

pub fn text_tooltip(draw: &mut dyn DrawContext, lines: &[String], at: [f32; 2]) {
    let lines: Vec<Text> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| if i == 0 { Text::literal(l.clone()) } else { styled(l, "gray", false) })
        .collect();
    let _ = draw.gui_tooltip(&lines, at);
}

pub fn styled(text: &str, color: &str, italic: bool) -> Text {
    let mut style = TextStyle::default();
    style.color = Some(color.to_owned());
    if italic {
        style.italic = Some(true);
    }
    Text::literal(text.to_owned()).with_style(style)
}

/// A mod's name from its namespace: `minecraft` → "Minecraft", `my_mod` → "My mod".
pub fn mod_name(namespace: &str) -> String {
    let text = namespace.replace('_', " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// A 7 × 7 pixel star (a recipe's "bookmark" button), with its top-left corner at `x`, `y`.
pub fn star(draw: &mut dyn DrawContext, x: f32, y: f32, color: u32) {
    const ROWS: [&str; 7] = ["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];
    pixels(draw, x, y, &ROWS, color);
}

/// The small star of a recipe bookmark, in the top-left corner of its slot.
pub fn small_star(draw: &mut dyn DrawContext, x: f32, y: f32) {
    const ROWS: [&str; 5] = ["..#..", "#####", ".###.", ".#.#.", "....."];
    pixels(draw, x, y, &ROWS, 0xFF00_0000);
    pixels(draw, x - 1.0, y - 1.0, &ROWS, GOLD);
}

/// A tiny drawing, one pixel per `#`.
fn pixels(draw: &mut dyn DrawContext, x: f32, y: f32, rows: &[&str], color: u32) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, c) in row.chars().enumerate() {
            if c == '#' {
                draw.fill([x + dx as f32, y + dy as f32, 1.0, 1.0], color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_namespace_reads_as_a_name() {
        assert_eq!(mod_name("minecraft"), "Minecraft");
        assert_eq!(mod_name("ore_crusher"), "Ore crusher");
    }

    #[test]
    fn rectangles_meet_only_when_they_overlap() {
        assert!(overlaps([0.0, 0.0, 10.0, 10.0], [5.0, 5.0, 10.0, 10.0]));
        assert!(!overlaps([0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 5.0, 5.0]));
        assert!(inside([0.0, 0.0], [0.0, 0.0, 1.0, 1.0]));
        assert!(!inside([1.0, 0.0], [0.0, 0.0, 1.0, 1.0]));
    }
}
