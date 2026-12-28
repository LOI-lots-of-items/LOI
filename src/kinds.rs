//! Recipe types: their order in the tabs, and the workstations that make them (the tab's icon,
//! and the "uses" of a crafting table = all of its recipes).

/// The vanilla types, in tab order. Mod types come after them, sorted.
const VANILLA: &[(&str, &[&str])] = &[
    ("minecraft:crafting", &["minecraft:crafting_table", "minecraft:crafter"]),
    ("minecraft:smelting", &["minecraft:furnace"]),
    ("minecraft:blasting", &["minecraft:blast_furnace"]),
    ("minecraft:smoking", &["minecraft:smoker"]),
    ("minecraft:campfire_cooking", &["minecraft:campfire", "minecraft:soul_campfire"]),
    ("minecraft:stonecutting", &["minecraft:stonecutter"]),
    ("minecraft:smithing", &["minecraft:smithing_table"]),
];

/// A type's rank in the tabs: vanilla first, in the order above.
pub fn rank(kind: &str) -> (usize, &str) {
    let index = VANILLA.iter().position(|(k, _)| *k == kind).unwrap_or(VANILLA.len());
    (index, kind)
}

/// The known workstations of a vanilla type.
pub fn vanilla_catalysts(kind: &str) -> &'static [&'static str] {
    VANILLA.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, items)| items)
}

/// The cooking types: one input over a flame.
pub fn is_cooking(kind: &str) -> bool {
    matches!(kind, "minecraft:smelting" | "minecraft:blasting" | "minecraft:smoking" | "minecraft:campfire_cooking")
}

/// The types that no menu makes, hence without a "+" button.
pub fn is_by_hand(kind: &str) -> bool {
    kind == crate::interactions::KIND || crate::loot::Origin::ALL.iter().any(|origin| origin.kind() == kind)
}

/// `mymod:ore_crusher` → "Ore crusher", when neither the game nor the mod gives a name.
pub fn pretty(kind: &str) -> String {
    let path = kind.split_once(':').map_or(kind, |(_, path)| path);
    let path = path.rsplit('/').next().unwrap_or(path);
    let mut out = String::with_capacity(path.len());
    for (i, word) in path.split('_').filter(|w| !w.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if i == 0 {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        } else {
            out.push_str(word);
        }
    }
    if out.is_empty() { kind.to_owned() } else { out }
}

/// The lang keys to look up a type's name under, in order: ours, then those that mods usually
/// provide for JEI, EMI or the recipe book.
pub fn name_keys(kind: &str) -> Vec<String> {
    let (ns, path) = kind.split_once(':').unwrap_or(("minecraft", kind));
    let dotted = path.replace('/', ".");
    vec![
        format!("loi.kind.{ns}.{dotted}"),
        format!("recipe_type.{ns}.{dotted}"),
        format!("emi.category.{ns}.{dotted}"),
        format!("{ns}.recipe.{dotted}"),
        format!("{ns}.jei.{dotted}"),
        format!("jei.{ns}.{dotted}"),
        format!("gui.{ns}.category.{dotted}"),
        format!("container.{ns}.{dotted}"),
        format!("block.{ns}.{dotted}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_kinds_come_first_in_their_order() {
        let mut kinds = vec!["zzz:mill", "minecraft:smelting", "aaa:press", "minecraft:crafting"];
        kinds.sort_by(|a, b| rank(a).cmp(&rank(b)));
        assert_eq!(kinds, vec!["minecraft:crafting", "minecraft:smelting", "aaa:press", "zzz:mill"]);
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("mymod:ore_crusher"), "Ore crusher");
        assert_eq!(pretty("create:sequenced_assembly"), "Sequenced assembly");
        assert_eq!(pretty("a:machines/press"), "Press");
        assert_eq!(pretty("weird"), "Weird");
    }

    #[test]
    fn catalysts() {
        assert_eq!(vanilla_catalysts("minecraft:smelting"), &["minecraft:furnace"]);
        assert!(vanilla_catalysts("x:y").is_empty());
        assert!(is_cooking("minecraft:smoking"));
        assert!(!is_cooking("minecraft:crafting"));
    }
}
