//! What a player gets by using an item on a block in the world, which no recipe file describes:
//! waxing copper with honeycomb, scraping wax and oxidation off with an axe, copper oxidizing
//! over time, stripping logs, paths, farmland and carved pumpkins.
//!
//! They are read from the item ids the game has: a version that adds a copper block or a wood
//! gets its interactions without a change here. Only vanilla items count: a mod's block of the
//! same name may not behave the same way.

/// The recipe type of the "World interaction" tab.
pub const KIND: &str = "loi:world_interaction";

/// The oxidation stages after the bare copper, in order.
const STAGES: [&str; 3] = ["exposed_", "weathered_", "oxidized_"];

/// What the player uses on the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// One item.
    Item(&'static str),
    /// Every item of a tag; the ids ending with `suffix` when the game cannot list the tag.
    Tag { tag: &'static str, suffix: &'static str },
    /// Nothing: time does it.
    Time,
}

const AXES: Tool = Tool::Tag { tag: "minecraft:axes", suffix: "_axe" };
const SHOVELS: Tool = Tool::Tag { tag: "minecraft:shovels", suffix: "_shovel" };
const HOES: Tool = Tool::Tag { tag: "minecraft:hoes", suffix: "_hoe" };

/// How the block changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Wax,
    WaxOff,
    Scrape,
    Oxidize,
    Strip,
    Flatten,
    Till,
    Carve,
    /// Shears on a full hive.
    Shear,
    /// A bottle on a full hive.
    Bottle,
}

impl How {
    pub fn tool(self) -> Tool {
        match self {
            How::Wax => Tool::Item("minecraft:honeycomb"),
            How::WaxOff | How::Scrape | How::Strip => AXES,
            How::Oxidize => Tool::Time,
            How::Flatten => SHOVELS,
            How::Till => HOES,
            How::Carve | How::Shear => Tool::Item("minecraft:shears"),
            How::Bottle => Tool::Item("minecraft:glass_bottle"),
        }
    }

    /// Its part of the entry's id, which a recipe bookmark keeps.
    pub fn name(self) -> &'static str {
        match self {
            How::Wax => "wax",
            How::WaxOff => "wax_off",
            How::Scrape => "scrape",
            How::Oxidize => "oxidize",
            How::Strip => "strip",
            How::Flatten => "flatten",
            How::Till => "till",
            How::Carve => "carve",
            How::Shear => "shear",
            How::Bottle => "bottle",
        }
    }

    /// The note under the entry: its lang key, and the English text.
    pub fn note(self) -> (&'static str, &'static str) {
        match self {
            How::Oxidize => ("loi.interaction.time", "Over time"),
            How::Shear | How::Bottle => ("loi.interaction.honey", "When full of honey"),
            _ => ("loi.interaction.use", "Right-click the block"),
        }
    }
}

/// A vanilla block, what is used on it, and what it becomes then what drops: (path, count).
type Fixed = (&'static str, How, &'static [(&'static str, u32)]);

/// The interactions whose names follow no rule.
const FIXED: &[Fixed] = &[
    ("grass_block", How::Flatten, &[("dirt_path", 1)]),
    ("dirt", How::Flatten, &[("dirt_path", 1)]),
    ("podzol", How::Flatten, &[("dirt_path", 1)]),
    ("coarse_dirt", How::Flatten, &[("dirt_path", 1)]),
    ("mycelium", How::Flatten, &[("dirt_path", 1)]),
    ("rooted_dirt", How::Flatten, &[("dirt_path", 1)]),
    ("grass_block", How::Till, &[("farmland", 1)]),
    ("dirt", How::Till, &[("farmland", 1)]),
    ("dirt_path", How::Till, &[("farmland", 1)]),
    ("coarse_dirt", How::Till, &[("dirt", 1)]),
    ("rooted_dirt", How::Till, &[("dirt", 1), ("hanging_roots", 1)]),
    ("pumpkin", How::Carve, &[("carved_pumpkin", 1), ("pumpkin_seeds", 4)]),
    ("beehive", How::Shear, &[("honeycomb", 3)]),
    ("bee_nest", How::Shear, &[("honeycomb", 3)]),
    ("beehive", How::Bottle, &[("honey_bottle", 1)]),
    ("bee_nest", How::Bottle, &[("honey_bottle", 1)]),
];

/// A block, what is used on it, and what it becomes (with what else drops).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interaction {
    pub block: String,
    pub how: How,
    /// The block it becomes first, then the items that drop: (id, count).
    pub results: Vec<(String, u32)>,
}

impl Interaction {
    fn new(block: &str, how: How, result: &str) -> Self {
        Self { block: block.to_owned(), how, results: vec![(result.to_owned(), 1)] }
    }

    /// Its id, for the "+" button and recipe bookmarks: unique and stable.
    pub fn id(&self) -> String {
        format!("{KIND}/{}/{}", self.how.name(), self.block)
    }
}

/// The interactions between the items the game has. `ids` holds full ids
/// (`minecraft:copper_block`).
pub fn all<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<Interaction> {
    let ids: std::collections::BTreeSet<&str> = ids.into_iter().collect();
    let exists = |id: &str| ids.contains(id);
    let mut out = Vec::new();
    for &id in &ids {
        let Some(path) = id.strip_prefix("minecraft:") else { continue };
        if let Some(rest) = path.strip_prefix("waxed_") {
            let bare = format!("minecraft:{rest}");
            if exists(&bare) {
                out.push(Interaction::new(&bare, How::Wax, id));
                out.push(Interaction::new(id, How::WaxOff, &bare));
            }
            continue;
        }
        if let Some((stage, rest)) = STAGES.iter().enumerate().find_map(|(i, s)| Some((i, path.strip_prefix(s)?))) {
            // The stage before: the bare copper (`copper_block` for `exposed_copper`), or the
            // previous stage.
            let before = match stage {
                0 => [format!("minecraft:{rest}"), format!("minecraft:{rest}_block")].into_iter().find(|b| exists(b)),
                _ => Some(format!("minecraft:{}{rest}", STAGES[stage - 1])).filter(|b| exists(b)),
            };
            if let Some(before) = before {
                out.push(Interaction::new(&before, How::Oxidize, id));
                out.push(Interaction::new(id, How::Scrape, &before));
            }
            continue;
        }
        if let Some(rest) = path.strip_prefix("stripped_") {
            let bare = format!("minecraft:{rest}");
            if exists(&bare) {
                out.push(Interaction::new(&bare, How::Strip, id));
            }
        }
    }
    for &(block, how, results) in FIXED {
        let block = format!("minecraft:{block}");
        let results: Vec<(String, u32)> = results.iter().map(|(id, n)| (format!("minecraft:{id}"), *n)).collect();
        if exists(&block) && results.iter().all(|(id, _)| exists(id)) {
            out.push(Interaction { block, how, results });
        }
    }
    out
}

/// The items of a tool that the game could not list as a tag: those whose id ends with `suffix`.
pub fn by_suffix<'a>(ids: impl IntoIterator<Item = &'a str>, suffix: &str) -> Vec<&'a str> {
    ids.into_iter().filter(|id| id.starts_with("minecraft:") && id.ends_with(suffix)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(all: &'a [Interaction], block: &str, how: How) -> Option<&'a Interaction> {
        all.iter().find(|i| i.block == format!("minecraft:{block}") && i.how == how)
    }

    fn result(i: Option<&Interaction>) -> Option<&str> {
        i.map(|i| i.results[0].0.trim_start_matches("minecraft:"))
    }

    const COPPER: &[&str] = &[
        "minecraft:copper_block",
        "minecraft:exposed_copper",
        "minecraft:weathered_copper",
        "minecraft:oxidized_copper",
        "minecraft:waxed_copper_block",
        "minecraft:waxed_exposed_copper",
        "minecraft:cut_copper",
        "minecraft:exposed_cut_copper",
        "minecraft:waxed_cut_copper",
        "minecraft:copper_door",
        "minecraft:waxed_copper_door",
    ];

    #[test]
    fn honeycomb_waxes_copper_and_an_axe_takes_the_wax_off() {
        let all = all(COPPER.iter().copied());
        assert_eq!(result(find(&all, "copper_block", How::Wax)), Some("waxed_copper_block"));
        assert_eq!(result(find(&all, "exposed_copper", How::Wax)), Some("waxed_exposed_copper"));
        assert_eq!(result(find(&all, "copper_door", How::Wax)), Some("waxed_copper_door"));
        assert_eq!(result(find(&all, "waxed_cut_copper", How::WaxOff)), Some("cut_copper"));
        assert_eq!(How::Wax.tool(), Tool::Item("minecraft:honeycomb"));
        assert_eq!(How::WaxOff.tool(), AXES);
    }

    #[test]
    fn copper_oxidizes_stage_by_stage_and_an_axe_scrapes_one_back() {
        let all = all(COPPER.iter().copied());
        // The bare block is `copper_block`, its next stage `exposed_copper`.
        assert_eq!(result(find(&all, "copper_block", How::Oxidize)), Some("exposed_copper"));
        assert_eq!(result(find(&all, "exposed_copper", How::Oxidize)), Some("weathered_copper"));
        assert_eq!(result(find(&all, "weathered_copper", How::Oxidize)), Some("oxidized_copper"));
        assert_eq!(result(find(&all, "cut_copper", How::Oxidize)), Some("exposed_cut_copper"));
        assert_eq!(result(find(&all, "oxidized_copper", How::Scrape)), Some("weathered_copper"));
        assert_eq!(result(find(&all, "exposed_copper", How::Scrape)), Some("copper_block"));
        // Waxed copper does not oxidize.
        assert!(find(&all, "waxed_copper_block", How::Oxidize).is_none());
        assert!(find(&all, "waxed_exposed_copper", How::Scrape).is_none());
    }

    #[test]
    fn axes_strip_logs_and_fixed_interactions_need_their_items() {
        let ids =
            ["minecraft:oak_log", "minecraft:stripped_oak_log", "minecraft:stripped_nothing", "minecraft:pumpkin"];
        let all = all(ids);
        assert_eq!(result(find(&all, "oak_log", How::Strip)), Some("stripped_oak_log"));
        assert_eq!(all.len(), 1, "no carved pumpkin or seeds in the game: no carving");

        let all = super::all(["minecraft:pumpkin", "minecraft:carved_pumpkin", "minecraft:pumpkin_seeds"]);
        let carve = find(&all, "pumpkin", How::Carve).unwrap();
        assert_eq!(carve.results[1], ("minecraft:pumpkin_seeds".to_owned(), 4));
        assert_eq!(carve.id(), "loi:world_interaction/carve/minecraft:pumpkin");
    }

    #[test]
    fn a_mod_block_of_the_same_name_is_left_out() {
        let all = all(["mymod:copper_block", "mymod:waxed_copper_block", "mymod:log", "mymod:stripped_log"]);
        assert!(all.is_empty());
    }

    #[test]
    fn tools_by_suffix() {
        let ids = ["minecraft:iron_axe", "minecraft:iron_pickaxe", "minecraft:axe_head", "other:stone_axe"];
        assert_eq!(by_suffix(ids, "_axe"), vec!["minecraft:iron_axe"]);
    }
}
