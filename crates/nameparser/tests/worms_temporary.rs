// SPDX-License-Identifier: Apache-2.0
//! WoRMS "temporary names": the 464 names WoRMS flags `taxonomicStatus = temporary name` — mostly
//! placeholders (`X incertae sedis`, `[unassigned] X`), provisional designations
//! (`Genus n_sp_NIWA_SO254 [of Dohrmann et al., 2023]`) and informal groupings. Each case is pinned
//! in both call shapes it reaches us in: the full string (name + authority concatenated) and the
//! ChecklistBank shape (name and authorship passed separately, plus the WoRMS rank as a hint).

mod common;
use common::*;
use nameparser::model::{warnings, NamePart, NameType, NomCode, Rank};

// ---- still-correct cases pinned so the fixes below can't regress them -------------------------

#[test]
fn incertae_sedis_variants_are_placeholders() {
    // hanging off a real taxon, a placeholder is parsed, anchored on it (#185)
    for (name, taxon, phrase) in [
        (
            "Abyssochrysoidea incertae sedis",
            "Abyssochrysoidea",
            "incertae sedis",
        ),
        (
            "Ophiuroidea Incertae sedis",
            "Ophiuroidea",
            "Incertae sedis",
        ),
        (
            "Erpocotyle (incertae sedis)",
            "Erpocotyle",
            "(incertae sedis)",
        ),
        (
            "Paleopneustina incertae sedis A",
            "Paleopneustina",
            "incertae sedis A",
        ),
        (
            "Sordariomycetes incertae sedis (fam.)",
            "Sordariomycetes",
            "incertae sedis (fam.)",
        ),
        (
            "Astrophorida incertae sedis Hooper & Maldonado, 2002",
            "Astrophorida",
            "incertae sedis Hooper & Maldonado, 2002",
        ),
    ] {
        assert_placeholder(name)
            .taxon(taxon)
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
    // the tags change nothing, they used to hide the taxon
    assert_placeholder("Cephalopoda <i>incertae sedis</i>")
        .taxon("Cephalopoda")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("incertae sedis")
        .warning(&[warnings::XML_TAGS])
        .nothing_else();
    assert_unparsable("[unassigned] Decapodiformes", NameType::Placeholder);
}

#[test]
fn comma_style_placeholders_are_anchored() {
    // Dyntaxa and LPSN put a comma after the taxon and a rank word, Latin or English, singular or
    // plural, before the keyword or `to <rank>` after it (#202). The comma is no part of the phrase.
    for (name, taxon, phrase) in [
        (
            "Hacrobia, classes incertae sedis",
            "Hacrobia",
            "classes incertae sedis",
        ),
        (
            "Acoelomorpha, classis incertae sedis",
            "Acoelomorpha",
            "classis incertae sedis",
        ),
        (
            "Protozoa, phylum incertae sedis",
            "Protozoa",
            "phylum incertae sedis",
        ),
        (
            "Coleoptera, genera incertae sedis",
            "Coleoptera",
            "genera incertae sedis",
        ),
        (
            "Diptera, families incertae sedis",
            "Diptera",
            "families incertae sedis",
        ),
        (
            "Insecta, ordo incertae sedis",
            "Insecta",
            "ordo incertae sedis",
        ),
        (
            "Hemiptera, familia incertae sedis",
            "Hemiptera",
            "familia incertae sedis",
        ),
        (
            "Insecta, ordines incertae sedis",
            "Insecta",
            "ordines incertae sedis",
        ),
        (
            "Insecta, orders incertae sedis",
            "Insecta",
            "orders incertae sedis",
        ),
        (
            "Anthozoa, subclassis incertae sedis",
            "Anthozoa",
            "subclassis incertae sedis",
        ),
        (
            "Hemiptera, subordines incertae sedis",
            "Hemiptera",
            "subordines incertae sedis",
        ),
        ("Mollusca, incertae sedis", "Mollusca", "incertae sedis"),
        (
            "Bacteria, not assigned to kingdom",
            "Bacteria",
            "not assigned to kingdom",
        ),
        (
            "Anaerolineae, not assigned to order",
            "Anaerolineae",
            "not assigned to order",
        ),
        // the comma-less form: a plural rank word is no epithet
        (
            "Hacrobia classes incertae sedis",
            "Hacrobia",
            "classes incertae sedis",
        ),
        (
            "Coleoptera genera incertae sedis",
            "Coleoptera",
            "genera incertae sedis",
        ),
    ] {
        assert_placeholder(name)
            .taxon(taxon)
            .taxon_rank(Rank::Unranked)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
    // a rank hint does not change the anchor
    for (name, rank) in [
        ("Ascomycota, classes incertae sedis", Rank::Subphylum),
        ("Bacillota, not assigned to class", Rank::Class),
    ] {
        let result = nameparser::parse(name, None, Some(rank), None);
        let pn = result
            .parsed()
            .unwrap_or_else(|| panic!("{name}: a parsed placeholder"));
        assert_eq!(pn.type_, NameType::Placeholder, "{name}");
        assert_eq!(
            pn.uninomial.as_deref(),
            Some(&name[..name.find(',').unwrap()]),
            "{name}"
        );
    }
    // a taxon that is no name leaves the placeholder unparsable, as without the comma (#185)
    assert_unparsable("Viruses, phylum not assigned", NameType::Placeholder);
}

#[test]
fn fish_suborders_are_scientific_monomials() {
    assert_name("Acanthistioidei")
        .monomial("Acanthistioidei")
        .nothing_else();
    assert_name("Trigloidei")
        .monomial("Trigloidei")
        .nothing_else();
}

#[test]
fn bracketed_of_citation_after_sp_stays_in_the_phrase() {
    assert_informal("Accacladocoelium sp. [of Sokolov et al., 2025]")
        .taxon("Accacladocoelium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. [of Sokolov et al., 2025]")
        .nothing_else();
}

// ---- A. a non-breaking space must not hide a placeholder ---------------------------------------

#[test]
fn nbsp_incertae_sedis_is_a_placeholder() {
    // a placeholder hanging off its taxon (#185)
    assert_placeholder("Assimineidae\u{a0}incertae\u{a0}sedis")
        .taxon("Assimineidae")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("incertae sedis")
        .nothing_else();
    let hinted = nameparser::parse(
        "Assimineidae\u{a0}incertae\u{a0}sedis",
        None,
        Some(Rank::Genus),
        None,
    );
    let pn = hinted.parsed().expect("a parsed placeholder");
    assert_eq!(pn.type_, NameType::Placeholder);
    assert_eq!(pn.phrase.as_deref(), Some("incertae sedis"));
}

#[test]
fn nbsp_separated_name_parses_like_a_spaced_one() {
    assert_name("Abies\u{a0}alba\u{a0}Mill.")
        .species("Abies", "alba")
        .comb_authors(None, &["Mill."])
        .nothing_else();
}

// ---- B. underscore-glued provisional designations ---------------------------------------------

#[test]
fn underscore_new_species_designation_is_informal() {
    assert_informal("Aulocalyx n_sp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .taxon("Aulocalyx")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("n_sp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .nothing_else();
    assert_informal_hinted(
        "Aulocalyx n_sp_NIWA_SO254",
        Some("[of Dohrmann et al., 2023]"),
        Some(Rank::Species),
        None,
    )
    .taxon("Aulocalyx")
    .taxon_rank(Rank::Genus)
    .rank(Rank::Species)
    .phrase("n_sp_NIWA_SO254 [of Dohrmann et al., 2023]")
    .nothing_else();
}

#[test]
fn underscore_sp_designation_is_informal() {
    assert_informal("Eurythenes sp_DISCOLL_PAP_B [of Horton et al., 2020]")
        .taxon("Eurythenes")
        .rank(Rank::Species)
        .phrase("sp_DISCOLL_PAP_B [of Horton et al., 2020]")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    assert_informal("Oerstedia sp_Bering [of Chernyshev & Polyakova, 2022]")
        .taxon("Oerstedia")
        .rank(Rank::Species)
        .phrase("sp_Bering [of Chernyshev & Polyakova, 2022]")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    assert_informal("Parandaniexis sp_JAVA")
        .taxon("Parandaniexis")
        .rank(Rank::Species)
        .phrase("sp_JAVA")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

#[test]
fn underscore_new_subspecies_designation_keeps_the_species() {
    assert_name("Farrea occa n_ssp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .binomial("Farrea", None, "occa", Rank::Subspecies)
        .type_(NameType::Informal)
        .phrase("n_ssp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .nothing_else();
}

#[test]
fn glued_new_genus_designation_is_informal_not_a_binomial() {
    assert_informal("Rossellidae_n_gen [of Dohrmann et al., 2023]")
        .taxon("Rossellidae")
        .rank(Rank::Genus)
        .phrase("n_gen [of Dohrmann et al., 2023]")
        .taxon_rank(Rank::Genus)
        .nothing_else();
    assert_informal("Rossellidae_n_gen n_sp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .taxon("Rossellidae")
        .rank(Rank::Species)
        .phrase("n_gen n_sp_NIWA_SO254 [of Dohrmann et al., 2023]")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

#[test]
fn underscore_designation_canonical_has_no_synthetic_sp_marker() {
    // the designation already names the rank — rendering must not prepend its own "sp."
    for (input, canonical) in [
        (
            "Aulocalyx n_sp_NIWA_SO254 [of Dohrmann et al., 2023]",
            "Aulocalyx n_sp_NIWA_SO254 [of Dohrmann et al., 2023]",
        ),
        ("Parandaniexis sp_JAVA", "Parandaniexis sp_JAVA"),
        (
            "Rossellidae_n_gen n_sp_NIWA_SO254 [of Dohrmann et al., 2023]",
            "Rossellidae n_gen n_sp_NIWA_SO254 [of Dohrmann et al., 2023]",
        ),
    ] {
        match nameparser::parse(input, None, None, None) {
            nameparser::ParseResult::Parsed(pn) => assert_eq!(
                pn.canonical_name_without_authorship().as_deref(),
                Some(canonical)
            ),
            other => panic!("expected `{input}` to parse, got {other:?}"),
        }
    }
}

#[test]
fn separate_authorship_of_a_provisional_name_lands_in_the_phrase() {
    // The embedded form swallows a trailing authorship into the phrase
    // (`Cantuaria sp. Forster, 1968` → phrase `sp. Forster, 1968`); the CLB shape must not
    // silently drop it instead.
    assert_informal_hinted(
        "Cantuaria sp.",
        Some("Forster, 1968"),
        Some(Rank::Species),
        None,
    )
    .taxon("Cantuaria")
    .taxon_rank(Rank::Genus)
    .rank(Rank::Species)
    .phrase("sp. Forster, 1968")
    .nothing_else();
}

#[test]
fn redundant_separate_authorship_is_not_appended_twice() {
    // sources often repeat the authorship in both columns, not always identically
    for authorship in ["Forster, 1968", "Forster 1968", "Forster"] {
        assert_informal_hinted(
            "Cantuaria sp. Forster, 1968",
            Some(authorship),
            Some(Rank::Species),
            None,
        )
        .taxon("Cantuaria")
        .phrase("sp. Forster, 1968")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .nothing_else();
    }
    // a bare marker repeated as the "authorship"
    assert_informal_hinted("Saprinus sp.", Some("sp."), Some(Rank::Genus), None)
        .taxon("Saprinus")
        .phrase("sp.")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Genus)
        .nothing_else();
}

#[test]
fn separate_of_citation_of_a_designation_lands_in_the_phrase() {
    assert_informal_hinted(
        "Accacladocoelium sp.",
        Some("[of Sokolov et al., 2025]"),
        Some(Rank::Species),
        None,
    )
    .taxon("Accacladocoelium")
    .taxon_rank(Rank::Genus)
    .rank(Rank::Species)
    .phrase("sp. [of Sokolov et al., 2025]")
    .nothing_else();
    assert_name_hinted(
        "Farrea occa n_ssp_NIWA_SO254",
        Some("[of Dohrmann et al., 2023]"),
        Some(Rank::Subspecies),
        None,
    )
    .binomial("Farrea", None, "occa", Rank::Subspecies)
    .type_(NameType::Informal)
    .phrase("n_ssp_NIWA_SO254 [of Dohrmann et al., 2023]")
    .nothing_else();
    // the same citation repeated in both columns is not appended twice
    assert_informal_hinted(
        "Accacladocoelium sp. [of Sokolov et al., 2025]",
        Some("[of Sokolov et al., 2025]"),
        None,
        None,
    )
    .taxon("Accacladocoelium")
    .phrase("sp. [of Sokolov et al., 2025]")
    .taxon_rank(Rank::Genus)
    .rank(Rank::Species)
    .nothing_else();
}

// ---- C. a bracketed single word is an annotation, not an author --------------------------------

#[test]
fn bracketed_single_word_is_a_phrase_not_an_author() {
    assert_informal("Acanthoecidae [Nudiform]")
        .taxon("Acanthoecidae")
        .phrase("[Nudiform]")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .nothing_else();
    assert_informal("Leptocephalus [Moringuidae]")
        .taxon("Leptocephalus")
        .phrase("[Moringuidae]")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .nothing_else();
    assert_informal_hinted(
        "Leptocephalus",
        Some("[Ophichthidae]"),
        Some(Rank::Genus),
        None,
    )
    .taxon("Leptocephalus")
    .rank(Rank::Genus)
    .phrase("[Ophichthidae]")
    .taxon_rank(Rank::Genus)
    .nothing_else();
}

#[test]
fn bracketed_author_in_the_separate_authorship_is_an_attributed_author() {
    // `[Renier]`, `[Boucek]`, `[Röding]` are common anonymous-work authors in CLB's authorship
    // column — only a family-group name in brackets is an annotation. The brackets mark the
    // work's anonymity (ICZN Recommendation 51D).
    assert_name_hinted("Spongia", Some("[Renier]"), Some(Rank::Genus), None)
        .monomial_rank("Spongia", Rank::Genus)
        .comb_anon(None, &["Renier"])
        .nothing_else();
}

#[test]
fn bracketed_anonymous_author_with_year_is_an_attributed_author() {
    // ICZN Recommendation 51D: the author of an anonymous work in square brackets.
    assert_name("Aus bus [Hübner], 1806")
        .species("Aus", "bus")
        .comb_anon(Some("1806"), &["Hübner"])
        .nothing_else();
}

#[test]
fn parenthesised_single_word_is_still_a_basionym_author() {
    assert_name("Abies alba (Müller)")
        .species("Abies", "alba")
        .bas_authors(None, &["Müller"])
        .nothing_else();
}

// ---- D. single-letter epithets are informal designations ---------------------------------------

#[test]
fn single_letter_species_epithet_is_informal() {
    // ICZN Art. 11.9.1: a species-group name has more than one letter. `a` is also an author
    // particle, which used to swallow it into the authorship.
    for letter in ["a", "b"] {
        assert_name(&format!(
            "Collettea {letter} Blazewicz-Paszkowycz & Larsen, 2005"
        ))
        .species("Collettea", letter)
        .type_(NameType::Informal)
        .comb_authors(Some("2005"), &["Blazewicz-Paszkowycz", "Larsen"])
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
    }
    assert_name_hinted(
        "Collettea a",
        Some("Blazewicz-Paszkowycz & Larsen, 2005"),
        Some(Rank::Species),
        None,
    )
    .species("Collettea", "a")
    .type_(NameType::Informal)
    .comb_authors(Some("2005"), &["Blazewicz-Paszkowycz", "Larsen"])
    .warning(&[nameparser::model::warnings::SINGLE_LETTER])
    .nothing_else();
}

#[test]
fn abbreviated_particle_after_the_genus_is_still_an_author_particle() {
    assert_name("Micropleura v Linstow, 1906")
        .monomial("Micropleura")
        .comb_authors(Some("1906"), &["v Linstow"])
        .nothing_else();
}

#[test]
fn single_letter_after_an_infraspecific_marker_is_the_epithet() {
    // mirrors the existing uppercase handling (`var. A` → infraspecificEpithet `A`, INFORMAL)
    for letter in ["a", "b"] {
        assert_name(&format!("Undella hyalina var. {letter} Brandt, 1907"))
            .infra_species("Undella", "hyalina", Rank::Variety, letter)
            .type_(NameType::Informal)
            .comb_authors(Some("1907"), &["Brandt"])
            .warning(&[nameparser::model::warnings::SINGLE_LETTER])
            .nothing_else();
    }
}

#[test]
fn letter_ahead_of_a_real_epithet_is_not_a_designation() {
    // an informal rank letter before the epithet, after a marker…
    assert_name("Tetraria compar var. b minor Kük.")
        .infra_species("Tetraria", "compar", Rank::Variety, "minor")
        .comb_authors(None, &["Kük."])
        .nothing_else();
    // …and one in the species slot lost its hyphen (ICZN Art. 32.5.2.4.3)
    for (name, genus, epithet, year, author) in [
        (
            "Curculio c.album Scopoli, J.A., 1763",
            "Curculio",
            "c-album",
            "1763",
            "J.A.Scopoli",
        ),
        (
            "Drepana z nigrum Bryk, 1942",
            "Drepana",
            "z-nigrum",
            "1942",
            "Bryk",
        ),
        (
            "Papilio C album Linnaeus, 1758",
            "Papilio",
            "c-album",
            "1758",
            "Linnaeus",
        ),
        (
            "Agrotis c.-nigrum Linnaeus, 1758",
            "Agrotis",
            "c-nigrum",
            "1758",
            "Linnaeus",
        ),
        (
            "Plusia v argenteum Esper, 1798",
            "Plusia",
            "v-argenteum",
            "1798",
            "Esper",
        ),
    ] {
        assert_name(name)
            .species(genus, epithet)
            .comb_authors(Some(year), &[author])
            .nothing_else();
    }
    assert_name("Xestia c nigrum (Linnaeus, 1758)")
        .species("Xestia", "c-nigrum")
        .bas_authors(Some("1758"), &["Linnaeus"])
        .nothing_else();
    // the species epithet of a subspecies cut short
    for (name, genus, letter, epithet) in [
        ("Corvus c. cornix Linnaeus, 1758", "Corvus", "c", "cornix"),
        ("Motacilla a alba Linnaeus, 1758", "Motacilla", "a", "alba"),
        (
            "Passer d. domesticus Linnaeus, 1758",
            "Passer",
            "d",
            "domesticus",
        ),
        ("Parus m. major Linnaeus, 1758", "Parus", "m", "major"),
    ] {
        assert_name(name)
            .infra_species(genus, letter, Rank::InfraspecificName, epithet)
            .comb_authors(Some("1758"), &["Linnaeus"])
            .warning(&[warnings::SINGLE_LETTER])
            .nothing_else();
    }
    // a rank or a hybrid sign
    assert_name("Agaricus campestris v. alba Fr.")
        .infra_species("Agaricus", "campestris", Rank::Variety, "alba")
        .comb_authors(None, &["Fr."])
        .nothing_else();
    assert_name("Rosa x alba")
        .species("Rosa", "alba")
        .notho(&[NamePart::Specific])
        .code(NomCode::Botanical)
        .nothing_else();
}

#[test]
fn parenthesised_letter_after_an_infraspecific_marker_is_the_phrase() {
    // the #16 designation path keeps it verbatim, like `var. 3`
    for letter in ["a", "A"] {
        assert_name(&format!(
            "Paraconchoecia oblonga f. ({letter}) Müller, 1906"
        ))
        .binomial("Paraconchoecia", None, "oblonga", Rank::Form)
        .phrase(&format!("({letter})"))
        .type_(NameType::Informal)
        .comb_authors(Some("1906"), &["Müller"])
        .nothing_else();
    }
}

// ---- E. a parenthesised sensu is a taxonomic note ----------------------------------------------

#[test]
fn parenthesised_sensu_is_a_taxonomic_note() {
    assert_name("Gregariella splendida (sensu Reeve, 1858)")
        .species("Gregariella", "splendida")
        .sensu("sensu Reeve, 1858")
        .nothing_else();
}

#[test]
fn parenthesised_sensu_of_a_provisional_name_stays_in_the_phrase() {
    // the citation tells whose designation this is — it must not be dropped
    assert_informal("Coprosma species a (sensu Eagle)")
        .taxon("Coprosma")
        .rank(Rank::Species)
        .phrase("species a (sensu Eagle)")
        .taxon_rank(Rank::Genus)
        .nothing_else();
}

// ---- F. a fully quoted multi-word label is not a name ------------------------------------------

#[test]
fn fully_quoted_group_label_is_unparsable() {
    assert_unparsable("\"Lower Heterobranchia\"", NameType::Other);
}

#[test]
fn fully_quoted_name_is_parsed_without_its_quotes() {
    // a CSV/export artefact: the quotes wrap a perfectly good name
    assert_name("\"Accipiter bicolor (Vieillot, 1817)\"")
        .species("Accipiter", "bicolor")
        .bas_authors(Some("1817"), &["Vieillot"])
        .nothing_else();
}

// ---- G. trace fossils / ichnotaxa ---------------------------------------------------------------

#[test]
fn trace_fossil_label_with_an_anchor_is_informal() {
    assert_informal("Echinoid trace fossils (ichnotaxa)")
        .taxon("Echinoid")
        .phrase("trace fossils (ichnotaxa)")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .nothing_else();
    assert_informal("Echinoid trace fossils")
        .taxon("Echinoid")
        .phrase("trace fossils")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .nothing_else();
    assert_informal("Trilobita-trace fossils")
        .taxon("Trilobita")
        .phrase("trace fossils")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Unranked)
        .nothing_else();
}

#[test]
fn trace_fossil_label_without_an_anchor_is_unparsable() {
    assert_unparsable("Trace fossils", NameType::Other);
    assert_unparsable("Trace-fossils", NameType::Other);
    assert_unparsable("Trace-fossils attributed to", NameType::Other);
}

#[test]
fn ichno_genera_and_bare_anchor_stay_scientific() {
    assert_name("Ichnospongia")
        .monomial("Ichnospongia")
        .nothing_else();
    assert_name("Echinoid").monomial("Echinoid").nothing_else();
}

// ---- H. a leading question mark doubts the genus ----------------------------------------------

#[test]
fn leading_question_mark_doubts_the_genus() {
    // like `Sydonia? alba` (a `?` qualifier, INFORMAL, doubtful) — the genus must not be lost
    for name in ["?Sydonia alba", "? Sydonia alba"] {
        assert_name(name)
            .species("Sydonia", "alba")
            .qualifiers(&[(NamePart::Generic, "?")])
            .type_(NameType::Informal)
            .doubtful()
            .warning(&["question marks removed"])
            .nothing_else();
    }
    assert_name("?Lupocyclus sexspinosus Leene, 1940")
        .species("Lupocyclus", "sexspinosus")
        .qualifiers(&[(NamePart::Generic, "?")])
        .type_(NameType::Informal)
        .doubtful()
        .warning(&["question marks removed"])
        .comb_authors(Some("1940"), &["Leene"])
        .nothing_else();
    // a bare uninomial is informal too, anchored on itself (#192)
    assert_name("?Monotremata")
        .monomial("Monotremata")
        .qualifiers(&[(NamePart::Generic, "?")])
        .type_(NameType::Informal)
        .doubtful()
        .warning(&["question marks removed"])
        .nothing_else();
}

#[test]
fn leading_question_mark_before_an_indet_marker_keeps_the_genus() {
    assert_name_hinted(
        "?Archaeopharetra sp.",
        Some("of Zhuravlev & Gravestock 1994"),
        Some(Rank::Species),
        None,
    )
    .genus_rank("Archaeopharetra", Rank::Species)
    .qualifiers(&[(NamePart::Generic, "?")])
    .phrase("sp. of Zhuravlev & Gravestock 1994")
    .type_(NameType::Informal)
    .doubtful()
    .warning(&[warnings::QUESTION_MARKS_REMOVED])
    .nothing_else();
}

#[test]
fn leading_question_mark_before_an_epithet_is_still_a_missing_genus() {
    // a placeholder like "fungi Meigen, 1830" (leading_prefixes.rs), whose parts the raw parse keeps
    assert_unparsable("? alba Smith", NameType::Placeholder);
    assert_raw_name("? alba Smith")
        .species("?", "alba")
        .comb_authors(None, &["Smith"])
        .type_(NameType::Placeholder)
        .nothing_else();
}

#[test]
fn leading_question_mark_with_a_subgenus_doubts_the_genus() {
    assert_name("? Callidium (Phymatodes) semicircularis")
        .species_ig("Callidium", "Phymatodes", "semicircularis")
        .qualifiers(&[(NamePart::Generic, "?")])
        .type_(NameType::Informal)
        .doubtful()
        .warning(&["question marks removed"])
        .nothing_else();
}

// ---- I. a leading cf./aff. qualifies the genus -------------------------------------------------

#[test]
fn leading_cf_aff_qualifies_the_genus() {
    // like the in-name `Abies cf. alba` (qualifier, INFORMAL) — the genus must not be lost
    for (name, q) in [
        ("cf. Platypeltis croftii", "cf."),
        ("Cf. Platypeltis croftii", "cf."),
        ("cf Platypeltis croftii", "cf."),
        ("aff. Platypeltis croftii", "aff."),
    ] {
        assert_name(name)
            .species("Platypeltis", "croftii")
            .qualifiers(&[(NamePart::Generic, q)])
            .type_(NameType::Informal)
            .nothing_else();
    }
    assert_name("aff. Abies alba Mill.")
        .species("Abies", "alba")
        .qualifiers(&[(NamePart::Generic, "aff.")])
        .type_(NameType::Informal)
        .comb_authors(None, &["Mill."])
        .nothing_else();
    // a bare uninomial stays a Parsed name, so the qualifier survives
    assert_name("cf. Anthomuricea")
        .monomial("Anthomuricea")
        .qualifiers(&[(NamePart::Generic, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn leading_cf_before_an_indet_marker_keeps_the_genus() {
    // the qualified genus leaves no anchor
    assert_name("cf. Stichococcus sp. FontaineG1")
        .genus_rank("Stichococcus", Rank::Species)
        .qualifiers(&[(NamePart::Generic, "cf.")])
        .phrase("sp. FontaineG1")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn leading_cf_canonical_shows_the_qualifier() {
    let pn = nameparser::parse_name("cf. Platypeltis croftii", None, None, None).unwrap();
    assert_eq!(
        pn.canonical_name_complete().as_deref(),
        Some("cf. Platypeltis croftii")
    );
}

#[test]
fn leading_cf_before_an_html_wrapped_genus_qualifies_the_genus() {
    assert_name("cf. <em>Dicopia</em> fragilis")
        .species("Dicopia", "fragilis")
        .qualifiers(&[(NamePart::Generic, "cf.")])
        .type_(NameType::Informal)
        .warning(&["xml tags removed"])
        .nothing_else();
}

#[test]
fn an_underscore_for_the_space_after_the_genus() {
    assert_name("Calopteryx_splendens splendens")
        .infra_species(
            "Calopteryx",
            "splendens",
            Rank::InfraspecificName,
            "splendens",
        )
        .nothing_else();
}

#[test]
fn a_question_mark_in_brackets_after_the_genus_doubts_it() {
    // the bracket made a uninomial and the epithet its author (#174)
    for name in [
        "Agrion (?) satelles",
        "Agrion(?) satelles",
        "Agrion ( ? ) satelles",
        "Agrion [?] satelles",
    ] {
        assert_name(name)
            .species("Agrion", "satelles")
            .qualifiers(&[(NamePart::Generic, "?")])
            .type_(NameType::Informal)
            .doubtful()
            .warning(&["question marks removed"])
            .nothing_else();
    }
    assert_name_auth("Abax (?) sulcipennis", "Macleay 1873")
        .species("Abax", "sulcipennis")
        .qualifiers(&[(NamePart::Generic, "?")])
        .type_(NameType::Informal)
        .doubtful()
        .warning(&["question marks removed"])
        .comb_authors(Some("1873"), &["Macleay"])
        .nothing_else();
    // the doubt stays out of the name (#243)
    let agrion = nameparser::parse_name("Agrion (?) satelles", None, None, None).unwrap();
    assert_eq!(agrion.canonical_name().as_deref(), Some("Agrion satelles"));

    // in the subgenus's brackets it doubts the subgenus
    for name in [
        "Glenea (? Macroglenea) anulicornis Gressitt, 1951",
        "Glenea (Macroglenea?) anulicornis Gressitt, 1951",
    ] {
        assert_name(name)
            .species_ig("Glenea", "Macroglenea", "anulicornis")
            .qualifiers(&[(NamePart::Infrageneric, "?")])
            .type_(NameType::Informal)
            .doubtful()
            .warning(&["question marks removed"])
            .comb_authors(Some("1951"), &["Gressitt"])
            .nothing_else();
    }
    let glenea =
        nameparser::parse_name("Glenea (? Macroglenea) anulicornis", None, None, None).unwrap();
    assert_eq!(
        glenea.canonical_name_complete().as_deref(),
        Some("Glenea (Macroglenea) anulicornis")
    );
    assert_eq!(
        glenea
            .anchor()
            .map(|a| a.canonical_name().unwrap_or_default()),
        Some("Glenea".to_string())
    );

    // a particle after it opens an author
    assert_name("Agrion (?) de Selys")
        .monomial("Agrion")
        .comb_authors(None, &["de Selys"])
        .qualifiers(&[(NamePart::Generic, "?")])
        .type_(NameType::Informal)
        .doubtful()
        .warning(&[warnings::QUESTION_MARKS_REMOVED])
        .nothing_else();
}

#[test]
fn a_quoted_genus_loses_its_quotes_but_stays_doubtful() {
    // #190
    assert_name("“Centrolene” durrellorum")
        .species("Centrolene", "durrellorum")
        .doubtful()
        .nothing_else();
    assert_name("\"Cryptorhynchops\"")
        .monomial("Cryptorhynchops")
        .doubtful()
        .nothing_else();
}

#[test]
fn a_qualified_uninomial_is_informal_and_anchored_on_itself() {
    // #186, #192
    for (name, q) in [("aff. Anthurium", "aff."), ("cf. Craticula", "cf.")] {
        let taxon = name.split(' ').nth(1).unwrap();
        assert_name(name)
            .monomial(taxon)
            .qualifiers(&[(NamePart::Generic, q)])
            .type_(NameType::Informal)
            .nothing_else();
    }
    for name in ["Sacculina?", "Sacculina ?"] {
        assert_name(name)
            .monomial("Sacculina")
            .qualifiers(&[(NamePart::Generic, "?")])
            .type_(NameType::Informal)
            .doubtful()
            .warning(&["question marks removed"])
            .nothing_else();
    }
}
