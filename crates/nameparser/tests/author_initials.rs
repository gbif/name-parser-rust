// SPDX-License-Identifier: Apache-2.0
//! Initials the authorship parser invented (#21, #22).
//!
//! Zoological author strings put initials after the surname, `LeConte, J.L.` or `Walker F`, and
//! the parser turns them round into `J.L.LeConte`. Two author strings looked enough like that
//! to be turned round too, each making one author out of something that is not an initial:
//!
//!   * **#21** — an all-capitals author after `&` / `et` became the initials of the author before
//!     it: `Lam. & DC.` → `D.C.Lam.`, one invented person instead of Lamarck and de Candolle.
//!   * **#22** — the generation `I` of `G. B. Sowerby I` became a leading initial,
//!     `I.G.B.Sowerby`, although `II` and `III` were always kept.
//!
//! Both are inherited from `org.gbif:name-parser` 4.2.0, so these are deliberate changes against
//! Java parity.

mod common;
use common::*;
use nameparser::model::{NamePart, NameType, NomCode};

// ---- #21: `&` / `et` always separate two authors -------------------------------------------------

#[test]
fn an_all_capitals_author_after_ampersand_stays_a_separate_author() {
    assert_authorship("Lam. & DC.", &["Lam.", "DC."])
        .comb_authors(None, &["Lam.", "DC."])
        .nothing_else();
    assert_authorship("Poir. & DC.", &["Poir.", "DC."])
        .comb_authors(None, &["Poir.", "DC."])
        .nothing_else();
    assert_authorship("Kindb. & DC", &["Kindb.", "DC"])
        .comb_authors(None, &["Kindb.", "DC"])
        .nothing_else();
    assert_authorship("Lam. & A.DC.", &["Lam.", "A.DC."])
        .comb_authors(None, &["Lam.", "A.DC."])
        .nothing_else();
    assert_authorship("Mill. & HBK.", &["Mill.", "HBK."])
        .comb_authors(None, &["Mill.", "HBK."])
        .nothing_else();
}

#[test]
fn et_and_and_separate_authors_just_like_ampersand() {
    assert_authorship("Lam. et DC.", &["Lam.", "DC."])
        .comb_authors(None, &["Lam.", "DC."])
        .nothing_else();
    assert_authorship("Lam. and DC.", &["Lam.", "DC."])
        .comb_authors(None, &["Lam.", "DC."])
        .nothing_else();
}

#[test]
fn the_basionym_team_is_kept_apart_too() {
    assert_name_auth("Abies alba", "(Lam. & DC.) Kunth")
        .species("Abies", "alba")
        .bas_authors(None, &["Lam.", "DC."])
        .comb_authors(None, &["Kunth"])
        .nothing_else();
}

#[test]
fn an_embedded_authorship_is_kept_apart_too() {
    assert_name("Abies alba Lam. & DC.")
        .species("Abies", "alba")
        .comb_authors(None, &["Lam.", "DC."])
        .nothing_else();
}

#[test]
fn an_abbreviated_author_before_ampersand_is_never_turned_round() {
    // Laporte & Gory, Mulsant & Rey, Milne-Edwards & Haime: two authors, not `G.Lap.`.
    assert_authorship("Lap. & G.", &["Lap.", "G."])
        .comb_authors(None, &["Lap.", "G."])
        .nothing_else();
    assert_authorship("Muls. & R.", &["Muls.", "R."])
        .comb_authors(None, &["Muls.", "R."])
        .nothing_else();
    assert_authorship("Edw. & H.", &["Edw.", "H."])
        .comb_authors(None, &["Edw.", "H."])
        .nothing_else();
}

#[test]
fn a_capital_run_after_ampersand_is_an_author_not_initials() {
    assert_authorship("Dunal & A.DC.", &["Dunal", "A.DC."])
        .comb_authors(None, &["Dunal", "A.DC."])
        .nothing_else();
    // in an all-capital team the short surname is title-cased too (#123)
    assert_authorship("MULSANT & REY 1852", &["Mulsant", "Rey"])
        .comb_authors(Some("1852"), &["Mulsant", "Rey"])
        .nothing_else();
    assert_authorship("ZHOU & LIU 1981", &["Zhou", "Liu"])
        .comb_authors(Some("1981"), &["Zhou", "Liu"])
        .nothing_else();
}

#[test]
fn a_comma_lost_to_ampersand_still_joins_surname_and_initials() {
    // `Lea, A.M.` delivered as `Lea & A.M.` — one author, as Java read it.
    assert_authorship("Lea & A.M., 1906", &["A.M.Lea"])
        .comb_authors(Some("1906"), &["A.M.Lea"])
        .nothing_else();
    assert_authorship("Denis & J-R, 1924", &["J-R.Denis"])
        .comb_authors(Some("1924"), &["J-R.Denis"])
        .nothing_else();
    assert_authorship("Say & T., 1826", &["T.Say"])
        .comb_authors(Some("1826"), &["T.Say"])
        .nothing_else();
}

#[test]
fn surname_then_initials_still_turns_round() {
    // The inversion itself stays: a comma joins a surname to its initials.
    assert_authorship("LeConte, J.L.", &["J.L.LeConte"])
        .comb_authors(None, &["J.L.LeConte"])
        .nothing_else();
    assert_authorship("Walker, F.", &["F.Walker"])
        .comb_authors(None, &["F.Walker"])
        .nothing_else();
    assert_authorship("Yin, T.-H.", &["T.-H.Yin"])
        .comb_authors(None, &["T.-H.Yin"])
        .nothing_else();
    assert_authorship("Smith, J. & Jones, K.", &["J.Smith", "K.Jones"])
        .comb_authors(None, &["J.Smith", "K.Jones"])
        .nothing_else();
    assert_authorship("Zhang F & Pan Z-X", &["F.Zhang", "Z-X.Pan"])
        .comb_authors(None, &["F.Zhang", "Z-X.Pan"])
        .nothing_else();
    assert_authorship("DC. & Lam.", &["DC.", "Lam."])
        .comb_authors(None, &["DC.", "Lam."])
        .nothing_else();
    assert_authorship("Humb. & Bonpl.", &["Humb.", "Bonpl."])
        .comb_authors(None, &["Humb.", "Bonpl."])
        .nothing_else();
}

// ---- #22: the generation `I` ---------------------------------------------------------------

#[test]
fn generation_i_after_leading_initials_stays_behind_the_surname() {
    // An author with leading initials does not also carry initials behind the surname.
    assert_authorship("G. B. Sowerby I, 1825", &["G.B.Sowerby I"])
        .comb_authors(Some("1825"), &["G.B.Sowerby I"])
        .nothing_else();
    assert_authorship("G.B. Sowerby I", &["G.B.Sowerby I"])
        .comb_authors(None, &["G.B.Sowerby I"])
        .nothing_else();
    assert_authorship("G.B.Sowerby I", &["G.B.Sowerby I"])
        .comb_authors(None, &["G.B.Sowerby I"])
        .nothing_else();
    // after leading initials a dotted "I." ending the author is the generation as well
    assert_authorship("G.B. Sowerby I.", &["G.B.Sowerby I"])
        .comb_authors(None, &["G.B.Sowerby I"])
        .nothing_else();
    // II and III always were kept.
    assert_authorship("G. B. Sowerby II, 1842", &["G.B.Sowerby II"])
        .comb_authors(Some("1842"), &["G.B.Sowerby II"])
        .nothing_else();
    assert_authorship("G. B. Sowerby III, 1912", &["G.B.Sowerby III"])
        .comb_authors(Some("1912"), &["G.B.Sowerby III"])
        .nothing_else();
}

#[test]
fn generation_i_next_to_a_later_generation_stays_behind_the_surname() {
    assert_authorship("Sowerby I & Sowerby II", &["Sowerby I", "Sowerby II"])
        .comb_authors(None, &["Sowerby I", "Sowerby II"])
        .nothing_else();
}

#[test]
fn generation_i_in_a_name_and_in_a_basionym() {
    assert_name("Conus textile G. B. Sowerby I, 1825")
        .species("Conus", "textile")
        .comb_authors(Some("1825"), &["G.B.Sowerby I"])
        .nothing_else();
    assert_name_auth("Haliotis asinina", "(Broderip & G. B. Sowerby I, 1829)")
        .species("Haliotis", "asinina")
        .bas_authors(Some("1829"), &["Broderip", "G.B.Sowerby I"])
        .nothing_else();
}

#[test]
fn a_trailing_i_without_that_evidence_stays_an_initial() {
    // Ambiguous on its own: `Sowerby I` may be the generation or the initial.
    assert_authorship("Sowerby I", &["I.Sowerby"])
        .comb_authors(None, &["I.Sowerby"])
        .nothing_else();
    // A dotted `I.` is an initial (`Kim I.` = I. Kim), even after leading initials.
    assert_authorship("Kim I.", &["I.Kim"])
        .comb_authors(None, &["I.Kim"])
        .nothing_else();
    // V and X are left alone.
    assert_authorship("Smith V", &["V.Smith"])
        .comb_authors(None, &["V.Smith"])
        .nothing_else();
}

#[test]
fn undotted_leading_initials_before_a_short_surname_are_kept() {
    // `NK Ng` (N.K. Ng), like `YJ Wang`: undotted initials in front stay as written, and the
    // two-letter surname `Ng` is no initial to be turned round.
    assert_name("Ptychognathus lipkei NK Ng, 2010")
        .species("Ptychognathus", "lipkei")
        .comb_authors(Some("2010"), &["NK Ng"])
        .nothing_else();
}

/// Every authorship on its own: the year, and the authors as they are rendered.
fn assert_teams(teams: &[(&str, Option<&str>, &[&str])]) {
    for (raw, year, authors) in teams {
        assert_authorship(raw, authors)
            .comb_authors(*year, authors)
            .nothing_else();
    }
}

#[test]
fn undotted_initials_keep_their_order() {
    assert_teams(&[
        ("Müller O F, 1776", Some("1776"), &["O.F.Müller"]),
        ("Smith J A K, 1900", Some("1900"), &["J.A.K.Smith"]),
        (
            "Zhang Y Z, Li X & Wang H Y, 2005",
            Some("2005"),
            &["Y.Z.Zhang", "X.Li", "H.Y.Wang"],
        ),
        // not the end of the author: the next one follows without a comma
        (
            "Balsamo M Fregni, 1990",
            Some("1990"),
            &["M.Balsamo", "Fregni"],
        ),
    ]);
}

#[test]
fn a_generation_after_a_comma_belongs_to_the_author_before_it() {
    assert_teams(&[
        ("Smith, Jr., 1900", Some("1900"), &["Smith Jr."]),
        (
            "Loeblich, Jr. & Tappan, 1964",
            Some("1964"),
            &["Loeblich Jr.", "Tappan"],
        ),
        ("Loeblich, III, 1969", Some("1969"), &["Loeblich III"]),
        (
            "Loeblich, A.R. III, 1969",
            Some("1969"),
            &["A.R.Loeblich III"],
        ),
        (
            "Smith, J.K., Jr. & Jones, 1990",
            Some("1990"),
            &["J.K.Smith Jr.", "Jones"],
        ),
        ("SMITH JR., 1900", Some("1900"), &["Smith Jr."]),
        ("G.B. Sowerby 2nd, 1847", Some("1847"), &["G.B.Sowerby II"]),
        // Sen is a surname, and so is Roy
        (
            "Smith, Sen & Roy, 1990",
            Some("1990"),
            &["Smith", "Sen", "Roy"],
        ),
        (
            "ROY, SEN & SAHA, 2015",
            Some("2015"),
            &["Roy", "Sen", "Saha"],
        ),
    ]);
}

#[test]
fn a_surname_first_author_keeps_its_particle() {
    assert_teams(&[
        (
            "van den Boom, P.P.G., 2014",
            Some("2014"),
            &["P.P.G.van den Boom"],
        ),
        (
            "Smith, G.F. & van Wyk, A.E.",
            None,
            &["G.F.Smith", "A.E.van Wyk"],
        ),
        ("d'Orbigny, A., 1840", Some("1840"), &["A.d'Orbigny"]),
        ("'t Hart, H., 1990", Some("1990"), &["H.'t Hart"]),
        // the particle behind the initials
        ("Haan, W. de, 1833", Some("1833"), &["W.de Haan"]),
        (
            "Hoeven, J. van der, 1833",
            Some("1833"),
            &["J.van der Hoeven"],
        ),
        ("Martens E. von, 1880", Some("1880"), &["E.von Martens"]),
        (
            "Martens, E. von & Thiele, J., 1908",
            Some("1908"),
            &["E.von Martens", "J.Thiele"],
        ),
        // a surname that looks like a particle
        ("Das I., 1990", Some("1990"), &["I.Das"]),
        ("Le T.H., 1990", Some("1990"), &["T.H.Le"]),
        ("Ten L.N. et al., 2005", Some("2005"), &["L.N.Ten", "al."]),
        // in capitals
        ("A.P. DE CANDOLLE, 1813", Some("1813"), &["A.P.de Candolle"]),
        (
            "J. VAN DER HOEVEN, 1833",
            Some("1833"),
            &["J.van der Hoeven"],
        ),
        ("COX, J.C., 1870", Some("1870"), &["J.C.Cox"]),
        ("LI, X. & WU, K., 1900", Some("1900"), &["X.Li", "K.Wu"]),
    ]);
}

#[test]
fn de_candolle_after_a_comma_is_an_author() {
    assert_teams(&[
        ("Lam., DC. & Poir.", None, &["Lam.", "DC.", "Poir."]),
        ("Kunth, A.DC. & Poir.", None, &["Kunth", "A.DC.", "Poir."]),
        (
            "C.Presl, DC. et al., 1962",
            Some("1962"),
            &["C.Presl", "DC.", "al."],
        ),
        // initials without their dot, or with one each
        ("Smith, DC, 1990", Some("1990"), &["D.C.Smith"]),
        ("Smith, D.C., 1990", Some("1990"), &["D.C.Smith"]),
    ]);
}

#[test]
fn a_space_after_an_elision_makes_no_initial() {
    assert_teams(&[
        ("O' Brien, 1980", Some("1980"), &["O'Brien"]),
        ("D' Orbigny, 1840", Some("1840"), &["D'Orbigny"]),
        ("M' Coy, 1844", Some("1844"), &["M'Coy"]),
    ]);
    assert_ex_authorship("L' Hér. ex Aiton", Some("L'Hér."), &["Aiton"]);
}

#[test]
fn letters_and_qualifiers_of_a_year_are_no_authors() {
    assert_teams(&[
        ("Popov, 1926A", Some("1926A"), &["Popov"]),
        (
            "Smith & Jones, 1900a, b",
            Some("1900a"),
            &["Smith", "Jones"],
        ),
        ("Storr, ca. 1900", Some("1900"), &["Storr"]),
        ("Storr c. 1900", Some("1900"), &["Storr"]),
    ]);
    assert_authorship("Storr, [1900a]", &["Storr"])
        .comb_authors(Some("1900a"), &["Storr"])
        .bracketed_year()
        .nothing_else();
}

#[test]
fn an_undotted_x_is_an_initial_among_authors() {
    // it made the whole name an unparsable hybrid formula, or was dropped
    assert_teams(&[
        ("Zhang X et al., 2005", Some("2005"), &["X.Zhang", "al."]),
        ("Zhang X & Li Y, 2005", Some("2005"), &["X.Zhang", "Y.Li"]),
        ("Zhang X, 2005", Some("2005"), &["X.Zhang"]),
        ("Zhang X 2005", Some("2005"), &["X.Zhang"]),
        ("Zhang Y & Li X", None, &["Y.Zhang", "X.Li"]),
        ("X Zhang, 2005", Some("2005"), &["X.Zhang"]),
        ("Smith & X Zhang, 2005", Some("2005"), &["Smith", "X.Zhang"]),
    ]);
    assert_name("Bacillus lixiangensis (Zhang X et al., 2005) Li Y et al., 2010")
        .species("Bacillus", "lixiangensis")
        .bas_authors(Some("2005"), &["X.Zhang", "al."])
        .comb_authors(Some("2010"), &["Y.Li", "al."])
        .nothing_else();
    // a hybrid all the same before an epithet or another name
    assert_name("Asplenium X inexpectatum")
        .species("Asplenium", "inexpectatum")
        .notho(&[NamePart::Specific])
        .code(NomCode::Botanical)
        .nothing_else();
    for formula in [
        "Abies alba X Abies nigra",
        "Salix alba L. X S. fragilis L.",
        "Quercus robur X petraea",
    ] {
        assert_unparsable(formula, NameType::Formula);
    }
}
