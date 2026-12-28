//! An item's information: how to get it when no recipe makes it (the copper golem, the Nether
//! star…), like JEI's "Information" pages. It is shown in its own tab of the recipe window.
//!
//! Two sources, which add up:
//!
//! - language files: the key `loi.info.<namespace>.<item>` (`loi.info.minecraft.nether_star`).
//!   Any mod or resource pack can add some in its language files, translated like everything
//!   else; LOI provides some for vanilla items;
//! - player notes, in `config/loi/info.json`: `{"minecraft:copper_golem_statue": "…"}`.

use std::collections::HashMap;

use mod_api::serde_json::{self, Value};
use mod_api::{ClientHost, ConfigPath};

pub const KIND: &str = "loi:information";
const FILE: &str = "loi/info.json";

/// The items whose text only says what a picture shows, once the server sent its loot tables: the
/// mob, the chests, or the block to use an item on.
pub const PICTURED: &[&str] = &[
    "minecraft:blaze_rod",
    "minecraft:echo_shard",
    "minecraft:enchanted_golden_apple",
    "minecraft:ender_pearl",
    "minecraft:ghast_tear",
    "minecraft:heart_of_the_sea",
    "minecraft:heavy_core",
    "minecraft:honeycomb",
    "minecraft:nautilus_shell",
    "minecraft:shulker_shell",
    "minecraft:sniffer_egg",
    "minecraft:totem_of_undying",
    "minecraft:trident",
    "minecraft:wither_skeleton_skull",
];

/// The lang key of an item's information.
pub fn lang_key(id: &str) -> String {
    format!("loi.info.{}", id.replacen(':', ".", 1))
}

/// The player notes, by item id.
pub fn notes(host: &dyn ClientHost) -> HashMap<String, String> {
    let Ok(path) = ConfigPath::new(FILE) else { return HashMap::new() };
    let Ok(bytes) = host.config_files().read(&path) else { return HashMap::new() };
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> HashMap<String, String> {
    let Ok(Value::Object(fields)) = serde_json::from_slice::<Value>(bytes) else { return HashMap::new() };
    fields
        .into_iter()
        .filter_map(|(id, value)| {
            let text = match value {
                Value::String(text) => text,
                // A list of paragraphs.
                Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
                _ => return None,
            };
            (!text.trim().is_empty()).then_some((id, text))
        })
        .collect()
}

/// An item's text: the one from the language files, then the player's note.
pub fn text(translated: Option<String>, note: Option<&String>) -> Option<String> {
    match (translated, note) {
        (Some(text), Some(note)) => Some(format!("{text}\n\n{note}")),
        (Some(text), None) => Some(text),
        (None, Some(note)) => Some(note.clone()),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_take_a_text_or_paragraphs() {
        let notes =
            parse(br#"{"minecraft:stone": "Everywhere.", "nexus:cable": ["One.", "Two."], "x:y": 3, "x:z": " "}"#);
        assert_eq!(notes.len(), 2);
        assert_eq!(notes["nexus:cable"], "One.\nTwo.");
        assert_eq!(lang_key("minecraft:copper_golem_statue"), "loi.info.minecraft.copper_golem_statue");
        assert_eq!(text(Some("A".into()), Some(&"B".to_owned())).as_deref(), Some("A\n\nB"));
    }
}
