//! Every text exists in every language LOI has: a new one must be written in all of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use mod_api::serde_json;

fn files(folder: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

/// The languages, by file name, each with its texts.
fn languages() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut found = Vec::new();
    files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/loi/lang"), "json", &mut found);
    let read = |path: PathBuf| {
        let texts = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        (path.file_stem().unwrap().to_string_lossy().into_owned(), texts)
    };
    found.into_iter().map(read).collect()
}

#[test]
fn every_language_has_every_text() {
    let languages = languages();
    let all: BTreeSet<&String> = languages.values().flat_map(BTreeMap::keys).collect();
    for (language, texts) in &languages {
        let missing: Vec<_> = all.iter().filter(|key| !texts.contains_key(**key)).collect();
        assert!(missing.is_empty(), "{language} lacks {missing:?}");
        let empty: Vec<_> = texts.iter().filter(|(_, text)| text.trim().is_empty()).collect();
        assert!(empty.is_empty(), "{language} leaves empty {empty:?}");
        // What a text fills in must stay in its translation.
        let filled = |texts: &BTreeMap<String, String>| -> Vec<String> {
            texts.iter().filter(|(_, text)| text.contains("%s")).map(|(key, _)| key.clone()).collect()
        };
        assert_eq!(filled(texts), filled(&languages["en_us"]), "{language}");
    }
}

#[test]
fn every_text_of_the_code_is_translated() {
    let mut sources = Vec::new();
    files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), "rs", &mut sources);
    let english = &languages()["en_us"];
    for path in sources.iter().filter(|path| !path.ends_with("lang_tests.rs")) {
        let code = std::fs::read_to_string(path).unwrap();
        let quoted = code.split('"').filter(|text| text.starts_with("loi."));
        let plain = |text: &&str| text.chars().all(|c| c.is_ascii_lowercase() || matches!(c, '.' | '_'));
        for key in quoted.filter(plain).filter(|key| !key.ends_with('.') && !key.starts_with("loi.info.")) {
            assert!(english.contains_key(key), "{} uses {key}, which no language has", path.display());
        }
    }
}
