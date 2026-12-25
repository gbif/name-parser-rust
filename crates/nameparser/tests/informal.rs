// SPDX-License-Identifier: Apache-2.0
//! Informal / semistructured names, tested through `parse` via the fluent `assert_informal` /
//! `assert_name` DSL helpers. Cases are lifted from the reservoir samples of the 67.5M
//! verbatim-corpus study: overwhelmingly molecular / DNA-barcoding provisional species
//! `Genus sp. <specimen/culture/BOLD code>`.
//!
//! The design contract this file pins:
//!  * a taxon carrying a provisional designation is a parsed INFORMAL name: its anchor (the taxon
//!    it hangs off), its rank and its verbatim `phrase`;
//!  * a name with a qualified species epithet (cf./aff.) or an indetermined infraspecific rank keeps
//!    its species epithet and `specific_authorship`;
//!  * a determined monomial (`Rhizobium`) stays SCIENTIFIC — not informal.

mod common;
use common::*;
use nameparser::model::{warnings, NamePart, NameType, NomCode, Rank, State};
use nameparser::ParseResult;

// ---- Informal: an anchor + a provisional designation, no species epithet ---------------------

#[test]
fn molecular_provisional_species_with_a_captured_tag() {
    // ~99.8% of the band: genus-anchored, SPECIES rank, a specimen/culture/BOLD code phrase.
    assert_informal("Serratia sp. RE1-2a")
        .taxon("Serratia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. RE1-2a")
        .nothing_else();
    assert_informal("Plasmodium sp. SYBOR9")
        .taxon("Plasmodium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. SYBOR9")
        .nothing_else();
}

#[test]
fn multi_token_specimen_tag_is_captured_as_the_phrase() {
    // The 5.0.0 tag-capture enhancement rescues the ~382k rows whose multi-token trailing tag the
    // 4.2.0 parser dropped (or misread as an author): the whole verbatim tail becomes the phrase.
    assert_informal("Rhizobium sp. RMCC TR1811")
        .taxon("Rhizobium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. RMCC TR1811")
        .nothing_else();
    assert_informal("Ichneumonidae sp. UAM Ento 145060")
        .taxon("Ichneumonidae") // a family, but the parser's best guess is the genus slot (not backbone-validated)
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. UAM Ento 145060")
        .nothing_else();
}

#[test]
fn species_n_with_a_trailing_note_keeps_the_whole_tail_as_the_phrase() {
    // "once a phrase starts, it runs to the end": everything after "(sp|spec|species) N" is part of
    // the phrase, verbatim — so a trailing "(=synonym)" note is NOT split off as a subgenus/epithet.
    // Surfaced by the CoL backend's dwca/17 fixture.
    assert_informal("Dichanthelium species 12 (=chrysopsidifolium)")
        .taxon("Dichanthelium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("species 12 (=chrysopsidifolium)")
        .nothing_else();
}

// ---- The tail runs to the end, authorship included -------------------------------------------

/// An informal name is not fully parsable by definition, so the phrase takes the WHOLE verbatim
/// tail — a trailing author citation included. Until 5.0.0 a year-bearing tail was exempted and
/// routed to `combinationAuthorship` instead, on the theory that it "IS an authorship citation,
/// not a specimen tag". In the 67.5M verbatim corpus that theory holds for barely half the band:
/// of 681 informal names carrying a parsed authorship, 43% were demonstrably spurious on a
/// conservative test — impossible years (`1002`, `2483`, `2951`) or "authors" carrying digits,
/// underscores or slashes — and that undercounts, because collection acronyms like `ZRC` and
/// `MNHN` pass both tests. Worse, the exemption truncated the tag as well:
/// `Rhodococcus sp. 14-2483-1-2` kept only `sp. 14` and invented the year 2483.
///
/// So the tail is now captured whole and nothing is invented. Round-tripping beats structure
/// here: on `Amphicynodon sp. 1 Filhol, 1881` the authorship is the GENUS author anyway — an
/// undetermined species has none — and a caller who wants it can resolve `taxon`.
#[test]
fn a_trailing_author_citation_is_part_of_the_phrase() {
    // No `code` either: the zoological inference keyed off the "Author, year" authorship that no
    // longer exists. Dropping it removes wrong answers rather than a right one — it used to label
    // the plant `Aster sp. Linnaeus, 1753` ZOOLOGICAL, and the alga `Ectocarpus sp. CCAP 1310/114`
    // ZOOLOGICAL off the bogus year 1310 it read out of a culture-collection accession.
    assert_informal("Cantuaria sp. Forster, 1968")
        .taxon("Cantuaria")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. Forster, 1968")
        .nothing_else();
    assert_informal("Amphicynodon sp. 1 Filhol, 1881")
        .taxon("Amphicynodon")
        .rank(Rank::Species)
        .phrase("sp. 1 Filhol, 1881")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    assert_informal("Aster sp. Linnaeus, 1753")
        .taxon("Aster")
        .rank(Rank::Species)
        .phrase("sp. Linnaeus, 1753")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    assert_informal("Anuropus species N. Bruce, 2008")
        .taxon("Anuropus")
        .rank(Rank::Species)
        .phrase("species N. Bruce, 2008")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

/// The misparses the old exemption produced: a digit-bearing specimen or collection code was
/// split into a bogus author + year AND had its tag truncated. Both are now kept verbatim.
#[test]
fn digit_bearing_specimen_codes_are_no_longer_split_into_a_bogus_author() {
    // was: phrase "sp. 14", combinationAuthorship year=2483
    assert_informal("Rhodococcus sp. 14-2483-1-2")
        .taxon("Rhodococcus")
        .rank(Rank::Species)
        .phrase("sp. 14-2483-1-2")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    // was: authors=["ZRC"], year=1999 — ZRC is the Zoological Reference Collection
    assert_informal("Atergatopsis sp. ZRC 1999.0472")
        .taxon("Atergatopsis")
        .rank(Rank::Species)
        .phrase("sp. ZRC 1999.0472")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    // was: authors=["Ccap"], year=1310
    assert_informal("Ectocarpus sp. CCAP 1310/114")
        .taxon("Ectocarpus")
        .rank(Rank::Species)
        .phrase("sp. CCAP 1310/114")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

/// An underscored OTU code is a specimen tag like any other, so it belongs in the phrase.
///
/// `stashTrailingOtuCode` (StripAndStash step 16, `\s+([A-Z0-9]{3,}_\d{3,})$`) amputates such a
/// code into `unparsed` BEFORE tokenising, so the informal tail-capture never saw it: on
/// `Streptomyces sp. NBC_00448` the phrase came back as a bare `"sp."` with `NBC_00448` parked in
/// `unparsed` and the name marked PARTIAL. The underscore was the whole difference —
/// `Streptomyces sp. NBC00448` already captured `"sp. NBC00448"` and parsed COMPLETE.
///
/// That mattered because the 5.x flat `Informal` result had no `unparsed` field, so for the
/// informal band the code was dropped outright. A determined name keeps its epithet and
/// stays `Parsed`, where `unparsed` survives on the `ParsedName` — so the stash is left alone
/// there and only the indet case is diverted to the phrase.
#[test]
fn underscored_otu_codes_are_captured_as_the_phrase_not_stashed_as_unparsed() {
    for (input, phrase) in [
        ("Streptomyces sp. NBC_00448", "sp. NBC_00448"),
        ("Hyalinobatrachium sp. ZSFQ_3906", "sp. ZSFQ_3906"),
        ("Salmonella sp. 2021_1741", "sp. 2021_1741"),
        ("Decapoda sp. KSA_1761", "sp. KSA_1761"),
        ("Limosilactobacillus sp. 252371_901", "sp. 252371_901"),
    ] {
        let genus = input.split(' ').next().unwrap();
        assert_informal(input)
            .taxon(genus)
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
}

/// A DETERMINED name stays `Parsed`, its code the phrase of the binomial like any other strain code
/// (#84; it used to be stashed as `unparsed`, a PARTIAL parse). Guard against widening the
/// diversion above.
#[test]
fn a_determined_name_keeps_its_otu_code_as_phrase() {
    let pn = match nameparser::parse("Oxalis barrelieri XXZ_21243", None, None, None) {
        ParseResult::Parsed(pn) => pn,
        other => panic!("expected Parsed, got {other:?}"),
    };
    assert_eq!(pn.genus.as_deref(), Some("Oxalis"));
    assert_eq!(pn.specific_epithet.as_deref(), Some("barrelieri"));
    assert_eq!(pn.unparsed, None);
    assert_eq!(pn.phrase.as_deref(), Some("XXZ_21243"));
}

/// A catalogue number's `:<digits>` tail belongs to the phrase, not to `publishedInPage`.
///
/// `stripPublishedPage` (StripAndStash step 45, `\s*:\s*(\d+(?:[-–]\d+)?)\s*$`) exists for a
/// trailing page citation — `Anolis marmoratus girafus LAZELL 1964: 377`. Museum and culture
/// catalogue numbers wear the same shape, so `Trachipterus sp. HUMZ:220860` had `220860` filed as
/// a publication page and the phrase truncated to `"sp. HUMZ"`. The number was not lost on the
/// `ParsedName`, but the 5.x flat `Informal` result had no `publishedInPage` field either, so the
/// informal band lost it — the third field to hit that projection after the authorship
/// and the OTU code.
///
/// The verbatim separator is restored, so `MIB:SASS:0006` comes back whole.
#[test]
fn a_catalogue_numbers_colon_tail_stays_in_the_phrase() {
    for (input, phrase) in [
        ("Trachipterus sp. HUMZ:220860", "sp. HUMZ:220860"),
        ("Prevotella sp. CAG:1031", "sp. CAG:1031"),
        ("Devario sp. CBM:ZF:11302", "sp. CBM:ZF:11302"),
        ("Ageratum sp. MIB:SASS:0006", "sp. MIB:SASS:0006"),
        ("Opistognathus sp. BSKU:121417", "sp. BSKU:121417"),
    ] {
        let genus = input.split(' ').next().unwrap();
        assert_informal(input)
            .taxon(genus)
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
}

/// A strain identifier on a DETERMINED binomial is the phrase, not a page and not an author.
///
/// `Bacteroides caccae CAG21` already stashed `CAG21` as its phrase via `stashTrailingStrainCode`
/// (step 9), but the far commoner written form `CAG:21` — a co-abundance-gene-group MAG bin — was
/// not in that step's character class, so it fell through 36 steps to `stripPublishedPage` and was
/// split into a bogus author `CAG` AND a bogus page `21`. Both spellings now behave alike.
#[test]
fn a_colon_separated_strain_code_on_a_binomial_is_the_phrase() {
    for (input, phrase) in [
        ("Bacteroides caccae CAG:21", "CAG:21"),
        ("Streptococcus salivarius CAG:79", "CAG:79"),
        ("Ligilactobacillus ruminis CAG:367", "CAG:367"),
        // the pre-existing glued spelling, unchanged
        ("Bacteroides caccae CAG21", "CAG21"),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.phrase.as_deref(), Some(phrase), "phrase for {input:?}");
        assert_eq!(pn.published_in_page, None, "page for {input:?}");
        assert!(
            pn.combination_authorship.authors.is_empty(),
            "no author should be invented for {input:?}, got {:?}",
            pn.combination_authorship.authors
        );
    }
}

/// gbif/name-parser-rust#16: the same treatment for a DIGIT-LEADING code. Java's strain-code
/// alternatives both require a leading letter, so `Genus species <number>` fell through to the
/// authorship parser, which silently dropped a 1-2 digit number, read a 3-4 digit one as a
/// publication year, and split `5a` into a dropped `5` plus a fabricated author `a` — in every
/// case returning `SCIENTIFIC`/`COMPLETE` with an empty `unparsed` and a canonical string
/// identical to a DIFFERENT real taxon (CatalogueOfLife/checklistbank#1725).
#[test]
fn a_digit_leading_strain_code_on_a_binomial_is_the_phrase() {
    for (input, phrase) in [
        // the ArchisBotany accession groupings from the issue
        ("Prunus domestica 6", "6"),
        ("Prunus domestica 5a", "5a"),
        ("Prunus domestica 5b", "5b"),
        ("Prunus domestica 6/12", "6/12"),
        ("Quercus robur 3/4", "3/4"),
        ("Abies alba 12", "12"),
        ("Abies alba 12a", "12a"),
        // microbial strain designations, the bulk of the band in the verbatim corpus
        ("Escherichia coli 18-41", "18-41"),
        ("Acinetobacter baumannii 1237893", "1237893"),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.phrase.as_deref(), Some(phrase), "phrase for {input:?}");
        assert_eq!(pn.type_, NameType::Informal, "type for {input:?}");
        assert!(
            pn.combination_authorship.authors.is_empty()
                && pn.combination_authorship.year.is_none(),
            "no authorship should be invented for {input:?}, got {:?}",
            pn.combination_authorship
        );
    }
    // behind a higher taxon's organism label the label opens the phrase: no epithet "bacterium"
    for (input, taxon, phrase) in [
        (
            "Actinomycetota bacterium 4327",
            "Actinomycetota",
            "bacterium 4327",
        ),
        (
            "Bacteroidetes bacterium 20/6",
            "Bacteroidetes",
            "bacterium 20/6",
        ),
        (
            "Lachnospiraceae bacterium 47-T17",
            "Lachnospiraceae",
            "bacterium 47-T17",
        ),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
}

/// A single full stop closing the string is sentence punctuation, not part of the code — without
/// tolerating it, one character was enough to put the name back on the truncation path.
#[test]
fn a_full_stop_after_the_code_does_not_defeat_the_capture() {
    for (input, phrase) in [
        ("Prunus domestica 6.", "6"),
        ("Bacteroides caccae CAG21.", "CAG21"),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.phrase.as_deref(), Some(phrase), "phrase for {input:?}");
        assert_eq!(pn.type_, NameType::Informal, "type for {input:?}");
    }
}

/// A NUMBERED indeterminate infraspecific under a named species — `Abies alba var. 3`. The
/// designation used to reach the authorship parser and be dropped there (a 3-4 digit one became a
/// bogus year), so every numbered variety of a species rendered as the same bare
/// "Abies alba var.". The marker itself stays out of the phrase: `rank` already carries it and the
/// formatter re-emits it, so the input still round-trips.
#[test]
fn a_numbered_indeterminate_infraspecific_keeps_its_designation() {
    for (input, rank, phrase) in [
        ("Abies alba var. 3", Rank::Variety, "3"),
        ("Abies alba var 3", Rank::Variety, "3"),
        ("Abies alba subsp. 7", Rank::Subspecies, "7"),
        ("Abies alba f. 2", Rank::Form, "2"),
        // the tokenizer splits "3a" into NUMBER + WORD; the lowercase tail is designation, not author
        ("Abies alba var. 3a", Rank::Variety, "3a"),
        // …and the letters-and-digits spelling
        ("Abies alba var. B12", Rank::Variety, "B12"),
        (
            "Erronea caurica ssp. 1-CPM-2005",
            Rank::Subspecies,
            "1-CPM-2005",
        ),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.rank, rank, "rank for {input:?}");
        assert_eq!(pn.phrase.as_deref(), Some(phrase), "phrase for {input:?}");
        assert_eq!(pn.type_, NameType::Informal, "type for {input:?}");
        assert!(
            pn.combination_authorship.authors.is_empty()
                && pn.combination_authorship.year.is_none(),
            "no authorship should be invented for {input:?}"
        );
    }
    // A designation AND a real authorship coexist: the phrase takes only what AuthorshipSplit
    // left in the name section.
    let pn = match nameparser::parse("Abies alba subsp. 7 Mill.", None, None, None) {
        ParseResult::Parsed(pn) => pn,
        other => panic!("expected Parsed, got {other:?}"),
    };
    assert_eq!(pn.phrase.as_deref(), Some("7"));
    assert_eq!(pn.combination_authorship.authors, vec!["Mill.".to_string()]);
}

/// The designation capture must not steal a real epithet. `var. 4-lineata` is a numeral-prefixed
/// epithet that `has_infraspecific_epithet_after` does not recognise (it starts with a digit), but
/// the ordinary epithet path does — found by the 6.4M-name COL corpus diff. A bare trailing marker
/// with nothing after it, and a marker followed by an author, are both untouched too.
#[test]
fn the_designation_capture_leaves_epithets_and_authors_alone() {
    assert_name("Benthogone rosea var. 4-lineata R. Perrier, 1896")
        .infra_species("Benthogone", "rosea", Rank::Variety, "4-lineata")
        .comb_authors(Some("1896"), &["R.Perrier"])
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    for (input, author) in [
        ("Abies alba var.", None),
        ("Abies alba var. Mill.", Some("Mill.")),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.phrase, None, "phrase for {input:?}");
        assert_eq!(
            pn.combination_authorship.authors,
            author.map(|a| vec![a.to_string()]).unwrap_or_default(),
            "authors for {input:?}"
        );
    }
}

/// An indeterminate INFRAGENERIC or INFRASPECIFIC name, numbered: the rank marker in the epithet
/// slot is not an epithet, so `<marker> <code>` is the phrase and the rank comes from the marker.
/// `Allium sect 1` used to render "Allium 1" (marker lost); the dotted `Allium sect. 1` and
/// `Allium subg. 3` lost the whole tail and came back as a plain SCIENTIFIC "Allium".
#[test]
fn an_indeterminate_rank_marker_name_keeps_its_marker_and_its_number() {
    // An infraspecific marker's rank IS applied; an infrageneric one's is not — at an
    // infrageneric rank Assemble would read the lone remaining word as the infrageneric EPITHET,
    // leaving "Allium sect 1" with no genus at all. The marker survives in the phrase regardless.
    for (input, rank, phrase) in [
        ("Allium var 3", Rank::Variety, "var 3"),
        ("Trachelomonas strain T101", Rank::Strain, "strain T101"),
    ] {
        assert_informal(input)
            .taxon(input.split(' ').next().unwrap())
            .taxon_rank(Rank::Genus)
            .rank(rank)
            .phrase(phrase)
            .nothing_else();
    }
    // The infrageneric spellings, dotted and not: the taxon stays an UNRANKED uninomial (see the
    // rank note above), with the whole marker+number tail in the phrase, and the input
    // round-trips.
    for (input, phrase) in [
        ("Allium sect 1", "sect 1"),
        ("Allium sect. 1", "sect. 1"),
        ("Allium subg. 3", "subg. 3"),
    ] {
        assert_informal(input)
            .taxon("Allium")
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
}

/// The one digit-leading shape that is NOT stashed: a bare `1xxx`/`2xxx` is a publication year,
/// and keeping it there preserves the pre-#16 reading (Java's `DIGITS_ONLY` guard's stated intent,
/// narrowed to the only shape that can actually be a year).
#[test]
fn a_bare_trailing_year_on_a_binomial_is_still_a_year() {
    for (input, year) in [
        ("Prunus domestica 1888", "1888"),
        ("Xanthomonas eucalypti 1974", "1974"),
    ] {
        let pn = match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => pn,
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        };
        assert_eq!(pn.phrase, None, "phrase for {input:?}");
        assert_eq!(
            pn.combination_authorship.year.as_deref(),
            Some(year),
            "year for {input:?}"
        );
    }
}

/// A numeral-prefixed Latin epithet (`7-maculatus`, `11-punctata`) is a real epithet the tokenizer
/// glues into one word — it must not be mistaken for a strain code.
#[test]
fn a_numeral_prefixed_epithet_is_not_a_strain_code() {
    assert_name("Episyron rufipes 7-maculatus")
        .infra_species(
            "Episyron",
            "rufipes",
            Rank::InfraspecificName,
            "7-maculatus",
        )
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    assert_name("Coccinella 2-pustulata")
        .species("Coccinella", "2-pustulata")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
}

/// An indeterminate `Genus species <n>` keeps its marker in the phrase — the strain-code path must
/// not reach in and strip the number on its own, which would render "Allium 1".
#[test]
fn an_indeterminate_species_marker_keeps_its_marker_in_the_phrase() {
    for (input, taxon, phrase) in [
        ("Allium species 1", "Allium", "species 1"),
        ("Allium spec 1", "Allium", "spec 1"),
        // the uppercase code path gains the marker back too: this was "NIWAV423C" alone.
        (
            "Abyssoninoe species NIWAV423C",
            "Abyssoninoe",
            "species NIWAV423C",
        ),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
}

/// A page reference is the tail of a PUBLICATION citation, so it must follow a year. Without one,
/// a `:<digits>` tail is an identifier — `Bacteroides caccae CAG:21` was filed as page 21.
#[test]
fn a_colon_digits_tail_with_no_year_is_not_a_published_page() {
    let input = "Bacteroides caccae CAG:21";
    match nameparser::parse(input, None, None, None) {
        ParseResult::Parsed(pn) => {
            assert_eq!(pn.published_in_page, None, "page for {input:?}")
        }
        other => panic!("expected `{input}` to be Parsed, got {other:?}"),
    }
}

/// The mycological sanctioning colon is untouched by the widened strain-code class — it carries
/// dots and spaces the class does not admit.
#[test]
fn the_sanctioning_author_colon_still_works() {
    assert_name("Agaricus campestris L. : Fr.")
        .species("Agaricus", "campestris")
        .comb_authors(None, &["L."])
        .sanct_author("Fr.")
        .nothing_else();
}

/// A DETERMINED name keeps the page strip: it stays `Parsed`, so `publishedInPage` survives on the
/// `ParsedName` and nothing is lost. Crucially this leaves GENUINE page citations alone — including
/// the tight `1933:54` form that carries no space after the colon, which no spacing rule could
/// separate from `CAG:21`; the year is what tells them apart.
#[test]
fn a_determined_name_keeps_its_published_page() {
    for (input, page) in [
        ("Anolis marmoratus girafus LAZELL 1964: 377", "377"),
        ("Anguis maculata Linnaeus, 1758: 228", "228"),
        ("Raphitydeus Thor 1933:54", "54"),
    ] {
        match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => {
                assert_eq!(
                    pn.published_in_page.as_deref(),
                    Some(page),
                    "publishedInPage for {input:?}"
                );
                assert_eq!(pn.phrase, None, "phrase for {input:?}");
            }
            other => panic!("expected `{input}` to be Parsed, got {other:?}"),
        }
    }
}

/// The phrase of a provisional species is its verbatim tail: anchor + `" "` + `phrase` reproduces
/// the input exactly.
#[test]
fn anchor_plus_phrase_round_trips_the_input() {
    for input in [
        "Cantuaria sp. Forster, 1968",
        "Rhodococcus sp. 14-2483-1-2",
        "Atergatopsis sp. ZRC 1999.0472",
        "Amphicynodon sp. 1 Filhol, 1881",
        "Rhizobium sp. RMCC TR1811",
        "Allium sp. 1",
        "Streptomyces sp. NBC_00448",
        "Salmonella sp. 2021_1741",
        "Trachipterus sp. HUMZ:220860",
        "Ageratum sp. MIB:SASS:0006",
    ] {
        match nameparser::parse(input, None, None, None) {
            ParseResult::Parsed(pn) => {
                let anchor = pn
                    .anchor()
                    .and_then(|a| a.canonical_name_without_authorship())
                    .unwrap_or_default();
                let round_tripped =
                    format!("{anchor} {}", pn.phrase.as_deref().unwrap_or_default());
                assert_eq!(round_tripped, input, "round-trip mismatch for {input:?}");
            }
            other => panic!("expected `{input}` to parse, got {other:?}"),
        }
    }
}

#[test]
fn australian_herbarium_locality_convention() {
    // "Genus sp. <Locality>" — the type-specimen-based convention; the locality becomes the phrase
    // instead of the 4.2.0 parser's misread "author Rocky Creek".
    assert_informal("Elaeocarpus sp. Rocky Creek")
        .taxon("Elaeocarpus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. Rocky Creek")
        .nothing_else();
}

#[test]
fn numbered_placeholder() {
    // Phrase leading tokens are dominated by bare numbers (sp. 1, sp. 2, …).
    assert_informal("Allium sp. 1")
        .taxon("Allium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. 1")
        .nothing_else();
}

#[test]
fn bare_genus_sp_captures_the_marker_as_phrase() {
    // A bare "Genus sp." — indeterminate, no distinguishing tag, but the verbatim marker is still
    // the phrase (uniform taxon+phrase round-trip). It stays INDETERMINED-flagged (asserted in the
    // name_tokens unit test); here we lock the phrase == the bare marker.
    assert_informal("Rhizobium sp.")
        .taxon("Rhizobium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp.")
        .nothing_else();
}

#[test]
fn single_uppercase_letter_designator() {
    // "Genus sp. E" — a single-letter informal designator captured as the phrase.
    assert_informal("Bryozoan sp. E")
        .taxon("Bryozoan")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. E")
        .nothing_else();
}

#[test]
fn molecular_provisional_species_keep_the_whole_biological_annotation_tail() {
    // NCBI / genetic-database style: everything after "sp." is a strain / pathovar / biovar /
    // serotype / host-association annotation, NOT nomenclature — so the whole verbatim tail
    // (marker included) becomes the phrase and the anchor stays the bare genus.
    // A phytoplasma (a bacterium) named after its host plant is no species of the plant genus:
    // the host is no anchor, as GNA has it.
    for name in [
        "Solanum sp. phytoplasma",
        "Citrus sp. phytoplasma",
        "Alstroemeria sp. phytoplasma",
    ] {
        assert_unparsable(name, NameType::Other);
    }
    // pathovar
    assert_informal("Xanthomonas sp. pv. citri")
        .taxon("Xanthomonas")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. pv. citri")
        .nothing_else();
    // biovar
    assert_informal("Pseudomonas sp. biovar 2")
        .taxon("Pseudomonas")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. biovar 2")
        .nothing_else();
    // strain designation
    assert_informal("Bacillus sp. strain ATCC 12345")
        .taxon("Bacillus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. strain ATCC 12345")
        .nothing_else();
}

// ---- A species epithet is present: kept, with its authorship --------------------------------

#[test]
fn cf_binomial_stays_parsed_with_its_qualifier() {
    // A complete binomial that was only "informal" via an open-nomenclature qualifier — the
    // qualifier is an annotation (epithetQualifier), not a reclassification.
    assert_name("Salicornia cf. patula")
        .species("Salicornia", "patula")
        .type_(NameType::Informal)
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .nothing_else();
}

/// A genus repeated after the qualifier is the same name written longhand: `Sorex cf. S. shinto`
/// is `Sorex cf. shinto`. The repetition — abbreviated (`S.`, `D.`) or spelled out — used to trip
/// the "capitalised word starts the authorship" boundary, so the whole binomial collapsed into a
/// uninomial with the invented author `S.shinto`, losing the epithet entirely. 83 of the 132
/// `Genus cf. Capitalised …` names in a 2.55M verbatim sample are this shape.
#[test]
fn a_genus_repeated_after_cf_is_skipped_not_read_as_an_author() {
    for (input, genus, epithet) in [
        ("Sorex cf. S. shinto", "Sorex", "shinto"),
        ("Sorex cf. Sorex shinto", "Sorex", "shinto"),
        ("Melanerpes cf. M. carolinus", "Melanerpes", "carolinus"),
        ("Diurodrilus cf. D. dohrni", "Diurodrilus", "dohrni"),
        ("Microtus cf. Microtus arvalis", "Microtus", "arvalis"),
        (
            "Archaeolagus cf. A. macrocephalus",
            "Archaeolagus",
            "macrocephalus",
        ),
        (
            "Eucytherura cf. Eucytherura complexa",
            "Eucytherura",
            "complexa",
        ),
    ] {
        assert_name(input)
            .species(genus, epithet)
            .type_(NameType::Informal)
            .qualifiers(&[(NamePart::Specific, "cf.")])
            .nothing_else();
    }
    // aff. behaves identically, keeping its own qualifier text
    assert_name("Soergelia aff. S. mayfieldi")
        .species("Soergelia", "mayfieldi")
        .type_(NameType::Informal)
        .qualifiers(&[(NamePart::Specific, "aff.")])
        .nothing_else();
}

/// Boundary: only a REPETITION of the anchor genus is skipped. A different capitalised word after
/// the qualifier is a genuinely different taxon — `Veneridae cf. Phacosoma sp` anchors on a family
/// and compares to another genus, `Onthophagus cf. Aphodius` compares two genera with no epithet at
/// all — so those keep their current reading rather than having an epithet invented for them.
/// #233: a capitalised epithet after a qualifier is put in lower case on evidence, a Latin ending or
/// an author after it, and the qualifier doubts it; a word without is the genus compared with.
#[test]
fn a_capitalised_epithet_after_a_qualifier() {
    assert_name("Phrynopus cf. Barlenae")
        .species("Phrynopus", "barlenae")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::CAPITALISED_EPITHET])
        .nothing_else();
    assert_name("Teucrium cf. Cyprium Boiss.")
        .species("Teucrium", "cyprium")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .comb_authors(None, &["Boiss."])
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::CAPITALISED_EPITHET])
        .nothing_else();
    assert_informal("Pristimantis cf. Ventrimarmoratus")
        .taxon("Pristimantis")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf. Ventrimarmoratus")
        .nothing_else();
}

#[test]
fn a_different_genus_after_cf_is_not_skipped() {
    // No species epithet is reachable: the qualifier opens the informal phrase, which keeps the
    // other taxon verbatim. Pinned here so the skip cannot widen onto them.
    assert_informal("Onthophagus cf. Aphodius")
        .taxon("Onthophagus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf. Aphodius")
        .nothing_else();
    assert_informal("Eudoxia cf. Chelophyes contorta")
        .taxon("Eudoxia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf. Chelophyes contorta")
        .nothing_else();
    assert_informal("Acroceridae aff. Terphis sp. SLW-2002")
        .taxon("Acroceridae")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("aff. Terphis sp. SLW-2002")
        .nothing_else();
}

#[test]
fn aff_binomial_with_authorship_stays_parsed() {
    // aff. on a complete binomial WITH authorship — the clearest reason it stayed Parsed in 5.x: the
    // flat Informal result could not represent the species-level authorship.
    assert_name("Turritella aff. adulterata Deshayes 1820-1851")
        .species("Turritella", "adulterata")
        .comb_authors(Some("1820"), &["Deshayes"])
        .qualifiers(&[(NamePart::Specific, "aff.")])
        .type_(NameType::Informal)
        .warning(&[
            "authorship year was extract but originally was a year range or other form of year",
        ])
        .nothing_else();
}

#[test]
fn aff_binomial_with_a_bracketed_non_note() {
    // CLB verbatim corpus: a misapplication note in square brackets after an aff. binomial. The
    // brackets are dropped and "non Vierh." lands in the taxonomic note — not in the authorship,
    // and not swallowed into an informal phrase.
    assert_name("Heliotropium aff. wagneri [non Vierh.]")
        .species("Heliotropium", "wagneri")
        .qualifiers(&[(NamePart::Specific, "aff.")])
        .sensu("non Vierh.")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn near_binomial_stays_parsed_with_its_qualifier() {
    // "near" is an open-nomenclature qualifier synonymous with aff. ("Poa near pratensis" = a Poa
    // near/affinis pratensis). Like cf./aff. it annotates a complete binomial, so the name stays
    // Parsed (type INFORMAL) with the qualifier in epithetQualifier — but as a full English word it
    // is stored verbatim, with NO synthesised trailing dot (unlike the abbreviations cf./aff.).
    assert_name("Poa near pratensis")
        .species("Poa", "pratensis")
        .type_(NameType::Informal)
        .qualifiers(&[(NamePart::Specific, "near")])
        .nothing_else();
}

#[test]
fn infraspecific_indeterminate_stays_parsed() {
    // "Salix alba subsp. B" has a species epithet ("alba"), so it keeps it — the 5.x flat Informal result
    // could not hold an infraspecific-level designation hanging off a determined species.
    assert_name("Salix alba subsp. B")
        .infra_species("Salix", "alba", Rank::Subspecies, "B")
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
}

#[test]
fn binomial_with_a_trailing_annotation_currently_stays_parsed() {
    // "Persea americana phytoplasma" is a phytoplasma named after its host plant (a complete
    // binomial): no anchor, OTHER like the "Genus sp. phytoplasma" cases above.
    assert_unparsable("Persea americana phytoplasma", NameType::Other);
}

#[test]
fn binomial_with_a_species_n_tag_stays_parsed_keeping_the_phrase() {
    // "Genus epithet species N" / "Genus epithet sp. N" — a placeholder tag appended to a binomial.
    // The species epithet is present, so it stays Parsed; the trailing tag is preserved as the phrase
    // (type INFORMAL) rather than reading "species"/"sp" as a (blacklisted) infraspecific epithet and
    // dropping the number. Surfaced by the CoL backend's dwca/17 fixture.
    assert_name("Dichanthelium chrysopsidifolium species 12")
        .species("Dichanthelium", "chrysopsidifolium")
        .type_(NameType::Informal)
        .phrase("species 12")
        .nothing_else();
    assert_name("Dichanthelium chrysopsidifolium sp. 12")
        .species("Dichanthelium", "chrysopsidifolium")
        .type_(NameType::Informal)
        .phrase("sp. 12")
        .nothing_else();
}

#[test]
fn bare_determined_genus_stays_parsed_scientific() {
    // "Rhizobium" alone is a determined SCIENTIFIC monomial — NOT informal (no provisional marker).
    assert_name("Rhizobium")
        .monomial("Rhizobium")
        .type_(NameType::Scientific)
        .nothing_else();
}

// ---- Monomial-aggregate / lineage groupings: anchored → informal, anchorless → OTHER -----------

#[test]
fn monomial_aggregate_groups_are_rescued_to_informal() {
    // 5.0.0 rescue (see pipeline::preflight): an anchored monomial-aggregate (group/complex) or a
    // clean-genus "-lineage" becomes an informal name — the monomial is the anchor, the marker the phrase.
    assert_informal("Bartonella group")
        .taxon("Bartonella")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .phrase("group")
        .nothing_else();
    assert_informal("Vermistella-lineage")
        .taxon("Vermistella")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .phrase("lineage")
        .nothing_else();
}

#[test]
fn anchorless_clade_and_code_labels_are_unparsable_other() {
    // Anchorless phylogenetic clade labels ("Unnamed clade") and OTU-/strain-code lineage stems
    // ("NC12A-lineage") have no clean single-taxon anchor → Unparsable(OTHER).
    for input in [
        "Amauropeltoid clade",
        "Unnamed clade",
        "NC12A-lineage",
        "he2-lineage",
    ] {
        match nameparser::parse(input, None, None, None) {
            ParseResult::Unparsable(e) => assert_eq!(
                e.type_,
                NameType::Other,
                "`{input}` should be Unparsable(OTHER)"
            ),
            other => panic!("expected `{input}` Unparsable(OTHER), got {other:?}"),
        }
    }
}

// ---- Not informal: "spec" as a genuine species epithet ---------------------------------------

#[test]
fn bare_spec_with_an_authorship_is_a_real_epithet() {
    // A handful of zoologists have actually published `spec` as a specific epithet. COL carries
    // nine of them; they are written WITHOUT the abbreviation dot and — unlike a provisional
    // `Genus spec.` — always carry an authorship. Both signals together (bare marker + a real
    // authorship) mark the word as the epithet rather than an indet marker.
    assert_name("Hemicloeina spec Platnick, 2002")
        .species("Hemicloeina", "spec")
        .comb_authors(Some("2002"), &["Platnick"])
        .nothing_else();
}

#[test]
fn bare_spec_is_a_real_epithet_with_a_yearless_authorship_too() {
    // No zoological year needed — a botanical-style authorship is just as good a signal.
    assert_name("Zygonyx spec Dijkstra & Kipping")
        .species("Zygonyx", "spec")
        .comb_authors(None, &["Dijkstra", "Kipping"])
        .nothing_else();
}

#[test]
fn the_spec_epithet_rescue_needs_both_a_missing_dot_and_an_authorship() {
    // Regression guards on the two signals the rescue above hinges on — each of these fails if
    // the rule is widened. The dot makes it an abbreviation, so it stays a provisional marker —
    // and the authorship, no longer needed to mark an epithet, rides along in the phrase…
    assert_informal("Hemicloeina spec. Platnick, 2002")
        .taxon("Hemicloeina")
        .rank(Rank::Species)
        .phrase("spec. Platnick, 2002")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    // …and with no authorship there is nothing to say the word is an epithet.
    assert_informal("Globigerina spec")
        .taxon("Globigerina")
        .rank(Rank::Species)
        .phrase("spec")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    // `sp` is deliberately NOT rescued: a dot-less `sp` is overwhelmingly a sloppy `sp.`, so
    // even a real `Genus sp Author, Year` (they exist) stays indeterminate.
    assert_informal("Megakhosara sp Sharov, 1961")
        .taxon("Megakhosara")
        .rank(Rank::Species)
        .phrase("sp Sharov, 1961")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

#[test]
fn a_designation_after_sp_behind_a_species_epithet_keeps_the_marker() {
    // a digit-led word is a designation like a number, and the marker stays in the phrase
    assert_name("Euxoa idahoensis sp. 1clay")
        .species("Euxoa", "idahoensis")
        .phrase("sp. 1clay")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn a_code_or_letter_after_sp_behind_a_species_epithet_is_its_phrase() {
    assert_name("Abies alba sp. JGP0404")
        .species("Abies", "alba")
        .phrase("sp. JGP0404")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Bacillus cereus group sp. FL70")
        .binomial("Bacillus", None, "cereus", Rank::SpeciesAggregate)
        .phrase("sp. FL70")
        .type_(NameType::Informal)
        .nothing_else();
}

/// #102, #244: a suffix of capitals belongs to the name part it is glued to, `Bacillus_BF` is one of
/// the genera GTDB splits Bacillus into. Such a taxon is no regular scientific name: the name is
/// informal, anchored on the taxon it was split from. With the bacterial code or without, the same
/// suffixes are used elsewhere in the tree.
#[test]
fn a_gtdb_name_is_informal_and_anchored_on_the_taxon_it_was_split_from() {
    fn anchor(input: &str) -> (String, Rank) {
        let ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
            panic!("parsed: {input}");
        };
        let a = pn.anchor().expect("anchor");
        (a.canonical_name().unwrap_or_default(), a.rank)
    }
    assert_name_hinted(
        "Bacillus_BF",
        None,
        Some(Rank::Genus),
        Some(NomCode::Bacterial),
    )
    .monomial_rank("Bacillus_BF", Rank::Genus)
    .code(NomCode::Bacterial)
    .type_(NameType::Informal)
    .nothing_else();
    assert_name("Bacillus_BF")
        .monomial("Bacillus_BF")
        .type_(NameType::Informal)
        .nothing_else();
    assert_eq!(
        anchor("Bacillus_BF"),
        ("Bacillus".to_string(), Rank::Unranked)
    );
    assert_name("Bacillaceae_B")
        .monomial_rank("Bacillaceae_B", Rank::Family)
        .type_(NameType::Informal)
        .nothing_else();
    assert_eq!(
        anchor("Bacillaceae_B"),
        ("Bacillaceae".to_string(), Rank::Family)
    );
    // on the genus or epithet of a binomial
    for (input, genus, epithet, anchored) in [
        (
            "Pseudomonas_E putida",
            "Pseudomonas_E",
            "putida",
            "Pseudomonas putida",
        ),
        (
            "Streptococcus mitis_I",
            "Streptococcus",
            "mitis_I",
            "Streptococcus mitis",
        ),
        (
            "Haemophilus_A parahaemolyticus_B",
            "Haemophilus_A",
            "parahaemolyticus_B",
            "Haemophilus parahaemolyticus",
        ),
    ] {
        assert_name(input)
            .species(genus, epithet)
            .type_(NameType::Informal)
            .nothing_else();
        assert_eq!(canonical(input), input);
        assert_eq!(anchor(input), (anchored.to_string(), Rank::Species));
    }
    // the unnamed species GTDB places in a genus, its genome assembly the phrase
    for (input, genus, anchored) in [
        ("Pseudomonas_E sp002874965", "Pseudomonas_E", "Pseudomonas"),
        (
            "Acidaminococcus sp000437815",
            "Acidaminococcus",
            "Acidaminococcus",
        ),
    ] {
        let phrase = input.split_once(' ').unwrap().1;
        assert_name(input)
            .genus_rank(genus, Rank::Species)
            .phrase(phrase)
            .type_(NameType::Informal)
            .warning(&[nameparser::model::warnings::INDETERMINED])
            .nothing_else();
        assert_eq!(canonical(input), input);
        assert_eq!(anchor(input), (anchored.to_string(), Rank::Genus));
    }
    // a code in the genus' place is no genus
    assert_unparsable_no_code("UBA1847 sp013042375", NameType::Other);
    assert_unparsable_no_code("UBA11359_C", NameType::Other);
    // a lower-case label or one with digits is no GTDB suffix
    assert_name("Nesomyrmex madecassus_01m")
        .species("Nesomyrmex", "madecassus_01m")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
}

/// #108: a numbered label after a uninomial is an informal name of an unnamed group, the uninomial
/// its anchor and the label its phrase. The number was dropped (`Spirochaeta 2` → `Spirochaeta`) or
/// went into the authorship with the word before it (`Barea Subgroup 4` → author `Subgroup`).
#[test]
fn a_numbered_label_after_a_uninomial_is_its_phrase() {
    assert_informal_hinted("Spirochaeta 2", None, Some(Rank::Genus), None)
        .taxon("Spirochaeta")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Genus)
        .phrase("2")
        .nothing_else();
    assert_informal_hinted(
        "Barea Subgroup 4",
        None,
        Some(Rank::Tribe),
        Some(NomCode::Zoological),
    )
    .taxon("Barea")
    .taxon_rank(Rank::Tribe)
    .rank(Rank::Tribe)
    .phrase("Subgroup 4")
    .code(NomCode::Zoological)
    .nothing_else();
    assert_informal_hinted(
        "Acidobacteriaceae (Subgroup 1)",
        None,
        Some(Rank::Family),
        None,
    )
    .taxon("Acidobacteriaceae")
    .taxon_rank(Rank::Family)
    .rank(Rank::Family)
    .phrase("(Subgroup 1)")
    .nothing_else();
    for (input, taxon, phrase) in [
        ("Phakellia 508 (Qld Mus.)", "Phakellia", "508 (Qld Mus.)"),
        ("Allograpta 75-6", "Allograpta", "75-6"),
        ("Nostoc SAG 60.79", "Nostoc", "SAG 60.79"),
        ("Cryptosporidium Pig 1", "Cryptosporidium", "Pig 1"),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
    // an unnamed genus is of rank GENUS (#174)
    assert_informal("Acrocirridae gen. 1 KJO-2009")
        .taxon("Acrocirridae")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Genus)
        .phrase("gen. 1 KJO-2009")
        .nothing_else();
    // a genomospecies is a species of the genus
    assert_informal("Acinetobacter genomosp. 3")
        .taxon("Acinetobacter")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("genomosp. 3")
        .nothing_else();
    // the authorship joins the phrase, as on a provisional species
    assert_informal_hinted("Curculio 13", Some("Geoffroy"), None, None)
        .taxon("Curculio")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("13 Geoffroy")
        .nothing_else();
    assert_informal_hinted("Pero Group 4", Some("Poole, 1987"), None, None)
        .taxon("Pero")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("Group 4 Poole, 1987")
        .nothing_else();
}

/// #108: a numbered group with no taxon before it has no anchor; it stands for an unnamed group of
/// its parent, as `Rissooidea indet. 1` does.
#[test]
fn a_numbered_group_without_a_taxon_is_a_placeholder() {
    for input in [
        "Subgroup 10",
        "Morphotype 1",
        "Genotype 3",
        "Genus Novum 10",
        "Genus nov. (2)",
        // the word Genus joined to its number (#240)
        "Genus_01 sp_01",
        "Genus_01",
        "Genus-01 sp-01",
        // an indet marker with nothing before it (#245): it was the genus "Sp", the number dropped
        "Sp. 12",
        "sp. 16",
        "Spec. 1",
        "Sp.",
        "Species 1",
    ] {
        assert_unparsable(input, NameType::Placeholder);
    }
    // an epithet after the marker makes it an abbreviated genus
    assert_name("Sp. albiflora")
        .species("Sp.", "albiflora")
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::ABBREVIATED_GENUS])
        .nothing_else();
}

/// #108's boundaries: a plausible year after a uninomial is still the year of an authorship, and a
/// numeral epithet still an epithet.
#[test]
fn a_year_or_a_numeral_epithet_after_a_uninomial_stays() {
    assert_name("Azotobacter 1901")
        .monomial("Azotobacter")
        .comb_authors(Some("1901"), &[])
        .nothing_else();
    assert_name("Leptura 4pustulata")
        .species("Leptura", "4pustulata")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    assert_name_auth("Callidium 2 fasciatum", "Zimsen, 1964")
        .species("Callidium", "2-fasciatum")
        .comb_authors(Some("1964"), &["Zimsen"])
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
}

#[test]
fn an_unnamed_genus_after_its_taxon_is_the_phrase() {
    // `gen.` and its designation, read as the species `gen` and an author before (#174)
    for (input, rank, phrase) in [
        ("Carabidae gen. sp.", Rank::Species, "gen. sp."),
        (
            "Amblyopinina gen. sp. 83 JJS-2019",
            Rank::Species,
            "gen. sp. 83 JJS-2019",
        ),
        (
            "Elachistidae gen. elachJanzen01 sp. Janzen592",
            Rank::Species,
            "gen. elachJanzen01 sp. Janzen592",
        ),
        (
            "Braconidae gen. n. sp. JS10_00530",
            Rank::Species,
            "gen. n. sp. JS10_00530",
        ),
        (
            "Entiminae gen. 3 stolidus",
            Rank::Species,
            "gen. 3 stolidus",
        ),
        ("Carabidae gen. 3", Rank::Genus, "gen. 3"),
        (
            "Tachinidae gen. tachinidWood18",
            Rank::Genus,
            "gen. tachinidWood18",
        ),
    ] {
        assert_informal(input)
            .taxon(input.split(' ').next().unwrap())
            .taxon_rank(Rank::Genus)
            .rank(rank)
            .phrase(phrase)
            .nothing_else();
        let pn = nameparser::parse_name(input, None, None, None).unwrap();
        assert_eq!(pn.canonical_name().as_deref(), Some(input));
    }

    // a genus-group name after `gen.` is an infrageneric name, unranked as after `unr.`
    assert_name("Achatinella gen. Baldwinia Ancey, 1899")
        .infrageneric_at("Achatinella", Rank::InfragenericName, "Baldwinia")
        .comb_authors(Some("1899"), &["Ancey"])
        .nothing_else();
    assert_name("Plusiocampa gen. Pentachaetocampa")
        .infrageneric_at("Plusiocampa", Rank::InfragenericName, "Pentachaetocampa")
        .nothing_else();
    // …but with only a year after it, the word is the genus's author
    assert_name_hinted(
        "Aegeria gen. Fabricius, 1807",
        None,
        Some(Rank::Genus),
        None,
    )
    .monomial_rank("Aegeria", Rank::Genus)
    .comb_authors(Some("1807"), &["Fabricius"])
    .nothing_else();
    // a bare `gen.` labels the genus
    assert_name("Ojrotella gen.")
        .monomial_rank("Ojrotella", Rank::Genus)
        .nothing_else();
}

#[test]
fn a_provisional_species_in_a_subgenus_or_section_is_a_species() {
    // #176: the rank is the species' its `sp.` stands for, not the subgenus's or section's
    for (input, taxon, phrase) in [
        (
            "Lasioglossum (Dialictus) sp. 1",
            "Lasioglossum subg. Dialictus",
            "sp. 1",
        ),
        (
            "Enochrus (Methydrus) sp.1",
            "Enochrus subg. Methydrus",
            "sp.1",
        ),
        (
            "Lasioglossum (Dialictus) sp.",
            "Lasioglossum subg. Dialictus",
            "sp.",
        ),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Subgenus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
    assert_informal("Abies subgen. Pseudotsuga sp.")
        .taxon("Abies subg. Pseudotsuga")
        .taxon_rank(Rank::Subgenus)
        .rank(Rank::Species)
        .phrase("sp.")
        .nothing_else();
    // the section is lost with the rank; a botanical anchor has no rank to tell
    assert_informal("Abies sect. Grandes sp. 1")
        .taxon("Abies (Grandes)")
        .taxon_rank(Rank::InfragenericName)
        .rank(Rank::Species)
        .phrase("sp. 1")
        .code(NomCode::Botanical)
        .nothing_else();
}

#[test]
fn sp_after_the_epithets_marks_an_unnamed_species() {
    // #252: `sp.` was read as a misspelt `ssp.`, and a word before it dropped. Several words before
    // it are no species, so the unnamed one hangs off the genus.
    let input = "Prionospio iberian canyons sp. c";
    assert_informal_hinted(input, None, Some(Rank::Species), None)
        .taxon("Prionospio")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("iberian canyons sp. c")
        .nothing_else();
    assert_eq!(canonical(input), input);
    // a qualified one too, which the qualifier only doubts
    for (input, species, qualifier, phrase) in [
        ("Prionospio aff. iberian sp. c", "iberian", "aff.", "sp. c"),
        (
            "Ramazzottius aff. szeptycki sp. n. 1 ALL-2022a",
            "szeptycki",
            "aff.",
            "sp. n. 1 ALL-2022a",
        ),
        (
            "Euxoa nr. idahoensis sp. 1clay",
            "idahoensis",
            "nr.",
            "sp. 1clay",
        ),
    ] {
        let genus = input.split_whitespace().next().unwrap();
        assert_name(input)
            .species(genus, species)
            .qualifiers(&[(NamePart::Specific, qualifier)])
            .phrase(phrase)
            .type_(NameType::Informal)
            .nothing_else();
        assert_eq!(canonical(input), input);
    }
    // one word before it is the species, as for `Abies alba sp. 1`
    assert_informal("Abies alba sp. c")
        .taxon("Abies alba")
        .taxon_rank(Rank::Species)
        .rank(Rank::Species)
        .phrase("sp. c")
        .nothing_else();
    assert_eq!(canonical("Abies alba sp. c"), "Abies alba sp. c");
}

#[test]
fn sp_before_a_final_subspecies_epithet_is_a_misspelt_ssp() {
    // four letters or more, lower case, nothing but an authorship after it
    assert_name("Oreocnide frutescens sp. occidentalis")
        .infra_species("Oreocnide", "frutescens", Rank::Subspecies, "occidentalis")
        .nothing_else();
    assert_name("Oryzaephilus surinamensis sp. mercator (Fauvel, 1889)")
        .infra_species("Oryzaephilus", "surinamensis", Rank::Subspecies, "mercator")
        .bas_authors(Some("1889"), &["Fauvel"])
        .nothing_else();
}

#[test]
fn sp_inc_after_an_epithet_is_a_note_on_the_species() {
    // #252: species incerta / inquirenda, read as the subspecies `inc` before
    assert_name("Munidopsis aries sp. inc. (A. Milne Edwards, 1880)")
        .species("Munidopsis", "aries")
        .bas_authors(Some("1880"), &["A.Milne Edwards"])
        .sensu("sp. inc.")
        .nothing_else();
    assert_name("Anopheles daciae sp. inq.")
        .species("Anopheles", "daciae")
        .sensu("sp. inq.")
        .nothing_else();
}

// ---- Alternatives: the identification stopped at several species (#225, #212) ----------------

/// An informal name anchored on the species all its alternatives lie in, the rest its phrase, left
/// partial.
#[track_caller]
fn assert_alternatives_in_species(
    input: &str,
    authorship: Option<&str>,
    rank: Option<Rank>,
    species: &str,
    phrase: &str,
) {
    assert_informal_hinted(input, authorship, rank, None)
        .taxon(species)
        .taxon_rank(Rank::Species)
        .rank(Rank::Unranked)
        .phrase(phrase)
        .partial()
        .nothing_else();
}

/// An informal name anchored on the genus, the alternatives its phrase, left partial.
#[track_caller]
fn assert_alternatives(input: &str, authorship: Option<&str>, rank: Option<Rank>, phrase: &str) {
    let genus = input.split_whitespace().next().unwrap();
    assert_informal_hinted(input, authorship, rank, None)
        .taxon(genus)
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .phrase(phrase)
        .partial()
        .nothing_else();
}

#[test]
fn a_slash_between_epithets_keeps_only_the_genus() {
    for (input, phrase) in [
        ("Festuca rubra/arenaria", "rubra/arenaria"),
        ("Festuca rubra / arenaria", "rubra / arenaria"),
        (
            "Bombus terrestris/lucorum/magnus/cryptarum",
            "terrestris/lucorum/magnus/cryptarum",
        ),
        ("Salmo salar/Salmo trutta", "salar/Salmo trutta"),
        (
            "Eunotia flexuosa/pseudoflexuosa/latitaenia - group",
            "flexuosa/pseudoflexuosa/latitaenia - group",
        ),
        // the second species' genus abbreviated (#212)
        (
            "Sorex tundrensis/S. arcticus complex",
            "tundrensis/S. arcticus complex",
        ),
        // a pipe (#219)
        (
            "Salicornia pusilla|Salicornia disarticulata",
            "pusilla|Salicornia disarticulata",
        ),
        // qualified
        (
            "Agabus cf. lutosus/griseipennis",
            "cf. lutosus/griseipennis",
        ),
        (
            "Aphaenogaster cf. rudis/texana ASMAS301-10",
            "cf. rudis/texana ASMAS301-10",
        ),
    ] {
        assert_alternatives(input, None, None, phrase);
    }
}

#[test]
fn alternatives_after_a_hyphenated_genus_keep_only_the_genus() {
    // the genus may carry a hyphen, with a capital or without behind it (#228)
    for (input, phrase) in [
        (
            "Pseudo-nitzschia pungens/multiseries",
            "pungens/multiseries",
        ),
        (
            "Pseudo-nitzschia fraudulenta/australis",
            "fraudulenta/australis",
        ),
        (
            "Pseudo-nitzschia pungens or multiseries",
            "pungens or multiseries",
        ),
        (
            "Pseudo-nitzschia cf. pseudodelicatissima/cuspidata",
            "cf. pseudodelicatissima/cuspidata",
        ),
        ("Saint-Hilaireia rubra/alba", "rubra/alba"),
        ("Sciuro-hypnum starkii/tromsoeense", "starkii/tromsoeense"),
        (
            "Pseudo-nitzschia pungens/P. multiseries",
            "pungens/P. multiseries",
        ),
    ] {
        assert_alternatives(input, None, None, phrase);
    }
    // a hyphenated genus of its own is a second genus
    assert_unparsable("Pseudo-nitzschia/Nitzschia", NameType::Other);
    assert_unparsable(
        "Saint-Hilaireia rubra/Saint-Augustinia alba",
        NameType::Other,
    );
}

#[test]
fn alternative_epithets_without_a_genus_are_no_name() {
    // nothing to anchor on, the first epithet is no uninomial (#228)
    for input in [
        "obsoletus/scoticus",
        "obsoletus / scoticus",
        "obsoletus|scoticus",
        "obsoletus or scoticus",
        "obsoletus/scoticus group",
        "hirtipes/mixtum group",
        "alexandriana or lyrata",
    ] {
        assert_unparsable(input, NameType::Other);
    }
}

#[test]
fn alternatives_inside_one_species_keep_the_species() {
    for (input, species, phrase) in [
        // the same species written out twice (#212)
        (
            "Bubo virginianus pallescens / Bubo virginianus pinorum intergrade",
            "Bubo virginianus",
            "pallescens / Bubo virginianus pinorum intergrade",
        ),
        (
            "Eremophila alpestris lamprochroma / Eremophila alpestris ammophila intergrade",
            "Eremophila alpestris",
            "lamprochroma / Eremophila alpestris ammophila intergrade",
        ),
        (
            "Bubo virginianus pallescens/B. virginianus pinorum",
            "Bubo virginianus",
            "pallescens/B. virginianus pinorum",
        ),
        // the second infraspecific epithet alone
        (
            "Tachybaptus ruficollis tricolor/vulcanorum",
            "Tachybaptus ruficollis",
            "tricolor/vulcanorum",
        ),
        (
            "Motacilla alba alba/dukhunensis/personata",
            "Motacilla alba",
            "alba/dukhunensis/personata",
        ),
        (
            "Phylloscopus collybita tristis/fulvescens group",
            "Phylloscopus collybita",
            "tristis/fulvescens group",
        ),
        (
            "Falco peregrinus calidus or tundrius",
            "Falco peregrinus",
            "calidus or tundrius",
        ),
        // only the second epithet is qualified
        (
            "Memphis philumena aff. xenica/promenaea",
            "Memphis philumena",
            "aff. xenica/promenaea",
        ),
    ] {
        assert_alternatives_in_species(input, None, None, species, phrase);
    }
}

#[test]
fn a_rank_or_an_authorship_stays_out_of_the_species_anchor() {
    // the rank of the alternatives, not of the anchor
    assert_alternatives_in_species(
        "Tachybaptus ruficollis tricolor/vulcanorum",
        None,
        Some(Rank::Subspecies),
        "Tachybaptus ruficollis",
        "tricolor/vulcanorum",
    );
    // the author of an alternative is not the author of the species
    assert_alternatives_in_species(
        "Bubo virginianus pallescens/pinorum",
        Some("Stone, 1897"),
        None,
        "Bubo virginianus",
        "pallescens/pinorum Stone, 1897",
    );
    assert_alternatives_in_species(
        "Bubo virginianus pallescens/pinorum Stone, 1897",
        Some("Stone, 1897"),
        None,
        "Bubo virginianus",
        "pallescens/pinorum Stone, 1897",
    );
}

#[test]
fn a_rank_marker_before_the_alternatives_gives_their_rank() {
    // the alternatives were the epithet and its author, `or phyllereus` was left unparsed
    for (input, species, rank, phrase) in [
        (
            "Acalitus brevitarsus subsp. brevitarsus/phyllereus",
            "Acalitus brevitarsus",
            Rank::Subspecies,
            "subsp. brevitarsus/phyllereus",
        ),
        (
            "Acalitus brevitarsus ssp. brevitarsus or phyllereus",
            "Acalitus brevitarsus",
            Rank::Subspecies,
            "ssp. brevitarsus or phyllereus",
        ),
        (
            "Sylvia cantillans subsp. inornata/iberiae",
            "Sylvia cantillans",
            Rank::Subspecies,
            "subsp. inornata/iberiae",
        ),
        (
            "Acalitus brevitarsus var. brevitarsus/phyllereus",
            "Acalitus brevitarsus",
            Rank::Variety,
            "var. brevitarsus/phyllereus",
        ),
    ] {
        assert_informal(input)
            .taxon(species)
            .taxon_rank(Rank::Species)
            .rank(rank)
            .phrase(phrase)
            .partial()
            .nothing_else();
        // the marker is not repeated in front of the phrase
        assert_eq!(canonical(input), input);
    }
    // the code a marker tells stays
    let input = "Bacillus thuringiensis serovar israelensis/tochigiensis";
    assert_informal(input)
        .taxon("Bacillus thuringiensis")
        .taxon_rank(Rank::Species)
        .rank(Rank::Serovar)
        .phrase("serovar israelensis/tochigiensis")
        .code(NomCode::Bacterial)
        .partial()
        .nothing_else();
    assert_eq!(canonical(input), input);
}

#[test]
fn another_species_among_the_alternatives_leaves_only_the_genus() {
    for (input, phrase) in [
        (
            "Bubo virginianus pallescens / Bubo scandiacus",
            "virginianus pallescens / Bubo scandiacus",
        ),
        (
            "Tachybaptus ruficollis tricolor/vulcanorum/Tachybaptus dominicus",
            "ruficollis tricolor/vulcanorum/Tachybaptus dominicus",
        ),
        // the species itself is what the qualifier doubts
        ("Agabus cf lutosus/griseipennis", "cf lutosus/griseipennis"),
        (
            "Agabus cf. lutosus griseus/Agabus bipustulatus",
            "cf. lutosus griseus/Agabus bipustulatus",
        ),
    ] {
        assert_alternatives(input, None, None, phrase);
    }
}

#[test]
fn a_qualified_species_keeps_the_alternatives_below_it() {
    // the qualifier doubts the species, the alternatives lie below it
    for (input, qualifier, phrase) in [
        (
            "Agabus cf. lutosus griseus/griseipennis",
            "cf.",
            "griseus/griseipennis",
        ),
        (
            "Agabus aff. lutosus griseus or griseipennis",
            "aff.",
            "griseus or griseipennis",
        ),
    ] {
        assert_name(input)
            .binomial("Agabus", None, "lutosus", Rank::Unranked)
            .qualifiers(&[(NamePart::Specific, qualifier)])
            .phrase(phrase)
            .type_(NameType::Informal)
            .state(State::Partial)
            .nothing_else();
        assert_eq!(canonical(input), input);
    }
}

#[test]
fn the_subgenus_stays_part_of_a_species_anchor() {
    assert_informal("Simulium (Ectemnaspis) lewisi alba/lutzianum")
        .taxon("Simulium lewisi")
        .taxon_rank(Rank::Species)
        .rank(Rank::Unranked)
        .phrase("alba/lutzianum")
        .partial()
        .nothing_else();
    let ParseResult::Parsed(pn) = nameparser::parse(
        "Simulium (Ectemnaspis) lewisi alba/lutzianum",
        None,
        None,
        None,
    ) else {
        panic!("parsed");
    };
    assert_eq!(pn.infrageneric_epithet.as_deref(), Some("Ectemnaspis"));
}

#[test]
fn or_between_epithets_keeps_only_the_genus() {
    for (input, phrase) in [
        ("Bombus terrestris or lucorum", "terrestris or lucorum"),
        (
            "Antechinomys laninger or Antechinomys auritus",
            "laninger or Antechinomys auritus",
        ),
        ("Hirundo scullii or H. rufula", "scullii or H. rufula"),
    ] {
        assert_alternatives(input, None, None, phrase);
    }
}

#[test]
fn a_rank_or_an_authorship_does_not_bring_the_first_species_back() {
    assert_alternatives(
        "Eunotia flexuosa/pseudoflexuosa/latitaenia - group",
        None,
        Some(Rank::SpeciesAggregate),
        "flexuosa/pseudoflexuosa/latitaenia - group",
    );
    assert_alternatives(
        "Festuca rubra/arenaria",
        None,
        Some(Rank::Species),
        "rubra/arenaria",
    );
    // the phrase takes an authorship, which belongs to no one of the alternatives for sure
    assert_alternatives(
        "Festuca rubra/arenaria",
        Some("Hack."),
        None,
        "rubra/arenaria Hack.",
    );
    assert_alternatives(
        "Festuca rubra/arenaria Hack.",
        Some("Hack."),
        None,
        "rubra/arenaria Hack.",
    );
}

/// The canonical name of `input` without authorship.
#[track_caller]
fn canonical(input: &str) -> String {
    match nameparser::parse(input, None, None, None) {
        ParseResult::Parsed(pn) => pn.canonical_name_without_authorship().unwrap_or_default(),
        other => panic!("`{input}` is parsed, got {other:?}"),
    }
}

#[test]
fn an_aggregate_marker_without_an_epithet_reads_like_sp() {
    // before alternatives `agg` became the species epithet and the second alternative its author,
    // flagged uncertain; after a genus alone the marker was dropped
    for (input, rank, phrase) in [
        (
            "Acalitus sp. brevitarsus/phyllereus",
            Rank::Species,
            "sp. brevitarsus/phyllereus",
        ),
        (
            "Acalitus agg. brevitarsus/phyllereus",
            Rank::SpeciesAggregate,
            "agg. brevitarsus/phyllereus",
        ),
        ("Acalitus sp.", Rank::Species, "sp."),
        ("Acalitus agg.", Rank::SpeciesAggregate, "agg."),
    ] {
        assert_informal(input)
            .taxon(input.split_whitespace().next().unwrap())
            .taxon_rank(Rank::Genus)
            .rank(rank)
            .phrase(phrase)
            .nothing_else();
        assert_eq!(canonical(input), input);
    }
    assert_informal("Acalitus (Aus) agg.")
        .taxon("Acalitus subg. Aus")
        .taxon_rank(Rank::Subgenus)
        .rank(Rank::SpeciesAggregate)
        .phrase("agg.")
        .nothing_else();
    // the word `aggregate` is an epithet too (given separately, its author leaves it a trailing
    // aggregate marker, so the dual-path `assert_name` does not apply)
    let ParseResult::Parsed(pn) =
        nameparser::parse("Centaurea aggregate Fisch. & C.A.Mey.", None, None, None)
    else {
        panic!("parsed");
    };
    assert_eq!(pn.type_, NameType::Scientific);
    assert_eq!(pn.specific_epithet.as_deref(), Some("aggregate"));
    assert_eq!(pn.combination_authorship.authors, ["Fisch.", "C.A.Mey."]);
    // after its species the marker is the rank of a species aggregate, as before
    assert_name("Acalitus brevitarsus agg.")
        .binomial("Acalitus", None, "brevitarsus", Rank::SpeciesAggregate)
        .nothing_else();
}

#[test]
fn the_subgenus_stays_part_of_the_anchor() {
    assert_informal("Simulium (Ectemnaspis) lewisi/lutzianum complex")
        .taxon("Simulium subg. Ectemnaspis")
        .taxon_rank(Rank::Subgenus)
        .rank(Rank::Unranked)
        .phrase("lewisi/lutzianum complex")
        .partial()
        .nothing_else();
}

#[test]
fn a_slash_that_separates_no_epithets_is_left_alone() {
    // inside the authorship
    assert_name("Harrisina americana Guerin-Meneville, 1829/44")
        .species("Harrisina", "americana")
        .comb_authors(Some("1829"), &["Guerin-Meneville"])
        .warning(&[nameparser::model::warnings::YEAR_INTERPRETED])
        .nothing_else();
    // a designation, informal already
    let ParseResult::Parsed(pn) =
        nameparser::parse("Barbus sp. (big mouth/big eye)", None, None, None)
    else {
        panic!("parsed");
    };
    assert_eq!(pn.type_, NameType::Informal);
    assert_eq!(pn.rank, Rank::Species);
    assert_eq!(pn.phrase.as_deref(), Some("sp. (big mouth/big eye)"));
    // a capital alone may be an author, and a strain code is no epithet
    for input in [
        "Entamoeba nuttalli / P19",
        "Festuca rubra/Hackel",
        "Festuca rubra/Hackel et Smith",
        "Mus musculus c57/bl6",
    ] {
        let ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
            panic!("`{input}` is parsed");
        };
        assert_eq!(pn.type_, NameType::Scientific, "{input}");
        assert!(pn.specific_epithet.is_some(), "{input}");
    }
    // a rank word is no alternative epithet
    let ParseResult::Parsed(pn) =
        nameparser::parse("Nanger petersii variety or form", None, None, None)
    else {
        panic!("parsed");
    };
    assert_eq!(pn.specific_epithet.as_deref(), Some("petersii"));
    // a hybrid formula stays one
    assert_unparsable("Potentilla anglica or erecta x reptans", NameType::Formula);
    assert_unparsable("Anser fabalis/serrirostris x anser", NameType::Formula);
    // the moth Tethea or, with its subspecies
    assert_name("Tethea or hibernica Turner, 1927")
        .infra_species("Tethea", "or", Rank::InfraspecificName, "hibernica")
        .comb_authors(Some("1927"), &["Turner"])
        .nothing_else();
}

#[test]
fn alternatives_of_two_genera_are_no_name() {
    // no genus to claim (#212)
    for input in [
        "Uria aalge / Alca torda",
        "Uria aalge/Alca torda",
        "Anser/Branta",
        "Agouticarpa/Borojoa",
        "Escherichia/Shigella sp.",
        "Bacillus/Lactobacillus/Streptococcus group",
        "Zea mays/Aspergillus flavus mixed library",
        "Sorex tundrensis/C. arcticus",
        "Entosthodon fascicularis or Physcomitrium pyriforme",
        "Abramis brama|Blicca bjoerkna",
        "Bilderdykia|Polygonum",
        // each with its own authorship (#235): it was Carduelis carduelis by "Serinus canaria"
        "Carduelis carduelis (Linnaeus, 1758) / Serinus canaria (Linnaeus, 1758)",
        "Gymnophryxe pretoriensis Bezzi, 1911/ Archiclops pretoriensis Bezzi, 1911",
    ] {
        assert_unparsable(input, NameType::Other);
    }
}

#[test]
fn alternatives_with_their_own_authorship() {
    // #235: the authorship of the first ended the name, the alternative was left unparsed
    for (input, phrase) in [
        (
            "Chionodoxa forbesii BAKER / luciliae BOISS.",
            "forbesii BAKER / luciliae BOISS.",
        ),
        ("Salmo salar L. / S. trutta L.", "salar L. / S. trutta L."),
        (
            "Abies alba Mill. / A. nordmanniana (Steven) Spach",
            "alba Mill. / A. nordmanniana (Steven) Spach",
        ),
    ] {
        assert_alternatives(input, None, None, phrase);
    }
    // alternative authors stay authors, and a code, a strain or a word holding a slash or pipe is
    // no alternative
    for input in [
        "Aus bus Jarocki / Schinz",
        "Geitlerinema acuminatum Shafa/soil/10",
        "Myrmecophila olmstediae Carnevali & M. Jua|arez",
        "Prostanthera lasianthos Girraween/Polblue variant",
    ] {
        let ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
            panic!("`{input}` is parsed");
        };
        assert!(pn.specific_epithet.is_some(), "{input}");
    }
}

// ---- A label joined to the first word by a dash or an underscore (#209, #210) ----------------

#[test]
fn a_number_dashed_to_a_taxon_is_its_phrase() {
    for (input, taxon, phrase) in [
        ("Apidae-223957883", "Apidae", "223957883"),
        ("Auchenorrhyncha-2556019", "Auchenorrhyncha", "2556019"),
        ("Brachycera-2609461", "Brachycera", "2609461"),
        ("Zygentoma-2609377", "Zygentoma", "2609377"),
        ("Spathidium-2", "Spathidium", "2"),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
    // as with a space
    assert_informal("Apidae 223957883")
        .taxon("Apidae")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("223957883")
        .nothing_else();
    // a virus stays one, a code with more behind it no taxon
    assert_unparsable_code("Crucivirus-112", NameType::Other, NomCode::Virus);
}

#[test]
fn an_underscored_indet_marker_stands_for_a_space() {
    for (input, taxon, phrase) in [
        ("Sph_spec_1", "Sph", "spec_1"),
        ("Sus_spec_2", "Sus", "spec_2"),
        ("Tac_spec_3", "Tac", "spec_3"),
        ("Candida_sp_NCIM3483", "Candida", "sp_NCIM3483"),
        // as with a space
        ("Sph spec_1", "Sph", "spec_1"),
        // before a dotted marker (#234): `sp` was the epithet
        ("Phoridae_sp. 873", "Phoridae", "sp. 873"),
        ("Phoridae_sp. BOLDABA6985", "Phoridae", "sp. BOLDABA6985"),
        (
            "Megaselia_sp. BOLD:AAG6185",
            "Megaselia",
            "sp. BOLD:AAG6185",
        ),
        // a marker glued to its number (#242): it was the epithet `sp2`
        ("Dynestinae sp2", "Dynestinae", "sp2"),
        ("Mus spec2", "Mus", "spec2"),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
    // the marker is not repeated in front of the phrase
    let ParseResult::Parsed(pn) = nameparser::parse("Sus_spec_2", None, None, None) else {
        panic!("parsed");
    };
    assert_eq!(
        pn.canonical_name_without_authorship().as_deref(),
        Some("Sus spec_2")
    );
    assert_eq!(canonical("Dynestinae sp2"), "Dynestinae sp2");
    // after an epithet it is the species' unnamed one, as `sp. c` is (#252)
    assert_informal("Mus alba sp2")
        .taxon("Mus alba")
        .taxon_rank(Rank::Species)
        .rank(Rank::Species)
        .phrase("sp2")
        .nothing_else();
}

#[test]
fn a_lower_case_underscore_label_with_a_digit_is_a_phrase() {
    for (input, taxon, phrase) in [
        ("Abies_01 sp_01", "Abies", "01 sp_01"),
        ("Acrocirridae_gen1", "Acrocirridae", "gen1"),
        ("Hapalidiales_unk3 sp. 1HG", "Hapalidiales", "unk3 sp. 1HG"),
        ("Parmales_env_2", "Parmales", "env_2"),
        ("Pelagomonadales_clade_A3", "Pelagomonadales", "clade_A3"),
        (
            "Sciaridae_genus_JH01 sp. 13_TM",
            "Sciaridae",
            "genus_JH01 sp. 13_TM",
        ),
    ] {
        assert_informal(input)
            .taxon(taxon)
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
    // no digit: a genus and its epithet, joined by the underscore
    assert_name("Oxalis_barrelieri")
        .species("Oxalis", "barrelieri")
        .nothing_else();
    // a capital or a lone number stays the phrase Assemble makes of it, with its authorship
    assert_informal("Entodinium_1")
        .taxon("Entodinium")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("1")
        .nothing_else();
}

// ---- A qualifier out of its place (#214) -----------------------------------------------------

/// `epithet_qualifier` of a parsed name, all that `assert_name` needs beyond the name parts.
#[track_caller]
fn qualifier(
    input: &str,
    authorship: Option<&str>,
) -> (Option<String>, NamePart, String, NameType) {
    let ParseResult::Parsed(pn) = nameparser::parse(input, authorship, None, None) else {
        panic!("`{input}` is parsed");
    };
    let q = pn.epithet_qualifier.as_ref().expect("a qualifier");
    let (part, value) = q.iter().next().expect("one qualifier");
    (
        pn.infraspecific_epithet.clone(),
        *part,
        value.clone(),
        pn.type_,
    )
}

#[test]
fn a_trailing_qualifier_goes_to_the_last_epithet() {
    for (input, infra, part) in [
        (
            "Canis lupus familiaris cf.",
            Some("familiaris"),
            NamePart::Infraspecific,
        ),
        (
            "Peromyscus leucopus ochraceus cf.",
            Some("ochraceus"),
            NamePart::Infraspecific,
        ),
        (
            "Abies alba var. nana cf.",
            Some("nana"),
            NamePart::Infraspecific,
        ),
        ("Canis lupus cf.", None, NamePart::Specific),
        ("Pleuroflammula ragazziana (cf.)", None, NamePart::Specific),
        ("Amanita gilbertii Beauseign. cf.", None, NamePart::Specific),
        ("Abies alba L. (aff.)", None, NamePart::Specific),
    ] {
        let (epithet, got, _, type_) = qualifier(input, None);
        assert_eq!(epithet.as_deref(), infra, "{input}");
        assert_eq!(got, part, "{input}");
        assert_eq!(type_, NameType::Informal, "{input}");
    }
    // the same in a separate authorship
    assert_paths_agree("Amanita gilbertii", "Beauseign. cf.");
    assert_paths_agree("Incrustoporia alutacea", "(Lowe) Reid cf.");
}

#[test]
fn a_qualifier_after_the_author_goes_to_the_infraspecific_epithet() {
    for (input, infra) in [
        ("Protium giganteum Engl. cf. var. giganteum", "giganteum"),
        (
            "Swartzia flaemingii Raddi cf. var. flaemingii",
            "flaemingii",
        ),
        ("Swartzia flaemingii Raddi cf. flaemingii", "flaemingii"),
        (
            "Gilia capitata Sims cf. subsp. mediomontana V. Grant",
            "mediomontana",
        ),
    ] {
        let (epithet, part, value, type_) = qualifier(input, None);
        assert_eq!(epithet.as_deref(), Some(infra), "{input}");
        assert_eq!(part, NamePart::Infraspecific, "{input}");
        assert_eq!(value, "cf.", "{input}");
        assert_eq!(type_, NameType::Informal, "{input}");
    }
    // a bare qualifier on a genus stays the phrase of an unnamed species
    assert_informal("Ulnaria cf.")
        .taxon("Ulnaria")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf.")
        .nothing_else();
    // inside a note, or after "vel", it is left alone
    let ParseResult::Parsed(pn) = nameparser::parse(
        "Trypanosyllis foliosa (Imajima, 2003) [as Trypanosyllis cf foliosa]",
        None,
        None,
        None,
    ) else {
        panic!("parsed");
    };
    assert_eq!(pn.infraspecific_epithet, None);
    // `vel aff.` is the qualifier as a whole, "this or one close to it", on the last epithet
    for (input, qualified) in [
        ("Hibbertia obtusifolia vel. aff.", "obtusifolia"),
        ("Garcinia riparia vel aff.", "riparia"),
        ("Clematis glycinoides vel cf.", "glycinoides"),
    ] {
        let genus = input.split_whitespace().next().unwrap();
        assert_name(input)
            .species(genus, qualified)
            .qualifiers(&[(
                NamePart::Specific,
                input
                    .rsplit_once(qualified)
                    .unwrap()
                    .1
                    .trim()
                    .replace("vel.", "vel")
                    .as_str(),
            )])
            .type_(NameType::Informal)
            .nothing_else();
    }
    assert_name("Pisonia macrocarpa Miranda vel aff.")
        .species("Pisonia", "macrocarpa")
        .comb_authors(None, &["Miranda"])
        .qualifiers(&[(NamePart::Specific, "vel aff.")])
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Dalbergia densa var. australis vel aff.")
        .infra_species("Dalbergia", "densa", Rank::Variety, "australis")
        .qualifiers(&[(NamePart::Infraspecific, "vel aff.")])
        .type_(NameType::Informal)
        .nothing_else();
    // no autonym and no marker after a qualified word: a second name, set aside
    assert_name("Septifer bilocularis Brachidontes cf. variabilis")
        .species("Septifer", "bilocularis")
        .partial("Brachidontes cf. variabilis")
        .nothing_else();
}

/// #246: a single letter is no genus or epithet; the misreadings behind most of them are mended and
/// what is left is flagged.
#[test]
fn single_letters_and_their_misreadings() {
    use nameparser::model::warnings::SINGLE_LETTER;
    // `c.f.` is cf., not the epithet `c`
    assert_name("Dracaena c.f. afromontana Mildbr")
        .species("Dracaena", "afromontana")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .comb_authors(None, &["Mildbr"])
        .type_(NameType::Informal)
        .nothing_else();
    // the author's initials stay initials
    assert_name("Actinidia chrysantha C.F. Liang")
        .species("Actinidia", "chrysantha")
        .comb_authors(None, &["C.F.Liang"])
        .nothing_else();
    // a dotless or glued n. sp. is the marker of a new species, not the epithet `n`
    for (input, phrase) in [
        (
            "Forcipata n sp. ancantha DeLong and Caldwell, 1936",
            "n sp. ancantha DeLong and Caldwell, 1936",
        ),
        ("Emblyna n. sp1", "n. sp1"),
    ] {
        assert_informal(input)
            .taxon(input.split_whitespace().next().unwrap())
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
        assert_eq!(
            canonical(input).split_whitespace().nth(1),
            input.split_whitespace().nth(1)
        );
    }
    // a lone letter as infraspecific epithet is a designation
    assert_name("Polypedates leucomystax b")
        .infra_species("Polypedates", "leucomystax", Rank::InfraspecificName, "b")
        .type_(NameType::Informal)
        .warning(&[SINGLE_LETTER])
        .nothing_else();
    assert_name("M mus")
        .species("M", "mus")
        .warning(&[SINGLE_LETTER])
        .nothing_else();
    // an abbreviated genus has its own warning
    assert_name("M. mus")
        .species("M.", "mus")
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::ABBREVIATED_GENUS])
        .nothing_else();
}

/// A code after a species, with full stops, underscores or a labelling word in it, or the
/// accessions of other collections after `=`, is the phrase of the species: split at a full stop,
/// the code became an author and its last digits were left over. A qualifier keeps the species, the
/// code its phrase.
#[test]
fn codes_with_full_stops_after_a_species() {
    for (input, phrase) in [
        ("Acaryochloris marina I2.1", "I2.1"),
        ("Anabaena bergii PMC215.03", "PMC215.03"),
        ("Aphanizomenon gracile PMC637.10", "PMC637.10"),
        ("Escherichia coli D6-117.29", "D6-117.29"),
        ("Escherichia coli P0305260.11", "P0305260.11"),
        ("Escherichia coli STEC_H.I.8", "STEC_H.I.8"),
        ("Acaulospora colossica spore IB.15", "spore IB.15"),
        ("Vandenboschia radicans type A14", "type A14"),
        (
            "Hebeloma incarnatulum ectomycorrhiza V24",
            "ectomycorrhiza V24",
        ),
        (
            "Acinetobacter calcoaceticus DSM 30006 = CIP 81.8",
            "DSM 30006 = CIP 81.8",
        ),
        (
            "Mycobacterium arosiense DSM 45069 = ATCC BAA-1401",
            "DSM 45069 = ATCC BAA-1401",
        ),
        ("Halimeda cuneata.Africa.1", "Africa.1"),
    ] {
        let mut words = input.split(|c: char| c.is_whitespace() || c == '.');
        let (genus, species) = (words.next().unwrap(), words.next().unwrap());
        assert_name(input)
            .species(genus, species)
            .phrase(phrase)
            .type_(NameType::Informal)
            .nothing_else();
    }
    for (input, qualifier, phrase) in [
        ("Acremonium aff. persicinum CBS203.73", "aff.", "CBS203.73"),
        ("Ancistrus cf. leucostictus PYLB97-3.1", "cf.", "PYLB97-3.1"),
        ("Botrylloides cf. lenis SMRC_3.1", "cf.", "SMRC_3.1"),
        (
            "Characidium cf. steindachneri CHIFF0007.1",
            "cf.",
            "CHIFF0007.1",
        ),
        ("Cryptococcus cf. flavus SU8.4", "cf.", "SU8.4"),
        ("Lemonniera cf. alabamensis UMB-550.10", "cf.", "UMB-550.10"),
    ] {
        let words: Vec<&str> = input.split_whitespace().collect();
        assert_name(input)
            .species(words[0], words[2])
            .qualifiers(&[(NamePart::Specific, qualifier)])
            .phrase(phrase)
            .type_(NameType::Informal)
            .nothing_else();
    }
    // an abbreviated author glued to a year is no code
    assert_name("Abies alba Mill.1768")
        .species("Abies", "alba")
        .comb_authors(Some("1768"), &["Mill."])
        .nothing_else();
    // a year with a full stop and more digits keeps its year, the rest is left over
    assert_name("Agapeta diversana Hübner 1811.18")
        .species("Agapeta", "diversana")
        .comb_authors(Some("1811"), &["Hübner"])
        .partial("18")
        .nothing_else();
}

/// `fam.` and a letter, a code or `gen.` after a taxon designates an unnamed family in it, the
/// phrase of an informal name on the taxon, as `gen.` does for a genus.
#[test]
fn an_unnamed_family_after_its_taxon() {
    for (input, phrase, taxon_rank, rank) in [
        (
            "Digenea fam. B sp. MAT.CG.2",
            "fam. B sp. MAT.CG.2",
            Rank::Genus,
            Rank::Species,
        ),
        (
            "Tetraphyllidea fam. gen. sp. scpl02",
            "fam. gen. sp. scpl02",
            Rank::Genus,
            Rank::Species,
        ),
        ("Digenea fam. A", "fam. A", Rank::Family, Rank::Family),
    ] {
        assert_informal(input)
            .taxon(input.split_whitespace().next().unwrap())
            .taxon_rank(taxon_rank)
            .rank(rank)
            .phrase(phrase)
            .nothing_else();
    }
}

/// A rank and an epithet in brackets after the author, and what follows, are left unparsed: a note
/// on the form or variety, mostly of a germplasm collection.
#[test]
fn a_bracketed_rank_after_the_author_is_left_over() {
    assert_name("Camelina sativa (L.) Crantz (f. annua), f.1")
        .species("Camelina", "sativa")
        .bas_authors(None, &["L."])
        .comb_authors(None, &["Crantz"])
        .partial("(f. annua), f.1")
        .nothing_else();
    // a cultivar after the note is the name's own
    assert_name("Brassica juncea (L.) Czern. (f. biennis), cv. Annushka")
        .cultivar_sp("Brassica", "juncea", "Annushka")
        .specific_bas_authors(None, &["L."])
        .specific_authors(None, &["Czern."])
        .partial("(f. biennis)")
        .nothing_else();
    assert_name("Marchantia polymorpha L. var. polymorpha (var. ruderalis)")
        .infra_species("Marchantia", "polymorpha", Rank::Variety, "polymorpha")
        .specific_authors(None, &["L."])
        .partial("(var. ruderalis)")
        .nothing_else();
}

/// A code of capitals and digits in the genus's place labels a clade; no genus.
#[test]
fn a_clade_code_is_no_genus() {
    for input in [
        "ANME-1 cluster archaeon GoMg3.2",
        "SAR324 cluster bacterium",
        "NC10 bacterium",
        "UBA4372 sp",
        "TM7 phylum",
    ] {
        assert_unparsable_no_code(input, NameType::Other);
    }
    // a retrovirus's strain is a virus
    assert_unparsable_code("HIV-1 06TG.HT064", NameType::Other, NomCode::Virus);
}

/// The initials of the species author before an infraspecific phrase were the letter of a
/// subspecies: `subsp. R Br. Young River`.
#[test]
fn species_author_before_an_infraspecific_phrase() {
    let parse = |author: &str| {
        let name = format!("Acacia mutabilis {author} subsp. Young River (G.F.Craig 2052)");
        let n = nameparser::parse_name(&name, None, None, None).expect("a name");
        assert_eq!(n.rank, Rank::Subspecies, "{name}");
        assert_eq!(n.specific_epithet.as_deref(), Some("mutabilis"), "{name}");
        assert_eq!(n.infraspecific_epithet, None, "{name}");
        assert_eq!(
            n.phrase.as_deref(),
            Some("Young River (G.F.Craig 2052)"),
            "{name}"
        );
        assert!(n.combination_authorship.authors.is_empty(), "{name}");
        let species = n.specific_authorship.expect("a species author");
        (
            species.basionym_authorship.authors,
            species.combination_authorship.authors,
        )
    };
    let team = |authors: &[&str]| authors.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    assert_eq!(parse("Maslin"), (team(&[]), team(&["Maslin"])));
    assert_eq!(parse("R.Br."), (team(&[]), team(&["R.Br."])));
    assert_eq!(parse("(L.) Willd."), (team(&["L."]), team(&["Willd."])));
    assert_eq!(
        parse("Maslin & Smith"),
        (team(&[]), team(&["Maslin", "Smith"]))
    );
}

/// `conf.` and `cfr.` are cf., "confer": the first was corrected to the rank marker of a convariety,
/// the second the epithet.
#[test]
fn confer_spelt_otherwise() {
    for qualifier in ["cf.", "cfr.", "conf."] {
        assert_name(&format!("Quercus {qualifier} robur L."))
            .species("Quercus", "robur")
            .qualifiers(&[(NamePart::Specific, "cf.")])
            .comb_authors(None, &["L."])
            .type_(NameType::Informal)
            .nothing_else();
    }
}

/// The qualifier is the one written, also in a name with an epithet `affinis`: `cf.` became `aff.`
#[test]
fn a_qualifier_in_a_name_with_affinis() {
    for qualifier in ["cf.", "aff."] {
        assert_name(&format!("Protium giganteum Engl. {qualifier} var. affine"))
            .infra_species("Protium", "giganteum", Rank::Variety, "affine")
            .qualifiers(&[(NamePart::Infraspecific, qualifier)])
            .specific_authors(None, &["Engl."])
            .type_(NameType::Informal)
            .nothing_else();
    }
}

#[test]
fn a_new_species_without_a_name() {
    // "Sp." was its genus, or "nov." its author
    for s in [
        "Sp. nov.",
        "sp. nov.",
        "sp. n.",
        "n. sp.",
        "n. sp. 2",
        "subsp. nov.",
        "sp. nov. 1163",
    ] {
        assert_unparsable(s, NameType::Placeholder);
    }
}

#[test]
fn undetermined_is_no_epithet() {
    // as "Aus indet."
    let undet = nameparser::parse_name("Aus undet.", None, None, None).expect("parses");
    let indet = nameparser::parse_name("Aus indet.", None, None, None).expect("parses");
    assert_eq!(undet, indet);
    assert_eq!(undet.type_, NameType::Informal);
    assert_eq!(undet.specific_epithet, None);
}

/// `sp. indet.` says no more than `sp.`: the name was rejected as a placeholder, and the genus lost.
#[test]
fn an_undetermined_taxon_labelled_twice() {
    for (twice, once) in [
        ("Chironomus sp. indet.", "Chironomus sp."),
        ("Chironomus sp. indet. 3", "Chironomus sp. 3"),
        ("Carabus auratus ssp. indet.", "Carabus auratus ssp."),
    ] {
        assert_eq!(
            nameparser::parse_name(twice, None, None, None).expect(twice),
            nameparser::parse_name(once, None, None, None).expect(once),
        );
    }
    assert_eq!(
        nameparser::parse_name("Carabus (Carabus) indet.", None, None, None)
            .expect("parses")
            .type_,
        NameType::Informal
    );
    // as "Bacillus sp. unidentified" (#185)
    assert_placeholder("Bacillus sp. uncultured")
        .taxon("Bacillus")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("sp. uncultured")
        .nothing_else();
}
