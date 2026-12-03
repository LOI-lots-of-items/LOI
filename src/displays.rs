//! The recipes a mod declares for Minecraft's recipe book (Horizon's `recipe_book_categories`
//! hook): their display, laid out like a vanilla recipe (a grid, a furnace, a stonecutter, a
//! smithing table), and the workstation that makes them.
//!
//! A mod that fills the recipe book for its machines thus shows up in LOI the way it described
//! them, without writing anything for LOI. Without these declarations, LOI reads the recipe's
//! file under the usual key names (`layout::generic`).
//!
//! This module does not touch the game: it only reads the declarations. LOI then resolves the
//! items and tags they name.

use mod_api::{ItemStack, RecipeBookDisplay, RecipeLayout, RecipeSlotDisplay};

/// What a display slot can show, once its wrappers are removed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leaf<'a> {
    /// An item by its id (`minecraft:iron_ingot`).
    Item(&'a str),
    Stack(&'a ItemStack),
    /// An item tag, without `#` (`c:ingots/iron`).
    Tag(&'a str),
}

/// The items a slot can show. Wrappers (any potion, a component, a dye, a remainder) show the
/// item they wrap; "any fuel" and an empty slot show nothing.
pub fn leaves(slot: &RecipeSlotDisplay) -> Vec<Leaf<'_>> {
    match slot {
        RecipeSlotDisplay::Empty | RecipeSlotDisplay::AnyFuel => Vec::new(),
        RecipeSlotDisplay::Item(id) => vec![Leaf::Item(id)],
        RecipeSlotDisplay::ItemStack(stack) => vec![Leaf::Stack(stack)],
        RecipeSlotDisplay::Tag(tag) => vec![Leaf::Tag(tag.strip_prefix('#').unwrap_or(tag))],
        RecipeSlotDisplay::WithAnyPotion(inner) => leaves(inner),
        RecipeSlotDisplay::OnlyWithComponent { source, .. } => leaves(source),
        RecipeSlotDisplay::Dyed { target, .. } => leaves(target),
        RecipeSlotDisplay::SmithingTrim { base, .. } => leaves(base),
        RecipeSlotDisplay::WithRemainder { input, .. } => leaves(input),
        RecipeSlotDisplay::Composite(list) => list.iter().flat_map(leaves).collect(),
    }
}

/// A display, slot by slot, before LOI resolves its items.
#[derive(Debug, PartialEq)]
pub struct Parts<'a> {
    pub layout: RecipeLayout,
    /// The grid's columns and rows (`RecipeLayout::Grid`).
    pub size: [u32; 2],
    pub inputs: Vec<&'a RecipeSlotDisplay>,
    pub result: &'a RecipeSlotDisplay,
    pub station: &'a RecipeSlotDisplay,
    /// Cooking: its duration in ticks and its experience.
    pub cooking: Option<(u32, f32)>,
}

pub fn parts(display: &RecipeBookDisplay) -> Parts<'_> {
    let part = |layout, size, inputs, result, station| Parts { layout, size, inputs, result, station, cooking: None };
    match display {
        RecipeBookDisplay::Shaped { width, height, ingredients, result, station } => {
            part(RecipeLayout::Grid, [*width, *height], ingredients.iter().collect(), result, station)
        }
        // A single input goes in one slot; several go three per row.
        RecipeBookDisplay::Shapeless { ingredients, result, station } if ingredients.len() == 1 => {
            part(RecipeLayout::Single, [1, 1], ingredients.iter().collect(), result, station)
        }
        RecipeBookDisplay::Shapeless { ingredients, result, station } => {
            let n = ingredients.len() as u32;
            part(
                RecipeLayout::Grid,
                [n.clamp(1, 3), n.div_ceil(3).max(1)],
                ingredients.iter().collect(),
                result,
                station,
            )
        }
        RecipeBookDisplay::Furnace { ingredient, result, station, duration, experience, .. } => Parts {
            cooking: Some((*duration, *experience)),
            ..part(RecipeLayout::Cooking, [1, 1], vec![ingredient], result, station)
        },
        RecipeBookDisplay::Stonecutter { input, result, station } => {
            part(RecipeLayout::Single, [1, 1], vec![input], result, station)
        }
        RecipeBookDisplay::Smithing { template, base, addition, result, station } => {
            part(RecipeLayout::Smithing, [1, 1], vec![template, base, addition], result, station)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> RecipeSlotDisplay {
        RecipeSlotDisplay::Item(id.to_owned())
    }

    #[test]
    fn a_slot_shows_what_its_wrappers_hold() {
        let slot = RecipeSlotDisplay::Composite(vec![
            item("a:one"),
            RecipeSlotDisplay::Tag("#c:ingots".to_owned()),
            RecipeSlotDisplay::WithRemainder {
                input: Box::new(item("a:bucket")),
                remainder: Box::new(item("a:empty")),
            },
            RecipeSlotDisplay::AnyFuel,
        ]);
        assert_eq!(leaves(&slot), [Leaf::Item("a:one"), Leaf::Tag("c:ingots"), Leaf::Item("a:bucket")]);
        assert!(leaves(&RecipeSlotDisplay::Empty).is_empty());
    }

    #[test]
    fn each_display_keeps_its_layout_and_station() {
        let press = item("a:press");
        let shaped = RecipeBookDisplay::Shaped {
            width: 2,
            height: 2,
            ingredients: vec![item("a:x"); 4],
            result: item("a:y"),
            station: press.clone(),
        };
        let parts_of = parts(&shaped);
        assert_eq!((parts_of.layout, parts_of.size, parts_of.inputs.len()), (RecipeLayout::Grid, [2, 2], 4));
        assert_eq!(parts_of.station, &press);

        let mixer = |n| RecipeBookDisplay::Shapeless {
            ingredients: vec![item("a:x"); n],
            result: item("a:y"),
            station: RecipeSlotDisplay::Empty,
        };
        assert_eq!(parts(&mixer(1)).layout, RecipeLayout::Single);
        assert_eq!(parts(&mixer(5)).size, [3, 2]);

        let kiln = RecipeBookDisplay::Furnace {
            ingredient: item("a:clay"),
            fuel: RecipeSlotDisplay::AnyFuel,
            result: item("a:brick"),
            station: item("a:kiln"),
            duration: 100,
            experience: 0.5,
        };
        let kiln = parts(&kiln);
        assert_eq!((kiln.layout, kiln.inputs.len(), kiln.cooking), (RecipeLayout::Cooking, 1, Some((100, 0.5))));
    }
}
