//! The item list search, with no dependency on the game.
//!
//! A query is a sequence of words, all of them required:
//! - `word`: in the displayed name or the id (`minecraft:oak_planks`);
//! - `@mod`: the namespace starts with `mod` (`@mine`, `@nexus`);
//! - `-word` or `-@mod`: excludes whatever matches.
//!
//! Case and accents are ignored: "epee" finds "Épée".

/// An item as the search sees it, already folded (lowercase, without accents).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Searchable {
    /// The displayed name, folded.
    pub name: String,
    /// The full id, folded (`minecraft:oak_planks`).
    pub id: String,
    /// The namespace (`minecraft`).
    pub namespace: String,
}

impl Searchable {
    pub fn new(name: &str, id: &str) -> Self {
        let namespace = id.split_once(':').map_or("minecraft", |(ns, _)| ns);
        Self { name: fold(name), id: fold(id), namespace: fold(namespace) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Term {
    Text(String),
    Mod(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Clause {
    negated: bool,
    term: Term,
}

/// A parsed query, ready to test items against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    clauses: Vec<Clause>,
}

impl Query {
    pub fn parse(text: &str) -> Self {
        let clauses = fold(text)
            .split_whitespace()
            .filter_map(|word| {
                let (negated, word) = match word.strip_prefix('-') {
                    Some(rest) => (true, rest),
                    None => (false, word),
                };
                let term = match word.strip_prefix('@') {
                    Some(ns) => Term::Mod(ns.to_owned()),
                    None => Term::Text(word.to_owned()),
                };
                match &term {
                    Term::Text(t) if t.is_empty() => None,
                    _ => Some(Clause { negated, term }),
                }
            })
            .collect();
        Self { clauses }
    }

    pub fn is_empty(&self) -> bool {
        self.clauses.is_empty()
    }

    pub fn matches(&self, item: &Searchable) -> bool {
        self.clauses.iter().all(|clause| {
            let hit = match &clause.term {
                Term::Text(text) => item.name.contains(text.as_str()) || item.id.contains(text.as_str()),
                // `@` alone keeps everything: the mod's name is still being typed.
                Term::Mod(ns) => item.namespace.starts_with(ns.as_str()),
            };
            hit != clause.negated
        })
    }
}

/// Lowercase, and Latin letters without accents (é → e, œ → oe, ß → ss).
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        for lower in c.to_lowercase() {
            match lower {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => out.push('a'),
                'ç' | 'ć' | 'č' => out.push('c'),
                'ď' | 'đ' => out.push('d'),
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => out.push('e'),
                'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
                'ł' => out.push('l'),
                'ñ' | 'ń' | 'ň' => out.push('n'),
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => out.push('o'),
                'ř' => out.push('r'),
                'ś' | 'š' => out.push('s'),
                'ť' => out.push('t'),
                'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
                'ý' | 'ÿ' => out.push('y'),
                'ź' | 'ż' | 'ž' => out.push('z'),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ß' => out.push_str("ss"),
                other => out.push(other),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, id: &str) -> Searchable {
        Searchable::new(name, id)
    }

    #[test]
    fn empty_query_keeps_everything() {
        let q = Query::parse("   ");
        assert!(q.is_empty());
        assert!(q.matches(&item("Stone", "minecraft:stone")));
    }

    #[test]
    fn words_match_name_or_id_ignoring_case_and_accents() {
        let sword = item("Épée en diamant", "minecraft:diamond_sword");
        assert!(Query::parse("epee").matches(&sword));
        assert!(Query::parse("ÉPÉE DIAM").matches(&sword));
        assert!(Query::parse("diamond_sword").matches(&sword));
        assert!(!Query::parse("épée fer").matches(&sword));
    }

    #[test]
    fn mod_filter_and_negation() {
        let disk = item("Floppy Disk", "nexus:floppy_disk_1");
        let stone = item("Stone", "minecraft:stone");
        assert!(Query::parse("@nex").matches(&disk));
        assert!(!Query::parse("@nex").matches(&stone));
        assert!(Query::parse("-@nexus").matches(&stone));
        assert!(!Query::parse("-@nexus").matches(&disk));
        assert!(Query::parse("@").matches(&stone));
        assert!(Query::parse("-stone").matches(&disk));
        assert!(!Query::parse("-stone").matches(&stone));
    }

    #[test]
    fn ligatures_fold() {
        assert_eq!(fold("Œuf"), "oeuf");
        assert_eq!(fold("Straße"), "strasse");
    }
}
