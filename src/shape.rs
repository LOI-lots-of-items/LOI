//! Where a recipe's slots go in the recipe window: the inputs, the arrow and the results, placed
//! as JEI does (the crafting table is 114 × 54: the grid, the arrow, one big slot).

use mod_api::{RecipeLayout, RecipeView};

use crate::gui::SLOT;

/// The big slot for a single result.
pub const BIG: f32 = 26.0;
pub const ARROW: [f32; 2] = [24.0, 16.0];
/// One line of text.
pub const LINE: f32 = 10.0;
const GAP: f32 = 5.0;

/// The positions in a recipe, from its top-left corner.
#[derive(Clone, Debug, PartialEq)]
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
    pub arrow: [f32; 2],
    pub flame: Option<[f32; 2]>,
    pub fluids_in: Vec<[f32; 2]>,
    pub fluids_out: Vec<[f32; 2]>,
    pub note: Option<[f32; 2]>,
}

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
    let mut note = None;
    if !view.note.is_empty() {
        note = Some([0.0, height + 2.0]);
        width = width.max(text_width(&view.note));
        height += 2.0 + LINE;
    }
    Shape { width, height, inputs, results, big, chances, arrow, flame, fluids_in, fluids_out, note }
}

#[cfg(test)]
mod tests {
    use mod_api::{RecipeLayout, RecipeResult, RecipeView};

    use super::*;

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
        assert_eq!(s.arrow, [59.0, 19.0]);
        assert_eq!(s.results, [[88.0, 14.0]]);
        assert!(s.big);
    }

    #[test]
    fn a_furnace_has_its_flame_and_note_under_it() {
        let mut furnace = view(RecipeLayout::Cooking, 1, 1);
        furnace.note = "10 s".to_owned();
        let s = shape(&furnace, &width);
        assert_eq!(s.flame, Some([2.0, 20.0]));
        assert_eq!(s.note, Some([0.0, 38.0]));
        assert_eq!(s.height, 48.0);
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
