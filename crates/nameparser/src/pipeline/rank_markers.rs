// SPDX-License-Identifier: Apache-2.0

//! Java `org.gbif.nameparser.pipeline.RankMarkers` — the two rank-marker lookup tables
//! (`INFRASPECIFIC`, `INFRAGENERIC`: marker string -> [`Rank`]) and their notho-aware
//! matchers. Consumed by the `AuthorshipSplit`/`NameTokens` stages (Phase 1
//! Slice 3 Tasks 2-3) to recognise rank-marker tokens ("subsp.", "var.", "sect.", …)
//! between name-part epithets.
//!
//! Recognised infraspecific and infrageneric rank markers (case-insensitive). Per Java's
//! own class doc, "trailing dot optional" — but that's a property of the SYSTEM, not this
//! module: every Java call site (`AuthorshipSplit`/`NameTokens`, both via their own private
//! `stripDot` helper) strips a trailing dot from the token text BEFORE calling in here, so
//! neither `INFRASPECIFIC`/`INFRAGENERIC` nor any function below ever sees or strips one
//! itself (verified against every call site in `AuthorshipSplit.java`/`NameTokens.java` —
//! all four pass `stripDot(t.text)`, never `t.text` directly). Tier 1 keeps the
//! high-coverage subset; rarer markers (cv., grex, microbial bv./ct./sv., agamosp.) are
//! already included below — nothing was trimmed from Java's map.
//!
//! `stripandstash.rs` has its own small pre-existing stand-in
//! (`KNOWN_INFRASPECIFIC_MARKERS`/`is_known_infraspecific_marker`, predating this module)
//! used only by its `normalise_letter_subdivision_marker` step; that file's own doc comment
//! already flags it as a placeholder for "the dedicated rank-handling slice" (this one) —
//! left as is here since consolidating it isn't in this task's scope, but a future cleanup
//! could replace it with [`match_infraspecific`].

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::model::Rank;

/// Java `RankMarkers.LETTER_SUBDIVISION` (`RankMarkers.java:21`): the synthetic
/// single-token marker `StripAndStash` substitutes for informal letter-based species
/// subdivisions ("a.", "b.", "a.b." — old floras) so the normal rank-marker machinery
/// (this module) treats the following epithet as an infraspecific one whose rank is unknown,
/// [`Rank::InfraspecificName`] (Java: OTHER). Never appears in user input. (`stripandstash.rs` carries its own
/// same-valued private copy of this literal, predating this module — see this module's
/// own doc comment.)
pub const LETTER_SUBDIVISION: &str = "infrasubdivision";

/// Java `RankMarkers.INFRASPECIFIC` (`RankMarkers.java:23,27-74`) — marker string ->
/// [`Rank`]. Every entry transcribed verbatim, including `LETTER_SUBDIVISION` itself
/// (which Java's own map also carries as a key) and the non-alphabetic `"*"` key (an old
/// infraspecific separator between two lowercase epithets).
static INFRASPECIFIC: LazyLock<HashMap<&'static str, Rank>> = LazyLock::new(|| {
    HashMap::from([
        (LETTER_SUBDIVISION, Rank::InfraspecificName),
        ("subsp", Rank::Subspecies),
        ("ssp", Rank::Subspecies),
        ("var", Rank::Variety),
        ("subvar", Rank::Subvariety),
        ("subv", Rank::Subvariety),
        ("f", Rank::Form),
        ("forma", Rank::Form),
        ("form", Rank::Form),
        ("fo", Rank::Form),
        ("subf", Rank::Subform),
        ("subforma", Rank::Subform),
        ("pv", Rank::Pathovar),
        ("pathovar", Rank::Pathovar),
        ("bv", Rank::Biovar),
        ("biovar", Rank::Biovar),
        ("ct", Rank::Chemoform),
        ("chemoform", Rank::Chemoform),
        ("sv", Rank::Serovar),
        ("serovar", Rank::Serovar),
        ("morph", Rank::Morph),
        ("morphovar", Rank::Morphovar),
        ("phagovar", Rank::Phagovar),
        ("nat", Rank::Natio),
        ("natio", Rank::Natio),
        ("mut", Rank::Mutatio),
        ("mutatio", Rank::Mutatio),
        // straight after the genus the marker of a plain species, see `strip_species_rank`; after a
        // species epithet Assemble makes it INFRASPECIFIC_NAME
        ("agamosp", Rank::Species),
        ("microsp", Rank::Species),
        ("agamospecies", Rank::Species),
        ("microspecies", Rank::Species),
        ("agamossp", Rank::Subspecies),
        ("agamovar", Rank::Variety),
        ("conv", Rank::Convariety),
        ("convar", Rank::Convariety),
        ("subspec", Rank::Subspecies),
        ("variety", Rank::Variety),
        ("fm", Rank::Form),
        ("fma", Rank::Form),
        ("prol", Rank::Proles),
        ("proles", Rank::Proles),
        ("ab", Rank::Aberration),
        ("aberration", Rank::Aberration),
        ("strain", Rank::Strain),
        ("str", Rank::Strain),
        // Rust-only: ranks written out in full, and markers the formatter writes itself
        ("subspecies", Rank::Subspecies),
        ("varietas", Rank::Variety),
        ("supervar", Rank::Supervariety),
        ("supervarietas", Rank::Supervariety),
        ("subvarietas", Rank::Subvariety),
        ("subvariety", Rank::Subvariety),
        ("convarietas", Rank::Convariety),
        ("convariety", Rank::Convariety),
        ("superf", Rank::Superform),
        ("superforma", Rank::Superform),
        ("subform", Rank::Subform),
        ("chemovar", Rank::Chemovar),
        // Rust-only: rarer botanical markers, and the "sssp." typo of "ssp."
        ("sssp", Rank::Subspecies),
        ("lusus", Rank::Lusus),
        ("lus", Rank::Lusus),
        // Sudre's microgène (Rubus), a rank below the species
        ("microg", Rank::InfraspecificName),
        // Below the subspecies, in older literature: "m." is ambiguous — the zoologists' morpha
        // (Breuning's "Eunidia simplex m. bifuscomaculata"), the botanists' monstrositas or
        // modificatio below the forma ("Phalaris canariensis L. m. bracteata Jansen & Wacht.") —
        // so it gets the rank they share; monstrositas and modificatio have none of their own.
        // Assemble makes a zoological one MORPH. Not INFRASPECIFIC_NAME, which a zoological name
        // turns into a subspecies. Not "mon" or "monstrositas", which are epithets too
        // ("Euchroeus mon", "Chordeuma pallidum monstrositas Rothenbühler, 1899"); see
        // [`needs_species_epithet`] for "m".
        ("m", Rank::InfrasubspecificName),
        ("morpha", Rank::Morph),
        ("monstr", Rank::InfrasubspecificName),
        ("mod", Rank::InfrasubspecificName),
        ("modif", Rank::InfrasubspecificName),
        ("modificatio", Rank::InfrasubspecificName),
        // The race of older zoological literature (Oberthür's "Lycaena rippertii r. fabressei",
        // Forel's ants, Verity's butterflies), read as a subspecies today: the generic rank, which
        // a zoological name turns into one. The race of French floras is a proles, so not that
        // rank either. See [`needs_species_epithet`].
        ("r", Rank::InfraspecificName),
        ("race", Rank::InfraspecificName),
        // "st." used in some old fungal works as a generic infraspecific marker.
        ("st", Rank::InfraspecificName),
        // "*" between two lowercase epithets is an old infraspecific separator.
        ("*", Rank::InfraspecificName),
        // Rust-only: the marker the formatter writes for an unranked infraspecific name, which
        // StripAndStash also puts in place of `[unranked]` after a species epithet
        ("infrasp", Rank::InfraspecificName),
    ])
});

/// Java `RankMarkers.INFRAGENERIC` (`RankMarkers.java:24,79-89`) — marker string ->
/// [`Rank`].
static INFRAGENERIC: LazyLock<HashMap<&'static str, Rank>> = LazyLock::new(|| {
    HashMap::from([
        // "div." between a genus and an infrageneric epithet is the botanical divisio rank
        // (Lindley's "Rosa div. Caninae"), not the zoological suprageneric division.
        ("div", Rank::DivisionBotany),
        ("divisio", Rank::DivisionBotany),
        ("subg", Rank::Subgenus),
        ("subgen", Rank::Subgenus),
        ("sect", Rank::SectionBotany),
        ("subsect", Rank::SubsectionBotany),
        ("supersect", Rank::SupersectionBotany),
        // IPNI also writes "supersect." as "suprasect." — same rank.
        ("suprasect", Rank::SupersectionBotany),
        ("ser", Rank::SeriesBotany),
        ("subser", Rank::SubseriesBotany),
        // Rust-only: written out in full, as the ICN does (Art. 21.1: "Costus subg. Metacostus",
        // "subgenus, sectio, series"), and the markers the formatter writes for the others
        ("subgenus", Rank::Subgenus),
        ("sectio", Rank::SectionBotany),
        ("section", Rank::SectionBotany),
        ("subsectio", Rank::SubsectionBotany),
        ("subsection", Rank::SubsectionBotany),
        ("supersectio", Rank::SupersectionBotany),
        ("supersection", Rank::SupersectionBotany),
        ("series", Rank::SeriesBotany),
        ("subseries", Rank::SubseriesBotany),
        ("superser", Rank::SuperseriesBotany),
        ("supraser", Rank::SuperseriesBotany),
        ("superseries", Rank::SuperseriesBotany),
        ("infragen", Rank::InfragenericName),
        // Rust-only: Fries's tribus within a genus ("Agaricus tr. Hypholoma"), and an unranked
        // infrageneric name ("Hieracium unr. Verbasciformia")
        ("tr", Rank::InfragenericName),
        ("subtr", Rank::InfragenericName),
        ("unr", Rank::InfragenericName),
    ])
    .into_iter()
    .chain(MADE_UP_RANKS.map(|m| (m, Rank::InfragenericName)))
    .collect()
});

/// Ranks authors made up under ICN Art. 4.3, cited in IPNI, of no rank of their own yet: Rehder's
/// grex ("Malus nothogrex Prunifoliae"), the German Gruppe ("Veronica Gruppe Pellidosperma"),
/// Murray's genitor, subgenitor and agglomeratio in the conifers ("Abies agglom. Sibiria"), and the
/// Soviet cyclus between section and series ("Artemisia cycl. Junceum", until
/// gbif/name-parser#108 adds the rank). Unranked infrageneric names (#167).
const MADE_UP_RANKS: [&str; 6] = ["grex", "gruppe", "genitor", "subgenitor", "agglom", "cycl"];

/// One of the made-up ranks above, which are epithets too ("Pheidole grex Wilson, 2003"), with or
/// without its "notho-" prefix.
pub fn is_made_up_rank(word: &str) -> bool {
    let w = word.to_lowercase();
    let w = w.strip_prefix("notho").unwrap_or(&w);
    MADE_UP_RANKS.contains(&w)
}

/// An infrageneric rank written out in full ("series", "subgenus") or one only the formatter or
/// ICN Art. H.3.1 abbreviates ("superser", "nsect"): a word that may stand where an epithet does.
pub fn is_written_out_infrageneric(word: &str) -> bool {
    let w = word.to_lowercase();
    matches!(
        w.strip_prefix("notho").unwrap_or(&w),
        "subgenus"
            | "sectio"
            | "section"
            | "subsectio"
            | "subsection"
            | "supersectio"
            | "supersection"
            | "series"
            | "subseries"
            | "superser"
            | "supraser"
            | "superseries"
            | "infragen"
    ) || w
        .strip_prefix('n')
        .is_some_and(|rest| INFRAGENERIC.contains_key(rest))
}

/// A marker only once the species epithet is there: right after the genus "m." and "r." are the
/// species epithet abbreviated ("Albana m. subsp. griseum Iablokoff, 1950", "Acaeroplastes m.
/// sardous").
pub fn needs_species_epithet(word: &str) -> bool {
    word.eq_ignore_ascii_case("m") || word.eq_ignore_ascii_case("r")
}

/// A marker only before its epithet. Without one, "r." abbreviates the repeated epithet of a
/// nominotypical subspecies ("Diacamma rugosum r. Karavajev & Karawajew 1935") or ends an author
/// ("Rubus deznensis Ny r."), and "race" numbers the physiological race of a plant pathogen
/// ("Fusarium oxysporum f. sp. cubense race 4"). "microsp." abbreviates `microspora` as well.
pub fn needs_epithet_after(word: &str) -> bool {
    needs_species_epithet(word)
        || word.eq_ignore_ascii_case("race")
        || word.eq_ignore_ascii_case("microsp")
}

/// Java `RankMarkers.matchInfraspecific(String)` (`RankMarkers.java:132-134`): plain
/// (non-notho) lookup, case-insensitive.
pub fn match_infraspecific(word: &str) -> Option<Rank> {
    // Java's `.toLowerCase()` uses the JVM default locale; Rust's `.to_lowercase()` is the
    // full-Unicode locale-independent mapping — every marker string in `INFRASPECIFIC` is
    // pure ASCII, so the two can never disagree on whether a given input matches (same
    // reasoning as `token::is_particle`/`Preflight::run`'s `.to_lowercase()` calls).
    INFRASPECIFIC.get(word.to_lowercase().as_str()).copied()
}

/// Abbreviations one letter off a marker that are no marker themselves: `sp.` and `spp.` (read as
/// `ssp.` between two epithets elsewhere), `cf.`, `pro` of `pro parte`, `nom. cons. prop.`,
/// `sp. nov.`, `ss.` (sensu stricto) and `mon`, an epithet.
const NOT_A_MISSPELT_MARKER: [&str; 9] =
    ["sp", "spp", "cf", "pro", "cons", "prop", "nov", "ss", "mon"];

/// The infraspecific marker a misspelt one stands for: a lowercase ASCII word one letter off a
/// marker of three letters or more, with the same first letter — `va` or `vat` for `var`, `subfo`
/// for `subf`, `morp` for `morph` (#115). Off several markers of different ranks, the one it
/// abbreviates: `subs` is `subsp`, not `subf` or `subv`; else `None` (`sub`), as for a marker or
/// one of [`NOT_A_MISSPELT_MARKER`]. `subp` is off `subsp`, `subf` and `subv` too, but only `subsp`
/// has its letters, a dropped one being the usual slip (#215). Shorter markers are left out, one
/// letter off them is too much: `cf` is not `ct`, nor `al` `ab`.
pub fn match_misspelt_infraspecific(word: &str) -> Option<&'static str> {
    if word == "subp" {
        return Some("subsp");
    }
    if word.len() < 2
        || !word.bytes().all(|b| b.is_ascii_lowercase())
        || NOT_A_MISSPELT_MARKER.contains(&word)
        || match_infraspecific_allow_notho(word).is_some()
        || match_infrageneric_allow_notho(word).is_some()
    {
        return None;
    }
    let mut hits: Vec<(&'static str, Rank)> = INFRASPECIFIC
        .iter()
        .filter(|(m, _)| {
            m.len() >= 3 && m.as_bytes()[0] == word.as_bytes()[0] && one_edit_apart(word, m)
        })
        .map(|(&m, &r)| (m, r))
        .collect();
    if hits.iter().any(|(_, r)| *r != hits[0].1) {
        hits.retain(|(m, _)| m.starts_with(word));
        if hits.len() != 1 {
            return None;
        }
    }
    // of several markers of one rank, the shortest, the usual abbreviation
    hits.iter().map(|(m, _)| *m).min_by_key(|m| (m.len(), *m))
}

/// Whether two different ASCII words are one insertion, deletion or substitution apart.
fn one_edit_apart(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    match long.len() - short.len() {
        0 => short.iter().zip(long).filter(|(x, y)| x != y).count() == 1,
        1 => (0..long.len()).any(|i| long[..i] == short[..i] && long[i + 1..] == short[i..]),
        _ => false,
    }
}

/// Java `RankMarkers.matchInfrageneric(String)` (`RankMarkers.java:136-138`): plain
/// (non-notho) lookup, case-insensitive.
pub fn match_infrageneric(word: &str) -> Option<Rank> {
    INFRAGENERIC.get(word.to_lowercase().as_str()).copied()
}

/// Java `RankMarkers.matchInfragenericAllowNotho(String, boolean[])`
/// (`RankMarkers.java:93-104`). Recognises a "notho-" prefix variant (e.g. "nothosect" for
/// "sect") ahead of the plain lookup. Returns `Some((rank, true))` when a notho prefix was
/// present AND stripped down to a recognised marker, `Some((rank, false))` for a direct
/// (non-notho) match, `None` for no match at all — collapsing Java's out-parameter
/// `boolean[] notho` (meaningless when the method returns `null`) into the tupled
/// `Option`.
///
/// Faithful to Java's exact fallthrough: a word that STARTS WITH "notho" but whose
/// remainder isn't itself a recognised marker does NOT short-circuit to `None` — it falls
/// through to the final plain-lookup line and is retried as a whole word (unreachable in
/// practice since no map key itself starts with "notho", but the control flow is ported
/// branch-for-branch, not simplified/short-circuited).
pub fn match_infrageneric_allow_notho(word: &str) -> Option<(Rank, bool)> {
    let w = word.to_lowercase();
    if let Some(rest) = w.strip_prefix("notho") {
        if let Some(&r) = INFRAGENERIC.get(rest) {
            return Some((r, true));
        }
    }
    // the short form of ICN H.3.1: "Ptilostemon nsect. Platon"
    if let Some(&r) = w.strip_prefix('n').and_then(|rest| INFRAGENERIC.get(rest)) {
        return Some((r, true));
    }
    INFRAGENERIC.get(w.as_str()).map(|&r| (r, false))
}

/// Java `RankMarkers.matchInfraspecificAllowNotho(String, boolean[])`
/// (`RankMarkers.java:108-127`). Same shape as [`match_infrageneric_allow_notho`], plus a
/// second, short "n"-prefix variant used in some literature ("nvar." == "nothovar.", "nf."
/// == "nothof.", "nsubsp." == "nothosubsp.") — tried strictly AFTER the full "notho-"
/// prefix and strictly BEFORE the final plain lookup, matching Java's linear
/// if/if/fallback order exactly (not restructured into an if/else-if/else: Java's is a bare
/// sequence of independent `if`s that each fall through on a failed INNER map lookup, not
/// merely on a failed prefix test, so an if/else-if would change behaviour for a
/// hypothetical "notho"-prefixed-but-unmapped word whose 1-char-stripped remainder happens
/// to map — see the doc comment on [`match_infrageneric_allow_notho`] for the same point).
pub fn match_infraspecific_allow_notho(word: &str) -> Option<(Rank, bool)> {
    let w = word.to_lowercase();
    // ICN Art. H.12.2: a name published at the rank of nothomorph is that of a variety
    if matches!(w.as_str(), "nothomorph" | "nothomorpha" | "nothom" | "nm") {
        return Some((Rank::Variety, true));
    }
    if let Some(rest) = w.strip_prefix("notho") {
        if let Some(&r) = INFRASPECIFIC.get(rest) {
            return Some((r, true));
        }
    }
    // Short "n" prefix. Byte-index slicing (`&w[1..]`) is safe here because the guard just
    // below confirms the first byte is the ASCII char 'n' (1 byte), so `1` is always a
    // valid char boundary regardless of what (possibly multi-byte) text follows. Java's
    // `w.length() > 1` (UTF-16 code units) and `w.charAt(0) == 'n'` are likewise equivalent
    // to `.len() > 1` (UTF-8 bytes) / `.starts_with('n')` for this ASCII-first-char case.
    if w.len() > 1 && w.starts_with('n') {
        if let Some(&r) = INFRASPECIFIC.get(&w[1..]) {
            return Some((r, true));
        }
    }
    INFRASPECIFIC.get(w.as_str()).map(|&r| (r, false))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_misspelt_marker_is_one_letter_off_a_marker() {
        for (word, marker) in [
            ("va", "var"),
            ("vat", "var"),
            ("varr", "var"),
            ("vars", "var"),
            ("subfo", "subf"),
            ("monst", "monstr"),
            ("morp", "morph"),
            ("fa", "fma"),
            ("subs", "subsp"),
        ] {
            assert_eq!(match_misspelt_infraspecific(word), Some(marker), "{word}");
        }
        // a marker, an ambiguous word, a short marker's neighbour, a known abbreviation
        for word in [
            "var", "f", "sub", "cf", "al", "sp", "spp", "cons", "ser", "ss", "Va", "v",
        ] {
            assert_eq!(match_misspelt_infraspecific(word), None, "{word}");
        }
    }

    use super::*;

    #[test]
    fn subsp_matches_subspecies() {
        assert_eq!(match_infraspecific("subsp"), Some(Rank::Subspecies));
        assert_eq!(
            match_infraspecific_allow_notho("subsp"),
            Some((Rank::Subspecies, false))
        );
    }

    #[test]
    fn var_matches_variety() {
        assert_eq!(match_infraspecific("var"), Some(Rank::Variety));
    }

    #[test]
    fn f_and_forma_both_match_form_java_has_no_forma_rank_constant() {
        // Java has no `Rank.FORMA` constant — both the abbreviation "f" and the
        // spelled-out "forma" map to the very same `Rank.FORM` (RankMarkers.java:34-37).
        assert_eq!(match_infraspecific("f"), Some(Rank::Form));
        assert_eq!(match_infraspecific("forma"), Some(Rank::Form));
        assert_eq!(match_infraspecific("form"), Some(Rank::Form));
        assert_eq!(match_infraspecific("fo"), Some(Rank::Form));
    }

    #[test]
    fn sect_matches_section_botany() {
        assert_eq!(match_infrageneric("sect"), Some(Rank::SectionBotany));
    }

    #[test]
    fn subg_and_subgen_both_match_subgenus() {
        assert_eq!(match_infrageneric("subg"), Some(Rank::Subgenus));
        assert_eq!(match_infrageneric("subgen"), Some(Rank::Subgenus));
    }

    #[test]
    fn nothovar_strips_the_notho_prefix_and_flags_it() {
        assert_eq!(
            match_infraspecific_allow_notho("nothovar"),
            Some((Rank::Variety, true))
        );
    }

    #[test]
    fn notho_prefix_also_recognised_for_infrageneric_markers() {
        assert_eq!(
            match_infrageneric_allow_notho("nothosect"),
            Some((Rank::SectionBotany, true))
        );
        // No match at all when the remainder isn't a recognised infrageneric marker.
        assert_eq!(match_infrageneric_allow_notho("nothoxyz"), None);
    }

    #[test]
    fn short_n_prefix_is_notho_flagged() {
        // "nvar" (short "n" prefix, no full "notho") == "nothovar" per Java's own comment.
        assert_eq!(
            match_infraspecific_allow_notho("nvar"),
            Some((Rank::Variety, true))
        );
        assert_eq!(
            match_infraspecific_allow_notho("nf"),
            Some((Rank::Form, true))
        );
        // ICN Art. H.3.1 allows it at any rank; Java only had it for the infraspecific ones
        assert_eq!(
            match_infrageneric_allow_notho("nsect"),
            Some((Rank::SectionBotany, true))
        );
    }

    #[test]
    fn case_insensitive_matching() {
        assert_eq!(match_infraspecific("SUBSP"), Some(Rank::Subspecies));
        assert_eq!(match_infrageneric("Sect"), Some(Rank::SectionBotany));
        assert_eq!(
            match_infraspecific_allow_notho("NOTHOVAR"),
            Some((Rank::Variety, true))
        );
    }

    #[test]
    fn unrecognised_marker_returns_none() {
        assert_eq!(match_infraspecific("xyz"), None);
        assert_eq!(match_infrageneric("xyz"), None);
        assert_eq!(match_infraspecific_allow_notho("xyz"), None);
        assert_eq!(match_infrageneric_allow_notho("xyz"), None);
    }

    #[test]
    fn trailing_dot_is_not_stripped_by_this_module_the_caller_must_do_it() {
        // Every real Java call site pre-strips the dot via its own `stripDot` helper
        // (ported in Tasks 2-3) before calling in here — RankMarkers itself never does, so
        // a dot-suffixed marker deliberately does NOT match in this module alone.
        assert_eq!(match_infraspecific("subsp."), None);
        assert_eq!(match_infraspecific_allow_notho("var."), None);
        assert_eq!(match_infrageneric("sect."), None);
    }

    #[test]
    fn letter_subdivision_synthetic_marker_has_an_unknown_rank() {
        assert_eq!(
            match_infraspecific(LETTER_SUBDIVISION),
            Some(Rank::InfraspecificName)
        );
    }

    #[test]
    fn star_is_the_old_infraspecific_separator() {
        assert_eq!(match_infraspecific("*"), Some(Rank::InfraspecificName));
    }

    #[test]
    fn division_botany_marker_and_its_suprasect_alias() {
        assert_eq!(match_infrageneric("div"), Some(Rank::DivisionBotany));
        assert_eq!(match_infrageneric("divisio"), Some(Rank::DivisionBotany));
        // "supersect."/"suprasect." (IPNI spelling variant) are aliases for the same rank.
        assert_eq!(
            match_infrageneric("supersect"),
            Some(Rank::SupersectionBotany)
        );
        assert_eq!(
            match_infrageneric("suprasect"),
            Some(Rank::SupersectionBotany)
        );
    }

    #[test]
    fn microbial_and_legacy_infraspecific_markers() {
        assert_eq!(match_infraspecific("pv"), Some(Rank::Pathovar));
        assert_eq!(match_infraspecific("biovar"), Some(Rank::Biovar));
        assert_eq!(match_infraspecific("ct"), Some(Rank::Chemoform));
        assert_eq!(match_infraspecific("sv"), Some(Rank::Serovar));
        assert_eq!(match_infraspecific("agamosp"), Some(Rank::Species));
        assert_eq!(match_infraspecific("agamossp"), Some(Rank::Subspecies));
        assert_eq!(match_infraspecific("agamovar"), Some(Rank::Variety));
        assert_eq!(match_infraspecific("strain"), Some(Rank::Strain));
        assert_eq!(match_infraspecific("str"), Some(Rank::Strain));
        assert_eq!(match_infraspecific("st"), Some(Rank::InfraspecificName));
    }
}
