// SPDX-License-Identifier: Apache-2.0
//! The work a name was published in, cited after its authors: `publishedIn`, never an author.

mod common;
use common::*;
use nameparser::model::{warnings, NameType, NomCode};

#[test]
fn a_journal_with_four_digits_after_the_year() {
    // the volume was read as the year of the issue and the journal as an author, while a volume
    // of three digits was right
    for (name, reference) in [
        (
            "Aus bus Smith, 2010, Phytotaxa 123: 45",
            "Phytotaxa 123: 45",
        ),
        ("Aus bus Smith, 2010, Zootaxa 1234: 45", "Zootaxa 1234: 45"),
        ("Aus bus Smith, 2010, Zootaxa 1723: 45", "Zootaxa 1723: 45"),
        (
            "Aus bus Smith, 2010. Zootaxa 1723: 45-50",
            "Zootaxa 1723: 45-50",
        ),
    ] {
        assert_name(name)
            .species("Aus", "bus")
            .comb_authors(Some("2010"), &["Smith"])
            .published_in(reference)
            .nothing_else();
    }
    // a page after the year of a second author stays one
    assert_name("Aus bus (Smith, 1900) Jones, 1905: 45")
        .species("Aus", "bus")
        .bas_authors(Some("1900"), &["Smith"])
        .comb_authors(Some("1905"), &["Jones"])
        .published_in_page("45")
        .nothing_else();
}

#[test]
fn the_title_starts_after_the_last_author_of_a_team() {
    // it was cut at the first comma, which left Smith alone
    assert_name("Aus bus Smith, Jones & Black, Zootaxa 1234: 45 (2010)")
        .species("Aus", "bus")
        .comb_authors(Some("2010"), &["Smith", "Jones", "Black"])
        .published_in("Zootaxa 1234: 45 (2010)")
        .published_in_year(Some(2010))
        .nothing_else();
    assert_name(
        "Aus bus (Schltr.) J.J.Sm., Rolfe & Ames, Bull. Jard. Bot. Buitenzorg 3: 45 (1920)",
    )
    .species("Aus", "bus")
    .bas_authors(None, &["Schltr."])
    .comb_authors(Some("1920"), &["J.J.Sm.", "Rolfe", "Ames"])
    .published_in("Bull. Jard. Bot. Buitenzorg 3: 45 (1920)")
    .published_in_year(Some(1920))
    .nothing_else();
}

#[test]
fn a_reference_after_an_author_with_a_hyphen_an_apostrophe_or_filius() {
    // the title was the second author
    for (name, author, reference) in [
        (
            "Hand.-Mazz., Symb. Sin. 7: 12 (1936)",
            "Hand.-Mazz.",
            "Symb. Sin. 7: 12 (1936)",
        ),
        (
            "O'Donell, Lilloa 4: 12 (1936)",
            "O'Donell",
            "Lilloa 4: 12 (1936)",
        ),
        (
            "Hook. f., Bot. Mag. 120: t. 7345 (1936)",
            "Hook.f.",
            "Bot. Mag. 120: t. 7345 (1936)",
        ),
    ] {
        assert_name(&format!("Aus bus {name}"))
            .species("Aus", "bus")
            .comb_authors(Some("1936"), &[author])
            .published_in(reference)
            .published_in_year(Some(1936))
            .nothing_else();
    }
    // without the comma "f." was a form and the work its phrase name
    assert_name("Rhododendron aus Hook. f. Fl. Brit. Ind. (1890)")
        .species("Rhododendron", "aus")
        .comb_authors(Some("1890"), &["Hook.f."])
        .published_in("Fl. Brit. Ind. (1890)")
        .published_in_year(Some(1890))
        .nothing_else();
}

#[test]
fn a_work_with_a_letter_after_its_year() {
    assert_name("Aus bus Smith in Jones, 1900a")
        .species("Aus", "bus")
        .comb_authors(Some("1900a"), &["Smith"])
        .comb_in_authors(&["Jones"])
        .published_in("Jones, 1900a")
        .published_in_year(Some(1900))
        .nothing_else();
}

#[test]
fn an_author_with_the_initials_gv_is_no_virus() {
    assert_name("Aus bus GV Smith, 1990")
        .species("Aus", "bus")
        .comb_authors(Some("1990"), &["GV Smith"])
        .nothing_else();
    assert_name("Aus bus Pavlov, GV")
        .species("Aus", "bus")
        .comb_authors(None, &["G.V.Pavlov"])
        .nothing_else();
    // a granulosis virus is
    assert_unparsable_code("Cydia pomonella GV", NameType::Other, NomCode::Virus);
}

#[test]
fn the_epithet_vector_with_an_author() {
    // parsed with a year only
    assert_name("Ceylonesmus vector Chamberlin")
        .species("Ceylonesmus", "vector")
        .comb_authors(None, &["Chamberlin"])
        .nothing_else();
    assert_unparsable_no_code("Cloning vector Litmus", NameType::Other);
}

#[test]
fn plates_and_figures_after_the_page() {
    // "p." and "pl." became authors, and a page after a colon was lost when a plate followed it
    for (citation, page, plates) in [
        ("1900, p.12, fig. 3", Some("12"), "fig. 3"),
        (
            "1900, p. 12, pl. 3, figs 1-4",
            Some("12"),
            "pl. 3, figs 1-4",
        ),
        ("1900: 12, pl. 3", Some("12"), "pl. 3"),
        ("1900, pl. 3", None, "pl. 3"),
    ] {
        let mut name = assert_name(&format!("Aus bus Smith, {citation}"))
            .species("Aus", "bus")
            .comb_authors(Some("1900"), &["Smith"])
            .partial(plates);
        if let Some(page) = page {
            name = name.published_in_page(page);
        }
        name.nothing_else();
    }
}

#[test]
fn an_untitled_journal_of_one_word() {
    // "Journal" was a co-author and "of Zoology, 1900" a concept
    assert_name("Aus bus Smith, Journal of Zoology, 1900")
        .species("Aus", "bus")
        .comb_authors(None, &["Smith"])
        .published_in("Journal of Zoology, 1900")
        .published_in_year(Some(1900))
        .warning(&[warnings::NOMENCLATURAL_REFERENCE])
        .nothing_else();
}

#[test]
fn an_in_citation_in_square_brackets() {
    assert_name("Aus bus Smith [in Jones], 1900")
        .species("Aus", "bus")
        .comb_authors(Some("1900"), &["Smith"])
        .comb_in_authors(&["Jones"])
        .published_in("Jones, 1900")
        .published_in_year(Some(1900))
        .nothing_else();
}

#[test]
fn an_author_named_clade() {
    assert_name("Aus bus Smith & Clade, 1900")
        .species("Aus", "bus")
        .comb_authors(Some("1900"), &["Smith", "Clade"])
        .nothing_else();
    assert_unparsable("Amauropeltoid clade", NameType::Other);
    assert_unparsable("Amauropeltoid Clade", NameType::Other);
}
