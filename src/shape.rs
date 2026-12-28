//! Where a recipe's slots go in the recipe window: the inputs, the arrow and the results, placed
//! as JEI does (the crafting table is 114 × 54: the grid, the arrow, one big slot).

use mod_api::{RecipeLayout, RecipeView};

use crate::gui::SLOT;
use crate::recipes::{LootPage, LootRow};

/// The big slot for a single result.
pub const BIG: f32 = 26.0;
pub const ARROW: [f32; 2] = [24.0, 16.0];
/// One line of text.
pub const LINE: f32 = 10.0;
const GAP: f32 = 5.0;
/// The picture of a mob, to the left of its loot.
const PICTURE: [f32; 2] = [42.0, 56.0];
/// A drop: its slot, and two lines of text beside it.
const ROW: f32 = 20.0;
/// The width of every entry of a loot tab: with the star, the inventory's. It is the same for all,
/// so that their pictures, arrows and drops line up down the page, whatever their texts.
const LOOT_WIDTH: f32 = 148.0;
/// Past that many drops, they go in two columns; past that many more, in a grid without texts.
const COLUMN: usize = 6;
const GRID: usize = 8;

/// The positions in a recipe, from its top-left corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub width: f32,
    pub height: f32,
    /// One per input slot (`RecipeView::slots`).
    pub inputs: Vec<[f32; 2]>,
    /// One per result.
    pub results: Vec<[f32; 2]>,
    /// The result is alone: one big slot.
    pub big: bool,
    /// The percentage under each result that has one.
    pub chances: Vec<Option<String>>,
    pub arrows: Vec<[f32; 2]>,
    pub flame: Option<[f32; 2]>,
    pub fluids_in: Vec<[f32; 2]>,
    pub fluids_out: Vec<[f32; 2]>,
    pub note: Option<[f32; 2]>,
    /// Where the mob is drawn: `[x, y, width, height]`.
    pub picture: Option<[f32; 4]>,
    /// The other texts, and the small pictures beside some of them.
    pub labels: Vec<Label>,
    pub marks: Vec<Mark>,
    /// The result to point out in a grid: the one being looked up.
    pub marked: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub at: [f32; 2],
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Soft,
    /// What must not be used.
    Warning,
}

/// A small picture beside a label: an enchanted book or shears, crossed out when banned.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub at: [f32; 2],
    pub shears: bool,
    pub banned: bool,
}

/// The side of a `Mark`.
pub const MARK: f32 = 10.0;

pub fn chance_text(chance: f32) -> String {
    if chance.fract() == 0.0 { format!("{chance:.0}%") } else { format!("{chance:.1}%") }
}

/// The layout of `view`; `text_width` measures text (percentages, note).
pub fn shape(view: &RecipeView, text_width: &dyn Fn(&str) -> f32) -> Shape {
    let n = view.slots.len();
    let row = |n: usize| (0..n).map(|i| [i as f32 * SLOT, 0.0]).collect::<Vec<_>>();
    let (mut inputs, in_w, in_h, flame) = match view.layout {
        RecipeLayout::Grid => {
            let columns = (view.width as usize).clamp(1, 9);
            let rows = n.div_ceil(columns).max(view.height as usize).max(1);
            let cells = (0..n).map(|i| [(i % columns) as f32 * SLOT, (i / columns) as f32 * SLOT]).collect();
            (cells, columns as f32 * SLOT, rows as f32 * SLOT, None)
        }
        RecipeLayout::Cooking => (row(n.min(1)), SLOT, 2.0 * SLOT, Some([2.0, SLOT + 2.0])),
        RecipeLayout::Single | RecipeLayout::Smithing | RecipeLayout::Brewing => {
            (row(n), n.max(1) as f32 * SLOT, SLOT, None)
        }
    };

    let chances: Vec<Option<String>> = view.results.iter().map(|r| r.chance.map(chance_text)).collect();
    let any_chance = chances.iter().any(Option::is_some);
    let count = view.results.len();
    let big = count == 1 && !any_chance;
    let step = if big { BIG } else { chances.iter().flatten().map(|t| text_width(t) + 2.0).fold(SLOT, f32::max) };
    let (res_w, res_h) =
        if big { (BIG, BIG) } else { (count as f32 * step, SLOT + if any_chance { LINE } else { 0.0 }) };

    let body = in_h.max(res_h).max(ARROW[1]);
    let in_y = ((body - in_h) / 2.0).floor();
    for cell in &mut inputs {
        cell[1] += in_y;
    }
    let flame = flame.map(|[x, y]| [x, y + in_y]);
    let arrow = [in_w + GAP, ((body - ARROW[1]) / 2.0).floor()];
    let rx = arrow[0] + ARROW[0] + GAP;
    let ry = ((body - res_h) / 2.0).floor();
    let results = (0..count)
        .map(|i| if big { [rx, ry] } else { [rx + i as f32 * step + ((step - SLOT) / 2.0).floor(), ry] })
        .collect();

    let mut width = rx + res_w;
    let mut height = body;
    let (mut fluids_in, mut fluids_out) = (Vec::new(), Vec::new());
    if !view.fluid_inputs.is_empty() || !view.fluid_outputs.is_empty() {
        let y = body + 2.0;
        fluids_in = (0..view.fluid_inputs.len().min(8)).map(|i| [i as f32 * SLOT, y]).collect();
        fluids_out = (0..view.fluid_outputs.len().min(8)).map(|i| [rx + i as f32 * SLOT, y]).collect();
        width = width.max(fluids_in.len() as f32 * SLOT).max(rx + fluids_out.len() as f32 * SLOT);
        height = y + SLOT;
    }
    let mut shape = Shape {
        width,
        height,
        inputs,
        results,
        big,
        chances,
        arrows: vec![arrow],
        flame,
        fluids_in,
        fluids_out,
        ..Shape::default()
    };
    // The note goes under the middle of the recipe, or the recipe over the middle of its note.
    if !view.note.is_empty() {
        let text = text_width(&view.note);
        shape.note = Some([((width - text) / 2.0).floor().max(0.0), height + 2.0]);
        shape.shift(((text - width) / 2.0).floor().max(0.0));
        shape.width = width.max(text);
        shape.height = height + 2.0 + LINE;
    }
    shape
}

impl Shape {
    /// Moves the slots to the right, not the note.
    fn shift(&mut self, dx: f32) {
        let rows = [&mut self.inputs, &mut self.results, &mut self.arrows, &mut self.fluids_in, &mut self.fluids_out];
        rows.into_iter().flatten().chain(&mut self.flame).for_each(|at| at[0] += dx);
        self.labels.iter_mut().for_each(|label| label.at[0] += dx);
        self.picture.iter_mut().for_each(|picture| picture[0] += dx);
    }
}

/// The layout of an entry of a loot tab, at a level of Looting or Fortune. `focus` is the result
/// being looked up, if any. Everything is at fixed places from the left.
pub fn loot(
    view: &RecipeView,
    page: &LootPage,
    level: usize,
    focus: Option<usize>,
    text_width: &dyn Fn(&str) -> f32,
) -> Shape {
    let mut shape = Shape { chances: vec![None; page.rows.len()], width: LOOT_WIDTH, ..Shape::default() };
    if page.block {
        broken(&mut shape, page, level, text_width);
        return shape;
    }

    // To the left, the mob, over what it is given: gold for a piglin. Without a mob, the chest.
    let top = if page.title.is_empty() { 0.0 } else { LINE + 2.0 };
    let count = page.rows.len();
    let slots_h = view.slots.len() as f32 * (SLOT + 2.0);
    let left = if page.mob.is_some() { PICTURE[0] } else { SLOT };
    let left_h = if page.mob.is_some() { PICTURE[1] + slots_h } else { slots_h - 2.0 };
    let right = left + 8.0;
    let grid = count > GRID;
    let columns = match count {
        _ if grid => ((LOOT_WIDTH - right) / SLOT).floor() as usize,
        n if n > COLUMN => 2,
        _ => 1,
    };
    let rows = count.div_ceil(columns);
    let step = if grid { SLOT } else { ROW };
    let right_h = (rows as f32 * step - (step - SLOT)).max(SLOT);
    let body = left_h.max(right_h);
    let mut y = top + ((body - left_h) / 2.0).floor();
    if page.mob.is_some() {
        shape.picture = Some([0.0, y, left, PICTURE[1]]);
        y += PICTURE[1] + 2.0;
    }
    let slot_x = ((left - SLOT) / 2.0).floor();
    shape.inputs = (0..view.slots.len()).map(|i| [slot_x, y + i as f32 * (SLOT + 2.0)]).collect();

    let right_y = top + ((body - right_h) / 2.0).floor();
    shape.height = top + body;
    if grid {
        shape.results =
            (0..count).map(|i| [right + (i % columns) as f32 * SLOT, right_y + (i / columns) as f32 * SLOT]).collect();
        // The odds of the item one came for; those of the others are in their tooltips.
        shape.marked = focus;
        if let Some(row) = focus.and_then(|i| page.rows.get(i)) {
            let (count, chance) = row.at(level);
            let text = [Some(count), chance, row.needs.first().map(String::as_str)];
            let text = text.into_iter().flatten().collect::<Vec<_>>().join("  ");
            let text = cut(&text, LOOT_WIDTH - right, text_width);
            shape.labels.push(Label { at: [right, shape.height + 3.0], text, tone: Tone::Plain });
            shape.height += 3.0 + LINE;
        }
    } else {
        // In two columns there is no room for what a drop takes: its tooltip says it.
        let column = ((LOOT_WIDTH - right) / columns as f32).floor();
        for (i, row) in page.rows.iter().enumerate() {
            let at = [right + (i / rows) as f32 * column, right_y + (i % rows) as f32 * ROW];
            shape.drop(at, lines(row, level, columns == 1, None), column - SLOT - BESIDE, text_width);
        }
    }
    if !page.title.is_empty() {
        // The name to the left, the enchantment to the right.
        let mut room = LOOT_WIDTH;
        if let Some(bonus) = page.bonus_at(level) {
            let at = LOOT_WIDTH - text_width(bonus);
            room = at - 4.0;
            shape.labels.push(Label { at: [at, 0.0], text: bonus.to_owned(), tone: Tone::Soft });
        }
        let text = cut(&page.title, room, text_width);
        shape.labels.push(Label { at: [0.0, 0.0], text, tone: Tone::Plain });
    }
    shape
}

/// The gap between a slot and its text.
const BESIDE: f32 = 3.0;

/// A way to break a block: the block, the tool, an arrow and the drops, over the enchantment that
/// the tool needs, and those it must not have.
fn broken(shape: &mut Shape, page: &LootPage, level: usize, text_width: &dyn Fn(&str) -> f32) {
    let tool = SLOT + 2.0;
    let arrow = tool + SLOT + 4.0;
    let drops = arrow + ARROW[0] + 4.0;
    let height = page.rows.len() as f32 * ROW - (ROW - SLOT);
    let middle = |size: f32| ((height - size) / 2.0).floor();
    shape.inputs = vec![[0.0, middle(SLOT)], [tool, middle(SLOT)]];
    shape.arrows = vec![[arrow, middle(ARROW[1])]];
    for (i, row) in page.rows.iter().enumerate() {
        let room = LOOT_WIDTH - drops - SLOT - BESIDE;
        shape.drop([drops, i as f32 * ROW], lines(row, level, true, page.bonus_at(level)), room, text_width);
    }
    shape.height = height;
    let needed = page.silk.iter().map(|text| (text, false, false));
    let banned = page.bans.iter().map(|ban| (&ban.text, ban.shears, true));
    for (text, shears, banned) in needed.chain(banned) {
        let y = shape.height + 2.0;
        shape.marks.push(Mark { at: [0.0, y], shears, banned });
        let text = cut(text, LOOT_WIDTH - MARK - 3.0, text_width);
        let tone = if banned { Tone::Warning } else { Tone::Soft };
        shape.labels.push(Label { text, at: [MARK + 3.0, y + 1.0], tone });
        shape.height = y + MARK;
    }
}

/// The two lines beside a drop: its count and chance, then what it takes, or the enchantment that
/// gives that many (`bonus`), when there is `room` for it; otherwise its count, then its chance.
fn lines(row: &LootRow, level: usize, room: bool, bonus: Option<&str>) -> [Option<String>; 2] {
    let (count, chance) = row.at(level);
    let bonus = bonus.filter(|_| row.odds.len() > 1).map(str::to_owned);
    match (chance, room) {
        (Some(chance), true) => [Some(format!("{count}  {chance}")), row.needs.first().cloned().or(bonus)],
        (None, true) => [Some(count.to_owned()), row.needs.first().cloned().or(bonus)],
        (chance, false) => [Some(count.to_owned()), chance.map(str::to_owned)],
    }
}

impl Shape {
    /// A drop's slot, and its lines beside it.
    fn drop(
        &mut self,
        at: [f32; 2],
        [first, second]: [Option<String>; 2],
        room: f32,
        text_width: &dyn Fn(&str) -> f32,
    ) {
        self.results.push(at);
        let alone = second.is_none();
        for (text, dy, tone) in [(first, if alone { 5.0 } else { 0.0 }, Tone::Plain), (second, 10.0, Tone::Soft)] {
            if let Some(text) = text {
                let at = [at[0] + SLOT + BESIDE, at[1] + dy];
                self.labels.push(Label { text: cut(&text, room, text_width), at, tone });
            }
        }
    }
}

/// `text` cut with "..." to fit in `width` pixels.
fn cut(text: &str, width: f32, text_width: &dyn Fn(&str) -> f32) -> String {
    if text_width(text) <= width {
        return text.to_owned();
    }
    let mut short = text.to_owned();
    while !short.is_empty() && text_width(&format!("{short}...")) > width {
        short.pop();
    }
    format!("{}...", short.trim_end())
}

#[cfg(test)]
mod tests {
    use mod_api::{RecipeLayout, RecipeResult, RecipeView};

    use super::*;
    use crate::mobs::seen;
    use crate::recipes::{Ban, Mob};

    fn width(text: &str) -> f32 {
        text.len() as f32 * 6.0
    }

    fn view(layout: RecipeLayout, slots: usize, results: usize) -> RecipeView {
        RecipeView::new(layout, vec![Vec::new(); slots], vec![RecipeResult::new(Vec::new()); results])
    }

    #[test]
    fn a_crafting_grid_is_laid_out_as_jei_does() {
        let mut grid = view(RecipeLayout::Grid, 9, 1);
        grid.width = 3;
        grid.height = 3;
        let s = shape(&grid, &width);
        assert_eq!((s.width, s.height), (114.0, 54.0));
        assert_eq!(s.inputs[4], [18.0, 18.0]);
        assert_eq!(s.arrows, [[59.0, 19.0]]);
        assert_eq!(s.results, [[88.0, 14.0]]);
        assert!(s.big);
    }

    #[test]
    fn a_furnace_has_its_flame_and_note_under_it() {
        let mut furnace = view(RecipeLayout::Cooking, 1, 1);
        furnace.note = "10 s".to_owned();
        let s = shape(&furnace, &width);
        assert_eq!(s.flame, Some([2.0, 20.0]));
        // "10 s": 24 pixels, under the middle of the 78 of the recipe.
        assert_eq!(s.note, Some([27.0, 38.0]));
        assert_eq!((s.width, s.height), (78.0, 48.0));
    }

    #[test]
    fn a_recipe_goes_over_the_middle_of_a_wider_note() {
        let mut waxing = view(RecipeLayout::Single, 2, 1);
        let bare = shape(&waxing, &width);
        waxing.note = "Right-click the block".to_owned();
        let s = shape(&waxing, &width);
        // 126 pixels of text, 96 of recipe: 15 on each side.
        assert_eq!((bare.width, s.width), (96.0, 126.0));
        assert_eq!(s.inputs[0][0], 15.0);
        assert_eq!(s.arrows[0][0], bare.arrows[0][0] + 15.0);
        assert_eq!(s.results[0][0] + BIG, 126.0 - 15.0);
        assert_eq!(s.note, Some([0.0, 28.0]));
    }

    /// (count, chance, need) per drop.
    fn page(title: &str, mob: bool, rows: &[(&str, Option<&str>, Option<&str>)]) -> LootPage {
        LootPage {
            mob: mob.then(|| Mob {
                kind: "minecraft:zombie".to_owned(),
                height: 1.95,
                seen: seen("minecraft:zombie", [0.6, 1.95]),
            }),
            title: title.to_owned(),
            block: false,
            silk: None,
            bans: Vec::new(),
            rows: rows
                .iter()
                .map(|(count, chance, need)| LootRow {
                    odds: vec![((*count).to_owned(), chance.map(str::to_owned)), ("9".to_owned(), None)],
                    needs: need.iter().map(|need| (*need).to_owned()).collect(),
                    notes: Vec::new(),
                })
                .collect(),
            bonus: None,
            levels: Vec::new(),
        }
    }

    fn fortune() -> Vec<String> {
        ["Without Fortune", "Fortune I", "Fortune II", "Fortune III"].map(str::to_owned).to_vec()
    }

    fn texts(s: &Shape) -> Vec<(&str, [f32; 2])> {
        s.labels.iter().map(|l| (l.text.as_str(), l.at)).collect()
    }

    #[test]
    fn a_mob_stands_beside_its_loot() {
        let page = page("Blaze", true, &[("0-1", None, Some("By a player")), ("1", Some("2.5%"), None)]);
        let view = view(RecipeLayout::Single, 0, 2);
        let s = loot(&view, &page, 0, None, &width);
        // The name, then the picture; the two drops in its middle (38 of 56 pixels).
        assert_eq!(s.picture, Some([0.0, 12.0, 42.0, 56.0]));
        assert_eq!(s.results, [[50.0, 21.0], [50.0, 41.0]]);
        assert!(s.arrows.is_empty());
        // A single line stands in the middle of its slot.
        let expected =
            [("0-1", [71.0, 21.0]), ("By a player", [71.0, 31.0]), ("1  2.5%", [71.0, 46.0]), ("Blaze", [0.0, 0.0])];
        assert_eq!((texts(&s), s.height), (expected.to_vec(), 68.0));
    }

    #[test]
    fn loot_lines_up_down_the_page_and_at_every_level() {
        let short = page("Cow", true, &[("0-2", None, None)]);
        let long = page("Zombified Piglin", true, &[("0-64", Some("0.83%"), Some("By a player")); 5]);
        let (one, five) = (view(RecipeLayout::Single, 0, 1), view(RecipeLayout::Single, 0, 5));
        let (a, b) = (loot(&one, &short, 0, None, &width), loot(&five, &long, 0, None, &width));
        assert_eq!(
            (a.width, a.picture.unwrap()[0], a.results[0][0]),
            (b.width, b.picture.unwrap()[0], b.results[0][0])
        );
        let raised = loot(&five, &long, 1, None, &width);
        assert_eq!((raised.width, &raised.results), (b.width, &b.results));
    }

    #[test]
    fn a_long_list_is_a_grid_with_the_odds_of_what_is_looked_up() {
        let page = page("Piglin", true, &[("2-4", Some("2.2%"), None); 18]);
        let s = loot(&view(RecipeLayout::Single, 1, 18), &page, 0, Some(6), &width);
        // Five columns beside the piglin, over the gold it takes.
        assert_eq!((s.results[4][0], s.results[5][0]), (50.0 + 4.0 * SLOT, 50.0));
        assert_eq!((s.inputs.len(), s.marked), (1, Some(6)));
        assert_eq!(texts(&s).iter().map(|t| t.0).collect::<Vec<_>>(), ["2-4  2.2%", "Piglin"]);
        assert!(loot(&view(RecipeLayout::Single, 1, 18), &page, 0, None, &width).height < s.height);
    }

    #[test]
    fn loot_never_widens_the_window() {
        let long = Some("Only on a very special night");
        for count in [1, 3, 6, 7, 8, 9, 40] {
            let title = "The very long name of a structure";
            let page = page(title, count % 2 == 0, &vec![("0-64", Some("0.83%"), long); count]);
            let s = loot(&view(RecipeLayout::Single, 1, count), &page, 0, Some(0), &width);
            assert_eq!((s.width, s.results.len()), (LOOT_WIDTH, count));
            let texts = s.labels.iter().map(|l| l.at[0] + width(&l.text)).fold(0.0, f32::max);
            let slots = s.results.iter().map(|at| at[0] + SLOT).fold(0.0, f32::max);
            assert!(texts.max(slots) <= s.width, "{count}: {texts} {slots} past {}", s.width);
        }
    }

    #[test]
    fn breaking_a_block_says_which_enchantment_to_use_and_to_avoid() {
        let mut lapis = page("", false, &[("4-9", None, None)]);
        (lapis.block, lapis.levels) = (true, fortune());
        lapis.bans = vec![Ban { text: "Without Silk Touch".to_owned(), shears: false }];
        let view = view(RecipeLayout::Single, 2, 1);
        let s = loot(&view, &lapis, 0, None, &width);
        assert_eq!((&s.inputs[..], &s.arrows[..]), (&[[0.0, 0.0], [20.0, 0.0]][..], &[[42.0, 1.0]][..]));
        assert_eq!((s.results[0], s.height), ([70.0, 0.0], 30.0));
        assert_eq!(texts(&s), [("4-9", [91.0, 5.0]), ("Without Silk Touch", [13.0, 21.0])]);
        assert_eq!(
            (&s.marks[..], s.labels[1].tone),
            (&[Mark { at: [0.0, 20.0], shears: false, banned: true }][..], Tone::Warning)
        );
        assert_eq!(lapis.enchantment(0), None);
        // With Fortune, its name beside what it gives; nothing else moves.
        let more = loot(&view, &lapis, 3, None, &|text| text.len() as f32 * 5.0);
        assert_eq!(texts(&more)[1], ("Fortune III", [91.0, 10.0]));
        assert_eq!((&more.results, &more.marks, more.height), (&s.results, &s.marks, s.height));
        assert_eq!(lapis.enchantment(3), Some("Fortune III"));

        // The ore itself.
        let mut ore = page("", false, &[("1", None, None)]);
        (ore.block, ore.silk) = (true, Some("Silk Touch".to_owned()));
        let s = loot(&view, &ore, 3, None, &width);
        assert_eq!((texts(&s)[1].0, s.marks[0].banned, ore.enchantment(0)), ("Silk Touch", false, Some("Silk Touch")));
    }

    #[test]
    fn the_enchantment_of_a_mob_page_is_beside_its_name() {
        let mut husk = page("Husk", true, &[("0-2", None, None)]);
        husk.levels = fortune();
        let view = view(RecipeLayout::Single, 0, 1);
        assert_eq!(texts(&loot(&view, &husk, 0, None, &width)).len(), 2, "nothing to say without it");
        let s = loot(&view, &husk, 1, None, &width);
        assert_eq!(texts(&s)[1..], [("Fortune I", [LOOT_WIDTH - 54.0, 0.0]), ("Husk", [0.0, 0.0])]);
        assert_eq!(husk.enchantment(1), None, "it has no tool to draw a book on");
    }

    #[test]
    fn results_with_chances_step_wide_enough_for_their_text() {
        let mut machine = view(RecipeLayout::Single, 1, 2);
        machine.results[1].chance = Some(12.5);
        let s = shape(&machine, &width);
        assert!(!s.big);
        // "12.5%": 30 pixels, plus 2.
        assert_eq!(s.results[1][0] - s.results[0][0], 32.0);
        assert_eq!(s.chances[1].as_deref(), Some("12.5%"));
        assert_eq!(s.height, 28.0);
    }

    #[test]
    fn machine_inputs_past_three_rows_grow_downwards() {
        let mut wide = view(RecipeLayout::Grid, 12, 1);
        wide.width = 3;
        wide.height = 3;
        let s = shape(&wide, &width);
        assert_eq!(s.height, 72.0);
        assert_eq!(s.inputs[11], [36.0, 54.0]);
    }
}
