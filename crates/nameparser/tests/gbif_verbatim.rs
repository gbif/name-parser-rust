// SPDX-License-Identifier: Apache-2.0
//! Shapes of real names in GBIF occurrence data, found by comparing two versions of the engine on the
//! 1.6 million distinct verbatim names of 250 random files of the snapshot of 2026-12-01.

mod common;
use common::*;
use nameparser::model::{warnings, NameType, NomCode, Rank};

/// The higher classification glued behind the name became an epithet, its taxon the first author.
#[test]
fn classification_between_name_and_author() {
    assert_name("Physa turrita subterclass Tectipleura A. E. Férussac, 1814")
        .species("Physa", "turrita")
        .comb_authors(Some("1814"), &["A.E.Férussac"])
        .warning(&["Removed: subterclass Tectipleura"])
        .nothing_else();
    assert_name("Carcinus maenas subsection Heterotremata section Eubrachyura (Linnaeus, 1758)")
        .species("Carcinus", "maenas")
        .bas_authors(Some("1758"), &["Linnaeus"])
        .warning(&["Removed: subsection Heterotremata section Eubrachyura"])
        .nothing_else();
    assert_name("Nebela tubulosa higher taxon Amoebae")
        .species("Nebela", "tubulosa")
        .warning(&["Removed: higher taxon Amoebae"])
        .nothing_else();
    assert_name("Bosmina coregoni lilljeborgi parvorder Cladoceromorpha Sars")
        .infra_species(
            "Bosmina",
            "coregoni",
            Rank::InfraspecificName,
            "lilljeborgi",
        )
        .comb_authors(None, &["Sars"])
        .warning(&["Removed: parvorder Cladoceromorpha"])
        .nothing_else();
    assert_name(
        "Potamon fluviatile ibericum var. ibericum subsection Heterotremata section Eubrachyura",
    )
    .infra_species("Potamon", "fluviatile", Rank::Variety, "ibericum")
    .warning(&[
        "Removed: subsection Heterotremata section Eubrachyura",
        "Removed: ibericum",
        warnings::QUADRINOMIAL,
    ])
    .nothing_else();
    assert_name("Talitrus saltator parvorder Talitridira epifamily Talitroidae")
        .species("Talitrus", "saltator")
        .warning(&["Removed: parvorder Talitridira epifamily Talitroidae"])
        .nothing_else();
    assert_name("Chimaera infraphylum Gnathostomata Linnaeus, 1758")
        .monomial("Chimaera")
        .comb_authors(Some("1758"), &["Linnaeus"])
        .warning(&["Removed: infraphylum Gnathostomata"])
        .nothing_else();
}

/// Ranks of infrageneric names stay what they are right behind the genus.
#[test]
fn infrageneric_ranks_are_no_classification() {
    assert_name("Rubus series Radulae (Focke) Focke")
        .infrageneric_at("Rubus", Rank::SeriesBotany, "Radulae")
        .bas_authors(None, &["Focke"])
        .comb_authors(None, &["Focke"])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("Leccinum subsection Scabra")
        .infrageneric_at("Leccinum", Rank::SubsectionBotany, "Scabra")
        .code(NomCode::Botanical)
        .nothing_else();
}

/// Some sources put the whole name into the authorship column; it became part of the first author.
#[test]
fn name_repeated_in_the_authorship() {
    assert_name_auth("Xylopia phloiodora", "Xylopia phloiodora Mildbr.")
        .species("Xylopia", "phloiodora")
        .comb_authors(None, &["Mildbr."])
        .nothing_else();
    assert_name_auth("Aus bus subsp. cus", "Aus bus subsp. cus (Mill.) De Wild.")
        .infra_species("Aus", "bus", Rank::Subspecies, "cus")
        .bas_authors(None, &["Mill."])
        .comb_authors(None, &["De Wild."])
        .nothing_else();
}

/// Old epithets after persons and genera have a capital. They became the author, or the phrase of an
/// unnamed taxon.
#[test]
fn capitalised_infraspecific_epithets() {
    assert_name("Aus bus subsp. Koenigii (Retz.) Durand")
        .infra_species("Aus", "bus", Rank::Subspecies, "koenigii")
        .bas_authors(None, &["Retz."])
        .comb_authors(None, &["Durand"])
        .warning(&[warnings::CAPITALISED_EPITHET])
        .nothing_else();
    assert_name("Imperata cylindrica (Linn.) Beauv. var. Koenigii (Retz.) Durand et Schinz")
        .infra_species("Imperata", "cylindrica", Rank::Variety, "koenigii")
        .bas_authors(None, &["Retz."])
        .comb_authors(None, &["Durand", "Schinz"])
        .specific_bas_authors(None, &["Linn."])
        .specific_authors(None, &["Beauv."])
        .warning(&[warnings::CAPITALISED_EPITHET])
        .nothing_else();
    assert_name_auth(
        "Elymus elymoides subsp. Californicus",
        "(J.G. Sm.) Barkworth",
    )
    .infra_species("Elymus", "elymoides", Rank::Subspecies, "californicus")
    .bas_authors(None, &["J.G.Sm."])
    .comb_authors(None, &["Barkworth"])
    .warning(&[warnings::CAPITALISED_EPITHET])
    .nothing_else();
    // a phrase name has a place there and the number of its voucher
    let n = nameparser::parse_name(
        "Eryngium pinnatifidum subsp. Umbraphilum (G.J.Keighery 13967)",
        None,
        None,
        None,
    )
    .expect("a name");
    assert_eq!(n.type_, NameType::Informal);
    assert_eq!(
        n.phrase.as_deref(),
        Some("Umbraphilum (G.J.Keighery 13967)")
    );
}

#[test]
fn a_cultivar_given_twice() {
    assert_name("Sedum spectabile Boreau var. 'Herbstfreude' 'Herbstfreude'")
        .cultivar_sp("Sedum", "spectabile", "Herbstfreude")
        .specific_authors(None, &["Boreau"])
        .code(NomCode::Cultivars)
        .nothing_else();
    assert_name("Rudbeckia laciniata L. subsp. 'Herbstsonne' var. 'Herbstsonne' 'Herbstsonne'")
        .cultivar_sp("Rudbeckia", "laciniata", "Herbstsonne")
        .specific_authors(None, &["L."])
        .code(NomCode::Cultivars)
        .nothing_else();
    assert_name("Cupressocyparis leylandii var. 'naylor's Blue' 'naylors Blue'")
        .cultivar_sp("Cupressocyparis", "leylandii", "naylors Blue")
        .code(NomCode::Cultivars)
        .nothing_else();
}

/// Two capitals behind the comma are initials, not the junior or the second.
#[test]
fn initials_that_look_like_a_generation() {
    assert_name("Gavia Forster, JR, 1788")
        .monomial("Gavia")
        .comb_authors(Some("1788"), &["J.R.Forster"])
        .nothing_else();
    assert_name("Oenanthe pleschanka (Lepekhin, II, 1770)")
        .species("Oenanthe", "pleschanka")
        .bas_authors(Some("1770"), &["I.I.Lepekhin"])
        .nothing_else();
    // the junior in any other spelling
    for name in ["Gavia Forster, Jr, 1788", "Gavia FORSTER, JR, 1788"] {
        assert_name(name)
            .monomial("Gavia")
            .comb_authors(Some("1788"), &["Forster Jr"])
            .nothing_else();
    }
}

/// Who changed the status of a name is no co-author of it.
#[test]
fn author_of_a_status_note() {
    assert_name("Amoebidae Ehrenberg, 1838, stat. nov. Page, 1987")
        .monomial("Amoebidae")
        .comb_authors(Some("1838"), &["Ehrenberg"])
        .nom_note("stat. nov. Page, 1987")
        .nothing_else();
    assert_name("Aus bus Smith, 1900 comb. nov. Jones, 1910")
        .species("Aus", "bus")
        .comb_authors(Some("1900"), &["Smith"])
        .nom_note("comb. nov. Jones, 1910")
        .nothing_else();
    // the combination author of a basionym in brackets
    assert_name("Aus bus (Smith, 1900) comb. nov. Jones")
        .species("Aus", "bus")
        .bas_authors(Some("1900"), &["Smith"])
        .comb_authors(None, &["Jones"])
        .nom_note("comb. nov.")
        .nothing_else();
}

/// Written out, "nova" after an infraspecific marker is an epithet, abbreviated it is a note.
#[test]
fn nova_as_an_infraspecific_epithet() {
    assert_name("Arabis nova subsp. nova")
        .infra_species("Arabis", "nova", Rank::Subspecies, "nova")
        .nothing_else();
    assert_name("Dalea cylindrica var. nova")
        .infra_species("Dalea", "cylindrica", Rank::Variety, "nova")
        .nothing_else();
}

#[test]
fn labels_of_unnamed_species() {
    assert_informal("Synbranchus sp. ANSP 197877 t3122")
        .taxon("Synbranchus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. ANSP 197877 t3122")
        .nothing_else();
    assert_informal("Wolbachia endosymbiont strain TRS of Brugia malayi")
        .taxon("Wolbachia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("endosymbiont strain TRS of Brugia malayi")
        .nothing_else();
    assert_informal("Pheidole SS yel01")
        .taxon("Pheidole")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("SS yel01")
        .nothing_else();
    // a submitter's initials, no granulovirus
    assert_informal("Dendromus sp. indet. 2 GV-2021")
        .taxon("Dendromus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. 2 GV-2021")
        .nothing_else();
}

#[test]
fn a_garden_catalogue_is_no_author() {
    assert_name("Bignonia corymbosa Vent., Jardin de la Malmaison")
        .species("Bignonia", "corymbosa")
        .comb_authors(None, &["Vent."])
        .published_in("Jardin de la Malmaison")
        .warning(&[warnings::NOMENCLATURAL_REFERENCE])
        .nothing_else();
}
