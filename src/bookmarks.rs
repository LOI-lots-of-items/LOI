//! Bookmarks (as in JEI), in `config/loi/bookmarks.json`, shared by all worlds. A bookmark is
//! an item, or an item and the recipe chosen to make it: clicking it then opens just that recipe.
//!
//! The file is a list: `"minecraft:stone"` for an item,
//! `{"item": "minecraft:stone_button", "recipe": "minecraft:stone_button"}` for a recipe.

use mod_api::serde_json::{self, Value, json};
use mod_api::{ClientHost, ConfigPath};

const FILE: &str = "loi/bookmarks.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub item: String,
    /// The id of the chosen recipe.
    pub recipe: Option<String>,
}

impl Saved {
    pub fn item(item: String) -> Self {
        Self { item, recipe: None }
    }
}

/// The saved bookmarks, in their order.
pub fn load(host: &dyn ClientHost) -> Vec<Saved> {
    let Ok(path) = ConfigPath::new(FILE) else { return Vec::new() };
    let Ok(bytes) = host.config_files().read(&path) else { return Vec::new() };
    parse(&bytes)
}

pub fn save(host: &dyn ClientHost, saved: &[Saved]) {
    let Ok(path) = ConfigPath::new(FILE) else { return };
    let Ok(text) = serde_json::to_vec_pretty(&to_json(saved)) else { return };
    // A full or read-only disk: the bookmarks still last for the current session.
    let _ = host.config_files().write(&path, &text);
}

fn to_json(saved: &[Saved]) -> Value {
    Value::Array(
        saved
            .iter()
            .map(|s| match &s.recipe {
                None => Value::String(s.item.clone()),
                Some(recipe) => json!({ "item": s.item, "recipe": recipe }),
            })
            .collect(),
    )
}

fn parse(bytes: &[u8]) -> Vec<Saved> {
    let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(bytes) else { return Vec::new() };
    let mut saved: Vec<Saved> = Vec::new();
    for value in &list {
        let entry = match value {
            Value::String(item) => Saved::item(item.clone()),
            Value::Object(fields) => {
                let Some(item) = fields.get("item").and_then(Value::as_str) else { continue };
                let recipe = fields.get("recipe").and_then(Value::as_str).map(str::to_owned);
                Saved { item: item.to_owned(), recipe }
            }
            _ => continue,
        };
        if !saved.contains(&entry) {
            saved.push(entry);
        }
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_list_reads_back_without_doubles() {
        let saved = parse(br#"["minecraft:stone", 3, "minecraft:dirt", "minecraft:stone"]"#);
        assert_eq!(saved, [Saved::item("minecraft:stone".into()), Saved::item("minecraft:dirt".into())]);
        assert!(parse(b"not json").is_empty());
    }

    #[test]
    fn a_recipe_bookmark_keeps_its_recipe() {
        let saved = vec![
            Saved { item: "minecraft:stone_button".into(), recipe: Some("minecraft:stone_button".into()) },
            Saved::item("minecraft:stone_button".into()),
        ];
        let text = serde_json::to_vec(&to_json(&saved)).unwrap();
        assert_eq!(parse(&text), saved);
        assert!(parse(br#"[{"recipe": "x"}]"#).is_empty());
    }
}
