//! The past searches, like a shell's history: an older one comes back with a key, and what is being
//! typed completes with the last search that starts the same way ("cob" → "cobblestone"). They are
//! kept from one session to the next in `config/loi/searches.json`: a list, the most recent first.

use mod_api::serde_json;
use mod_api::{ClientHost, ConfigPath};

const FILE: &str = "loi/searches.json";
/// How many are kept.
const KEPT: usize = 100;

#[derive(Default)]
pub struct Searches {
    /// The most recent first.
    past: Vec<String>,
    /// The file was read: once per session.
    loaded: bool,
    /// Going back through them: what was typed, and the position among its matches.
    recall: Option<(String, usize)>,
}

fn starts_with(text: &str, typed: &str) -> bool {
    text.to_lowercase().starts_with(&typed.to_lowercase())
}

fn parse(bytes: &[u8]) -> Vec<String> {
    let mut past: Vec<String> = serde_json::from_slice(bytes).unwrap_or_default();
    past.retain(|search| !search.trim().is_empty());
    past.truncate(KEPT);
    past
}

impl Searches {
    /// Reads the searches of the past sessions, the first time.
    pub fn load(&mut self, host: &dyn ClientHost) {
        if std::mem::replace(&mut self.loaded, true) {
            return;
        }
        let Ok(path) = ConfigPath::new(FILE) else { return };
        let Ok(bytes) = host.config_files().read(&path) else { return };
        self.past = parse(&bytes);
    }

    pub fn save(&self, host: &dyn ClientHost) {
        let Ok(path) = ConfigPath::new(FILE) else { return };
        let Ok(text) = serde_json::to_vec_pretty(&self.past) else { return };
        // A full or read-only disk: they still last for the current session.
        let _ = host.config_files().write(&path, &text);
    }

    /// A search that served: the field was left, or an item of the list used. True when there is
    /// something to save.
    pub fn remember(&mut self, search: &str) -> bool {
        self.recall = None;
        let search = search.trim();
        if search.is_empty() || self.past.first().is_some_and(|last| last == search) {
            return false;
        }
        self.past.retain(|known| !known.eq_ignore_ascii_case(search));
        self.past.insert(0, search.to_owned());
        self.past.truncate(KEPT);
        true
    }

    /// The text changed by hand: the next recall starts from it.
    pub fn typed(&mut self) {
        self.recall = None;
    }

    /// The past searches for what was typed: those that start the same way; without `smart`, only
    /// the last one, whatever was typed.
    fn matches(&self, typed: &str, smart: bool) -> Vec<&String> {
        if smart {
            self.past.iter().filter(|known| starts_with(known, typed) && known.as_str() != typed).collect()
        } else {
            self.past.iter().take(1).filter(|known| known.as_str() != typed).collect()
        }
    }

    /// The end of the search that `typed` seems to begin: "blestone" for "cob".
    pub fn completion(&self, typed: &str, smart: bool) -> Option<String> {
        if !smart || typed.is_empty() {
            return None;
        }
        let known = self.matches(typed, smart).into_iter().next()?;
        // By characters: a capital letter may not take as many bytes as its small one.
        let end: String = known.chars().skip(typed.chars().count()).collect();
        (!end.is_empty()).then_some(end)
    }

    /// The text to put in the field for an older search (or a newer one, down to what was typed).
    /// None when there is no further one.
    pub fn recall(&mut self, current: &str, older: bool, smart: bool) -> Option<String> {
        let (typed, at) = match (&self.recall, older) {
            (Some((typed, at)), true) => (typed.clone(), at + 1),
            (Some((_, 0)), false) => return self.recall.take().map(|(typed, _)| typed),
            (Some((typed, at)), false) => (typed.clone(), at - 1),
            (None, true) => (current.to_owned(), 0),
            (None, false) => return None,
        };
        let found = (*self.matches(&typed, smart).get(at)?).clone();
        self.recall = Some((typed, at));
        Some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn past(searches: &[&str]) -> Searches {
        let mut out = Searches::default();
        searches.iter().for_each(|search| {
            out.remember(search);
        });
        out
    }

    #[test]
    fn cob_completes_with_a_search_from_four_searches_ago() {
        let searches = past(&["cobble", "ender", "iron", "@minecraft log", "stone"]);
        assert_eq!(searches.completion("cob", true).as_deref(), Some("ble"));
        assert_eq!(searches.completion("Cob", true).as_deref(), Some("ble"));
        assert_eq!(searches.completion("cobble", true), None);
        assert_eq!(searches.completion("zzz", true), None);
        assert_eq!(searches.completion("", true), None, "an empty field shows its hint");
        assert_eq!(searches.completion("cob", false), None);
    }

    #[test]
    fn older_then_newer_comes_back_to_what_was_typed() {
        let mut searches = past(&["cobble", "copper", "iron", "coal"]);
        let recalled: Vec<_> = (0..4).map(|_| searches.recall("co", true, true)).collect();
        assert_eq!(recalled, [Some("coal".to_owned()), Some("copper".to_owned()), Some("cobble".to_owned()), None]);
        assert_eq!(searches.recall("cobble", false, true).as_deref(), Some("copper"));
        assert_eq!(searches.recall("copper", false, true).as_deref(), Some("coal"));
        assert_eq!(searches.recall("coal", false, true).as_deref(), Some("co"));
        assert_eq!(searches.recall("co", false, true), None);
    }

    #[test]
    fn without_the_smart_search_only_the_last_one_comes_back() {
        let mut searches = past(&["cobble", "iron"]);
        assert_eq!(searches.recall("cob", true, false).as_deref(), Some("iron"));
        assert_eq!(searches.recall("iron", true, false), None);
        assert_eq!(searches.recall("iron", false, false).as_deref(), Some("cob"));
    }

    #[test]
    fn they_come_back_from_the_file_in_their_order() {
        let searches = past(&["cobble", "épée", "@minecraft -log"]);
        let file = serde_json::to_vec_pretty(&searches.past).unwrap();
        assert_eq!(parse(&file), ["@minecraft -log", "épée", "cobble"]);
        assert_eq!(parse(br#"["iron", "  ", ""]"#), ["iron"]);
        assert!(parse(b"not a list").is_empty() && parse(b"{}").is_empty() && parse(b"").is_empty());
        let many: Vec<String> = (0..500).map(|i| i.to_string()).collect();
        assert_eq!(parse(&serde_json::to_vec(&many).unwrap()).len(), KEPT);
    }

    #[test]
    fn each_search_is_kept_once_and_the_oldest_are_forgotten() {
        let mut searches = past(&["iron", "", "  ", "gold", "Iron "]);
        assert_eq!(searches.past, ["Iron", "gold"]);
        assert!(!searches.remember("Iron"), "already the last one: nothing to save");
        assert!((0..150).all(|i| searches.remember(&format!("search {i}"))));
        assert_eq!((searches.past.len(), searches.past[0].as_str()), (KEPT, "search 149"));
    }
}
