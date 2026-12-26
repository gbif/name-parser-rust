// SPDX-License-Identifier: Apache-2.0
//! Nomenclatural notes on a new rank or status, in lists and before other notes: what
//! `org.gbif:name-parser` read as an epithet or an author. `subsp. nov.` replaced the epithet of
//! the subspecies, and `nom. illeg. non L.` made L. an author of the name.

mod common;
use common::*;
use nameparser::model::{NamePart, NameType, NomCode, Rank};

#[test]
fn a_new_rank_after_a_complete_name() {
    assert_name("Aus bus subsp. cus Smith, 1990, subsp. nov.")
        .infra_species("Aus", "bus", Rank::Subspecies, "cus")
        .comb_authors(Some("1990"), &["Smith"])
        .nom_note("subsp. nov.")
        .nothing_else();
    assert_name("Aus bus subsp. cus Smith (subsp. nov.)")
        .infra_species("Aus", "bus", Rank::Subspecies, "cus")
        .comb_authors(None, &["Smith"])
        .nom_note("subsp. nov.")
        .nothing_else();
    assert_name("Aus bus cus Smith, ssp. nov.")
        .infra_species("Aus", "bus", Rank::InfraspecificName, "cus")
        .comb_authors(None, &["Smith"])
        .nom_note("ssp. nov.")
        .nothing_else();
    assert_name("Aus bus f. cus Smith, f. nov.")
        .infra_species("Aus", "bus", Rank::Form, "cus")
        .comb_authors(None, &["Smith"])
        .nom_note("f. nov.")
        .nothing_else();
    assert_name("Ausinae Smith, subfam. nov.")
        .monomial_rank("Ausinae", Rank::Subfamily)
        .comb_authors(None, &["Smith"])
        .nom_note("subfam. nov.")
        .nothing_else();
    assert_name("Aus (Bus) Smith, subgen. nov.")
        .infrageneric_at("Aus", Rank::Subgenus, "Bus")
        .comb_authors(None, &["Smith"])
        .nom_note("subgen. nov.")
        .nothing_else();
    assert_name("Carex sect. Ovales Kunth, sect. nov.")
        .infrageneric_at("Carex", Rank::SectionBotany, "Ovales")
        .comb_authors(None, &["Kunth"])
        .nom_note("sect. nov.")
        .code(NomCode::Botanical)
        .nothing_else();
}

/// No epithet yet: an informal name, as `Abies sp. nov.` is.
#[test]
fn a_new_subspecies_not_named_yet() {
    assert_name("Heliconius timareta subsp. nov.")
        .indet("Heliconius", "timareta", Rank::Subspecies)
        .nom_note("subsp. nov.")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn a_new_or_revived_status() {
    for (name, note) in [
        ("Aus bus (Smith, 1900) stat. nov.", "stat. nov."),
        ("Aus bus (Smith, 1900) Stat. Nov.", "Stat. Nov."),
        ("Aus bus (Smith, 1900) Comb. Nov.", "Comb. Nov."),
        ("Aus bus (Smith, 1900) stat. rev.", "stat. rev."),
        ("Aus bus (Smith, 1900) [stat. rev.]", "stat. rev."),
        ("Aus bus (Smith, 1900) (stat. nov.)", "stat. nov."),
        (
            "Aus bus (Smith, 1900) stat. et comb. nov.",
            "stat. et comb. nov.",
        ),
        ("Aus bus (Smith, 1900), n. comb.", "n. comb."),
        ("Aus bus (Smith, 1900), nov. comb.", "nov. comb."),
        (
            "Aus bus (Smith, 1900), comb. nov., stat. nov.",
            "comb. nov., stat. nov.",
        ),
    ] {
        assert_name(name)
            .species("Aus", "bus")
            .bas_authors(Some("1900"), &["Smith"])
            .nom_note(note)
            .nothing_else();
    }
    // before the author, where "stat" was an infraspecific epithet
    assert_name("Aus bus stat. nov. Smith")
        .species("Aus", "bus")
        .comb_authors(None, &["Smith"])
        .nom_note("stat. nov.")
        .nothing_else();
}

#[test]
fn a_list_of_notes() {
    for (name, note) in [
        (
            "Abies alba Mill., nom. illeg., nom. superfl.",
            "nom. illeg., nom. superfl.",
        ),
        (
            "Abies alba Mill. nom. cons., typ. cons.",
            "nom. cons., typ. cons.",
        ),
        (
            "Abies alba Mill. gen. nov., sp. nov.",
            "gen. nov., sp. nov.",
        ),
        ("Abies alba Mill., gen. et sp. nov.", "gen. et sp. nov."),
        // Latin as they are, whichever "and" the source has, but not between two authors
        ("Abies alba Mill., gen. & sp. nov.", "gen. et sp. nov."),
        (
            "Abies alba Mill. [nom. et typ. cons.]",
            "nom. et typ. cons.",
        ),
        ("Abies alba Mill., nom. & typ. cons.", "nom. et typ. cons."),
        (
            "Abies alba Mill., nom. and typ. cons.",
            "nom. et typ. cons.",
        ),
        (
            "Abies alba Mill. nom. nov. pro Aus cus Smith et Jones",
            "nom. nov. pro Aus cus Smith & Jones.",
        ),
        // the article of the Code the name is invalid under was an author "Art."
        (
            "Abies alba Mill., nom. inval. (Art. 36.1)",
            "nom. inval. (Art. 36.1)",
        ),
        (
            "Abies alba Mill., nom. inval., Art. 32.1",
            "nom. inval., Art. 32.1",
        ),
        // the name replaced was a second author
        (
            "Abies alba Mill., nom. nov. pro Abies nigra",
            "nom. nov. pro Abies nigra.",
        ),
        (
            "Abies alba Mill., orth. var. of Abies alva",
            "orth. var. of Abies alva.",
        ),
        (
            "Abies alba Mill., sine descr. [nom. inval.]",
            "sine descr. nom. inval.",
        ),
    ] {
        assert_name(name)
            .species("Abies", "alba")
            .comb_authors(None, &["Mill."])
            .nom_note(note)
            .nothing_else();
    }
}

/// With no comma before `non`, as IPNI writes it, the author of the homonym was one of the name.
#[test]
fn a_taxonomic_note_after_a_nomenclatural_one() {
    for (name, nom, sensu) in [
        (
            "Abies alba Mill., nom. illeg. non L.",
            "nom. illeg.",
            "non L.",
        ),
        (
            "Abies alba Mill. nom. illeg. non Mill. 1768",
            "nom. illeg.",
            "non Mill. 1768",
        ),
        (
            "Abies alba Mill. nom. nud. sensu Smith",
            "nom. nud.",
            "sensu Smith",
        ),
        (
            "Abies alba Mill., nom. illeg. [non L.]",
            "nom. illeg.",
            "non L.",
        ),
    ] {
        assert_name(name)
            .species("Abies", "alba")
            .comb_authors(None, &["Mill."])
            .nom_note(nom)
            .sensu(sensu)
            .nothing_else();
    }
    assert_name("Aus bus (Smith) comb. nov. non Jones")
        .species("Aus", "bus")
        .bas_authors(None, &["Smith"])
        .nom_note("comb. nov.")
        .sensu("non Jones")
        .nothing_else();
}

/// Orth describes snail-killing flies; his name in the bracket of a basionym was a note (#222).
#[test]
fn surnames_like_a_note() {
    assert_name("Pherbellia bus (Orth, 1978)")
        .species("Pherbellia", "bus")
        .bas_authors(Some("1978"), &["Orth"])
        .nothing_else();
    assert_name("Pherbellia bus (Orth et al., 1978)")
        .species("Pherbellia", "bus")
        .bas_authors(Some("1978"), &["Orth", "al."])
        .nothing_else();
    // the initials of an author, not "s.s.", sensu stricto
    assert_name("Aus bus SS Rao, 1950")
        .species("Aus", "bus")
        .comb_authors(Some("1950"), &["SS Rao"])
        .nothing_else();
}

/// With the basionym author behind it the note was read as the epithet `comb` and an author.
#[test]
fn a_note_before_the_basionym_author() {
    for note in [
        "comb. nov.",
        "stat. nov.",
        "nom. nov.",
        "sp. nov.",
        "nom. nud.",
    ] {
        assert_name(&format!("Aus bus {note} (Smith) Jones"))
            .species("Aus", "bus")
            .bas_authors(None, &["Smith"])
            .comb_authors(None, &["Jones"])
            .nom_note(note)
            .nothing_else();
    }
    assert_name("Aus bus subsp. cus comb. nov. (Smith, 1900) de Vries, 1950")
        .infra_species("Aus", "bus", Rank::Subspecies, "cus")
        .bas_authors(Some("1900"), &["Smith"])
        .comb_authors(Some("1950"), &["de Vries"])
        .nom_note("comb. nov.")
        .nothing_else();
    assert_name_auth("Aus bus", "comb. nov. (Smith) Jones")
        .species("Aus", "bus")
        .bas_authors(None, &["Smith"])
        .comb_authors(None, &["Jones"])
        .nom_note("comb. nov.")
        .nothing_else();
}

/// In the authorship column the bracket was read as authors, "L.Mill.non".
#[test]
fn a_homonym_note_before_the_nomenclatural_one() {
    for authorship in [
        "Mill. [non L.] nom. nud.",
        "Mill. (non L.) nom. nud.",
        "Mill. [non L.], nom. nud.",
        "Mill., nom. nud. [non L.]",
    ] {
        assert_name_auth("Abies alba", authorship)
            .species("Abies", "alba")
            .comb_authors(None, &["Mill."])
            .sensu("non L.")
            .nom_note("nom. nud.")
            .nothing_else();
    }
}

/// The rank of a new hybrid has the prefix notho- (ICN Art. H.3.1). The marker became an epithet or an
/// author, and `nov` the epithet of a `nothovar.` It tells the hybrid as its sign does.
#[test]
fn a_new_hybrid() {
    for (name, note) in [
        ("Mentha ×smithiana Smith, nothosp. nov.", "nothosp. nov."),
        ("Mentha ×smithiana Smith nothosp. nov.", "nothosp. nov."),
        ("Mentha ×smithiana nothosp. nov. Smith", "nothosp. nov."),
        ("Mentha ×smithiana Smith (nothosp. nov.)", "nothosp. nov."),
        ("Mentha ×smithiana Smith, nothosp. n.", "nothosp. n."),
        ("Mentha ×smithiana Smith, nothosp. nova", "nothosp. nova"),
        // without the hybrid sign
        ("Mentha smithiana Smith, nothosp. nov.", "nothosp. nov."),
    ] {
        assert_name(name)
            .species("Mentha", "smithiana")
            .notho(&[NamePart::Specific])
            .comb_authors(None, &["Smith"])
            .nom_note(note)
            .code(NomCode::Botanical)
            .nothing_else();
    }
    for (marker, rank) in [
        ("nothosubsp.", Rank::Subspecies),
        ("nothossp.", Rank::Subspecies),
        ("nothovar.", Rank::Variety),
        ("nothof.", Rank::Form),
        ("nothomorph.", Rank::Variety),
    ] {
        assert_name(&format!("Rosa alba {marker} rubra Smith, {marker} nov."))
            .infra_species("Rosa", "alba", rank, "rubra")
            .notho(&[NamePart::Infraspecific])
            .comb_authors(None, &["Smith"])
            .nom_note(&format!("{marker} nov."))
            .code(NomCode::Botanical)
            .nothing_else();
    }
    assert_name("×Rosmentha Smith, nothogen. nov.")
        .monomial_rank("Rosmentha", Rank::Genus)
        .notho(&[NamePart::Generic])
        .comb_authors(None, &["Smith"])
        .nom_note("nothogen. nov.")
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("×Rosmentha smithii nothogen. et nothosp. nov.")
        .species("Rosmentha", "smithii")
        .notho(&[NamePart::Generic, NamePart::Specific])
        .nom_note("nothogen. et nothosp. nov.")
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("Rosa sect. Rubra Smith, nothosect. nov.")
        .infrageneric_at("Rosa", Rank::SectionBotany, "Rubra")
        .notho(&[NamePart::Infrageneric])
        .comb_authors(None, &["Smith"])
        .nom_note("nothosect. nov.")
        .code(NomCode::Botanical)
        .nothing_else();
    // not named yet
    assert_name("Rosa alba nothosubsp. nov.")
        .indet("Rosa", "alba", Rank::Subspecies)
        .notho(&[NamePart::Infraspecific])
        .nom_note("nothosubsp. nov.")
        .type_(NameType::Informal)
        .code(NomCode::Botanical)
        .nothing_else();
}

/// In brackets the note was unparsed or an author.
#[test]
fn a_new_species_in_brackets() {
    assert_name("Chassalia dekoningii (sp. nov.) O. Lachenaud")
        .species("Chassalia", "dekoningii")
        .comb_authors(None, &["O.Lachenaud"])
        .nom_note("sp. nov.")
        .nothing_else();
    assert_name("Psychotria droissartii (sp.nov.)")
        .species("Psychotria", "droissartii")
        .nom_note("sp. nov.")
        .nothing_else();
}
