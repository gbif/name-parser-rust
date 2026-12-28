// SPDX-License-Identifier: Apache-2.0
//! Java `org.gbif.nameparser.pipeline.Preflight` — the 33-pattern early gate that rejects
//! viruses, hybrid formulas, placeholders, OTU codes and other non-scientific-name input
//! before the rest of the pipeline tokenises it.

use std::sync::LazyLock;

use crate::rx::Regex;

use crate::model::{NamePart, NameType, NomCode, ParseError, Rank, State};
use crate::pipeline::ParseContext;
use crate::token::is_initial_x;
use crate::unicode::java_trim;
use crate::viral::is_viral;

// Per-pattern flag rule applied throughout this file (see the Task 5 brief/report for the
// full rationale, worked out once here rather than repeated per pattern):
//
//   * Java `Pattern.UNICODE_CHARACTER_CLASS` patterns keep the `regex` crate's DEFAULT
//     Unicode-aware shorthand classes (`\s`/`\d`/`\w`/`\b` all Unicode already) — no
//     `(?-u:…)` scoping. `\p{Lu}`/`\p{Ll}`/`\p{L}` are Unicode in both engines regardless.
//   * Java `CASE_INSENSITIVE`-or-no-flags patterns become `(?i)` (only where Java actually
//     set the flag/inline modifier) with every `\s`/`\d`/`\w`/`\b` ASCII-scoped via
//     `(?-u:…)`, since Java did NOT set UNICODE_CHARACTER_CLASS for these and so its
//     shorthand classes are ASCII-only. `\p{Lu}`/`\p{Ll}`/`\p{L}` (where present) are left
//     untouched in the ambient Unicode scope.
//   * Where a pattern has no `\p{…}` class at all, the WHOLE alternation is wrapped in one
//     `(?-u:…)` group rather than scoping each shorthand class individually — flag scoping
//     applies to the entire AST subtree under the group (including nested character
//     classes like `[\s_-]`), so this is exactly equivalent to per-atom scoping, just
//     shorter and harder to typo across a long alternation. This is NEVER done for a
//     pattern containing an unescaped wildcard `.` (disabling `u` turns `.` from "any
//     Unicode scalar value" into "any byte", a real semantic change — regex-syntax rejects
//     `(?-u:…)` outright when it contains `\p{…}`/`\W`, but silently changes `.`'s meaning
//     instead of erroring) — those patterns (DELETE_MARKER, NON_HOMONYM, NN_PLACEHOLDER)
//     scope only the individual `\s` atoms, leaving every `.` outside any `(?-u:…)` group so
//     it stays the default Unicode "any scalar value except newline".
//   * Java's possessive quantifiers (`++`, `*+`) appear only in `ZOOLOGICAL_BINOMIAL`;
//     dropped to plain greedy (`+`, `*`) per this port's established convention (see
//     `regexes.rs`'s module doc) — the `regex` crate is a linear-time automaton with no
//     backtracking, so possessive-vs-greedy cannot change whether an overall match exists.
//   * Every one of the 33 patterns below is expressible in the linear `regex` crate; NONE
//     needs `fancy_regex`. Exactly one, `PURE_ALPHANUM`, is restructured (its lookahead
//     `(?=.*\d)` dropped) rather than ported verbatim — see that pattern's own doc comment.

// ---------- VIRUS ----------
// Match anything ending in -virus / -viruses / -viroid / -viroids / -phage(s) /
// -satellite, plus standalone viral keywords. Word characters can precede the
// suffix (so "Sapovirus", "papillomavirus", "C2-like viruses" all match).
// Divergence from Java: `phages?` is anchored to a word end or a glued `_`/digit (`phage_Kente`,
// `phage1_…`), plus a word-initial `phage` followed by a mixed-case strain code (`phageBT1`) or
// `phagemid`. Java's unanchored `phages?` also fired inside words — Sphagesauridae,
// Sphagebranchus, `Treponema phagedenis` — rejecting ~460 real CLB names as viruses.
// Java: `Pattern.CASE_INSENSITIVE`. Rust-only: the word boundaries know every letter, not only ASCII
// ones, so `gv` inside `Vágvölgyi` or `rna` in `Šrna` is no viral word (#238). Java's ASCII `\b`
// rejected any name with such an author as a virus.
static VIRUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:(?:viru(?:s|ses)\b|viroid(?:s)?\b|phages?(?:\b|[_\d])|\bphage(?:mids?\b|(?-i:[a-z]*[A-Z0-9_]))|virion(?:s)?\b|\bsatellite\b|(?:alpha|beta|delta|circular)[\s_-]*satellites?\b|\b(?:Clecru|Milvet|Subclov)satellite\b|bacteriophages?\b|\b[MSC]?NPV\b|\bGV\b|\bICTV\b|(?:fusion\s+)?vector\b|\bprions?\b|\bparticles?\b|\breplicons?\b|\bRNA\b))",
    )
    .unwrap()
});

/// The cloning vectors, plasmids and replicons NCBI lists beside its viruses (`Cre expression
/// vector`, `Plasmid pACYC184`, `20S RNA replicon`) are no organisms, nor viruses: rejected
/// without the virus code unless a viral word names them too (`Baculovirus expression vector
/// pLM`, #124). Rust-only: Java gave them the virus code, and parsed a plasmid as a binomial.
static GENETIC_ELEMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:vectors?|replicons?|(?:mega|mini)?plasmids?)\b").unwrap()
});
/// An author and a year, perhaps bracketed: `Chamberlin, 1941`, `(Chamberlin, 1941)`, `Marshall,
/// 2008`.
static DATED_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\p{Lu}\p{Ll}+(?:\s+(?:et|&)\s+al\.?)?,?\s+\(?(?:1[6-9]|20)\d\d\b").unwrap()
});
/// A plasmid outside brackets: `Plasmid pACYC184`, `Agrobacterium vitis plasmid pTiAB4`. In
/// brackets it is a note on its host, `Agrobacterium rhizogenes (RI plasmid PRI1724)`, which
/// parses. Not `Piroplasmida`.
static PLASMID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[^(\[]*\b(?:mega|mini)?plasmids?\b").unwrap());

// "Genus species [(Subgenus)] [Author], YYYY" — zoological author-year pattern.
// Allows VIRUS-matching epithets (vector, virus, phage) to be parsed as real species when
// an explicit Title-cased author + 4-digit year follows. Java: `Pattern.UNICODE_CHARACTER_CLASS`,
// every quantifier possessive (ReDoS-hardened — see Java's own comment); possessive → greedy
// per this port's convention (linear-time automaton, no backtracking to guard against).
static ZOOLOGICAL_BINOMIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}\p{Ll}+\s+(?:\(\p{Lu}\p{Ll}+\)\s+)?\p{Ll}[\p{Ll}\-]*\s+(?:\([^)]*\)\s*)?\p{Lu}[\p{Lu}.,&'\-\s]*\p{Ll}[\p{L}.,&'\-\s]*\b(1[6-9]\d\d|20\d\d)\b",
    )
    .unwrap()
});

/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static CLEAN_BINOMIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}\p{Ll}+(?:\s+\(\p{Lu}\p{Ll}+\))?\s+\p{Ll}[\p{Ll}\d\-]*$").unwrap()
});
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static CLEAN_MONOMIAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}[\p{Ll}\-]+$").unwrap());

/// Java: `Pattern.CASE_INSENSITIVE`. No `\s`/`\d`/`\w`/`\b` at all, so nothing to ASCII-scope.
static SOFT_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:vector|prions?|particles?|replicons?|rna)$").unwrap());
// A soft virus-word appearing as the leading Title-cased GENUS token — "Prion vittatus",
// "Prion Lacépède, 1799". These are real animal genera (Prion = petrels), not viruses. The
// reject only fires on them when a genuinely viral token (HARD_VIRUS below) is also present.
// Case-sensitive and anchored so a lowercase epithet ("Euragallia prion") or a viral genus with
// a suffix ("Rnavirus …", where "Rna" is not followed by a word boundary) never matches.
// Java: no flags at all (deliberately case-SENSITIVE — no `(?i)`). Has `\b`, no `\p{…}` → whole
// pattern (after `^`) is `(?-u:…)`-wrapped.
static SOFT_GENUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?-u:(?:Vector|Prions?|Particles?|Replicons?|Rna)\b)").unwrap());
// The genuinely viral triggers (VIRUS minus the ambiguous English SOFT_WORDs). When only a soft
// word matched, there is no real viral signal and a leading soft-genus is let through to parse.
// Java: `Pattern.CASE_INSENSITIVE`. Same treatment as VIRUS, Unicode word boundaries included.
static HARD_VIRUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:(?:viru(?:s|ses)\b|viroid(?:s)?\b|phages?(?:\b|[_\d])|\bphage(?:mids?\b|(?-i:[a-z]*[A-Z0-9_]))|virion(?:s)?\b|\bsatellite\b|(?:alpha|beta|delta|circular)[\s_-]*satellites?\b|\b(?:Clecru|Milvet|Subclov)satellite\b|bacteriophages?\b|\b[MSC]?NPV\b|\bGV\b|\bICTV\b))",
    )
    .unwrap()
});
/// Java: `Pattern.CASE_INSENSITIVE`. No `\s`/`\d`/`\w`/`\b`, nothing to ASCII-scope.
static HARD_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:virus|viroid|phages?|virion|satellite)$").unwrap());
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static AUTH_ZOO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(?\p{Lu}\p{Ll}{2,}.*\b(?:1[6-9]\d\d|20\d\d)\b").unwrap());

// ---------- HYBRID FORMULA ----------
// Hybrid-formula detection is done structurally in looks_like_hybrid_formula() below
// rather than with a single regex — it needs to inspect the spans on either side of
// the cross to avoid false positives on single-genus notho markers.

// ---------- NO_NAME ----------
// Pure alphanumeric codes / OTU identifiers.
/// Java: `Pattern.CASE_INSENSITIVE`. No `\s`/`\d`/`\w`/`\b` (`[A-Z0-9]`/`[:_-]` are explicit
/// ranges, not shorthand classes), nothing to ASCII-scope.
static OTU_BOLD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^BOLD[:_-][A-Z0-9]+$").unwrap());
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\d` → scoped.
static OTU_SH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^SH(?-u:\d{6,})\.[0-9A-Z.]+$").unwrap());

/// The canonical form of a BOLD BIN or UNITE SH code matched by `OTU_BOLD` / `OTU_SH`: uppercase,
/// a BIN with a colon after `BOLD` (`bold_aax3687` -> `BOLD:AAX3687`) (#119).
pub(super) fn canonical_identifier(code: &str) -> String {
    let up = code.to_uppercase();
    match up.strip_prefix("BOLD") {
        Some(rest) if rest.starts_with([':', '_', '-']) => format!("BOLD:{}", &rest[1..]),
        _ => up,
    }
}

/// A first word of two or more capitals and digits, perhaps hyphenated, and more words after it:
/// see its use in [`run`].
static CLADE_CODE_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z]{2,}[-_]?[0-9][A-Za-z0-9-]*(?-u:\s+)\S").unwrap());

/// The human and simian immunodeficiency and T-lymphotropic viruses, by their acronym and number.
static RETROVIRUS_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:HIV|SIV|HTLV)[-_]?[0-9]").unwrap());

/// Java: `Pattern.CASE_INSENSITIVE`. Has `\d` (in a class) → scoped.
static OTU_GTDB_UBA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:UBA|GTDB|GCA|GCF)(?-u:[\d_-]+)$").unwrap());
/// 5.0.0 (no Java counterpart — these were plain OTHER in 4.2.0): further anchorless molecular
/// operational-unit schemes — OTU/ASV/ESV/zOTU (amplicon/exact sequence variants) and MAG
/// (metagenome-assembled genome). Whole string with a required trailing number, so it cannot sweep
/// up a genus that merely starts with the letters (e.g. "Uba fallai" — a real beetle genus).
static OTU_MOTU: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:z?OTU|ASV|ESV|MAG)(?-u:[ _-]?\d+)$").unwrap());
/// 5.0.0 (no Java counterpart): a STANDALONE culture-collection accession — one of the curated
/// [`super::culture_collections`] ALL-CAPS acronyms then an accession body ("DSM 10",
/// "ATCC BAA-123", "CBS 123.89", "ATCC-11775", "LMG 6923T"). Case-sensitive on the acronym
/// (conservative). The ANCHORED case (an accession trailing a determined name) is captured as a
/// phrase in `stripandstash` instead, not classified here.
static CULTURE_ACCESSION_STANDALONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^{}(?-u:[ :=_-]*(?:[A-Z]{{1,4}}-)?\d[\dA-Za-z.:-]*)$",
        super::culture_collections::acronym_alternation()
    ))
    .unwrap()
});
// Anything starting with a digit, or containing only mixed letters+digits (no Latin epithet
// shape). Java: `Pattern.UNICODE_CHARACTER_CLASS`, `^(?=.*\d)[\p{L}\d_.\-]+$` — a lookahead
// requiring a digit somewhere. RESTRUCTURED: the lookahead is dropped here (the `regex` crate
// has no lookaround at all) — this is sound rather than a behavioural gap because the ONLY
// call site (below, in `run`) already ANDs the match with a separate `has_digit(s)` check:
// Java's `PURE_ALPHANUM.matcher(s).matches() && hasDigit(s)` already has the digit requirement
// twice over (once via the lookahead, once via the explicit call), so
// `restructured_matches(s) && has_digit(s)` is exactly equivalent to Java's
// `PURE_ALPHANUM.matches(s) && hasDigit(s)` at that one call site.
static PURE_ALPHANUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\d_.\-]+$").unwrap());

/// Two names given as alternatives, `or` right after the first name's last epithet: `Achilidae or
/// Cixiidae`, `Antechinomys laninger or Antechinomys auritus` (#194). There is no one name to parse
/// (the first became a species with the epithet "or"). Uncertain alternative authors stand after
/// the name and are left alone: `Aus bus Jarocki or Schinz`. So is the moth `Tethea or`, whose
/// authorship follows ([`AUTHORSHIP_AFTER_OR`]).
static ALTERNATIVE_NAMES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}\p{Ll}+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+){0,2}(?-u:\s+)or(?-u:\s+)\p{Lu}")
        .unwrap()
});
/// An authorship after an epithet "or": capitalised words up to a comma, an `&`, a bracket or a
/// year, `Tethea or Schiffermüller & Denis, 1776`, `Monocloeus or Jordan, 1904`.
static AUTHORSHIP_AFTER_OR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s)or(?-u:\s+)\p{Lu}[\p{L}'.\-]*(?:(?-u:\s+)\p{Lu}[\p{L}'.\-]*)*(?-u:\s*)(?:[,&(]|(?-u:\d{4}))").unwrap()
});

/// A genus in front of alternatives, hyphenated too: `Pseudo-nitzschia`, `Saint-Hilaireia` (#228).
const ALTERNATIVE_GENUS: &str = r"\p{Lu}\p{Ll}+(?:-\p{Lu}?\p{Ll}+)?";
/// A name followed by alternatives, a slash, a pipe or `or` right after its last epithet: `Festuca
/// rubra/arenaria`, `Bombus terrestris or lucorum`, `Salmo salar/Salmo trutta`, also qualified,
/// `Aphaenogaster cf. rudis/texana` (#225), or with an infraspecific rank marker, `Sylvia cantillans
/// subsp. inornata/iberiae`. The groups: genus, subgenus, the epithets, the rank marker, the
/// alternatives. Read by [`read_alternatives`]. The marker is lazy, so that a qualifier stays the
/// epithet's: `Aus bus cf. cus/dus`. Before a slash or pipe an authorship may follow the epithets,
/// each alternative carrying its own (#235): `Chionodoxa forbesii BAKER / luciliae BOISS.`,
/// `Carduelis carduelis (Linnaeus, 1758) / Serinus canaria (Linnaeus, 1758)`. Alternative authors
/// stay authors, a capitalised word alone being no alternative: `Aus bus Smith/Jones`. After an
/// authorship the slash stands apart on one side at least, so that a word holding one is no
/// alternative: `Carnevali & M. Jua|arez`, `Prostanthera lasianthos Girraween/Polblue variant`.
static ALTERNATIVE_EPITHETS: LazyLock<Regex> = LazyLock::new(|| {
    let epithet = r"(?:(?:cf|aff|nr)\.?(?-u:\s+))?\p{Ll}[\p{Ll}\-]+";
    Regex::new(&format!(
        r"^({ALTERNATIVE_GENUS})(?:(?-u:\s+)\((\p{{Lu}}\p{{Ll}}+)\))?(?-u:\s+)({epithet}(?:(?-u:\s+)(?:(\p{{Ll}}+)\.?(?-u:\s+))??{epithet})?)(?:(?-u:\s+)(?P<auth>{ALTERNATIVE_AUTHORSHIP})(?:(?-u:\s+)[/|](?-u:\s*)|[/|](?-u:\s+))|(?-u:\s*)[/|](?-u:\s*)|(?-u:\s+)or(?-u:\s+))(?P<alts>.+)$"
    ))
    .unwrap()
});
/// The authorship of one of several alternatives (#235): capitalised names, years, `&`, `et`, `ex`,
/// `in` and brackets, no lower-case word or code, so that a strain (`indica PD1998/pus`), a page
/// (`pl. 222 / figs 1 – 7`) or a host (`ex Ficus popenoei/nymphaefolia`) is no authorship.
const ALTERNATIVE_AUTHORSHIP: &str = r"\(?\p{Lu}[\p{L}.'\-]*\)?(?:,?(?-u:\s+)(?:\(?\p{Lu}[\p{L}.'\-]*\)?|\(?\d{4}\)?|&|et|ex|in))*,?";
/// An alternative after one that carries an authorship: an epithet or a species, its genus written
/// out or abbreviated, perhaps with its own authorship, and nothing else.
static ALTERNATIVE_WITH_AUTHORSHIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:{ALTERNATIVE_GENUS}(?-u:\s+)|\p{{Lu}}\.(?-u:\s*))?\p{{Ll}}[\p{{Ll}}\-]+(?:(?-u:\s+){ALTERNATIVE_AUTHORSHIP})?(?-u:\s*)$"
    ))
    .unwrap()
});
/// An alternative epithet: letters only up to a word end, so no strain code (`Mus musculus c57/bl6`).
static ALTERNATIVE_EPITHET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Ll}[\p{Ll}\-]+(?:[\s/,.;)\]]|$)").unwrap());
/// An alternative species, its genus written out or abbreviated: `Salmo trutta`, `S. arcticus`.
static ALTERNATIVE_SPECIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^({ALTERNATIVE_GENUS}(?-u:\s+)|\p{{Lu}}\.(?-u:\s*))(\p{{Ll}}[\p{{Ll}}\-]+)(?:[\s/,.;)\]]|$)"
    ))
    .unwrap()
});
/// Two uninomials on either side of a slash: `Anser/Branta`, `Escherichia/Shigella sp.` (#212).
static ALTERNATIVE_GENERA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^({ALTERNATIVE_GENUS})(?-u:\s*)[/|](?-u:\s*)({ALTERNATIVE_GENUS})(?:[\s/|,.;)\]]|$)"
    ))
    .unwrap()
});
/// Epithets alone as alternatives, no genus in front: `obsoletus/scoticus`, `pungens or
/// multiseries group` (#228). There is no name to anchor on; the first word would become a
/// uninomial, the second its author.
static ALTERNATIVES_WITHOUT_GENUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Ll}[\p{Ll}\-]+(?:(?:(?-u:\s*)[/|](?-u:\s*)|(?-u:\s+)or(?-u:\s+))\p{Ll}[\p{Ll}\-]+)+(?:(?-u:\s)|$)",
    )
    .unwrap()
});
/// What stands between two alternatives.
static ALTERNATIVE_SEPARATOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s*)[/|](?-u:\s*)|(?-u:\s+)or(?-u:\s+)").unwrap());
/// Words next to the slash or `or` that say no epithet: `Nanger petersii variety or form`.
const NO_ALTERNATIVE_EPITHET: &[&str] = &[
    "species",
    "subspecies",
    "variety",
    "form",
    "forma",
    "race",
    "hybrid",
    "cultivar",
    "strain",
    "sp",
    "spp",
    "ssp",
    "subsp",
    "var",
    "cv",
];
/// Words after a capitalised one that make it an author, not the genus of a second species:
/// `Festuca rubra/Hackel et Smith`.
const AUTHOR_LINK: &[&str] = &[
    "et", "and", "ex", "in", "de", "del", "der", "den", "van", "von", "da", "di", "du", "la", "le",
    "fil", "jr",
];

/// What the alternatives after a slash or `or` leave of a name, see [`read_alternatives`].
enum Alternatives<'a> {
    /// All in one genus: anchored on it, or on the one species they all lie in, the rest its phrase.
    /// The rank is the one of an infraspecific rank marker in front of the alternatives of a species.
    OneTaxon {
        genus: &'a str,
        subgenus: Option<&'a str>,
        species: Option<&'a str>,
        /// The qualifier of that species: `Agabus cf. lutosus griseus/griseipennis`.
        qualifier: Option<&'a str>,
        rank: Option<Rank>,
        phrase: &'a str,
    },
    /// In different genera: there is no one taxon to claim.
    TwoGenera,
}

/// The alternatives in `s`, if the slash or `or` stands between names: an identification that
/// stopped at several species, where the second epithet was read as the author of the first species
/// (#225, #212). A capitalised word alone may be an author and is left to the authorship: `Festuca
/// rubra/Hackel`.
fn read_alternatives(s: &str) -> Option<Alternatives<'_>> {
    if let Some(caps) = ALTERNATIVE_GENERA.captures(s) {
        return (caps[1] != caps[2]).then_some(Alternatives::TwoGenera);
    }
    let caps = ALTERNATIVE_EPITHETS.captures(s)?;
    let genus = caps.get(1)?.as_str();
    let is_rank_word = |word: &str| NO_ALTERNATIVE_EPITHET.contains(&word);
    if is_rank_word(caps[3].split_whitespace().last()?) {
        return None;
    }
    // a word between the epithets is an infraspecific rank marker or no alternatives are read
    let rank = match caps.get(4) {
        Some(marker) => {
            match crate::pipeline::rank_markers::match_infraspecific_allow_notho(marker.as_str()) {
                Some((rank, false)) => Some(rank),
                _ => return None,
            }
        }
        None => None,
    };
    let alternatives = &caps["alts"];
    // after an authorship every alternative is a whole one, with its own authorship or none
    if caps.name("auth").is_some()
        && !ALTERNATIVE_SEPARATOR
            .split(alternatives)
            .all(|alternative| ALTERNATIVE_WITH_AUTHORSHIP.is_match(alternative))
    {
        return None;
    }
    if let Some(species) = ALTERNATIVE_SPECIES.captures(alternatives) {
        if AUTHOR_LINK.contains(&&species[2]) {
            return None;
        }
        if !names_genus(&species[1], genus) {
            return Some(Alternatives::TwoGenera);
        }
    } else if !ALTERNATIVE_EPITHET.is_match(alternatives)
        || is_rank_word(
            alternatives
                .split_whitespace()
                .next()?
                .trim_end_matches(['/', ',', '.']),
        )
    {
        return None;
    }
    let epithets = caps.get(3)?;
    let shared = shared_species(genus, epithets.as_str(), alternatives);
    // the phrase starts below the species, at the epithets if there is none
    let below = shared.map_or(0, |(_, _, below)| epithets.len() - below.len());
    Some(Alternatives::OneTaxon {
        genus,
        subgenus: caps.get(2).map(|m| m.as_str()),
        species: shared.map(|(_, species, _)| species),
        qualifier: shared.and_then(|(qualifier, _, _)| qualifier),
        rank: rank.filter(|_| shared.is_some()),
        phrase: &s[epithets.start() + below..],
    })
}

/// Whether `written`, the genus of an alternative species, is `genus`, in full or abbreviated.
fn names_genus(written: &str, genus: &str) -> bool {
    let written = written.trim_end();
    match written.strip_suffix('.') {
        Some(initial) => genus.starts_with(initial),
        None => written == genus,
    }
}

/// The species all alternatives lie in, so that it is sure while what is below it is not: `Bubo
/// virginianus pallescens / Bubo virginianus pinorum intergrade`, `Tachybaptus ruficollis
/// tricolor/vulcanorum` (#212). `epithets` needs a word below the species, since a lone epithet after
/// a binomial is another species. A qualifier in front of the species doubts it, and the species
/// keeps it: `Agabus cf. lutosus griseus/griseipennis`. Returns the qualifier without its full stop,
/// the species and the epithets below it.
fn shared_species<'a>(
    genus: &str,
    epithets: &'a str,
    alternatives: &str,
) -> Option<(Option<&'a str>, &'a str, &'a str)> {
    let (first, rest) = epithets.split_once(char::is_whitespace)?;
    let (qualifier, (species, below)) = match first.trim_end_matches('.') {
        qualifier @ ("cf" | "aff" | "nr") => (
            Some(qualifier),
            rest.trim_start().split_once(char::is_whitespace)?,
        ),
        _ => (None, (first, rest)),
    };
    let below = below.trim_start();
    if NO_ALTERNATIVE_EPITHET.contains(&species) {
        return None;
    }
    ALTERNATIVE_SEPARATOR
        .split(alternatives)
        .all(
            |alternative| match ALTERNATIVE_SPECIES.captures(alternative) {
                Some(other) => names_genus(&other[1], genus) && &other[2] == species,
                None => ALTERNATIVE_EPITHET.is_match(alternative),
            },
        )
        .then_some((qualifier, species, below))
}

/// A capitalised word, an underscore and a label opening with a capital or a digit, in a word with
/// a digit: a designation under a real taxon, `Entodinium_1`, `Acrididae_20230928_001_ORT_001`,
/// `Stygiellidae_STYG2` (#193). Assemble makes it the uninomial with a phrase, as a GTDB name
/// (`Clostridium_R`). A lower-case label would become an epithet: `Acrocirridae_gen1` stays junk.
static UNDERSCORE_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}{2,}_[\p{Lu}\d][\p{L}\d_.\-]*$").unwrap());
/// A capitalised word, a dash and a number: a designation under a real taxon, `Apidae-223957883`,
/// `Spathidium-2` (#210). As `Apidae 223957883` is, the taxon with the number as its phrase. Rejected
/// as junk before, like any single word with a digit.
static DASH_NUMBER_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}{2,})-(\d+)$").unwrap());
/// A capitalised word, an underscore and an indet marker with its code: `Sus_spec_2`,
/// `Candida_sp_NCIM3483` (#209). The underscore stands for the space of `Sus spec_2`. So it does
/// before a dotted marker, `Phoridae_sp. 873`, `Megaselia_sp. BOLD:AAG6185` (#234), which made `sp`
/// the epithet.
static UNDERSCORE_INDET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)_((?:sp|spec)_\S+|(?:sp|spp|spec)\.(?:(?-u:\s+)\S.*)?)$").unwrap()
});
/// A capitalised word, an underscore and a label opening in lower case or with a digit, the rest of
/// the name in lower case: `Acrocirridae_gen1`, `Parmales_env_2`, `Abies_01 sp_01`,
/// `Strat_genus3 sp. 1` (#209). Read by [`read_underscore_label`].
static UNDERSCORE_LOWER_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}{2,})_([\p{Ll}\d][\p{L}\d_.\-]*)((?-u:\s+)\p{Ll}.*)?$").unwrap()
});

/// The taxon and the phrase of a name with an underscore label: the label holds a digit, or it would
/// be an epithet (`Calopteryx_splendens splendens`), and one starting with a digit and standing alone
/// is an [`UNDERSCORE_LABEL`] left to Assemble (`Entodinium_1`).
fn read_underscore_label(s: &str) -> Option<(&str, &str)> {
    let caps = UNDERSCORE_LOWER_LABEL.captures(s)?;
    let label = caps.get(2)?;
    let digit_led = label.as_str().starts_with(|c: char| c.is_ascii_digit());
    if !has_digit(label.as_str()) || (digit_led && caps.get(3).is_none()) {
        return None;
    }
    Some((caps.get(1)?.as_str(), &s[label.start()..]))
}

// Patterns like "Basal_Cryptophyceae-1" — single underscore-separated parts with a digit
// suffix. Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
// NB (dead-code finding, not fixed — faithful port keeps it): every character PR2_LIKE's
// regex can match ({L, `_`, `-`, digit}) is already inside PURE_ALPHANUM's broader alphabet
// ({L, digit, `_`, `.`, `-`}), and both call sites require `hasDigit(s)`; the only extra
// requirement PR2_LIKE's caller adds is `s.contains("-")`. So whenever PR2_LIKE's full
// call-site condition would hold, PURE_ALPHANUM's (checked first, above) already does too —
// this appears to make PR2_LIKE unreachable in the ORIGINAL JAVA source itself (independent
// of the restructuring above), not something this port introduced. Ported verbatim anyway,
// dead code and all, since removing it would be an unfaithful "fix" of Preflight.java.
static PR2_LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{L}]+_[\p{L}\-]+(?:-\d+)?$").unwrap());
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\s` (x3), no `\p{…}`, no wildcard `.` (only escaped
/// `\.`) → whole pattern (after `^`) is `(?-u:…)`-wrapped.
static GEN_NOV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?-u:Gen\.?\s*nov\.?(?:\s+(?:sp|species)\.?\s*nov\.?)?\s*)$").unwrap()
});
// GTDB/SILVA specimen codes: anything ending with "sp" + 8+ digits after whitespace.
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\b`, `\d`, no `\p{…}` → whole pattern wrapped
/// (keeping the trailing `$` outside the wrap since anchors aren't `u`-sensitive either way).
static OTU_SPECIMEN_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\bsp\d{8,})$").unwrap());

/// The unnamed species GTDB places in a genus, the genus with or without its GTDB suffix and `sp`
/// with the number of a genome assembly: `Pseudomonas_E sp002874965`.
static GTDB_UNNAMED_SPECIES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}+(?:_[A-Z]{1,3})?(?-u:\s+)sp\d{8,}$").unwrap());

// ---------- PLACEHOLDER ----------
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\s`/`\b` (many), no `\p{…}`, no wildcard `.` (only
/// escaped `\.`) → whole alternation `(?-u:…)`-wrapped. `incertae sedis` needs no word boundary
/// before it: glued to the taxon (`Uropodoideaincertaesedis`, `KobresiaIncertaeSedis`) it is
/// still the placeholder. Java required one.
static PLACEHOLDER_KEYWORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:(?:\(delete\)|incertae[\s_]*sedis\b|\b(?:inc\.\s*sed\.?|not\s+assigned|unassigned|unknown|unaccepted|unidentified|undetermined|undet|indet\.?|indeterminate|uncultured|undescribed(?:\s+(?:species|genus|family))?|temp\s+dummy(?:\s+name)?)\b))",
    )
    .unwrap()
});
/// A real taxon followed by a placeholder keyword: `Chromista incertae sedis`, `Cisticola unnamed`,
/// `Balaenoptera acutorostrata subsp. unnamed`, `Erpocotyle (incertae sedis)`. Group 1 is the
/// taxon (a genus, perhaps its bracketed subgenus, up to two epithets), group 2 the placeholder
/// from its keyword on, rank markers or words before it included (`Davidsonia species
/// (unnamed)`, `Saccharum hybrid cultivar (unknown)`). A bracketed keyword ends the name: inside it, `Oxypoda (incertae sedis) inimica
/// Casey, 1911`, it is a note on the species, before an author, `(unknown) C. Agardh`, the basionym
/// author unknown. `unnamed` counts only here: an
/// `Unnamed clade` names nothing.
/// Dyntaxa and LPSN put a comma after the taxon and a rank word in Latin or English, singular or
/// plural, before the keyword (`Hacrobia, classes incertae sedis`, `Insecta, ordines incertae
/// sedis`) or `to <rank>` after it (`Bacillota, not assigned to class`); the comma is in neither
/// group, and a plural rank word is no epithet (`Hacrobia classes incertae sedis`, #202).
static ANCHORED_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    let keyword = r"(?i:incertae(?-u:\s+)sedis|inc\.(?-u:\s*)sed\.?|unknown|unnamed|unassigned|not(?-u:\s+)assigned|unidentified|undetermined|indeterminate|undescribed|uncultured)";
    let rank_word = r"(?:sub|super|infra)?(?:species|genus|genera|family|families|familia|familiae|ordo|ordines|orders?|classis|classes|class|phylum|phyla|divisio|divisions?|kingdoms?|regnum|tribus|tribes?|sectio|sections?)|variety|form|hybrid|cultivar";
    Regex::new(&format!(
        r"^(\p{{Lu}}\p{{Ll}}+(?:(?-u:\s+)\(\p{{Lu}}\p{{Ll}}+\))?(?:(?-u:\s+)\p{{Ll}}[\p{{Ll}}\-]+){{0,2}}?),?(?-u:\s+)((?:(?:\p{{Ll}}{{1,8}}\.|{rank_word})(?-u:\s+)){{0,2}}(?:[(\[]{keyword}[)\]]|{keyword}\b.*))$"
    ))
    .unwrap()
});
/// The placement note behind something else (group 1), itself group 2.
static INCERTAE_SEDIS_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*?)(?-u:[\s,;]*[(\[]?\s*\b)((?i:incertae(?-u:\s+)sedis|inc\.(?-u:\s*)sed))\.?(?-u:\s*)[)\]]?$")
        .unwrap()
});
/// A genus, perhaps with a subgenus, that is followed by an author with a year or an author in
/// brackets, or a bi- or trinomial followed by any author.
static NAME_WITH_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}\p{Ll}+(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?:(?-u:\s+)(?:\(?\p{Lu}[^\d]*,?(?-u:\s+)\(?(?-u:1[789]\d\d|20\d\d)\)?|\(\p{Lu}[^()]*\)(?-u:\s+)\p{Lu}.*)$|(?:(?-u:\s+)(?:\p{Ll}{1,6}\.(?-u:\s*))?\p{Ll}[\p{Ll}\-]+)+(?-u:\s+)\(?(?:\p{Ll}{1,3}(?-u:\s+)){0,2}\p{Lu})",
    )
    .unwrap()
});

/// What stands before a closing "incertae sedis", and that note in lower case.
pub(super) fn cut_incertae_sedis(s: &str) -> Option<(&str, String)> {
    let caps = INCERTAE_SEDIS_NOTE.captures(s)?;
    let note = caps[2].split_whitespace().collect::<Vec<_>>().join(" ");
    let note = match note.to_lowercase() {
        n if n.starts_with("inc.") => "inc. sed.".to_string(),
        n => n,
    };
    Some((caps.get(1).unwrap().as_str(), note))
}

// One to four lowercase words ending in a generic organism word. Group 1 = the qualifier words
// before it (`marine `, `delta `), group 2 = the remainder after it.
static ORGANISM_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^((?:[a-z][a-z-]* ){0,4}?)[a-z]*(?:bacteri(?:um|a)|archae(?:on|a|ote)|actinomycetes?|symbionts?|fung(?:us|al|i)|yeasts?|algae?|protists?|microorganisms?)(?: (.+))?$",
    )
    .unwrap()
});
// The authorship of a real epithet whose genus is missing (`fungi Meigen, 1830`).
static AUTHOR_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    // a lowercase-bearing surname and a plausible year — `DSM 6505`, `RCC 1888` are accessions
    Regex::new(
        r"^\(?\p{Lu}\p{Ll}[\p{L}'.\-]*(?:(?:,? | & | et )\p{Lu}[\p{L}'.\-]+)*,? (?:1[789]\d\d|20[0-2]\d)\)?$",
    )
    .unwrap()
});
// What may precede the code: `enrichment culture`, then a `clone`/`strain`/`str.`/`isolate`/`sp.`.
static CODE_LEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:enrichment culture )?(?:(?:clone|strain|str\.?|isolate|sp\.?) )?").unwrap()
});

/// A name string led by an author's lower-case particle and a capitalised surname.
static PARTICLE_LED_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:van|von|de|del|della|delle|dei|du|la|le|des|der|den|dos|da|di|zu|zur|ten|ter)\s+\p{Lu}",
    )
    .unwrap()
});
/// A French name led by its article, "Le dragon Bonnaterre, 1788", "Le pégase volant" (#160): no
/// genus is called "Le" or "Les". "La" and "Des" are genera ("La paloma Bleszynski, 1966", "Des
/// griffini Lowry & Kilgallen, 2014").
static FRENCH_ARTICLE_LED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:Le|Les)(?-u:\s+)\p{L}").unwrap());
/// A taxon's environmental samples: group 1 = a "Candidatus" prefix, group 2 = the taxon, group 3
/// = the label.
static ENVIRONMENTAL_SAMPLES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Candidatus )?(\p{Lu}\p{Ll}+) (environmental samples?)$").unwrap()
});
/// A phytoplasma anywhere, glued to its host too ("Allium ampeloprasumphytoplasma") — in lower
/// case: the genus *Phytoplasma* is a name.
static PHYTOPLASMA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)\p{Ll}*phytoplasmas?(?:\s|$)").unwrap());
/// A symbiont after a two-word host or a quoted one: group 1 = the host's second word.
static HOST_SYMBIONT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Lu}\p{Ll}+ (\p{Ll}+)\.?|'[^']+') (?:endo)?symbionts?(?:\s|$)").unwrap()
});

/// A phytoplasma, or a symbiont after its host binomial — but not after an organism label or an
/// indet marker, which belong to the symbiont ("Enterobacterales bacterium endosymbiont of Trioza
/// cinnamomi", "Wolbachia species endosymbiont of Delia platura").
fn is_host_named_label(s: &str) -> bool {
    if PHYTOPLASMA.is_match(s) {
        return true;
    }
    HOST_SYMBIONT.captures(s).is_some_and(|caps| {
        caps.get(1).is_none_or(|w| {
            !matches!(w.as_str(), "sp" | "spp" | "species")
                && !ORGANISM_LABEL_WORD.is_match(w.as_str())
        })
    })
}
/// A generic organism word, as [`ORGANISM_LABEL`] ends in.
static ORGANISM_LABEL_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:bacteri(?:um|a)|archae(?:on|a|ote))$").unwrap());

/// A capitalised English organism word opening the string: `Crenarchaeote`, `Euryarchaeote` —
/// not the Latin `-bacterium` of genera such as *Mycobacterium*.
static CAPITALISED_ORGANISM_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}[a-z]*archaeote(?:\s|$)").unwrap());

/// A genus in `-bacterium` in lower case, group 1, with its epithet, group 2.
static LOWER_CASE_BACTERIUM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-z]{3,}bacterium) ([a-z]{4,})(?: .*)?$").unwrap());
/// A word after an organism label that is no epithet.
static LABEL_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:clones?|strains?|isolates?|enrichment|cultures?|[a-z]*symbionts?|species|associated|from|with|samples?|scaffold|contig|phage|virus|plasmid|genus|genomosp|like|metagenome)$").unwrap()
});

/// [`ORGANISM_LABEL`]: `Some(Identifier)` when a strain/clone code follows the label, `Some(Other)`
/// for any other label, `None` when it is no such label — or the label word is a real epithet
/// with an authorship, its genus missing (`fungi Meigen, 1830`), left to the missing-genus path.
fn classify_organism_label(s: &str) -> Option<NameType> {
    // a capitalised English organism word is the same label ("Crenarchaeote enrichment culture
    // clone OREC-B1022")
    let lowered;
    let s = if CAPITALISED_ORGANISM_WORD.is_match(s) {
        let mut chars = s.chars();
        let first = chars
            .next()
            .map(|c| c.to_lowercase().to_string())
            .unwrap_or_default();
        lowered = first + chars.as_str();
        lowered.as_str()
    } else {
        s
    };
    // a genus in lower case: "mycobacterium tuberculosis", as "escherichia coli"
    if LOWER_CASE_BACTERIUM
        .captures(s)
        // not the English names of the classes, "gammaproteobacterium"
        .is_some_and(|caps| !caps[1].ends_with("proteobacterium") && !LABEL_WORD.is_match(&caps[2]))
    {
        return None;
    }
    let caps = ORGANISM_LABEL.captures(s)?;
    let Some(rest) = caps.get(2).map(|m| m.as_str()) else {
        return Some(NameType::Other);
    };
    if caps[1].is_empty() && AUTHOR_YEAR.is_match(rest) {
        return None;
    }
    Some(classify_label_rest(rest))
}

/// What follows an organism label: a strain or clone code makes it an IDENTIFIER, anything else
/// OTHER.
fn classify_label_rest(rest: &str) -> NameType {
    let code = &rest[CODE_LEAD.find(rest).map_or(0, |m| m.end())..];
    let quoted = (code.starts_with('\'') && code.ends_with('\''))
        || (code.starts_with('"') && code.ends_with('"'));
    let tokens: Vec<&str> = code.split_whitespace().collect();
    let codeish = |t: &str| {
        t.chars().any(|c| c.is_ascii_digit()) || t.chars().filter(|c| c.is_uppercase()).count() >= 2
    };
    let is_code = quoted
        || tokens.len() == 1
        || (tokens.len() <= 3
            && (tokens
                .last()
                .is_some_and(|t| t.chars().any(|c| c.is_ascii_digit()))
                || tokens.iter().all(|t| codeish(t))));
    if is_code {
        NameType::Identifier
    } else {
        NameType::Other
    }
}

/// A capitalised word and a lowercase one, then more: the lead of a vernacular organism label.
static VERNACULAR_LEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}+ \p{Ll}[\p{Ll}\-]* ").unwrap());

/// An English organism word no Latin epithet is: not `alga`, `fungi`, which are (`Andrena minutula
/// alga Warncke, 1974`).
static VERNACULAR_LABEL_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Ll}*bacteri(?:um|a)|\p{Ll}*archae(?:on|ote)s?|\p{Ll}*symbionts?|fungus|fungal|yeasts?|protists?|microorganisms?|actinomycetes?)$").unwrap()
});

/// A vernacular organism label that opens with a capital, its label words after two or more others:
/// `Adelie penguin guano bacterium 92`, `Amazonian soil bacterium M14`, `Acyrthosiphon pisum
/// primary endosymbiont`. Taken for a genus, an epithet and an infraspecific epithet, it made one
/// SCIENTIFIC name of all numbered isolates (#103). Classified as [`classify_organism_label`] does
/// a lowercase one. A label right after the genus is left to StripAndStash (`Acidimicrobiales
/// bacterium JGI 01_E13`), as is a Candidatus name.
fn classify_vernacular_label(s: &str) -> Option<NameType> {
    if !VERNACULAR_LEAD.is_match(s) || s.starts_with("Candidatus ") {
        return None;
    }
    let words: Vec<&str> = s.split(' ').collect();
    // an indet marker belongs to the symbiont ("Wolbachia species endosymbiont of Delia platura"),
    // and a label right after the taxon is its informal phrase ("Bacteroidetes bacterium
    // endosymbiont of Bemisia tabaci")
    if matches!(words[1], "sp" | "sp." | "spp" | "spp." | "species")
        || VERNACULAR_LABEL_WORD.is_match(words[1])
    {
        return None;
    }
    let at = words
        .iter()
        .skip(2)
        .position(|w| VERNACULAR_LABEL_WORD.is_match(w))?
        + 2;
    // every word before the label is lowercase, but for the first
    if !words[1..at]
        .iter()
        .all(|w| w.starts_with(|c: char| c.is_lowercase()))
    {
        return None;
    }
    if at + 1 == words.len() {
        return Some(NameType::Other);
    }
    let rest = words[at + 1..].join(" ");
    // an author behind it makes it an epithet
    if AUTHOR_YEAR.is_match(&rest) {
        return None;
    }
    // "symbiont bacterium" is two labels, no code
    if VERNACULAR_LABEL_WORD.is_match(&rest) {
        return Some(NameType::Other);
    }
    Some(classify_label_rest(&rest))
}

/// The `unclassified` placeholder word, kept out of [`PLACEHOLDER_KEYWORDS`] so it is tested after
/// the virus gate.
static UNCLASSIFIED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\bunclassified\b)").unwrap());
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\s` (in `[-\s]`), no `\p{…}` → whole pattern
/// (after `^`) wrapped.
static PLACEHOLDER_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?-u:(?:Unident|Undescribed|Unpublished|IncertaeSedis|Undet)(?:[-\s]|$))")
        .unwrap()
});
/// Java: no flags. Has `\s` AND `\p{Ll}` → only `\s` is scoped (matches the brief's own
/// worked example verbatim: `^\?\s+\p{Ll}` → `^\?(?-u:\s+)\p{Ll}`).
static QUESTION_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\?(?-u:\s+)\p{Ll}").unwrap());
// Two or more leading question marks ("?? not a name", "? ? foo"). A single leading "?" is a
// valid missing-genus placeholder ("? gryphoidis"), but a run of them is junk — the tokeniser
// would otherwise emit one "?" placeholder per mark and coerce the input into a nonsensical
// "? ? …" INFORMAL name. Reject as OTHER instead.
/// Java: no flags. Has `\s`, no `\p{…}` → whole pattern (after `^`) wrapped.
static MULTI_QUESTION_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\?(?-u:\s*)\?").unwrap());
/// Java: no flags (deliberately case-sensitive: `[Nn]` spells out the one letter allowed to
/// vary, so a lowercase-only "n. n." never matches). Has `\s` (x3) AND a wildcard `.` inside
/// `\(.*\)` → only the three `\s` atoms are individually scoped, leaving the wildcard `.`
/// (and the two literal `\.` after "N"/"n") untouched.
static NN_PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^N\.(?-u:\s*)[Nn]\.?(?:(?-u:\s*)\(.*\))?(?-u:\s*)$").unwrap());
/// The word "genus" abbreviated in front, a genus not named (yet): "Gen. et n. sp. Kaimatira Pumice
/// Sand", "Genn. et n. sp.", "gen. nov.", "Gen. (AQ520454) sp. (Iron Range L.J.Brass 19119)", "Gen
/// et sp non descr". Rust-only: Java took "Gen." for an abbreviated genus, the "et" after it for
/// the epithet and a locality for the authorship. Undotted, only before "et"/"nov"/"n.", so the
/// genus-like "Gen 1" or "Gen nilotica Simon 1906" is left alone.
/// The word `Genus` itself is no genus either (#211): `Genus sp.`, `Genus B sp. 1`, `Genus asaemoides`,
/// also joined to its number by an underscore or a dash, `Genus_01 sp_01`, `Genus-01` (#240).
static GENUS_WORD_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[Gg]enn?(?:\.|(?-u:\s+)(?:et|nov|n\.)(?:(?-u:\s)|\.|$))|^[Gg]enus(?:(?-u:\s)|[_\-])",
    )
    .unwrap()
});
/// A first word that is no genus, but the common word for what was found: `ADN Suelo`, Spanish for
/// soil DNA, and `Wurm-8005097` (#211). No taxon to hang anything off, so OTHER.
static NO_GENUS_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:ADN|Wurm)(?:(?-u:\s)|-|$)").unwrap());
/// A herbarium record: `HNT_Specimen:5625_Accession:29540`, `HNT_Accession:2213*3_Specimen:15133`
/// (#211). OTHER.
static SPECIMEN_RECORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|_)(?:Specimen|Accession):").unwrap());
/// A numbered group with no taxon before it: `Subgroup 10`, `Morphotype 1`, `Genotype 3`, `Group
/// 1.1c`, and a numbered new genus, `Genus Novum 10`, `Genus nov. (2)`. It stands for an unnamed
/// group of its parent, as `Rissooidea indet. 1` does, and there is no anchor for an informal name
/// (gbif/name-parser-rust#108). Java read the word as a genus and dropped the number.
static NUMBERED_GROUP_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?i:sub-?group|group|cluster|lineage|phylotype|morphotype|ribotype|genotype|serotype|morphospecies|genomospecies|genospecies)|Genus(?-u:\s+)(?i:novum|nov\.?|n\.))(?-u:\s+)\(?\d(?:[\p{L}\d_:/.\-]*[\p{L}\d])?\)?$",
    )
    .unwrap()
});
/// An indet marker with no taxon before it, perhaps with its number or code: `Sp. 12`, `sp. 16`,
/// `Spec. 1`, `Sp.`, `Species 1` (#245). Nothing to anchor an informal name on, as for the numbered
/// groups above; Java read the marker as a genus and dropped the number. Nor is a new one with no
/// name: `Sp. nov.`, `n. sp. 2`. An epithet after it makes
/// the marker an abbreviated genus instead: `Sp. albiflora`.
static INDET_MARKER_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?i:(?:sp|spp|spec|species)\.?(?:(?-u:\s+)(?:nov\.?|nova|n\.))?|(?:subsp|ssp|var)\.(?-u:\s+)(?:nov\.?|n\.)|(?:n|nov)\.(?-u:\s*)(?:sp|spec|species|subsp|ssp|var)\.?)(?:(?-u:\s+)[\d\p{Lu}][\p{L}\d.:_\-]*)?$").unwrap()
});
/// The identifier of a name in a database instead of the name: `gbif:12345`, `irmng:1017387`,
/// `urn:lsid:marinespecies.org:taxname:12345`, `https://www.gbif.org/species/5231190`. It was a genus
/// "Gbif", and its number was lost. IDENTIFIER, as `BOLD:AAA0001` is.
static DATABASE_IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[A-Za-z][A-Za-z_.\-]*:(?-u:\d)+|(?i:urn):[^\s]+:[^\s]+|(?i:https?)://[^\s]+)$")
        .unwrap()
});
/// A record that names nothing: "None", "None recorded", "not recorded" (any case). Rust-only:
/// Java parsed them as the genus "None" or "Not".
static NO_NAME_RECORDED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:none|(?:none|not)(?-u:\s+)recorded)$").unwrap());
// "Genus indet." / "Genus indet" patterns are INFORMAL, not PLACEHOLDER.
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static INDET_SPECIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{Lu}][\p{L}\-]+(?:\s+[\p{Lu}][\p{L}]+|\s+\([\p{Lu}][\p{L}]+\))?\s+(?:indet|undet)\.?\s*$").unwrap()
});

// Two or more Title-case words and nothing else: an informal group label once its quotes are gone.
static QUOTED_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}+(?:[ -]\p{Lu}\p{Ll}+)+$").unwrap());

// "clade" as a standalone word: a phylogenetic clade label, not a Linnean name.
/// Java: `Pattern.CASE_INSENSITIVE`. Has `\b` (x2), no `\p{…}` → whole pattern wrapped.
static CLADE_KEYWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\bclade\b)").unwrap());

/// The surname Clade: after an epithet or another author, and before a co-author or the year.
static CLADE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}\p{Ll}+ \p{Ll}[\p{Ll}\-]+ .*?\(?Clade(?:,(?-u:\s*)(?-u:\d{4})| (?:&|et|and) )",
    )
    .unwrap()
});

// Monomial aggregate forms: "Iteaphila-group" / "Bartonella group" / "Foo-complex" — a single
// Title-case uninomial + an aggregate marker. Since the stem is regex-constrained to a Title-case
// all-letter word it is ALWAYS a clean genus-shaped anchor, so 5.0.0 RESCUES these into an
// informal name (anchor = the monomial, phrase = the marker) rather than erroring. Captures: group 1 =
// the stem, group 2 = the marker word. (Match set is unchanged from the Java port; capture groups
// added for stem/marker extraction.) Java origin: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
//
// Rust-only (#263): also the lower-case abbreviations `grp`, `gr.` and the French and German
// `groupe` and `gruppe` ("Astyanax gr.", "Tanytarsus grp"), after a space only.
static MONOMIAL_AGGREGATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([\p{Lu}][\p{L}]+)(?:(?:-|\s+)(group|complex)|\s+(grp\.?|gr\.|groupe|gruppe))$")
        .unwrap()
});

// "-lineage" / " lineage" labels ("Vermistella-lineage", "NC12A-lineage", "he2-lineage"): informal
// phylogenetic lineage names. The stem accepts any letter case and embedded digits, so it may be a
// clean genus ("Vermistella") OR an OTU-/strain-like code ("NC12A", "he2"). 5.0.0 rescues only the
// clean-genus stems into an informal name (see `is_clean_genus_stem`); code-shaped stems have no real
// anchor and stay Unparsable(OTHER). Captures: group 1 = the stem, group 2 = "lineage". Java origin:
// `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static LINEAGE_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([\p{L}][\p{L}\d]*)(?:-|\s+)(lineage)$").unwrap());

// Trace-fossil / ichnotaxon labels ("Echinoid trace fossils (ichnotaxa)", "Trilobita-trace fossils",
// "Trace fossils"): an informal grouping of ichnotaxa, optionally hung off an anchor. Captures:
// group 1 = the optional stem, group 2 = the marker (kept verbatim as the phrase). Only the whole
// words count — real genera like Ichnospongia or Ichnoceros never match.
static TRACE_FOSSIL_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(\p{L}+)(?:-|\s+))?((?:trace[-\s]+fossils?|ichnotax(?:a|on))(?:\s+\((?:ichnotaxa|ichnotaxon)\))?)$",
    )
    .unwrap()
});
// The same marker words anywhere in the string — a label the anchored form above can't take apart.
static TRACE_FOSSIL_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:trace[-\s]+fossils?|ichnotax(?:a|on))(?-u:\b)").unwrap()
});

// ---------- Precompiled in-method literals ----------
/// Java: no flags. No `\s`/`\d`/`\w`/`\b`; called via `.matches()` on an UNANCHORED Java
/// pattern, so the Rust port adds explicit `^…$` to reproduce full-match semantics.
static HTML_ENTITY_NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:&[a-zA-Z]+;)$").unwrap());
/// Java: no flags. Has `\d`; same unanchored-pattern-called-via-`.matches()` situation as
/// above → `^…$` added, `\d` scoped (no `\p{…}` present, safe to wrap the whole thing).
static HTML_ENTITY_NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?-u:&#\d+;)$").unwrap());
/// Java: no flags (moot — always called against an already-lowercased string). Has `\s`
/// (x3) AND wildcard `.` (in `.*`, x3) → only the `\s` atoms are individually scoped;
/// unanchored Java pattern called via `.matches()` → `^…$` added.
static DELETE_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:.*(?-u:\s))?delete(?:(?-u:\s).*|,.*|(?-u:\s*))$").unwrap());
/// Java: no compile flags, but an inline `(?i)` in the pattern text itself. Has `\s` (x2)
/// AND `\p{Lu}`/`\p{L}` AND wildcard `.` (in the trailing `.*`) → only the two `\s` atoms
/// are individually scoped; unanchored Java pattern called via `.matches()` → `^…$` added.
static NON_HOMONYM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?i)non(?-u:\s+)\p{Lu}\p{L}+(?:(?-u:\s).*)?$").unwrap());
/// Java: no flags. Has `\s` (x2) AND `\p{Ll}` → only `\s` scoped; already `^…$`-anchored in
/// Java so no extra full-match wrap is needed.
static QUESTION_ONLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\?(?-u:\s+)\p{Ll}+(?-u:\s*)$").unwrap());
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static LATIN_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}][\p{L}.\-]+").unwrap());
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`, no scoping.
static LATIN_WORD_MIN2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}]{2,}").unwrap());
/// Java: `Pattern.UNICODE_CHARACTER_CLASS`. Has `\b`, kept Unicode (matches Java exactly,
/// since UNICODE_CHARACTER_CLASS makes Java's own `\b` Unicode-aware here too).
static AUTHOR_ABBREV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[\p{Lu}][\p{L}]*\.").unwrap());

/// If the input matches a non-scientific category, returns `Err(ParseError)` with the
/// appropriate [`NameType`] (mirrors Java throwing `UnparsableNameException`). Otherwise
/// returns `Ok(())` silently, letting the rest of the pipeline continue.
///
/// Port of Java `Preflight.run(String original, ParseContext ctx)`. Control-flow order is
/// exactly Java's: empty → single-letter/abbrev → HTML-entity → delete-markers →
/// non-homonym → placeholder-keywords → virus gate → monomial-aggregate → lineage →
/// multi-question → question-placeholder → clade → OTU/code group → hybrid-formula.
pub fn run(original: &str, ctx: &mut ParseContext) -> Result<(), ParseError> {
    // `ctx.working` is a plain owned `String`; copy the trimmed text out so `s` doesn't
    // keep an outstanding borrow of `ctx` alive across the later `&mut ctx` needed by
    // `apply_virus_gate`.
    let mut s: String = java_trim(&ctx.working).to_string();
    if s.is_empty() {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // A whole multi-word input wrapped in one pair of double quotes is a CSV/export artefact
    // (`"Accipiter bicolor (Vieillot, 1817)"`): unwrap it so every stage sees the name itself.
    // A single quoted word (`"Prosthete"`) is left to StripAndStash's quoted-monomial step.
    let was_quoted = match unwrap_quoted_phrase(&s) {
        Some(inner) => {
            s = inner.to_string();
            ctx.working = s.clone();
            true
        }
        None => false,
    };

    // Inputs that are too short or that are just an HTML entity stub (no real name content)
    // — bail out before any regex work touches them. A single bare letter ("X" / "a") is not
    // a name. An abbreviated genus ("B.") is allowed because the dot marks it as a stand-in
    // for a longer name.
    //
    // Java re-trims the already-trimmed `s` into a local `t` (`String t = s.trim();`) —
    // trimming is idempotent, so `t` is always structurally identical to `s`; `s` is used
    // directly here instead of a redundant second trim.
    if count_letters(&s) == 1 {
        // Java indexes `t.charAt(0)`/`t.charAt(1)` (UTF-16 code units); ported as Unicode
        // scalar (`char`) indexing, the closest faithful analogue without a UTF-16
        // dependency (diverges only for astral-plane single-letter input, vanishingly rare
        // for genus abbreviations — same tradeoff already documented for `Pipeline::run`'s
        // `MAX_LENGTH` guard).
        let chars: Vec<char> = s.chars().collect();
        let is_abbrev = chars.len() == 2 && chars[1] == '.' && chars[0].is_alphabetic();
        if !is_abbrev {
            return Err(ParseError::new(NameType::Other, None, original));
        }
    }
    if HTML_ENTITY_NAMED.is_match(&s) || HTML_ENTITY_NUMERIC.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // NO_NAME markers (text deletion / discard tags). A leading "non " followed by a proper
    // Latin name is a homonym citation, not a deletion marker — leave those to the regular
    // parser path. Only reject "non" when it precedes a single short word or punctuation
    // (the typical checklist-cleanup leftover).
    //
    // Java's `s.toLowerCase()` uses the JVM default locale; Rust's `to_lowercase()` is the
    // full-Unicode default-locale-independent mapping. Every needle searched for below
    // ("tobedeleted", "(delete)", …) is pure ASCII, so the two only-`toLowerCase()`-flavour
    // divergences that exist in principle (Turkish dotless-I, etc.) cannot change whether
    // these ASCII substrings are found — inert for this call site.
    let lower = s.to_lowercase();
    if lower.contains("tobedeleted")
        || lower.contains("(delete)")
        || s.starts_with('@')
        || DELETE_MARKER.is_match(&lower)
        || lower.contains("[delete]")
        || lower.contains("[none]")
    {
        return Err(ParseError::new(NameType::Other, None, original));
    }
    if lower.starts_with("non ") && (!NON_HOMONYM.is_match(&s) || s.contains('=')) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // A name with its author is a name however uncertain its placement, which is a note on it:
    // `Aus bus Jones, 1900 incertae sedis`. Without an author the words stand for the unplaced
    // members of a taxon, see below.
    if let Some((name, note)) = cut_incertae_sedis(&s).filter(|(n, _)| NAME_WITH_AUTHOR.is_match(n))
    {
        ctx.name.add_taxonomic_note(&note);
        s = name.to_string();
        ctx.working = s.clone();
    }

    // A placeholder keyword after a real taxon keeps the taxon: it is the anchor of the
    // placeholder (#185). Only the taxon parses on; Assemble makes the tail its phrase.
    // An authorship placeholder ("Ascidia zara author unknown") is no placeholder taxon, see below.
    let authorship_placeholder =
        super::stripandstash::without_authorship_placeholder(&s).len() != s.len();
    if let Some(caps) = ANCHORED_PLACEHOLDER
        .captures(&s)
        .filter(|caps| !authorship_placeholder && &caps[1] != "Genus")
    {
        ctx.placeholder_tail = Some(caps[2].to_string());
        s = caps[1].to_string();
        ctx.working = s.clone();
    }

    // Placeholder keywords first — some placeholder strings contain "virus" (e.g.
    // "uncultured virus") and the explicit keyword wins over the virus marker. A trailing
    // authorship placeholder ("Ascidia zara author unknown") is no placeholder taxon — StripAndStash
    // removes it later, with a warning.
    let unbracketed = super::stripandstash::without_bracketed_placeholder(&s);
    if (PLACEHOLDER_KEYWORDS.is_match(super::stripandstash::without_authorship_placeholder(
        &unbracketed,
    )) || NN_PLACEHOLDER.is_match(&s)
        || NO_NAME_RECORDED.is_match(&s)
        || PLACEHOLDER_PREFIX.is_match(&s)
        || s.starts_with("[unassigned]")
        || s.eq_ignore_ascii_case("Unaccepted"))
        && !INDET_SPECIES.is_match(&s)
    {
        return Err(ParseError::new(NameType::Placeholder, None, original));
    }
    if DATABASE_IDENTIFIER.is_match(&s) {
        return Err(ParseError::new(NameType::Identifier, None, original));
    }
    if GENUS_WORD_PLACEHOLDER.is_match(&s)
        || NUMBERED_GROUP_PLACEHOLDER.is_match(&s)
        || INDET_MARKER_PLACEHOLDER.is_match(&s)
    {
        return Err(ParseError::new(NameType::Placeholder, None, original));
    }

    // Virus — check before the leading-question-mark placeholder so that "? circular
    // satellites" reads as a virus rather than an unstructured placeholder.
    // Clean ICTV binomials/monomials with a viral genus suffix are let through to parse;
    // legacy vernacular virus names become OTHER + NomCode::Virus.
    apply_virus_gate(&s, ctx, original)?;

    // `unclassified` (61k CLB names: `unclassified Aaadonta constricta`) is a placeholder like
    // `unidentified` — but checked only after the virus gate, so a virus that carries it
    // (`Grapevine red globe virus (unclassified)`) keeps its VIRUS code.
    if UNCLASSIFIED.is_match(&s) {
        return Err(ParseError::new(NameType::Placeholder, None, original));
    }

    if NO_GENUS_WORD.is_match(&s) || SPECIMEN_RECORD.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // A generic organism label instead of a genus — `bacterium Ac10`, `marine actinobacterium F10`,
    // `bacterium enrichment culture clone OB115` (~90k CLB names): the label plus a strain/clone
    // code is an IDENTIFIER; any other label (`endosymbiont of Chlamys farreri`) is OTHER. These
    // used to come back as genus `?` + epithet `bacterium`, or as a SCIENTIFIC genus `marine`.
    if let Some(type_) = classify_organism_label(&s).or_else(|| classify_vernacular_label(&s)) {
        return Err(ParseError::new(type_, None, s));
    }
    // An author's name alone, its particle leading ("van Berg", "del Rosario Author"): no taxon.
    if PARTICLE_LED_AUTHOR.is_match(&s) || FRENCH_ARTICLE_LED.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }
    // A phytoplasma, or a symbiont named after its host ("Persea americana phytoplasma", "'Bois
    // noir' phytoplasma", "Acyrthosiphon kondoi endosymbiont"): the plant or animal named is the
    // host, no anchor — OTHER, as an anchorless label is.
    if is_host_named_label(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }
    // A taxon's environmental samples ("Candidatus Anammoxoglobus environmental samples",
    // "Haptophyta environmental samples"): an informal name anchored on the taxon.
    if let Some(caps) = ENVIRONMENTAL_SAMPLES.captures(&s) {
        if caps.get(1).is_some() {
            ctx.name.candidatus = true;
            ctx.name.code = ctx.name.code.or(Some(NomCode::Bacterial));
        }
        rescue_informal_group(ctx, &caps[2], &caps[3]);
        return Ok(());
    }

    // Monomial-aggregate forms ("Iteaphila-group", "Bartonella group", "Foo-complex"): a single
    // Title-case uninomial + an aggregate marker. The stem is always a clean genus-shaped anchor, so
    // 5.0.0 RESCUES this into an informal name (anchor = the monomial, phrase = the marker) rather than
    // erroring. (Was `Err(INFORMAL)` in 4.2.0.)
    if let Some(caps) = MONOMIAL_AGGREGATE.captures(&s) {
        let marker = caps.get(2).or(caps.get(3)).unwrap().as_str();
        rescue_informal_group(ctx, &caps[1], marker);
        return Ok(());
    }

    // "-lineage" / " lineage" labels. RESCUE to an informal name only when the stem is a clean genus
    // ("Vermistella-lineage"); an OTU-/strain-like code stem ("NC12A-lineage", "he2-lineage") has no
    // real anchor and stays Unparsable(OTHER). (Was `Err(INFORMAL)` for both in 4.2.0.)
    if let Some(caps) = LINEAGE_LABEL.captures(&s) {
        if is_clean_genus_stem(&caps[1]) {
            rescue_informal_group(ctx, &caps[1], &caps[2]);
            return Ok(());
        }
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // Trace-fossil / ichnotaxon labels. RESCUE to an informal name when a clean anchor precedes the marker
    // ("Trilobita-trace fossils"); an anchorless label ("Trace fossils") or one the anchored form
    // can't take apart ("Trace-fossils attributed to") is Unparsable(OTHER).
    if let Some(caps) = TRACE_FOSSIL_LABEL.captures(&s) {
        if let Some(stem) = caps.get(1).filter(|m| is_clean_genus_stem(m.as_str())) {
            rescue_informal_group(ctx, stem.as_str(), &caps[2]);
            return Ok(());
        }
        return Err(ParseError::new(NameType::Other, None, original));
    }
    if TRACE_FOSSIL_WORD.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // Leading "?? …" — a run of two or more question marks is junk, not a missing-genus
    // placeholder (that is a single "?"). Reject before the single-"?" handling below.
    if MULTI_QUESTION_PREFIX.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // Leading "? <epithet>" — placeholder for missing genus. Only fully unparsable when
    // there's nothing else on the line; with authorship/year following, the missing-genus
    // form is reconstructed downstream (see StripAndStash).
    if QUESTION_PREFIX.is_match(&s) && !INDET_SPECIES.is_match(&s) && QUESTION_ONLY.is_match(&s) {
        return Err(ParseError::new(NameType::Placeholder, None, original));
    }

    // Phylogenetic clade label ("Amauropeltoid clade", "Unnamed clade") — an anchorless informal
    // grouping the model can't hang off a single taxon → Unparsable(OTHER). (Was `Err(INFORMAL)` in
    // 4.2.0; 5.0.0 forbids a parsable type in an unparsable result, and these have no clean anchor.)
    if CLADE_KEYWORD.is_match(&s) && !CLADE_AUTHOR.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // A quoted label of Title-case words only ("Lower Heterobranchia", "Sieblosioid Group") is an
    // informal group name with no anchor — the quotes mark it as not-a-name.
    if was_quoted && QUOTED_LABEL.is_match(&s) && !s.starts_with("Candidatus ") {
        return Err(ParseError::new(NameType::Other, None, original));
    }

    // Anchorless, scheme-prefixed machine IDENTIFIERS — BOLD BINs, GTDB/assembly accessions,
    // OTU/ASV/ESV/zOTU/MAG operational units, and standalone culture-collection accessions
    // (DSM 10, ATCC 11775). Not names, but a more specific 5.0.0 classification than the catch-all
    // Other (in 4.2.0 these were all OTHER). Use the normalised (trimmed) form as the name.
    // BOLD BINs and UNITE SH identifiers are case-insensitive, canonical in uppercase (#119).
    if OTU_BOLD.is_match(&s) || OTU_SH.is_match(&s) {
        return Err(ParseError::new(
            NameType::Identifier,
            None,
            canonical_identifier(&s),
        ));
    }
    if OTU_GTDB_UBA.is_match(&s)
        || OTU_MOTU.is_match(&s)
        || CULTURE_ACCESSION_STANDALONE.is_match(&s)
    {
        return Err(ParseError::new(NameType::Identifier, None, s));
    }
    // Non-identifier NO_NAME junk (gen. nov. placeholder, `@…`) stays OTHER.
    if GEN_NOV.is_match(&s)
        // Dead-but-faithful (same shape as the PR2_LIKE note above): the `@`-check in the delete-marker gate above (Preflight.java:212) already returns for any `s.starts_with('@')`, so this second one (Preflight.java:278) can never fire — ported verbatim anyway to stay faithful.
        || s.starts_with('@')
        // Rust-only: a synonym reference alone, `=ixioides?` (#241), names nothing
        || s.starts_with('=')
    {
        return Err(ParseError::new(NameType::Other, None, s));
    }
    // Rust-only: a code of capitals and digits in the genus's place is the label of a clade, no
    // genus: `ANME-1 cluster archaeon GoMg3.2`, `SAR324 cluster bacterium`, `NC10 bacterium`,
    // `UBA4372 sp`. It was title-cased into a genus `Anme-1`. The retroviruses' strains are
    // viruses: `HIV-1 06TG.HT064`, `SIV-1 …`, `HTLV-1 …`.
    if CLADE_CODE_HEAD.is_match(&s) {
        let code = RETROVIRUS_HEAD.is_match(&s).then_some(NomCode::Virus);
        return Err(ParseError::new(NameType::Other, code, s));
    }
    if let Some(caps) = DASH_NUMBER_LABEL.captures(&s) {
        rescue_label(ctx, &caps[1], &caps[2]);
        return Ok(());
    }
    if let Some(caps) = UNDERSCORE_INDET.captures(&s) {
        s = format!("{} {}", &caps[1], &caps[2]);
        ctx.working = s.clone();
    } else if let Some((taxon, phrase)) = read_underscore_label(&s) {
        rescue_label(ctx, taxon, phrase);
        return Ok(());
    }
    // Pure alphanumeric mash with digit (no spaces) and no obvious Latin epithet.
    if !s.contains(' ')
        && PURE_ALPHANUM.is_match(&s)
        && has_digit(&s)
        && !is_plausible_single_word_name(&s)
        && !UNDERSCORE_LABEL.is_match(&s)
    {
        return Err(ParseError::new(NameType::Other, None, s));
    }
    // a hybrid formula stays one, whatever its parents' alternatives: `Anser fabalis/serrirostris x
    // anser`
    if ALTERNATIVES_WITHOUT_GENUS.is_match(&s) && !looks_like_hybrid_formula(&s) {
        return Err(ParseError::new(NameType::Other, None, s));
    }
    match read_alternatives(&s).filter(|_| !looks_like_hybrid_formula(&s)) {
        Some(Alternatives::TwoGenera) => return Err(ParseError::new(NameType::Other, None, s)),
        Some(Alternatives::OneTaxon {
            genus,
            subgenus,
            species,
            qualifier,
            rank,
            phrase,
        }) => {
            rescue_informal_group(ctx, genus, phrase);
            if let Some(qualifier) = qualifier {
                ctx.name
                    .set_epithet_qualifier(NamePart::Specific, &format!("{qualifier}."));
            }
            if let Some(rank) = rank {
                ctx.name.rank = rank;
                // the code a marker tells: `Bacillus thuringiensis serovar aizawai/pacificus`
                ctx.name.code = ctx.name.code.or(rank.is_restricted_to_code());
            }
            ctx.name.infrageneric_epithet = subgenus.map(str::to_string);
            ctx.name.specific_epithet = species.map(str::to_string);
            ctx.name.state = State::Partial;
            ctx.phrase_takes_authorship = true;
            return Ok(());
        }
        None => {}
    }
    if ALTERNATIVE_NAMES.is_match(&s) && !AUTHORSHIP_AFTER_OR.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, s));
    }
    // PR2-style underscored name with hyphenated digit suffix → NO_NAME.
    if PR2_LIKE.is_match(&s) && s.contains('-') && has_digit(&s) {
        return Err(ParseError::new(NameType::Other, None, s));
    }
    // GTDB/SILVA specimen codes ending with "sp" + 8+ digits (e.g. "18JY21-1 sp004344915"). After
    // a genus, its GTDB suffix or not, it is the unnamed species GTDB placed there, an informal
    // name: `Pseudomonas_E sp002874965`, `Acidaminococcus sp000437815`.
    if s.contains(' ') && OTU_SPECIMEN_SUFFIX.is_match(&s) && !GTDB_UNNAMED_SPECIES.is_match(&s) {
        return Err(ParseError::new(NameType::Other, None, s));
    }

    // Hybrid formula — only when the cross sits between two distinct name spans.
    if looks_like_hybrid_formula(&s) {
        return Err(ParseError::new(NameType::Formula, None, original));
    }

    Ok(())
}

/// True if `stem` is a clean genus-shaped anchor for the 5.0.0 informal-group rescue: Title-case
/// (uppercase first) AND all-alphabetic (no digits). Excludes OTU-/strain-like code stems ("NC12A",
/// "he2") that carry no real taxon anchor. (The monomial-aggregate stem is already regex-constrained
/// to this shape; only the looser lineage stem needs the runtime check.)
fn is_clean_genus_stem(stem: &str) -> bool {
    stem.chars().next().is_some_and(char::is_uppercase) && stem.chars().all(char::is_alphabetic)
}

/// Build a complete supraspecific INFORMAL `ParsedName` for a rescued monomial-aggregate /
/// lineage grouping (5.0.0) and flag the pipeline to short-circuit ([`ParseContext::preflight_complete`]).
/// The anchor goes in the `genus` slot (so [`ParsedName::anchor`] is that genus), `rank` is
/// `UNRANKED` (the grouping carries no Linnean rank of its own), and the aggregate word becomes
/// the `phrase`.
fn rescue_informal_group(ctx: &mut ParseContext, taxon: &str, marker: &str) {
    ctx.name.genus = Some(taxon.to_string());
    ctx.name.rank = Rank::Unranked;
    ctx.name.phrase = Some(marker.to_string());
    ctx.name.type_ = NameType::Informal;
    ctx.name.state = State::Complete;
    ctx.preflight_complete = true;
}

/// A taxon with a designation that is not its epithet, as a GTDB name is: the uninomial and the
/// label its phrase, `Apidae-223957883`, `Acrocirridae_gen1` (#209, #210).
fn rescue_label(ctx: &mut ParseContext, taxon: &str, label: &str) {
    ctx.name.uninomial = Some(taxon.to_string());
    ctx.name.rank = Rank::Unranked;
    ctx.name.phrase = Some(label.to_string());
    ctx.name.type_ = NameType::Informal;
    ctx.phrase_takes_authorship = true;
    ctx.preflight_complete = true;
}

/// The undotted initials G. V. of an author, before the surname (group 2) or after it (group 1), or
/// of whoever submitted a sequence in that year: `Dendromus sp. 2 GV-2021`.
static GV_INITIALS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{Lu}\p{Ll}+,\s*)GV\b|\bGV\s+(\p{Lu}\p{Ll}+)|\bGV-20\d\d\b").unwrap()
});

/// A bi- or trinomial ending in a word of [`SOFT_WORD`] with an author behind it, no code or number.
static SOFT_EPITHET_WITH_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}\p{Ll}+\s+(?:\(\p{Lu}\p{Ll}+\)\s+)?(?:\p{Ll}[\p{Ll}\-]+\s+)?(?:vector|prion|particle)\s+(\(?(?:\p{Lu}\.\s?)*\p{Lu}\p{Ll}[\p{L}.,&'\-\s()]*)$",
    )
    .unwrap()
});

/// The first word of a construct, no genus: `Cloning vector`, `Expression vector Pichia`.
static CONSTRUCT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:ing|ion|tle|[ai]ry|ial|virus|viral|gene|dna|cre|yeast|plasmid|plant|phage|cosmid|broad|low|high)$").unwrap()
});

/// See [`SOFT_EPITHET_WITH_AUTHOR`]. The disease in `Bse prion (Bovine spongiform encephalopathy)`
/// is no author.
fn has_authored_soft_epithet(s: &str) -> bool {
    SOFT_EPITHET_WITH_AUTHOR.captures(s).is_some_and(|caps| {
        !CONSTRUCT.is_match(first_word(s))
            && !caps[1]
                .split_whitespace()
                .any(|w| w.starts_with(char::is_lowercase) && w.len() > 4)
    })
}

/// Port of Java `private static void applyVirusGate(String s, ParseContext ctx, String
/// original)`. Bucket A: a clean uni/binomial whose genus/monomial carries a viral rank
/// suffix parses, recording `ctx.viral_shape`. Bucket B: everything else that trips the
/// VIRUS marker is either rescued (zoological author-year override, soft-genus, caller
/// asserted a non-virus code, soft/hard virus-word rescues) or rejected as
/// `OTHER + NomCode::Virus`.
fn apply_virus_gate(s: &str, ctx: &mut ParseContext, original: &str) -> Result<(), ParseError> {
    let clean = CLEAN_BINOMIAL.is_match(s) || CLEAN_MONOMIAL.is_match(s);
    let req = ctx.requested_code;

    // Bucket A: clean uni/binomial whose genus/monomial carries a viral rank suffix.
    if clean && is_viral(first_word(s)) {
        if req.is_none() || req == Some(NomCode::Virus) {
            ctx.viral_shape = true;
        }
        return Ok(()); // parse; a non-virus caller code is kept and wins over inference
    }
    // the initials of an author, "GV Smith" or "Pavlov, GV", are no granulosis virus, as in "Cydia
    // pomonella GV"
    let without_initials = GV_INITIALS.replace_all(s, "$1$2");
    let s = without_initials.as_ref();
    let hard = HARD_VIRUS.is_match(s);
    if PLASMID.is_match(s) && !hard {
        return Err(ParseError::new(NameType::Other, None, original));
    }
    if !VIRUS.is_match(s) {
        return Ok(()); // no viral trigger at all
    }
    // Inline "Genus [(Subgenus)] epithet Author, YYYY" overrides a stray viral token.
    if ZOOLOGICAL_BINOMIAL.is_match(s) {
        return Ok(());
    }
    if req == Some(NomCode::Virus) {
        if clean {
            ctx.viral_shape = true;
            return Ok(());
        }
        return Err(ParseError::new(
            NameType::Other,
            Some(NomCode::Virus),
            original,
        ));
    }
    // Soft virus-word as the leading GENUS with no genuinely viral token present → a real
    // animal genus (e.g. "Prion vittatus", "Prion Lacépède, 1799"), not a virus. Covers both
    // the clean binomial and the authored-monomial forms, which the last-word SOFT_WORD
    // rescue below misses.
    if SOFT_GENUS.is_match(s) && !hard {
        return Ok(());
    }
    // and so is one as the epithet of a species with its author: "Ceylonesmus vector Chamberlin"
    if !hard && has_authored_soft_epithet(s) {
        return Ok(());
    }
    // A soft word with an author and a year, in the name or given apart, is an epithet the inline
    // zoological override misses, in a trinomial or before a bracketed author: `Desmoxytes vector
    // (Chamberlin, 1941)`, `Neoaemula vector vector Mackinnon, Hiller, Long & Marshall, 2008`
    // (#124).
    let dated = DATED_AUTHOR.is_match(s)
        || ctx
            .authorship_input
            .as_deref()
            .is_some_and(|a| DATED_AUTHOR.is_match(a));
    if !hard && dated {
        return Ok(());
    }
    if clean && req.is_some() {
        return Ok(()); // caller asserts a non-virus code for a clean binomial
    }
    if clean && SOFT_WORD.is_match(last_word(s)) {
        return Ok(()); // bucket B soft
    }
    if clean && is_eater_epithet(last_word(s)) {
        return Ok(());
    }
    if clean && HARD_WORD.is_match(last_word(s)) {
        if let Some(auth) = ctx.authorship_input.as_deref() {
            if AUTH_ZOO.is_match(java_trim(auth)) {
                return Ok(()); // bucket B hard, rescued by a separately supplied zoological author+year
            }
        }
    }
    let virus = hard || !GENETIC_ELEMENT.is_match(s);
    Err(ParseError::new(
        NameType::Other,
        virus.then_some(NomCode::Virus),
        original,
    ))
}

/// A compound epithet in "-phages", an "eater" of something: `Cuthona poritophages`, `Diplogaster
/// coprophages`, `Alopus coccophages` (#239). A phage is named in the singular (`Synechococcus
/// cyanophage`, `Archips abiephage` aside) or with a strain after it, and the plural of a viral
/// word is no epithet (`bacteriophages`, `cyanophages`).
fn is_eater_epithet(word: &str) -> bool {
    static EATER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Ll}{2,}phages$").unwrap());
    static VIRAL_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:bacterio|mycobacterio|cyano|coli|viro|pro|actino|myco)phages$").unwrap()
    });
    EATER.is_match(word) && !VIRAL_PREFIX.is_match(word)
}

fn first_word(s: &str) -> &str {
    match s.find(' ') {
        Some(idx) => &s[..idx],
        None => s,
    }
}

fn last_word(s: &str) -> &str {
    match s.rfind(' ') {
        Some(idx) => &s[idx + 1..],
        None => s,
    }
}

/// Port of Java `private static boolean looksLikeHybridFormula(String s)`. A hybrid formula
/// has the cross between two NAME spans where the left side contains a *binomial* (Genus +
/// epithet) or an authored monomial. A single "× epithet" (notho marker) on either side does
/// NOT count.
///
/// Java indexes UTF-16 code units (`s.charAt(i)`, `s.substring(..)`); ported here over
/// `char_indices()` (byte offset, Unicode scalar value) pairs — `i` becomes a char-position
/// index into that Vec, and the paired byte offsets are used for the actual `&str` slicing,
/// so multi-byte UTF-8 sequences are never bisected (Rust `char`s need no surrogate-pair
/// handling at all, unlike Java `char`).
fn looks_like_hybrid_formula(s: &str) -> bool {
    let cs: Vec<(usize, char)> = s.char_indices().collect();
    let n = cs.len();
    let quoted = quoted_spans(&cs);
    for i in 0..n {
        // a cross inside a quoted cultivar epithet is part of the epithet:
        // `Sus domesticus 'Landrace x Large White'` (#259)
        if quoted.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let c = cs[i].1;
        let cross = c == '×';
        let ascii_x = !cross
            && (c == 'x' || c == 'X')
            && i > 0
            && i + 1 < n
            && cs[i - 1].1 == ' '
            && cs[i + 1].1 == ' ';
        let plus = !cross
            && !ascii_x
            && c == '+'
            && i > 0
            && i + 1 < n
            && cs[i - 1].1 == ' '
            && cs[i + 1].1 == ' ';
        if !cross && !ascii_x && !plus {
            continue;
        }
        if i == 0 || cs[i - 1].1 != ' ' {
            continue;
        }
        if ascii_x && is_initial_x(s, cs[i].0) {
            continue;
        }
        // Right of cross must be whitespace-separated; otherwise ×x is a notho marker
        // glued to an epithet (e.g. "var. ×alpina").
        if i + 1 >= n || cs[i + 1].1 != ' ' {
            continue;
        }
        let left = java_trim(&s[..cs[i].0]);
        let right = java_trim(&s[cs[i + 1].0..]);
        // Between a rank marker and its epithet the cross marks a nothotaxon, with the space or
        // without (ICN Rec. H.3A.1): "Mentha × piperita var. × citrata"
        if right.starts_with(char::is_lowercase)
            && crate::pipeline::rank_markers::match_infraspecific_allow_notho(
                last_word(left).trim_end_matches('.'),
            )
            .is_some()
        {
            continue;
        }
        // Accept "?" as a valid right side (the second taxon is unspecified).
        let right_ok = contains_latin_word(right) || right.starts_with('?');
        if !right_ok {
            continue;
        }
        // A genus with only its subgenus or a qualifier before the cross is no binomial: the cross
        // marks a named nothospecies ("Daphnia (Daphnia) x krausi Flossner 1993", "Aesculus cf. ×
        // hybrida").
        let genus_only = GENUS_WITH_SUBGENUS_OR_QUALIFIER.is_match(left)
            && right.chars().next().is_some_and(char::is_lowercase);
        if (count_latin_words(left) >= 2 && !genus_only) || has_author_abbrev(left) {
            return true;
        }
        // Graft-chimera formula: single genus on each side (e.g. "Crataegus + Mespilus").
        // Java re-trims `right.trim()` a second time here even though `right` is already
        // trimmed above; idempotent, so `right` is used directly. Rust-only, a cross alike: a genus
        // crossed with a capitalised name is an intergeneric hybrid formula, "Crataegus × Mespilus"
        // or "Crataegus × Mespilus germanica" was the uninomial Crataegus by the author "Mespilus".
        // An author after the cross is none: "Aloe x L.C. Leach", "Dasytes x Waltl, 1835".
        if (plus || (NAME_AFTER_CROSS.is_match(right) && !AUTHOR_AFTER_CROSS.is_match(right)))
            && count_latin_words(left) == 1
            && !left.is_empty()
            && left.chars().next().is_some_and(|c| c.is_uppercase())
            && !right.is_empty()
            && right.chars().next().is_some_and(|c| c.is_uppercase())
        {
            return true;
        }
    }
    false
}

/// The char-position ranges of the quoted spans in `cs`, as a cultivar epithet is quoted: a quote
/// after a space (or at the start) opens, before a letter or digit, and the same quote closes before
/// a space, the end or a punctuation mark. An apostrophe between letters neither opens nor closes
/// one (`d'Orbigny`, `'Gill's Gem'`), and an unclosed quote marks no span.
fn quoted_spans(cs: &[(usize, char)]) -> Vec<std::ops::Range<usize>> {
    let is_quote = |c: char| c == '\'' || c == '"';
    let mut spans = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let q = cs[i].1;
        let opens = is_quote(q)
            && (i == 0 || cs[i - 1].1.is_whitespace())
            && cs.get(i + 1).is_some_and(|&(_, c)| c.is_alphanumeric());
        if opens {
            let close = (i + 2..cs.len()).find(|&j| {
                cs[j].1 == q
                    && !cs[j - 1].1.is_whitespace()
                    && cs.get(j + 1).is_none_or(|&(_, c)| !c.is_alphanumeric())
            });
            if let Some(j) = close {
                spans.push(i..j + 1);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    spans
}

/// A name after a cross, as opposed to an author or a cultivar: a plain capitalised Latin word
/// first ("Mespilus germanica", not "L.C. Leach", "Waltl, 1835" or "Alladin's").
static NAME_AFTER_CROSS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}+(?:(?-u:\s)|$)").unwrap());
/// An author after a cross all the same: an `&` or a year in it.
static AUTHOR_AFTER_CROSS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&|\b(?:1[5-9]|20)(?-u:\d\d)\b").unwrap());

/// A genus with nothing but a bracketed subgenus or a cf./aff. qualifier after it.
static GENUS_WITH_SUBGENUS_OR_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}\p{Ll}+(?:\s+\(\p{Lu}\p{Ll}+\))?(?:\s+(?:cf|aff)\.?)?$").unwrap()
});

fn count_latin_words(s: &str) -> usize {
    LATIN_WORD.find_iter(s).count()
}

fn contains_latin_word(s: &str) -> bool {
    LATIN_WORD_MIN2.is_match(s)
}

fn has_author_abbrev(s: &str) -> bool {
    AUTHOR_ABBREV.is_match(s)
}

/// java.lang.Character.isLetter — see `token.rs`'s `is_letter` for the same approximation
/// (`is_alphabetic`, slightly broader than Java's L*-only category) used throughout this
/// port; kept as a separate private fn here since `token.rs`'s is module-private.
fn count_letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphabetic()).count()
}

/// java.lang.Character.isDigit — see `token.rs`'s `is_digit` for the same ASCII-only
/// approximation used throughout this port (non-ASCII decimal digits are rare in names).
fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

/// Conservative check: a single-token name with at least one digit is plausibly NOT
/// scientific.
fn is_plausible_single_word_name(s: &str) -> bool {
    !has_digit(s)
}

/// The trimmed content of `"two or more words"` — one pair of double quotes wrapping the whole
/// input, with an inner space and no further double quote — or `None`.
fn unwrap_quoted_phrase(s: &str) -> Option<&str> {
    let inner = java_trim(s.strip_prefix('"')?.strip_suffix('"')?);
    (inner.contains(' ') && !inner.contains('"')).then_some(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a fresh `ParseContext` the way `Pipeline::run` would just before calling
    /// `Preflight.run`, and calls it — per the brief, unit-testing Preflight directly
    /// rather than through the (still-skeletal) full pipeline.
    fn check(input: &str) -> Result<(), ParseError> {
        let mut ctx = ParseContext::new(input.to_string(), None, None, None);
        run(input, &mut ctx)
    }

    /// Run preflight and return the ctx, asserting it RESCUED the input into a complete informal
    /// name (5.0.0) rather than erroring — for inspecting the rescued `ctx.name`.
    fn rescued(input: &str) -> ParseContext {
        let mut ctx = ParseContext::new(input.to_string(), None, None, None);
        run(input, &mut ctx).unwrap_or_else(|e| panic!("`{input}` should be rescued, got {e:?}"));
        assert!(
            ctx.preflight_complete,
            "`{input}` should set preflight_complete"
        );
        ctx
    }

    // ---------- category: virus ----------

    #[test]
    fn virus_vernacular_name_is_rejected_other_virus() {
        let err = check("Tobacco mosaic virus").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, Some(NomCode::Virus));
    }

    #[test]
    fn soft_genus_prion_is_rescued_and_parses() {
        // Prion (petrels) is a real animal genus; the soft word "prion" alone (no HARD_VIRUS
        // token also present) must not trip the virus gate. Java `virusFalsePositiveAnimals()`.
        assert!(check("Prion vittatus").is_ok());
    }

    #[test]
    fn zoological_binomial_with_author_year_overrides_stray_viral_token() {
        // Documented motivating example for ZOOLOGICAL_BINOMIAL (Java commit db606be): a real
        // species whose epithet is a VIRUS-triggering word ("vector") is rescued by an inline
        // "Genus species Author, YYYY" citation.
        assert!(check("Ceylonesmus vector Chamberlin, 1941").is_ok());
    }

    #[test]
    fn clean_ictv_binomial_parses_with_viral_shape_flag_set() {
        // Bucket A: a clean binomial whose genus carries an ICTV viral suffix parses, and
        // Preflight records viral_shape for a later Assemble stage to turn into NomCode::Virus.
        let mut ctx = ParseContext::new("Lausannevirus francensis".to_string(), None, None, None);
        assert!(run("Lausannevirus francensis", &mut ctx).is_ok());
        assert!(ctx.viral_shape);
    }

    // ---------- category: hybrid formula ----------

    #[test]
    fn cross_between_two_binomials_is_a_hybrid_formula() {
        let err = check("Homo sapiens x Homo neanderthalensis").unwrap_err();
        assert_eq!(err.type_, NameType::Formula);
        assert_eq!(err.code, None);
    }

    #[test]
    fn graft_chimera_plus_formula_is_rejected() {
        let err = check("Crataegus + Mespilus").unwrap_err();
        assert_eq!(err.type_, NameType::Formula);
    }

    // ---------- category: OTU / specimen code ----------

    #[test]
    fn bold_code_is_classified_identifier() {
        // 5.0.0: a BOLD BIN is an anchorless machine identifier -> NameType::Identifier (was OTHER).
        let err = check("BOLD:ACW2100").unwrap_err();
        assert_eq!(err.type_, NameType::Identifier);
        assert_eq!(err.code, None);
    }

    #[test]
    fn lowercase_bold_code_is_uppercased() {
        // #119: BOLD BINs are case-insensitive, normalised like SH codes.
        let err = check("bold:aax3687").unwrap_err();
        assert_eq!(err.type_, NameType::Identifier);
        assert_eq!(err.name, "BOLD:AAX3687");
    }

    #[test]
    fn bold_code_separator_is_a_colon() {
        for s in ["BOLD_AAX3687", "bold-aax3687", "BOLD:AAX3687"] {
            assert_eq!(check(s).unwrap_err().name, "BOLD:AAX3687", "{s}");
        }
        assert_eq!(canonical_identifier("sh205817.07fu"), "SH205817.07FU");
    }

    #[test]
    fn sh_code_is_classified_identifier_with_uppercased_name() {
        // 5.0.0: a UNITE species hypothesis -> Identifier (was OTHER); still uppercased canonical.
        let err = check("sh460441.07fu").unwrap_err();
        assert_eq!(err.type_, NameType::Identifier);
        assert_eq!(err.name, "SH460441.07FU");
    }

    #[test]
    fn otu_asv_mag_operational_units_are_classified_identifier() {
        // 5.0.0: further anchorless MOTU schemes -> Identifier (plain OTHER/unclassified in 4.2.0).
        for s in ["OTU-17", "OTU 34", "ASV_103", "zOTU44", "MAG-24"] {
            let err = check(s).unwrap_err();
            assert_eq!(
                err.type_,
                NameType::Identifier,
                "{s} should be an IDENTIFIER"
            );
        }
    }

    #[test]
    fn standalone_culture_collection_accession_is_classified_identifier() {
        // 5.0.0: a bare culture-collection accession (curated acronym + body) -> Identifier.
        for s in [
            "DSM 10",
            "ATCC 11775",
            "ATCC BAA-123",
            "CBS 123.89",
            "LMG 6923T",
            "ATCC-11775",
        ] {
            let err = check(s).unwrap_err();
            assert_eq!(
                err.type_,
                NameType::Identifier,
                "{s} should be an IDENTIFIER"
            );
        }
    }

    #[test]
    fn a_genus_starting_with_an_identifier_prefix_is_not_an_identifier() {
        // "Uba fallai" is a real beetle genus, NOT the UBA scheme — the whole-string + trailing-digit
        // guard (and the space) let it through to the parser instead of matching OTU_GTDB_UBA.
        assert!(check("Uba fallai Fletcher, 1938").is_ok());
    }

    #[test]
    fn trailing_bold_code_in_multiword_input_passes_on_to_the_parser() {
        // #101: StripAndStash makes the code the phrase of the taxon before it
        assert!(check("Festuca sp. BOLD:ACW2100").is_ok());
        assert!(check("Russula sp. SH1957732.10FU").is_ok());
    }

    // ---------- category: informal (5.0.0 — anchored groupings RESCUED, anchorless → OTHER) --------

    #[test]
    fn monomial_group_aggregate_rescued_to_informal() {
        // The stem is always a clean genus-shaped anchor → always rescued.
        let ctx = rescued("Iteaphila-group");
        assert_eq!(ctx.name.type_, NameType::Informal);
        assert_eq!(ctx.name.genus.as_deref(), Some("Iteaphila"));
        assert_eq!(ctx.name.phrase.as_deref(), Some("group"));
        assert_eq!(ctx.name.rank, Rank::Unranked);
        assert!(ctx.name.specific_epithet.is_none());
        // spaced + "complex" variants likewise
        assert_eq!(
            rescued("Bartonella group").name.genus.as_deref(),
            Some("Bartonella")
        );
        assert_eq!(
            rescued("Foo-complex").name.phrase.as_deref(),
            Some("complex")
        );
    }

    #[test]
    fn lineage_with_clean_genus_stem_rescued_to_informal() {
        let ctx = rescued("Vermistella-lineage");
        assert_eq!(ctx.name.type_, NameType::Informal);
        assert_eq!(ctx.name.genus.as_deref(), Some("Vermistella"));
        assert_eq!(ctx.name.phrase.as_deref(), Some("lineage"));
    }

    #[test]
    fn trace_fossil_label_with_clean_stem_rescued_to_informal() {
        let n = rescued("Echinoid trace fossils (ichnotaxa)").name;
        assert_eq!(n.genus.as_deref(), Some("Echinoid"));
        assert_eq!(n.phrase.as_deref(), Some("trace fossils (ichnotaxa)"));
        assert_eq!(n.type_, NameType::Informal);
        let n = rescued("Trilobita-trace fossils").name;
        assert_eq!(n.genus.as_deref(), Some("Trilobita"));
        assert_eq!(n.phrase.as_deref(), Some("trace fossils"));
    }

    #[test]
    fn trace_fossil_label_without_stem_is_unparsable_other() {
        for label in [
            "Trace fossils",
            "Trace-fossils",
            "Trace-fossils attributed to",
            "ichnotaxa",
        ] {
            assert_eq!(check(label).unwrap_err().type_, NameType::Other, "{label}");
        }
        assert!(check("Ichnospongia").is_ok());
        assert!(check("Ichnoceros robustus").is_ok());
    }

    #[test]
    fn lineage_with_code_stem_is_unparsable_other() {
        // OTU-/strain-like code stems have no real anchor → Unparsable(OTHER), not rescued.
        assert_eq!(check("NC12A-lineage").unwrap_err().type_, NameType::Other);
        assert_eq!(check("he2-lineage").unwrap_err().type_, NameType::Other);
    }

    #[test]
    fn clade_keyword_is_unparsable_other() {
        // Clade labels are anchorless phylogenetic groupings → OTHER (5.0.0; was INFORMAL).
        assert_eq!(
            check("Amauropeltoid clade").unwrap_err().type_,
            NameType::Other
        );
        assert_eq!(check("Unnamed clade").unwrap_err().type_, NameType::Other);
    }

    // ---------- category: other (junk / non-names) ----------

    #[test]
    fn double_question_mark_prefix_is_other_not_informal() {
        let err = check("?? not a name").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn bare_gen_nov_is_placeholder() {
        let err = check("Gen.nov.").unwrap_err();
        assert_eq!(err.type_, NameType::Placeholder);
    }

    #[test]
    fn delete_marker_is_other() {
        let err = check("Scelotes tobedeleted , 1999").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn html_named_entity_only_is_other() {
        let err = check("&amp;").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn single_bare_letter_is_other() {
        let err = check("X").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn single_letter_abbreviation_with_dot_is_not_rejected_by_the_letter_count_guard() {
        // "B." is an abbreviated genus stand-in, not a bare letter -- Preflight's own
        // letter-count guard must let it through (downstream stages are responsible for
        // actually expanding/handling it).
        assert!(check("B.").is_ok());
    }

    #[test]
    fn empty_input_is_other() {
        let err = check("").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    // ---------- category: placeholder ----------

    #[test]
    fn fully_quoted_multi_word_label_is_unparsable_other() {
        assert_eq!(
            check("\"Lower Heterobranchia\"").unwrap_err().type_,
            NameType::Other
        );
        assert_eq!(
            check("\"Sieblosioid Group\"").unwrap_err().type_,
            NameType::Other
        );
        assert!(check("\"Prosthete\"").is_ok());
        assert!(check("\"Candidatus Riegeria\"").is_ok());
        assert!(check("\"Aus\" bus").is_ok());
    }

    #[test]
    fn fully_quoted_name_is_unwrapped() {
        let input = "\"Accipiter bicolor (Vieillot, 1817)\"";
        let mut ctx = ParseContext::new(input.to_string(), None, None, None);
        assert!(run(input, &mut ctx).is_ok());
        assert_eq!(ctx.working, "Accipiter bicolor (Vieillot, 1817)");
    }

    #[test]
    fn incertae_sedis_is_placeholder() {
        let err = check("incertae sedis").unwrap_err();
        assert_eq!(err.type_, NameType::Placeholder);
    }

    #[test]
    fn nn_placeholder_is_placeholder() {
        let err = check("N.N.").unwrap_err();
        assert_eq!(err.type_, NameType::Placeholder);
    }

    #[test]
    fn single_question_mark_alone_is_placeholder() {
        let err = check("? unclassed").unwrap_err();
        assert_eq!(err.type_, NameType::Placeholder);
    }

    // ---------- category: scientific (Ok) ----------

    #[test]
    fn clean_binomial_parses() {
        assert!(check("Abies alba").is_ok());
    }

    // ---------- additional edge cases surfaced during the port ----------

    #[test]
    fn hard_virus_word_is_rescued_by_separately_supplied_zoological_authorship() {
        // Bucket B hard rescue (`apply_virus_gate`'s `clean && HARD_WORD.is_match(last_word)`
        // branch): "virus" IS a HARD_WORD (unlike the previous version of this test, which
        // used "vector" — a SOFT_WORD only, rescued several branches earlier and so never
        // actually reaching this one). "Exochus virus" is a clean binomial with no inline
        // author+year, but a separately supplied authorship string that itself looks like a
        // zoological author+year citation rescues it. Mirrors Java's
        // `virusFalsePositiveAnimals` two-argument `assertName` calls.
        let mut ctx = ParseContext::new(
            "Exochus virus".to_string(),
            Some("Gauld & Sithole, 2002".to_string()),
            None,
            None,
        );
        assert!(run("Exochus virus", &mut ctx).is_ok());

        // Proof the rescue above is load-bearing rather than the input already passing at an
        // earlier branch: the identical clean-binomial-with-HARD_WORD input, minus the
        // rescuing authorship, must be rejected as OTHER + Virus.
        let mut ctx_no_auth = ParseContext::new("Exochus virus".to_string(), None, None, None);
        let err = run("Exochus virus", &mut ctx_no_auth).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, Some(NomCode::Virus));
    }

    #[test]
    fn clean_binomial_with_hard_virus_word_and_requested_non_virus_code_parses() {
        // `apply_virus_gate`'s `clean && req.is_some()` branch: the caller asserting ANY
        // non-virus code for a clean binomial is, by itself, enough to let a HARD_WORD-ending
        // epithet through — no authorship rescue needed at all. Same "Exochus virus" input as
        // the rule-H test above, this time with no authorship but an explicit requested code.
        let mut ctx = ParseContext::new(
            "Exochus virus".to_string(),
            None,
            None,
            Some(NomCode::Zoological),
        );
        assert!(run("Exochus virus", &mut ctx).is_ok());
    }

    #[test]
    fn requested_virus_code_sets_viral_shape_for_clean_input_and_rejects_non_clean_input() {
        // `apply_virus_gate`'s `req == Some(NomCode::Virus)` branch, both arms. (a) A clean
        // uni/binomial parses and records `viral_shape` for Assemble to turn into
        // `NomCode::Virus` later. (b) Non-clean (three-word vernacular) input is rejected as
        // OTHER + Virus regardless — the requested code cannot rescue a shape that was never
        // even a plausible uni/binomial.
        let mut ctx = ParseContext::new(
            "Exochus virus".to_string(),
            None,
            None,
            Some(NomCode::Virus),
        );
        assert!(run("Exochus virus", &mut ctx).is_ok());
        assert!(ctx.viral_shape);

        let mut ctx2 = ParseContext::new(
            "Tobacco mosaic virus".to_string(),
            None,
            None,
            Some(NomCode::Virus),
        );
        let err = run("Tobacco mosaic virus", &mut ctx2).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, Some(NomCode::Virus));
    }

    #[test]
    fn gca_code_is_classified_identifier() {
        // Java test data only exercises the "UBA" alternative of OTU_GTDB_UBA directly;
        // this covers the untested "GCA" alternative in the same alternation. 5.0.0: Identifier.
        let err = check("GCA_000123").unwrap_err();
        assert_eq!(err.type_, NameType::Identifier);
    }

    #[test]
    fn non_prefix_followed_by_a_proper_latin_name_is_not_rejected() {
        // A leading "non " followed by what looks like a genuine homonym-citation author
        // name (NON_HOMONYM matches, no "=") must NOT be treated as a deletion marker.
        assert!(check("non Linnaeus").is_ok());
    }

    #[test]
    fn non_prefix_with_equals_sign_is_still_rejected() {
        // Even when NON_HOMONYM would otherwise match, an embedded "=" (a synonymy marker
        // in the typical checklist-cleanup leftover) still forces rejection.
        let err = check("non Linnaeus = Smith").unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn question_prefixed_epithet_with_trailing_authorship_is_not_preflight_rejected() {
        // QUESTION_ONLY only fires when there's nothing else on the line; with an author
        // citation following, the missing-genus placeholder is reconstructed downstream, so
        // Preflight itself must let it through.
        assert!(check("? gryphoidis Bourguignat 1870").is_ok());
    }

    #[test]
    fn virus_gate_classifies_adversarial_input_without_hanging() {
        // Java's `virusGateNoCatastrophicBacktracking` guards ZOOLOGICAL_BINOMIAL's
        // possessive-quantifier ReDoS hardening against a backtracking engine. The `regex`
        // crate has no backtracking at all (linear-time automaton), so this can't
        // pathologically hang here the way an unguarded Java `Matcher.find()` could — this
        // test documents that guarantee rather than defending against real risk.
        let adversarial = format!("Rnavirus bus {}", "Aa.-".repeat(30));
        let start = std::time::Instant::now();
        let _ = check(&adversarial);
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
    }
}
