// SPDX-License-Identifier: Apache-2.0
//! The Java suite's resource-file tests (`NameParserImplTest`'s `virusesFile`, `hybridsFile`,
//! `placeholderFile`, `otherFile`, `namesWithAuthorFile`, plus the OTU list): every line of a
//! `testdata/*.txt` file must parse the way the file is named for. The golden snapshot only pins
//! the benchmark corpus, so these lists were otherwise unchecked.

use nameparser::model::{NameType, NomCode, State};
use nameparser::ParseResult;

/// Lines that are known not to parse as their file says, each with the reason. Every entry must
/// still fail — a fixed one is reported, so it can be removed.
const KNOWN: &[(&str, &str)] = &[(
    "Thermus thermophilus phagein in93",
    // the anchored `phages?` virus gate no longer fires inside a word, which `phagein` (for "phage
    // IN93") needs — but the unanchored gate rejected ~460 real names (Sphagesauridae,
    // `Treponema phagedenis`), a deliberate trade-off
    "a word-initial phage-… is a real epithet as often",
)];

fn lines(file: &str) -> Option<Vec<String>> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata");
    if !std::path::Path::new(dir).is_dir() {
        return None; // a packaged crate, without the repo's testdata
    }
    let text = std::fs::read_to_string(format!("{dir}/{file}"))
        .unwrap_or_else(|e| panic!("testdata/{file}: {e}"));
    Some(
        text.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect(),
    )
}

/// A name twice in a file checks nothing more, and makes every change of its parse show up twice.
#[test]
fn no_name_is_listed_twice() {
    for file in [
        "benchmark-data.txt",
        "hybrids.txt",
        "names-with-authors.txt",
        "other.txt",
        "otu.txt",
        "placeholder.txt",
        "viruses.txt",
    ] {
        let mut seen = std::collections::HashSet::new();
        for name in lines(file).unwrap_or_default() {
            assert!(seen.insert(name.clone()), "testdata/{file}: {name:?}");
        }
    }
}

/// Asserts `expected` for every line of `file`, except the [`KNOWN`] ones, which must still fail.
fn check(file: &str, expected: impl Fn(&ParseResult) -> bool) {
    let Some(names) = lines(file) else { return };
    let mut problems = Vec::new();
    for name in &names {
        let ok = expected(&nameparser::parse(name, None, None, None));
        let known = KNOWN.iter().any(|(k, _)| k == name);
        match (ok, known) {
            (false, false) => problems.push(format!(
                "{name:?} parses as {:?}",
                nameparser::parse(name, None, None, None)
            )),
            (true, true) => problems.push(format!("{name:?} is fixed — remove it from KNOWN")),
            _ => {}
        }
    }
    assert!(
        problems.is_empty(),
        "testdata/{file}:\n  {}",
        problems.join("\n  ")
    );
}

fn unparsable(result: &ParseResult, type_: NameType) -> bool {
    matches!(result, ParseResult::Unparsable(e) if e.type_ == type_)
}

#[test]
fn viruses_have_the_virus_code() {
    check("viruses.txt", |r| r.code() == Some(NomCode::Virus));
}

#[test]
fn hybrid_formulas_are_unparsable_formulas() {
    check("hybrids.txt", |r| unparsable(r, NameType::Formula));
}

#[test]
fn placeholders_are_placeholders() {
    // unparsable, or parsed when it hangs off a real taxon, its anchor (#185)
    check("placeholder.txt", |r| {
        unparsable(r, NameType::Placeholder)
            || r.parsed()
                .is_some_and(|pn| pn.type_ == NameType::Placeholder && pn.anchor().is_some())
    });
}

#[test]
fn otu_codes_are_identifiers() {
    check("otu.txt", |r| unparsable(r, NameType::Identifier));
}

#[test]
fn other_strings_are_unparsable() {
    check("other.txt", |r| unparsable(r, NameType::Other));
}

#[test]
fn names_with_authors_keep_their_authors() {
    // all of them: nothing is left unparsed, and every year and surname of the line is in the
    // authorship or the reference
    let Some(names) = lines("names-with-authors.txt") else {
        return;
    };
    for name in &names {
        let result = nameparser::parse(name, None, None, None);
        let pn = result
            .parsed()
            .unwrap_or_else(|| panic!("{name} is a name"));
        assert_eq!(pn.state, State::Complete, "{name}");
        let authorship = format!(
            "{} {}",
            pn.authorship_complete().unwrap_or_default(),
            pn.published_in.as_deref().unwrap_or_default()
        );
        let epithets = name
            .split_whitespace()
            .skip(1)
            .skip_while(|w| !w.starts_with(|c: char| c == '(' || c.is_uppercase()));
        for word in epithets.flat_map(|w| w.split(['.', ',', '(', ')', '-'])) {
            let whole = word.chars().count() > 1 && !word.starts_with(char::is_lowercase);
            assert!(
                !whole || authorship.contains(word),
                "{name:?}: {word} is not in {authorship:?}"
            );
        }
    }
}

/// Benchmark names `parse` returns in breach of its contract, each still expected to.
const CONTRACT_EXCEPTIONS: &[&str] = &[];

/// Over the benchmark corpus, `parse` keeps its contract: a `Parsed` name has a parsable type, an
/// informal one an anchor, or is a placeholder with an anchor; an `Unparsable` one a non-parsable
/// type.
#[test]
fn parse_keeps_its_contract_over_the_benchmark_corpus() {
    let Some(names) = lines("benchmark-data.txt") else {
        return;
    };
    let mut problems = Vec::new();
    for name in &names {
        let breach = match nameparser::parse(name, None, None, None) {
            ParseResult::Parsed(pn)
                if !pn.type_.is_parsable()
                    && !(pn.type_ == NameType::Placeholder && pn.anchor().is_some()) =>
            {
                Some(format!("Parsed with type {:?}", pn.type_))
            }
            ParseResult::Parsed(pn) => (pn.type_ == NameType::Informal && pn.anchor().is_none())
                .then(|| "informal without an anchor".into()),
            ParseResult::Unparsable(e) => e
                .type_
                .is_parsable()
                .then(|| format!("Unparsable with type {:?}", e.type_)),
        };
        let known = CONTRACT_EXCEPTIONS.contains(&name.as_str());
        match (breach, known) {
            (Some(b), false) => problems.push(format!("{name:?}: {b}")),
            (None, true) => problems.push(format!("{name:?} keeps the contract now — remove it")),
            _ => {}
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
