// SPDX-License-Identifier: Apache-2.0

//! Port of Java `org.gbif.nameparser.util.NameFormatter` — renders a [`ParsedName`] back
//! into a formatted scientific-name string.
//!
//! The Java class exposes a family of convenience methods (`canonical`,
//! `canonicalWithoutAuthorship`, `canonicalMinimal`, `canonicalComplete`,
//! `canonicalCompleteHtml`, `authorshipComplete`, `authorString`) that all delegate to one
//! private `buildName(ParsedName, 16 booleans)`. This port keeps that exact shape: the 16
//! positional booleans become a named [`Flags`] struct (safer to read than 16 positional
//! `bool`s while preserving the same semantics), each public method fills the same flag
//! values Java passes, and [`build_name`] mirrors the Java control flow statement for
//! statement. The public entry points hang off [`ParsedName`] as methods so bindings can
//! call e.g. `pn.canonical_name()`.
//!
//! Cross-validated byte-for-byte against Java `NameFormatter` over the full corpus by
//! `tests/format_golden.rs` (the Java oracle emits the same five renderings per name).

use std::sync::LazyLock;

use crate::rx::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::model::enums::{NamePart, NomCode, Rank};
use crate::model::name::{Authorship, CombinedAuthorship, ParsedName};
use crate::unicode::java_trim;

const HYBRID_MARKER: char = '×';
/// Java `NameFormatter.GRAFT_MARKER`: the plus sign before the genus of a graft-chimaera.
const GRAFT_MARKER: char = '+';
const NOTHO_PREFIX: &str = "notho";
const ET_AL: &str = "et al.";
const ITALICS_OPEN: &str = "<i>";
const ITALICS_CLOSE: &str = "</i>";

/// Java `NameFormatter.AL` = `^al\.?$`, tested with `Matcher.find()`. Detects a trailing
/// "al"/"al." author so `X, al.` renders with " et al." rather than " & al.". The `^…$`
/// anchors make find() a whole-string test for every real author token; the one Java/Rust
/// `$` difference (Java `$` also matches just before a trailing `\n`, Rust `$` = `\z` does
/// not) is unreachable — author tokens never carry a trailing line terminator.
static AL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^al\.?$").unwrap());

/// Java `NameFormatter.PHRASE_SPECIES_MARKER` = `^(?:species|spec|sp)\b.*`
/// (CASE_INSENSITIVE, tested with `Matcher.matches()`). Java's `\b` here is ASCII (no
/// UNICODE_CHARACTER_CLASS flag on this pattern), so it is pinned to `(?-u:\b)`. Detects a
/// phrase that already spells out the species marker as its leading word ("species 1"), so
/// the formatter must not also synthesise an "sp." marker. Extended beyond Java with the
/// underscore-glued designations (`n_sp_NIWA_SO254`, `sp_JAVA`, `spec_2`, `n_gen n_sp_…`): `\b` sees no
/// boundary between `sp` and `_`, which rendered "Aulocalyx sp. n_sp_NIWA_SO254". And with the
/// open-nomenclature qualifiers that stand for the species marker in a phrase (`cf.`, `aff.`,
/// `nr.`, `near`: "Formicidae cf.", "Acroceridae aff. Terphis sp. SLW-2002"), which rendered
/// "Formicidae sp. cf.". And with the generic organism labels that open the phrase of an unnamed
/// species (`Wolbachia endosymbiont of Leptogenys gracilis`, `Acidimicrobiales bacterium JGI
/// 01_E13`), which rendered "Wolbachia sp. endosymbiont of …". And with the new-species markers
/// `n. sp.` and `nsp` (#139), the unnamed genus of `Carabidae gen. sp.` (#174), and the aggregate
/// marker of `Acalitus agg. brevitarsus/phyllereus`, which rendered "Acalitus agg. agg. …", and a
/// marker glued to its number, `Dynestinae sp2` (#242), and the dotless `n sp` (#246).
static PHRASE_SPECIES_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:spp?|spec)\d|(?:species|spec|spp|sp|nsp|agg|n\.?(?-u:\s*)sp\d*|cf|aff|nr|near|[a-z]*(?:bacteri(?:um|a)|archae(?:on|a|ote)|symbionts?))(?-u:\b)|(?:n_)?sp(?:ec)?_|n_gen(?-u:\b)|gen(?:\.|(?-u:\s))).*$",
    )
    .unwrap()
});

/// Java's inline author-tail pattern `(?U)[\p{Lu}](?:\.[\p{Lu}])*\..+`, tested with
/// `String.matches()` (full match → anchored `^…$` here). Recognises an author-shaped tail
/// after a phrase's parenthesised collector reference (e.g. "…(D.Murfet 3190) R.J.Bates"),
/// which canonical rendering drops. `\p{Lu}` is Unicode by default in the Rust `regex`
/// crate, matching Java's `(?U)` flag. The `.`/`$` line-terminator set differs subtly from
/// Java's (Rust `.` excludes only `\n`; Java's also excludes `\r`/U+0085/U+2028/U+2029), but
/// the tail is `java_trim`'d and realistic author tails contain no embedded line terminators,
/// so it is not observable. The sibling `PHRASE_SPECIES_MARKER` shares this caveat.
static PHRASE_AUTHOR_TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{Lu}](?:\.[\p{Lu}])*\..+$").unwrap());

/// The 16 boolean knobs of Java `NameFormatter.buildName`, one named field per positional
/// argument (declaration order matches Java's parameter order). See the Java Javadoc for
/// each flag's meaning; the field docs below repeat the load-bearing ones.
struct Flags {
    /// include the hybrid marker (×) with the name if existing
    hybrid_marker: bool,
    /// include the infraspecific or infrageneric rank marker with the name if existing
    rank_marker: bool,
    /// include the name's authorship (author team and year)
    authorship: bool,
    /// show the genus for infrageneric names
    genus_for_infrageneric: bool,
    /// include the infrageneric name in brackets for species or infraspecies
    infrageneric: bool,
    /// decompose unicode ligatures into their ascii ones, e.g. æ becomes ae
    decomposition: bool,
    /// transform unicode letters into their ascii ones, e.g. ø becomes o and ü u
    ascii_only: bool,
    /// include the epithet qualifiers
    show_qualifier: bool,
    /// include the rank marker for incomplete determinations, e.g. Puma spec.
    show_indet: bool,
    /// include nomenclatural notes
    nom_note: bool,
    /// include the sensu/sec taxonomic note
    show_sensu: bool,
    /// include the cultivar epithet
    show_cultivar: bool,
    /// include the phrase name
    show_phrase: bool,
    /// include the strain (a non-phrase `phrase` value)
    show_strain: bool,
    /// render the genus author of an infrageneric name and the species author of a
    /// below-species name
    show_extra_authorship: bool,
    /// add html `<i>` markup around the italicised parts
    html: bool,
}

impl ParsedName {
    /// Java `NameFormatter.canonical(ParsedName)`. A full scientific name with authorship in
    /// its canonical form. Autonym authorship is placed per the nomenclatural code (after the
    /// species epithet for botany, at the very end for zoology); subspecies use the `subsp.`
    /// rank marker unless the name is zoological.
    pub fn canonical_name(&self) -> Option<String> {
        build_name(
            self,
            &Flags {
                hybrid_marker: true,
                rank_marker: true,
                authorship: true,
                genus_for_infrageneric: true,
                infrageneric: false,
                decomposition: false,
                ascii_only: false,
                show_qualifier: true,
                show_indet: true,
                nom_note: false,
                show_sensu: false,
                show_cultivar: true,
                show_phrase: true,
                show_strain: true,
                show_extra_authorship: false,
                html: false,
            },
        )
    }

    /// Java `NameFormatter.canonicalWithoutAuthorship(ParsedName)`. As [`Self::canonical_name`]
    /// but omitting any authorship.
    pub fn canonical_name_without_authorship(&self) -> Option<String> {
        build_name(
            self,
            &Flags {
                hybrid_marker: true,
                rank_marker: true,
                authorship: false,
                genus_for_infrageneric: true,
                infrageneric: false,
                decomposition: false,
                ascii_only: false,
                show_qualifier: true,
                show_indet: true,
                nom_note: false,
                show_sensu: false,
                show_cultivar: true,
                show_phrase: true,
                show_strain: true,
                show_extra_authorship: false,
                html: false,
            },
        )
    }

    /// Java `NameFormatter.canonicalMinimal(ParsedName)`. Just the three main name parts
    /// (genus, species, infraspecific) — no rank or hybrid markers, no authorship, cultivar
    /// or strain. Infrageneric names are shown without a leading genus. Unicode characters
    /// are folded to their ascii equivalents.
    pub fn canonical_name_minimal(&self) -> Option<String> {
        build_name(
            self,
            &Flags {
                hybrid_marker: false,
                rank_marker: false,
                authorship: false,
                genus_for_infrageneric: false,
                infrageneric: false,
                decomposition: true,
                ascii_only: true,
                show_qualifier: false,
                show_indet: false,
                nom_note: false,
                show_sensu: false,
                show_cultivar: false,
                show_phrase: false,
                show_strain: false,
                show_extra_authorship: false,
                html: false,
            },
        )
    }

    /// Java `NameFormatter.canonicalComplete(ParsedName)`. A full name with all details,
    /// including non-code-compliant informal remarks (subgenus in brackets, strain, sensu,
    /// nom. note, extra authorship). Unicode ligatures are decomposed.
    pub fn canonical_name_complete(&self) -> Option<String> {
        build_name(self, &complete_flags(false))
    }

    /// Java `NameFormatter.canonicalCompleteHtml(ParsedName)`. As
    /// [`Self::canonical_name_complete`] but with `<i>…</i>` markup around the italicised
    /// name parts.
    pub fn canonical_name_complete_html(&self) -> Option<String> {
        build_name(self, &complete_flags(true))
    }

    /// Java `NameFormatter.authorshipComplete(ParsedName)`. The full concatenated authorship
    /// (basionym in brackets, combination, sanctioning author, years) using the name's own
    /// nomenclatural code, or `None` when the name carries no authorship.
    pub fn authorship_complete(&self) -> Option<String> {
        let mut sb = String::new();
        append_authorship_parts(
            &mut sb,
            &self.basionym_authorship,
            &self.combination_authorship,
            true,
            self.code,
        );
        if sb.is_empty() {
            None
        } else {
            Some(sb)
        }
    }

    // ---- ParsedName predicates the formatter relies on (Java `ParsedName` API) ----

    /// Java `ParsedName.hasGenericAuthorship()`: the infrageneric genus author slot carries
    /// an actual authorship.
    pub fn has_generic_authorship(&self) -> bool {
        self.generic_authorship
            .as_ref()
            .is_some_and(CombinedAuthorship::has_authorship)
    }

    /// Java `ParsedName.hasSpecificAuthorship()`: the below-species species-author slot
    /// carries an actual authorship.
    pub fn has_specific_authorship(&self) -> bool {
        self.specific_authorship
            .as_ref()
            .is_some_and(CombinedAuthorship::has_authorship)
    }

    /// Java `ParsedName.hasEpithetQualifier(NamePart)`: a qualifier (cf./aff./…) is recorded
    /// for the given name part.
    pub fn has_epithet_qualifier(&self, part: NamePart) -> bool {
        self.epithet_qualifier
            .as_ref()
            .is_some_and(|m| m.contains_key(&part))
    }

    /// Java `ParsedName.isHybridName()`: at least one part is marked notho- (a named hybrid).
    pub fn is_hybrid_name(&self) -> bool {
        self.notho.as_ref().is_some_and(|s| !s.is_empty())
    }

    /// Java `ParsedName.isPhraseName()`: the `phrase` field is set and non-empty.
    pub fn is_phrase_name(&self) -> bool {
        self.phrase.as_ref().is_some_and(|p| !p.is_empty())
    }
}

/// Shared flag set for `canonicalComplete` / `canonicalCompleteHtml` — identical except for
/// the trailing `html` knob.
fn complete_flags(html: bool) -> Flags {
    Flags {
        hybrid_marker: true,
        rank_marker: true,
        authorship: true,
        genus_for_infrageneric: true,
        infrageneric: true,
        decomposition: true,
        ascii_only: false,
        show_qualifier: true,
        show_indet: true,
        nom_note: true,
        show_sensu: true,
        show_cultivar: true,
        show_phrase: true,
        show_strain: true,
        show_extra_authorship: true,
        html,
    }
}

/// Java `NameFormatter.hasNotho(ParsedName, NamePart)`.
fn has_notho(n: &ParsedName, part: NamePart) -> bool {
    n.notho.as_ref().is_some_and(|s| s.contains(&part))
}

/// Java `NameFormatter.isUnknown(Rank)` — `r == null || r.otherOrUnranked()`. Rank is never
/// null in this port (defaults to `Unranked`), so it reduces to `other_or_unranked()`.
fn is_unknown(r: Rank) -> bool {
    r.other_or_unranked()
}

/// Java `NameFormatter.isInfraspecificMarker(Rank)`.
fn is_infraspecific_marker(r: Rank) -> bool {
    r.is_infraspecific() && !r.is_uncomparable()
}

fn append_in_italics(sb: &mut String, x: &str, html: bool) {
    if html {
        sb.push_str(ITALICS_OPEN);
        sb.push_str(x);
        sb.push_str(ITALICS_CLOSE);
    } else {
        sb.push_str(x);
    }
}

/// Java `NameFormatter.appendIfNotEmpty(StringBuilder, String)` — append only when `sb` is
/// already non-empty.
fn append_if_not_empty(sb: &mut String, to_append: &str) {
    if !sb.is_empty() {
        sb.push_str(to_append);
    }
}

/// Java `NameFormatter.phraseLeadsWithSpeciesMarker(ParsedName)`. Rust-only, a `sp.` further on
/// counts too: the phrase of `Prionospio iberian canyons sp. c` holds the words before its marker
/// (#252), which rendered "Prionospio sp. iberian canyons sp. c".
fn phrase_leads_with_species_marker(n: &ParsedName) -> bool {
    let phrase = java_trim(n.phrase.as_deref().unwrap_or(""));
    n.is_phrase_name()
        && (PHRASE_SPECIES_MARKER.is_match(phrase) || PHRASE_INNER_SPP_MARKER.is_match(phrase))
}

/// A `sp.` or `spp.` word inside a phrase, see [`phrase_leads_with_species_marker`].
static PHRASE_INNER_SPP_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|(?-u:\s))spp?\.?(?:(?-u:\s)|$)").unwrap());

/// gbif/name-parser-rust#16: true when an informal phrase already OPENS with this name's own
/// rank marker, spelled out verbatim — "sect. 1" on a `SECTION_BOTANY`, "strain T101" on a
/// `STRAIN`, "var 3" on a `VARIETY`. `StripAndStash::stash_trailing_rank_marker_code` keeps the
/// source spelling of an indeterminate `Genus <marker> <code>` in the phrase, so synthesising the
/// marker from the rank as well would double it ("Trachelomonas strain strain T101"). Compared
/// dot-insensitively, since the marker is stored with its dot ("var.") and the source may write
/// it without one, and in any spelling of an infraspecific rank: "ssp." and "subsp" on a
/// `SUBSPECIES` (`Sylvia cantillans subsp. inornata/iberiae`).
///
/// The sibling [`phrase_leads_with_species_marker`] stays separate rather than folding into this:
/// it matches the SPELLED-OUT species markers ("species 1", "spec 3"), none of which equal
/// `Rank::Species`'s own marker "sp.", and it is a faithful port of a Java pattern.
fn phrase_leads_with_rank_marker(n: &ParsedName) -> bool {
    let Some(marker) = n.rank.marker() else {
        return false;
    };
    let phrase = java_trim(n.phrase.as_deref().unwrap_or(""));
    let Some(lead) = phrase.split_whitespace().next() else {
        return false;
    };
    let lead = lead.trim_end_matches('.');
    lead.eq_ignore_ascii_case(marker.trim_end_matches('.'))
        || n.rank.is_infraspecific()
            && crate::pipeline::rank_markers::match_infraspecific(lead) == Some(n.rank)
}

/// The Prokaryotic Code abbreviates subgenus "subgen." (Rules 10c, 34c), where the rank's own
/// marker is the botanical "subg.".
const BACTERIAL_SUBGENUS_MARKER: &str = "subgen.";

/// The marker of a bacterial subgenus, which is not the rank's own.
fn bacterial_subgenus_marker(n: &ParsedName) -> Option<&'static str> {
    (n.rank == Rank::Subgenus && n.code == Some(NomCode::Bacterial))
        .then_some(BACTERIAL_SUBGENUS_MARKER)
}

/// Java `NameFormatter.appendRankMarker(sb, rank, ifRank, nothoPrefix)` (both the 3- and
/// 4-arg overloads; the 3-arg one passes `if_rank = None`). Returns true if a marker was
/// appended.
fn append_rank_marker(
    sb: &mut String,
    rank: Rank,
    if_rank: Option<fn(Rank) -> bool>,
    notho_prefix: bool,
) -> bool {
    if let Some(marker) = rank.marker() {
        if if_rank.is_none_or(|f| f(rank)) {
            if notho_prefix {
                sb.push_str(NOTHO_PREFIX);
            }
            sb.push_str(marker);
            return true;
        }
    }
    false
}

/// Java `NameFormatter.appendGenus(sb, n, hybridMarker, showQualifier, html)`.
fn append_genus(
    sb: &mut String,
    n: &ParsedName,
    hybrid_marker: bool,
    show_qualifier: bool,
    html: bool,
) {
    append_qualifier(sb, n, NamePart::Generic, show_qualifier);
    if hybrid_marker && n.graft_chimaera {
        sb.push(GRAFT_MARKER);
        sb.push(' ');
    } else if hybrid_marker && has_notho(n, NamePart::Generic) {
        sb.push(HYBRID_MARKER);
        sb.push(' ');
    }
    // In every call site the genus is Some (guarded by the caller), matching Java's
    // unconditional n.getGenus() dereference here.
    append_in_italics(sb, n.genus.as_deref().unwrap_or(""), html);
}

/// Java `NameFormatter.appendInfraspecific(...)`.
fn append_infraspecific(
    sb: &mut String,
    n: &ParsedName,
    hybrid_marker: bool,
    show_qualifier: bool,
    rank_marker: bool,
    force_rank_marker: bool,
    html: bool,
) {
    sb.push(' ');
    append_qualifier(sb, n, NamePart::Infraspecific, show_qualifier);
    if hybrid_marker && has_notho(n, NamePart::Infraspecific) {
        if rank_marker && is_infraspecific_marker(n.rank) {
            sb.push_str("notho");
        } else {
            // without the space: "Pyrocrataegus willei × libidi" would be a hybrid formula
            sb.push(HYBRID_MARKER);
        }
    }
    // Render the infraspecific rank marker. Other ranks always show it; the subspecies
    // marker is hidden only for zoological names (ICZN trinomials carry no marker).
    // Kept as Java's two nested `if`s (not collapsed) because the inner condition's
    // `append_rank_marker` has a side effect (it appends the marker) — folding it into the
    // outer guard would bury that write inside a compound boolean.
    // The rank of a cultivar is that of its own epithet, not of the infraspecific one before it:
    // "Gallus gallus domesticus 'Leghorn'".
    let of_cultivar =
        n.cultivar_epithet.is_some() && n.rank.is_restricted_to_code() == Some(NomCode::Cultivars);
    #[allow(clippy::collapsible_if)]
    if force_rank_marker
        || (rank_marker
            && !of_cultivar
            && (n.code != Some(NomCode::Zoological)
                || n.rank != Rank::Subspecies
                || n.is_hybrid_name()))
    {
        if append_rank_marker(sb, n.rank, Some(is_infraspecific_marker), false)
            && n.infraspecific_epithet.is_some()
        {
            sb.push(' ');
        }
    }
    if let Some(ie) = &n.infraspecific_epithet {
        append_in_italics(sb, ie, html);
    }
}

/// A qualifier of `part` and a space, if shown and there is one: `Abies cf. alba`. The `?` of a
/// doubted part is left out, the doubtful flag and the qualifier itself carry it (#243):
/// `Metacnephia ? sommermanae` is `Metacnephia sommermanae`, `Glenea (? Macroglenea) anulicornis`
/// is `Glenea (Macroglenea) anulicornis`.
fn append_qualifier(sb: &mut String, n: &ParsedName, part: NamePart, show_qualifier: bool) {
    let shown = n
        .epithet_qualifier
        .as_ref()
        .and_then(|m| m.get(&part))
        .filter(|q| show_qualifier && q.as_str() != "?");
    if let Some(q) = shown {
        sb.push_str(q);
        sb.push(' ');
    }
}

/// Java `NameFormatter.joinAuthors(List<String>, Integer maxAuthors)`.
fn join_authors(authors: &[String], max_authors: Option<usize>) -> String {
    if let Some(max) = max_authors {
        if authors.len() > max {
            return format!("{} {}", authors[0], ET_AL);
        }
    }
    if authors.len() > 1 {
        let last = &authors[authors.len() - 1];
        let end = if AL.is_match(last) {
            format!(" {ET_AL}")
        } else {
            format!(" & {last}")
        };
        return format!("{}{}", authors[..authors.len() - 1].join(", "), end);
    }
    authors.join(", ")
}

/// Java `NameFormatter.appendAuthorship(StringBuilder, Authorship, boolean, NomCode)`.
/// Java `NameFormatter.anonymousAuthor(NomCode)`: the author citation of an anonymous work
/// without attributed authors — "anon." in the botanical codes, "Anon." (ICZN Recommendation 51D)
/// in all others and when the code is unknown.
pub fn anonymous_author(code: Option<NomCode>) -> &'static str {
    match code {
        Some(NomCode::Botanical | NomCode::Cultivars | NomCode::Phyto) => "anon.",
        _ => "Anon.",
    }
}

fn append_authorship(
    sb: &mut String,
    auth: &Authorship,
    include_year: bool,
    code: Option<NomCode>,
) {
    if !auth.exists() {
        return;
    }
    let mut authors_appended = false;
    let max = if code == Some(NomCode::Bacterial) {
        Some(2)
    } else {
        None
    };
    if !auth.ex_authors.is_empty() {
        sb.push_str(&join_authors(&auth.ex_authors, max));
        sb.push_str(" ex ");
        authors_appended = true;
    }
    if auth.anonymous {
        // attributed authors of an anonymous work go in square brackets (ICZN Recommendation 51D)
        if auth.authors.is_empty() {
            sb.push_str(anonymous_author(code));
        } else {
            sb.push('[');
            sb.push_str(&join_authors(&auth.authors, max));
            sb.push(']');
        }
        authors_appended = true;
    } else if !auth.authors.is_empty() {
        sb.push_str(&join_authors(&auth.authors, max));
        authors_appended = true;
    }
    // the authors of the work the name was published in follow the authors and precede the year,
    // "Natterer in Kuhl, 1817" (ICN Art. 46.2, ICZN Recommendation 51E)
    if authors_appended && !auth.in_authors.is_empty() {
        sb.push_str(" in ");
        sb.push_str(&join_authors(&auth.in_authors, max));
    }
    if include_year {
        if let Some(year) = &auth.year {
            if authors_appended {
                if code != Some(NomCode::Bacterial) {
                    sb.push(',');
                }
                sb.push(' ');
            }
            // a year established from external evidence is cited in square brackets (ICZN
            // Rec. 22A.2.3)
            if auth.bracketed_year {
                sb.push('[');
                sb.push_str(year);
                sb.push(']');
            } else {
                sb.push_str(year);
            }
        }
        if let Some(iy) = &auth.imprint_year {
            sb.push_str(" [");
            sb.push_str(iy);
            sb.push(']');
        }
    }
    // the sanctioning author via colon, inside the brackets of a basionym (ICN Rec. 50E)
    if let Some(sanct) = &auth.sanctioning_author {
        sb.push_str(" : ");
        sb.push_str(sanct);
    }
}

/// Java `NameFormatter.appendAuthorship(StringBuilder, CombinedAuthorshipIF, boolean,
/// NomCode)` — used both for a name's own authorship (its flattened
/// combination/basionym fields) and for the nested
/// generic/specific `CombinedAuthorship` slots.
fn append_authorship_parts(
    sb: &mut String,
    basionym: &Authorship,
    combination: &Authorship,
    include_year: bool,
    code: Option<NomCode>,
) {
    let orig_len = sb.len();
    if basionym.exists() {
        sb.push('(');
        append_authorship(sb, basionym, include_year, code);
        sb.push(')');
    }
    if combination.exists() {
        if orig_len < sb.len() {
            sb.push(' ');
        }
        append_authorship(sb, combination, include_year, code);
    }
}

/// Append the name's OWN authorship — Java `appendAuthorship(sb, n, includeYear, code)`
/// where `n` (a `ParsedName`) is the `CombinedAuthorshipIF`.
fn append_name_authorship(sb: &mut String, n: &ParsedName, include_year: bool) {
    append_authorship_parts(
        sb,
        &n.basionym_authorship,
        &n.combination_authorship,
        include_year,
        n.code,
    );
}

/// Append a nested `CombinedAuthorship` slot (generic or specific authorship).
fn append_combined_authorship(
    sb: &mut String,
    c: &CombinedAuthorship,
    include_year: bool,
    code: Option<NomCode>,
) {
    append_authorship_parts(
        sb,
        &c.basionym_authorship,
        &c.combination_authorship,
        include_year,
        code,
    );
}

/// Java `UnicodeUtils.decompose(String)` — expands the fixed set of two-letter ligatures.
/// Every search key is a single unicode scalar and no replacement contains a search key, so
/// a single char-by-char pass reproduces `StringUtils.replaceEach` exactly.
fn decompose(x: &str) -> String {
    let mut out = String::with_capacity(x.len());
    for c in x.chars() {
        match c {
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("Ae"),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("Oe"),
            'Ĳ' => out.push_str("Ij"),
            'ĳ' => out.push_str("ij"),
            'ǈ' => out.push_str("Lj"),
            'ǉ' => out.push_str("lj"),
            'ȸ' => out.push_str("db"),
            'ȹ' => out.push_str("qp"),
            'ß' => out.push_str("ss"),
            'ﬆ' => out.push_str("st"),
            'ﬅ' => out.push_str("ft"),
            'ﬀ' => out.push_str("ff"),
            'ﬁ' => out.push_str("fi"),
            'ﬂ' => out.push_str("fl"),
            'ﬃ' => out.push_str("ffi"),
            'ﬄ' => out.push_str("ffl"),
            other => out.push(other),
        }
    }
    out
}

/// Java `UnicodeUtils.replaceSpecialCases(String)` — cases the java Normalizer misses.
fn replace_special_cases(x: &str) -> String {
    let mut out = String::with_capacity(x.len());
    for c in x.chars() {
        match c {
            'ß' => out.push_str("ss"),
            'ſ' => out.push('s'),
            'Æ' => out.push_str("AE"),
            'æ' => out.push_str("ae"),
            'Ð' => out.push('D'),
            'đ' => out.push('d'),
            'ð' => out.push('d'),
            'Ø' => out.push('O'),
            'ø' => out.push('o'),
            'Œ' => out.push_str("OE"),
            'œ' => out.push_str("oe"),
            'Ŧ' => out.push('T'),
            'ŧ' => out.push('t'),
            'Ł' => out.push('L'),
            'ł' => out.push('l'),
            'Đ' => out.push('D'),
            'Þ' => out.push_str("Th"),
            'þ' => out.push_str("th"),
            'ı' => out.push('i'),
            'Ħ' => out.push('H'),
            'ħ' => out.push('h'),
            other => out.push(other),
        }
    }
    out
}

/// Java `UnicodeUtils.MARKER` = `Pattern.compile("\\p{M}")` — the Unicode general category
/// Mark (Mn/Mc/Me). The `regex` crate's `\p{M}` is the same category, so this reproduces
/// Java's `MARKER.matcher(x).replaceAll("")` byte-for-byte (no hand-rolled range set).
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{M}").unwrap());

/// Java `UnicodeUtils.foldToAscii(String)` — `replaceSpecialCases`, then Unicode NFD (which
/// splits accented letters into base + combining mark), then drop all `\p{M}` marks, leaving
/// the ascii base letters.
pub(crate) fn fold_to_ascii(x: &str) -> String {
    let x = replace_special_cases(x);
    let nfd: String = x.nfd().collect();
    MARK.replace_all(&nfd, "").into_owned()
}

/// Java `NameFormatter.buildName(ParsedName, 16 booleans)` — the core renderer every public
/// method delegates to. Ported statement-for-statement; see the field docs on [`Flags`] for
/// each knob.
fn build_name(n: &ParsedName, f: &Flags) -> Option<String> {
    let mut sb = String::new();

    // `html`/`authorship` are reassigned below (Candidatus turns html off; several indet
    // branches turn authorship off), so shadow them as locals like Java's mutable params.
    let mut html = f.html;
    let mut authorship = f.authorship;

    let mut candidate_italics = false;
    if n.candidatus {
        sb.push('"');
        if html {
            sb.push_str(ITALICS_OPEN);
            candidate_italics = true;
            // the entire name goes in italics, so turn off per-part html
            html = false;
        }
        sb.push_str("Candidatus ");
    }

    if let Some(uninomial) = &n.uninomial {
        // higher rank names being just a uninomial! In doubt it says so, "cf. Craticula"
        append_qualifier(&mut sb, n, NamePart::Generic, f.show_qualifier);
        if f.hybrid_marker && n.graft_chimaera {
            sb.push(GRAFT_MARKER);
            sb.push(' ');
        } else if f.hybrid_marker && has_notho(n, NamePart::Generic) {
            sb.push(HYBRID_MARKER);
            sb.push(' ');
        }
        append_in_italics(&mut sb, uninomial, html);
    } else {
        // bi- or trinomials or infrageneric names
        if let Some(infrageneric_epithet) = &n.infrageneric_epithet {
            if (is_unknown(n.rank) && n.specific_epithet.is_none())
                || n.rank.is_infrageneric_strictly()
            {
                let mut show_infra_gen = true;
                // the infrageneric is the terminal rank. Always show it and wrap it with its
                // genus if requested
                if n.genus.is_some() && f.genus_for_infrageneric {
                    append_genus(&mut sb, n, f.hybrid_marker, f.show_qualifier, html);
                    // The genus author of an infrageneric name sits between the genus and the
                    // rank marker ("Cordia (Adans.) Kuntze sect. Salimori").
                    if f.show_extra_authorship && n.has_generic_authorship() {
                        sb.push(' ');
                        append_combined_authorship(
                            &mut sb,
                            n.generic_authorship.as_ref().unwrap(),
                            true,
                            n.code,
                        );
                    }
                    sb.push(' ');
                    // Only a subgenus and an unranked infrageneric go in brackets, with no
                    // marker: "infragen." is no marker anyone writes ("Calathus (Lindrothius)
                    // Kurnakov, 1961", "Agaricus (Hypholoma) Fr."). A subgenus only when
                    // zoological: of no code it keeps the marker it was written with, as a
                    // botanical one must (ICN Art. 21.1). Every other rank shows its marker
                    // ("Achillea sect. Ptarmica").
                    if n.rank == Rank::InfragenericName
                        || (n.rank == Rank::Subgenus && n.code == Some(NomCode::Zoological))
                    {
                        sb.push('(');
                        append_qualifier(&mut sb, n, NamePart::Infrageneric, f.show_qualifier);
                        if f.hybrid_marker && has_notho(n, NamePart::Infrageneric) {
                            sb.push(HYBRID_MARKER);
                            sb.push(' ');
                        }
                        append_in_italics(&mut sb, infrageneric_epithet, html);
                        sb.push(')');
                        show_infra_gen = false;
                    }
                }
                if show_infra_gen {
                    if f.rank_marker {
                        // If we know the rank we use explicit rank markers — this is how
                        // botanical infrageneric names are formed, see
                        // http://www.iapt-taxon.org/nomen/main.php?page=art21
                        let notho = f.hybrid_marker && has_notho(n, NamePart::Infrageneric);
                        if let Some(marker) = bacterial_subgenus_marker(n) {
                            if notho {
                                sb.push_str(NOTHO_PREFIX);
                            }
                            sb.push_str(marker);
                            sb.push(' ');
                        } else if append_rank_marker(&mut sb, n.rank, None, notho) {
                            sb.push(' ');
                        }
                    }
                    append_qualifier(&mut sb, n, NamePart::Infrageneric, f.show_qualifier);
                    append_in_italics(&mut sb, infrageneric_epithet, html);
                }
            } else {
                if n.genus.is_some() {
                    append_genus(&mut sb, n, f.hybrid_marker, f.show_qualifier, html);
                }
                if f.infrageneric {
                    // additional subgenus shown for binomial. Always shown in brackets, with
                    // its marker in bacteriology (Prokaryotic Code Rule 10c)
                    sb.push_str(" (");
                    if n.code == Some(NomCode::Bacterial) {
                        sb.push_str(BACTERIAL_SUBGENUS_MARKER);
                        sb.push(' ');
                    }
                    append_qualifier(&mut sb, n, NamePart::Infrageneric, f.show_qualifier);
                    append_in_italics(&mut sb, infrageneric_epithet, html);
                    sb.push(')');
                }
            }
        } else if n.genus.is_some() {
            append_genus(&mut sb, n, f.hybrid_marker, f.show_qualifier, html);
        }

        if n.specific_epithet.is_none() {
            if (f.show_indet && n.genus.is_some() && n.cultivar_epithet.is_none())
                || (f.show_phrase && n.is_phrase_name())
            {
                if n.rank.is_species_or_below() {
                    // no species epithet given, indetermined!
                    if n.rank.is_infraspecific() {
                        // maybe we have an infraspecific epithet? force to show the rank marker —
                        // unless the phrase already spells that marker out ("strain T101"), in
                        // which case synthesising it would double it.
                        if !phrase_leads_with_rank_marker(n) {
                            append_infraspecific(
                                &mut sb,
                                n,
                                f.hybrid_marker,
                                f.show_qualifier,
                                f.rank_marker,
                                true,
                                html,
                            );
                        }
                    } else if !phrase_leads_with_species_marker(n) {
                        // Skip the synthetic "sp." when an informal phrase already spells out
                        // the species marker verbatim ("Allium species 1") — the phrase
                        // carries it.
                        sb.push(' ');
                        // Java `sb.append(n.getRank().getMarker())`. Here the rank is
                        // species-or-below-but-not-infraspecific (SPECIES / SPECIES_AGGREGATE),
                        // both of which always have a marker, so the default is never taken; unlike
                        // line 757 there is no null-marker rank to mirror Java's "null" for.
                        sb.push_str(n.rank.marker().unwrap_or(""));
                    }
                    // An infraspecific epithet under a bare genus ("Navicula var. fasciata
                    // Grunow") is no indetermined name: its author stays.
                    if n.infraspecific_epithet.is_none() {
                        authorship = false;
                    }
                }
            } else if n.infraspecific_epithet.is_some() {
                append_infraspecific(
                    &mut sb,
                    n,
                    f.hybrid_marker,
                    f.show_qualifier,
                    f.rank_marker,
                    false,
                    html,
                );
            }
        } else {
            // species part
            sb.push(' ');
            append_qualifier(&mut sb, n, NamePart::Specific, f.show_qualifier);
            if f.hybrid_marker && has_notho(n, NamePart::Specific) {
                sb.push(HYBRID_MARKER);
                sb.push(' ');
            }
            append_in_italics(&mut sb, n.specific_epithet.as_deref().unwrap_or(""), html);
            // The species author of a below-species name (cultivar / trinomial) sits right
            // after the species epithet ("Acer campestre L. 'Elsrijk' Broerse").
            if f.show_extra_authorship && n.has_specific_authorship() {
                sb.push(' ');
                append_combined_authorship(
                    &mut sb,
                    n.specific_authorship.as_ref().unwrap(),
                    true,
                    n.code,
                );
            }

            if n.infraspecific_epithet.is_none() {
                // Indetermined infraspecies? Only show indet cultivar marker if no cultivar
                // epithet exists
                if f.show_indet
                    && n.rank.is_infraspecific()
                    && (n.rank.is_restricted_to_code() != Some(NomCode::Cultivars)
                        || n.cultivar_epithet.is_none())
                {
                    // no infraspecific epitheton given, but rank below species. Indetermined!
                    // use ssp. for subspecies in case of indetermined names. Not when the phrase
                    // spells the marker out already, as alternatives do: `Sylvia cantillans
                    // subsp. inornata/iberiae`
                    let marker_in_phrase = n.is_phrase_name() && phrase_leads_with_rank_marker(n);
                    if marker_in_phrase {
                        // the phrase follows with its own spelling of the marker
                    } else if n.rank == Rank::Subspecies {
                        sb.push_str(" ssp.");
                    } else {
                        sb.push(' ');
                        // Faithful to Java `sb.append(n.getRank().getMarker())`: when the marker
                        // is null Java's `StringBuilder.append((String) null)` appends the literal
                        // "null". The only infraspecific rank with a null marker is CULTIVAR_GROUP
                        // (which reaches here only for a specific-but-no-infraspecific, no-cultivar
                        // name — not producible by `parse()`, but the formatter is public API over
                        // any hand-built ParsedName), so mirror the "null" rather than dropping it.
                        sb.push_str(n.rank.marker().unwrap_or("null"));
                    }
                    authorship = false;
                }
            } else {
                // Autonym authorship placement follows the codes. The autonym's final epithet
                // never carries an author of its own; the author shown is the species author.
                //   ICN Art. 22.1/26.1 (botany): cite it right after the species epithet.
                //   ICZN (zoology): cite it at the very end of the trinomen.
                // Only an explicit botanical code triggers the after-species placement;
                // zoological and unknown-code autonyms keep the author in its default end
                // position below.
                if n.is_autonym() && n.code == Some(NomCode::Botanical) {
                    if authorship && n.has_authorship() {
                        sb.push(' ');
                        append_name_authorship(&mut sb, n, true);
                    }
                    authorship = false;
                }
                // infraspecific part
                append_infraspecific(
                    &mut sb,
                    n,
                    f.hybrid_marker,
                    f.show_qualifier,
                    f.rank_marker,
                    false,
                    html,
                );
            }
        }
    }

    // closing quotes for Candidatus names
    if n.candidatus {
        if candidate_italics {
            sb.push_str(ITALICS_CLOSE);
        }
        sb.push('"');
    }

    // uninomial, genus, infragen, species or infraspecies authorship. For a cultivar the
    // name's authorship IS the cultivar author, rendered AFTER the cultivar epithet below,
    // so it is suppressed here.
    let cultivar_shown = f.show_cultivar && n.cultivar_epithet.is_some();
    if authorship && n.has_authorship() && !cultivar_shown {
        sb.push(' ');
        append_name_authorship(&mut sb, n, true);
    }

    // add strain name (phrase names get special treatment)
    if f.show_strain && n.phrase.is_some() && !n.is_phrase_name() {
        sb.push(' ');
        sb.push_str(n.phrase.as_deref().unwrap_or(""));
    }

    // add cultivar name
    if f.show_cultivar {
        if let Some(cultivar) = &n.cultivar_epithet {
            if n.rank == Rank::CultivarGroup {
                sb.push(' ');
                sb.push_str(cultivar);
                sb.push_str(" Group");
            } else if n.rank == Rank::Grex {
                sb.push(' ');
                sb.push_str(cultivar);
                sb.push_str(" gx");
            } else {
                sb.push_str(" '");
                sb.push_str(cultivar);
                sb.push('\'');
            }
            // The cultivar author follows the cultivar epithet ("Acer campestre 'Elsrijk'
            // Broerse").
            if authorship && n.has_authorship() {
                sb.push(' ');
                append_name_authorship(&mut sb, n, true);
            }
        }
    }

    // Add phrase name. Phrase values may include a trailing author span after the collector
    // parenthesised reference ("Sandheath (D.Murfet 3190) R.J.Bates"); for canonical
    // rendering we drop that author-shaped tail so the output stays clean while the stored
    // phrase keeps the full annotation. A non-author suffix (e.g. "NT Herbarium") is kept.
    if f.show_phrase && n.is_phrase_name() {
        let phrase_full = n.phrase.as_deref().unwrap_or("");
        let mut phrase = phrase_full;
        if let Some(last_close) = phrase_full.rfind(')') {
            // ')' is ASCII (1 byte), so the byte comparison matches Java's char check for
            // "is there content after the last ')'".
            if last_close < phrase_full.len() - 1 {
                let tail = java_trim(&phrase_full[last_close + 1..]);
                // Author-shaped tail: initials with dots (e.g. "R.J.Bates").
                if PHRASE_AUTHOR_TAIL.is_match(tail) {
                    phrase = &phrase_full[..last_close + 1];
                }
            }
        }
        append_if_not_empty(&mut sb, " ");
        sb.push_str(phrase);
    }

    // add sensu/sec reference
    if f.show_sensu {
        if let Some(tn) = &n.taxonomic_note {
            append_if_not_empty(&mut sb, " ");
            sb.push_str(tn);
        }
    }

    // add nom status
    if f.nom_note {
        if let Some(nn) = &n.nomenclatural_note {
            append_if_not_empty(&mut sb, ", ");
            sb.push_str(nn);
        }
    }

    // final char transformations
    let mut name = java_trim(&sb).to_string();
    if f.decomposition {
        name = decompose(&name);
    }
    if f.ascii_only {
        name = fold_to_ascii(&name);
    }
    // Java StringUtils.trimToNull: trim again, null if empty.
    let name = java_trim(&name);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

#[cfg(test)]
mod tests {
    //! Always-on formatter regression guards. Every `expect_*` value here is
    //! **Java-authoritative** — produced by running the input through the real Java
    //! `NameFormatter` (via the `FormatOracle`, same tool `tests/format_golden.rs` uses), not
    //! hand-derived — so these pin the exact Java behaviour for the structural rendering
    //! paths (autonym placement, infrageneric markers, notho/hybrid spacing, Candidatus
    //! quoting, sanctioning author, cultivar, ascii folding, html) without needing the oracle
    //! present at test time.

    use crate::parse_name as parse;

    /// Parse with the default (no hints) entry point; panics if the name is unparsable — every
    /// input below is a parseable name chosen precisely to exercise a formatter path.
    fn p(input: &str) -> crate::model::ParsedName {
        parse(input, None, None, None).unwrap_or_else(|_| panic!("should parse: {input:?}"))
    }

    #[test]
    fn informal_canonical_places_marker_and_phrase() {
        use crate::model::enums::{NameType, Rank};
        use crate::model::name::ParsedName;
        let inf = |genus: &str, rank, phrase: Option<&str>| ParsedName {
            type_: NameType::Informal,
            genus: Some(genus.into()),
            rank,
            phrase: phrase.map(str::to_string),
            ..ParsedName::default()
        };
        let canonical = |pn: ParsedName| pn.canonical_name_without_authorship().unwrap();
        // provisional species with a captured phrase tag
        assert_eq!(
            canonical(inf("Rhizobium", Rank::Species, Some("sp. RMCC TR1811"))),
            "Rhizobium sp. RMCC TR1811"
        );
        // numbered placeholder without its marker in the phrase
        assert_eq!(
            canonical(inf("Allium", Rank::Species, Some("1"))),
            "Allium sp. 1"
        );
        // bare "Genus sp." — no phrase (a higher-taxon anchor still sits in the genus slot)
        assert_eq!(
            canonical(inf("Ichneumonidae", Rank::Species, None)),
            "Ichneumonidae sp."
        );
        // informal group — UNRANKED, the phrase carries the designation (no synthetic sp.)
        assert_eq!(
            canonical(inf("Bartonella", Rank::Unranked, Some("group"))),
            "Bartonella group"
        );
        // Candidatus status, quoted around the name (#76)
        let candidatus = ParsedName {
            candidatus: true,
            ..inf("Pelagibacter", Rank::Species, Some("sp. HTCC7211"))
        };
        assert_eq!(
            canonical(candidatus),
            "\"Candidatus Pelagibacter\" sp. HTCC7211"
        );
    }

    #[test]
    fn basic_binomial_with_author() {
        let n = p("Abies alba Mill.");
        assert_eq!(n.canonical_name().as_deref(), Some("Abies alba Mill."));
        assert_eq!(
            n.canonical_name_without_authorship().as_deref(),
            Some("Abies alba")
        );
        assert_eq!(n.canonical_name_minimal().as_deref(), Some("Abies alba"));
        assert_eq!(
            n.canonical_name_complete().as_deref(),
            Some("Abies alba Mill.")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("Mill."));
    }

    #[test]
    fn authorless_name_has_no_authorship_string() {
        let n = p("Abies alba");
        assert_eq!(n.canonical_name().as_deref(), Some("Abies alba"));
        assert_eq!(n.authorship_complete(), None);
    }

    #[test]
    fn zoological_subspecies_shows_no_rank_marker() {
        // ICZN trinomials carry no infraspecific marker.
        let n = p("Vulpes vulpes silaceus Miller, 1907");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Vulpes vulpes silaceus Miller, 1907")
        );
        assert_eq!(
            n.canonical_name_without_authorship().as_deref(),
            Some("Vulpes vulpes silaceus")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("Miller, 1907"));
    }

    #[test]
    fn botanical_autonym_keeps_marker_but_minimal_drops_it() {
        let n = p("Acer rubrum var. rubrum");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Acer rubrum var. rubrum")
        );
        // canonicalMinimal drops the rank marker: three bare epithets.
        assert_eq!(
            n.canonical_name_minimal().as_deref(),
            Some("Acer rubrum rubrum")
        );
    }

    #[test]
    fn botanical_autonym_places_author_after_species_epithet() {
        // ICN Art. 22.1/26.1: the species author sits before the (repeated) rank marker. Parsed,
        // it is the specific authorship, the autonym having none of its own (#86).
        let n = p("Trimezia spathata (Klatt) Baker subsp. spathata");
        assert_eq!(
            n.canonical_name_complete().as_deref(),
            Some("Trimezia spathata (Klatt) Baker subsp. spathata")
        );
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Trimezia spathata subsp. spathata")
        );
        assert_eq!(n.authorship_complete(), None);
        // one given as the autonym's goes to the same place
        let mut n = p("Trimezia spathata subsp. spathata (Klatt) Baker");
        n.code = Some(crate::model::NomCode::Botanical);
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Trimezia spathata (Klatt) Baker subsp. spathata")
        );
    }

    #[test]
    fn infrageneric_botanical_uses_rank_marker_and_minimal_drops_genus() {
        // the botanical "subg." marker; minimal shows only the terminal epithet.
        let n = p("Astragalus subg. Cercidothrix");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Astragalus subg. Cercidothrix")
        );
        assert_eq!(n.canonical_name_minimal().as_deref(), Some("Cercidothrix"));
    }

    #[test]
    fn basionym_and_combination_authorship() {
        let n = p("Baeomyces rufus (Huds.) Rebent.");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Baeomyces rufus (Huds.) Rebent.")
        );
        assert_eq!(
            n.canonical_name_without_authorship().as_deref(),
            Some("Baeomyces rufus")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("(Huds.) Rebent."));
    }

    #[test]
    fn basionym_parens_with_year() {
        let n = p("Oenanthe oenanthe (Linnaeus, 1758)");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Oenanthe oenanthe (Linnaeus, 1758)")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("(Linnaeus, 1758)"));
    }

    #[test]
    fn sanctioning_author_rendered_with_colon() {
        // http://www.iapt-taxon.org/nomen/main.php?page=r50E — sanctioning author after " : ".
        let n = p("Agaricus campestris L. : Fr.");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Agaricus campestris L. : Fr.")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("L. : Fr."));
    }

    #[test]
    fn basionym_sanctioning_author_rendered_inside_the_brackets() {
        let n = p("Merulius lacrimans (Wulfen : Fr.) Schum.");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Merulius lacrimans (Wulfen : Fr.) Schum.")
        );
        let n = p("Boletus edulis Bull. : Fr., 1821");
        assert_eq!(
            n.authorship_complete().as_deref(),
            Some("Bull., 1821 : Fr.")
        );
    }

    #[test]
    fn notho_genus_hybrid_marker_with_space() {
        let n = p("×Agropogon littoralis");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("× Agropogon littoralis")
        );
        // minimal drops the hybrid marker.
        assert_eq!(
            n.canonical_name_minimal().as_deref(),
            Some("Agropogon littoralis")
        );
    }

    #[test]
    fn notho_species_hybrid_marker() {
        let n = p("Salix ×capreola Andersson");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Salix × capreola Andersson")
        );
        assert_eq!(
            n.canonical_name_minimal().as_deref(),
            Some("Salix capreola")
        );
    }

    #[test]
    fn cultivar_epithet_in_single_quotes_and_minimal_drops_it() {
        let n = p("Acer campestre 'Elsrijk'");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("Acer campestre 'Elsrijk'")
        );
        assert_eq!(
            n.canonical_name_minimal().as_deref(),
            Some("Acer campestre")
        );
    }

    #[test]
    fn candidatus_wraps_in_quotes_with_bacterial_comma_less_year() {
        // Candidatus implies the bacterial code: the year carries no comma, and the whole
        // name is wrapped in double quotes.
        let n = p("Candidatus Nanopelagicus abundans Ghai, 2013");
        assert_eq!(
            n.canonical_name().as_deref(),
            Some("\"Candidatus Nanopelagicus abundans\" Ghai 2013")
        );
        assert_eq!(n.authorship_complete().as_deref(), Some("Ghai 2013"));
    }

    #[test]
    fn minimal_folds_ligatures_and_diacritics_to_ascii() {
        // decompose expands the "æ" ligature; foldToAscii's NFD strips the "ü" umlaut.
        assert_eq!(
            p("Læptura").canonical_name_minimal().as_deref(),
            Some("Laeptura")
        );
        assert_eq!(
            p("Rübsaamenia excelsa").canonical_name_minimal().as_deref(),
            Some("Rubsaamenia excelsa")
        );
        // ...but the non-minimal renderings keep the original unicode.
        assert_eq!(p("Læptura").canonical_name().as_deref(), Some("Læptura"));
    }

    #[test]
    fn cultivar_group_indet_mirrors_javas_null_marker_append() {
        // Latent faithfulness case flagged by review, unreachable via parse(): a CULTIVAR_GROUP
        // name with a specific but no infraspecific/cultivar epithet. CULTIVAR_GROUP is
        // infraspecific yet has a null rank marker, so Java's
        // `sb.append(n.getRank().getMarker())` appends the literal "null"
        // (`StringBuilder.append((String) null)`). Java-verified: `canonical(pn)` == "Aaa bbb
        // null". The formatter is public API over any hand-built ParsedName, so we mirror it.
        use crate::model::{ParsedName, Rank};
        let pn = ParsedName {
            rank: Rank::CultivarGroup,
            genus: Some("Aaa".to_string()),
            specific_epithet: Some("bbb".to_string()),
            ..Default::default()
        };
        assert_eq!(pn.canonical_name().as_deref(), Some("Aaa bbb null"));
        assert_eq!(
            pn.canonical_name_complete().as_deref(),
            Some("Aaa bbb null")
        );
    }

    #[test]
    fn only_a_subgenus_or_an_unranked_infrageneric_goes_in_brackets() {
        use crate::model::NomCode;
        let canonical = |name: &str, code| {
            parse(name, None, None, code)
                .unwrap()
                .canonical_name()
                .unwrap()
        };
        assert_eq!(
            canonical("Agaricus trib. Pholiota Fr.", None),
            "Agaricus (Pholiota) Fr."
        );
        assert_eq!(
            canonical("Hieracium unr. Verbasciformia", Some(NomCode::Botanical)),
            "Hieracium (Verbasciformia)"
        );
        assert_eq!(
            canonical("Carabus subgen. Megodontus", Some(NomCode::Zoological)),
            "Carabus (Megodontus)"
        );
        // of no code a subgenus keeps its marker
        assert_eq!(
            canonical("Carabus subgen. Megodontus", None),
            "Carabus subg. Megodontus"
        );
        // the Prokaryotic Code's "subgen.", in a species' brackets too (Rule 10c)
        assert_eq!(
            canonical(
                "Acetobacter subg. Gluconoacetobacter",
                Some(NomCode::Bacterial)
            ),
            "Acetobacter subgen. Gluconoacetobacter"
        );
        let complete = |name: &str, code| {
            parse(name, None, None, code)
                .unwrap()
                .canonical_name_complete()
                .unwrap()
        };
        assert_eq!(
            complete(
                "Acetobacter (Gluconoacetobacter) liquefaciens",
                Some(NomCode::Bacterial)
            ),
            "Acetobacter (subgen. Gluconoacetobacter) liquefaciens"
        );
        assert_eq!(
            complete("Acetobacter (Gluconoacetobacter) liquefaciens", None),
            "Acetobacter (Gluconoacetobacter) liquefaciens"
        );
        assert_eq!(
            canonical("Achillea sect. Ptarmica", None),
            "Achillea sect. Ptarmica"
        );
    }

    #[test]
    fn the_rank_of_a_cultivar_is_not_of_the_infraspecific_epithet() {
        for name in [
            "Gallus gallus domesticus 'Leghorn'",
            "Brassica oleracea capitata 'Primo'",
        ] {
            assert_eq!(p(name).canonical_name().as_deref(), Some(name));
        }
        // the marker of an unnamed one stays
        assert_eq!(
            p("Rosa rugosa cv.").canonical_name().as_deref(),
            Some("Rosa rugosa cv.")
        );
    }

    #[test]
    fn a_qualified_uninomial_shows_its_qualifier() {
        let n = p("cf. Craticula Grunow");
        assert_eq!(n.canonical_name().as_deref(), Some("cf. Craticula Grunow"));
        assert_eq!(n.canonical_name_minimal().as_deref(), Some("Craticula"));
        // the question mark is in the flag
        assert_eq!(
            p("Ferganoconcha?").canonical_name().as_deref(),
            Some("Ferganoconcha")
        );
    }

    #[test]
    fn letters_without_an_accent_fold_to_ascii() {
        assert_eq!(
            super::fold_to_ascii("Þórarinsson, Yıldırım & Đorđević"),
            "Thorarinsson, Yildirim & Dordevic"
        );
    }

    #[test]
    fn complete_html_italicises_name_parts() {
        assert_eq!(
            p("Abies alba Mill.")
                .canonical_name_complete_html()
                .as_deref(),
            Some("<i>Abies</i> <i>alba</i> Mill.")
        );
        // notho marker sits (un-italicised) between the italic parts.
        assert_eq!(
            p("Salix ×capreola Andersson")
                .canonical_name_complete_html()
                .as_deref(),
            Some("<i>Salix</i> × <i>capreola</i> Andersson")
        );
        assert_eq!(
            p("Astragalus subg. Cercidothrix")
                .canonical_name_complete_html()
                .as_deref(),
            Some("<i>Astragalus</i> subg. <i>Cercidothrix</i>")
        );
    }
}
