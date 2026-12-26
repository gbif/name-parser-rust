// SPDX-License-Identifier: Apache-2.0
//! How an authorship is cut into people.
//!
//! A Spanish `y` joins the two surnames of one person (`Bolívar y Pieltain`, `Dusmet y Alonso`)
//! as often as it joins two people (`Spix y Agassiz`, `Rivero y Serna`), and the string alone
//! cannot tell which. An `X y Y` is one author only when the pair is listed in
//! `resources/double-surnames.tsv` (164 people from ChecklistBank, COL, Wikidata and the CLB person
//! registry); any other `y` separates two people, as in Java.
//!
//! Two initials sharing one surname are two people of that name (`A. & D. Löve`, `H. & A.
//! Adams`), where Java kept the lone `A.` as an author of its own.

mod common;
use common::*;
use nameparser::model::{warnings, NomCode, Rank};

#[test]
fn a_spanish_y_joins_the_two_surnames_of_one_person() {
    assert_single_author("Martinez y Saez")
        .comb_authors(None, &["Martinez y Saez"])
        .nothing_else();
    assert_authorship("Dusmet y Alonso, 1915", &["Dusmet y Alonso"])
        .comb_authors(Some("1915"), &["Dusmet y Alonso"])
        .nothing_else();
    assert_authorship("(Vilanova y Piera, 1863)", &[])
        .bas_authors(Some("1863"), &["Vilanova y Piera"])
        .nothing_else();
    // another separator in the team: the y is inside a person
    assert_authorship("Almera & Bofill y Poch, 1894", &["Almera", "Bofill y Poch"])
        .comb_authors(Some("1894"), &["Almera", "Bofill y Poch"])
        .nothing_else();
    assert_authorship("Truan y Luard & Witt, 1888", &["Truan y Luard", "Witt"])
        .comb_authors(Some("1888"), &["Truan y Luard", "Witt"])
        .nothing_else();
    // leading initials, and an abbreviated maternal surname
    assert_single_author("J.J.Rodríguez y Femenías")
        .comb_authors(None, &["J.J.Rodríguez y Femenías"])
        .nothing_else();
    assert_authorship("Caballero y C., 1943", &["Caballero y C."])
        .comb_authors(Some("1943"), &["Caballero y C."])
        .nothing_else();
    // without accents, misspelt or abbreviated as the data writes them
    assert_single_author("Rodriguez y Femenias")
        .comb_authors(None, &["Rodriguez y Femenias"])
        .nothing_else();
    assert_authorship("Bolivar y Pidtain, 1930", &["Bolivar y Pidtain"])
        .comb_authors(Some("1930"), &["Bolivar y Pidtain"])
        .nothing_else();
    assert_single_author("Dus. y Alon.")
        .comb_authors(None, &["Dus. y Alon."])
        .nothing_else();
    // a particle opening the maternal surname
    assert_authorship("Graells y de la Agüera, 1858", &["Graells y de la Agüera"])
        .comb_authors(Some("1858"), &["Graells y de la Agüera"])
        .nothing_else();
}

#[test]
fn a_spanish_y_between_people_stays_a_separator() {
    // two people the list does not hold
    assert_authorship("Spix y Agassiz, 1829", &["Spix", "Agassiz"])
        .comb_authors(Some("1829"), &["Spix", "Agassiz"])
        .nothing_else();
    assert_authorship("(Rivero y Serna, 1986)", &[])
        .bas_authors(Some("1986"), &["Rivero", "Serna"])
        .nothing_else();
    // a hyphenated double surname already holds both surnames of its person
    assert_authorship("Ruiz-Carranza y Lynch, 1991", &["Ruiz-Carranza", "Lynch"])
        .comb_authors(Some("1991"), &["Ruiz-Carranza", "Lynch"])
        .nothing_else();
    // initials start the next person
    assert_authorship("Skelton y G.R.South", &["Skelton", "G.R.South"])
        .comb_authors(None, &["Skelton", "G.R.South"])
        .nothing_else();
    // abbreviated surnames (Amyot & Serville)
    assert_authorship("Amy. y Serv.", &["Amy.", "Serv."])
        .comb_authors(None, &["Amy.", "Serv."])
        .nothing_else();
    // the y closes a list
    assert_authorship("Smith, Jones y Brown, 1990", &["Smith", "Jones", "Brown"])
        .comb_authors(Some("1990"), &["Smith", "Jones", "Brown"])
        .nothing_else();
}

#[test]
fn spanish_double_surnames_in_a_name_string() {
    assert_name("Carabus (Tanaocarabus) hendrichsi Bolvar y Pieltain, Rotger & Coronado 1967")
        .species_ig("Carabus", "Tanaocarabus", "hendrichsi")
        .comb_authors(Some("1967"), &["Bolvar y Pieltain", "Rotger", "Coronado"])
        .nothing_else();
    assert_name("Dicranum saxatile Lagasca y Segura, García & Clemente y Rubio, 1802")
        .species("Dicranum", "saxatile")
        .comb_authors(
            Some("1802"),
            &["Lagasca y Segura", "García", "Clemente y Rubio"],
        )
        .nothing_else();
}

#[test]
fn two_initials_share_the_surname() {
    assert_authorship("A. & D. Löve", &["A.Löve", "D.Löve"])
        .comb_authors(None, &["A.Löve", "D.Löve"])
        .nothing_else();
    assert_authorship("(H. & A. Adams, 1853)", &[])
        .bas_authors(Some("1853"), &["H.Adams", "A.Adams"])
        .nothing_else();
    assert_authorship("R. & G. Forst.", &["R.Forst.", "G.Forst."])
        .comb_authors(None, &["R.Forst.", "G.Forst."])
        .nothing_else();
    // Linnaeus keeps his own name
    assert_authorship("L. & D. Don", &["L.", "D.Don"])
        .comb_authors(None, &["L.", "D.Don"])
        .nothing_else();
}

/// "et al." glued into one word, as `etal`, `Etal` or `etal.`, is still "et al." — Java took it
/// for a surname or a second author, or stopped parsing at it (30 ChecklistBank rows).
#[test]
fn a_glued_etal_is_et_al() {
    assert_name("Pachypus baroniensis Ahrens, Bazzato, Lopez, etal, 2026")
        .species("Pachypus", "baroniensis")
        .comb_authors(Some("2026"), &["Ahrens", "Bazzato", "Lopez", "al."])
        .nothing_else();
    assert_authorship(
        "Ahrens, Bazzato, Lopez, etal, 2026",
        &["Ahrens", "Bazzato", "Lopez", "al."],
    )
    .comb_authors(Some("2026"), &["Ahrens", "Bazzato", "Lopez", "al."])
    .nothing_else();
    assert_authorship("Bianchi etal. 2015", &["Bianchi", "al."])
        .comb_authors(Some("2015"), &["Bianchi", "al."])
        .nothing_else();
    assert_authorship("(Ragsdale etal. 2011)", &[])
        .bas_authors(Some("2011"), &["Ragsdale", "al."])
        .nothing_else();
    assert_authorship("Ying Xu etal.,2012", &["Ying Xu", "al."])
        .comb_authors(Some("2012"), &["Ying Xu", "al."])
        .nothing_else();
    // after a conjunction: the "&" or "and" is the "et" already
    assert_authorship("Fang & etal, 2007", &["Fang", "al."])
        .comb_authors(Some("2007"), &["Fang", "al."])
        .nothing_else();
    assert_authorship("Wang & Etal, 2001", &["Wang", "al."])
        .comb_authors(Some("2001"), &["Wang", "al."])
        .nothing_else();
    assert_authorship("Xing and etal 2018", &["Xing", "al."])
        .comb_authors(Some("2018"), &["Xing", "al."])
        .nothing_else();
    // a surname that merely starts with it
    assert_authorship("Étallon, 1859", &["Étallon"])
        .comb_authors(Some("1859"), &["Étallon"])
        .nothing_else();
}

/// A capitalised "Et Al." is "et al." too — it gave the author "Al.", rendered "Wilson & Al.".
#[test]
fn a_capitalised_et_al_is_et_al() {
    for raw in [
        "Wilson Et Al., 2013",
        "Wilson ET AL., 2013",
        "Wilson et Al. 2013",
    ] {
        assert_name_auth("Abies alba", raw)
            .species("Abies", "alba")
            .comb_authors(Some("2013"), &["Wilson", "al."])
            .nothing_else();
    }
    // a surname after "Et" stays one
    assert_authorship("Smith Et Alvarez", &["Smith", "Alvarez"])
        .comb_authors(None, &["Smith", "Alvarez"])
        .nothing_else();
}

/// A chain of ex-authors keeps them all, each once: Java kept only the last.
#[test]
fn a_chain_of_ex_authors_keeps_them_all() {
    assert_name_auth(
        "Festuca pachyphylla",
        "Degen ex Nyár. ex Csürös, Gergely & Pop",
    )
    .species("Festuca", "pachyphylla")
    .comb_authors(None, &["Csürös", "Gergely", "Pop"])
    .comb_ex_authors(&["Degen", "Nyár."])
    .nothing_else();
    assert_name_auth("Ageratum conyzoides", "Sieber ex Sieber ex Steudel")
        .species("Ageratum", "conyzoides")
        .comb_authors(None, &["Steudel"])
        .comb_ex_authors(&["Sieber"])
        .nothing_else();
}

/// A bracket opening with "ex" names the ex-authors: whose manuscript name the author before it
/// published ("Stephens (ex Kirby MS) 1828", zoology), or the earlier proposer of a revived
/// prokaryote name ("(ex Choukévitch 1911) Nakamura 1984", ICNP Rule 28a, its year dropped). Read
/// as "Kirby ex Stephens", never as a basionym, and the "MS" is no manuscript name.
#[test]
fn a_bracket_opening_with_ex_holds_the_ex_authors() {
    assert_name("Harpalus notatus Stephens (ex Kirby MS) 1828")
        .species("Harpalus", "notatus")
        .comb_authors(Some("1828"), &["Stephens"])
        .comb_ex_authors(&["Kirby"])
        .nothing_else();
    assert_name_auth("Phila obtusa", "v. Mochulski (? ex Dej. MS) 1850")
        .species("Phila", "obtusa")
        .comb_authors(Some("1850"), &["v.Mochulski"])
        .comb_ex_authors(&["Dej."])
        .nothing_else();
    // the revived name is the prokaryote code's
    assert_name_auth(
        "Bacillus amylolyticus",
        "(ex Choukévitch 1911) Nakamura 1984",
    )
    .species("Bacillus", "amylolyticus")
    .comb_authors(Some("1984"), &["Nakamura"])
    .comb_ex_authors(&["Choukévitch"])
    .code(NomCode::Bacterial)
    .nothing_else();
    assert_name_auth("Argythamnia humilis var. laevis", "(ex Torr.) Shinners")
        .infra_species("Argythamnia", "humilis", Rank::Variety, "laevis")
        .comb_authors(None, &["Shinners"])
        .comb_ex_authors(&["Torr."])
        .nothing_else();
    // nobody after them: they are the authors
    assert_name_auth("Alicyclobacillus mali", "(ex Matsubara et al. 2002)")
        .species("Alicyclobacillus", "mali")
        .comb_authors(Some("2002"), &["Matsubara", "al."])
        .code(NomCode::Bacterial)
        .nothing_else();
}

/// Zoologists write "Author ex ExAuthor", the author who published the name first (#166). Turned
/// round where the authorship says so: a manuscript or letter cited after the ex-author, a year
/// before the `ex` and none after it, or the work of the author before the `ex`.
#[test]
fn zoologists_put_the_publishing_author_first() {
    // the manuscript is the ex-author's, under any code
    assert_name("Sabella aggregata Nardo, 1847 ex Chiereghini ms")
        .species("Sabella", "aggregata")
        .comb_authors(Some("1847"), &["Nardo"])
        .comb_ex_authors(&["Chiereghini"])
        .nothing_else();
    assert_name_auth("Conferva nebulosa", "Grateloup ex Mertens in litt.")
        .species("Conferva", "nebulosa")
        .comb_authors(None, &["Grateloup"])
        .comb_ex_authors(&["Mertens"])
        .nothing_else();
    assert_name_hinted(
        "Holothuria brunneus",
        Some("(W. Thompson, 1840, ex Forbes MS)"),
        Some(Rank::Species),
        Some(NomCode::Zoological),
    )
    .species("Holothuria", "brunneus")
    .bas_authors(Some("1840"), &["W.Thompson"])
    .bas_ex_authors(Some("1840"), &["Forbes"])
    .code(NomCode::Zoological)
    .nothing_else();
    // a year before the ex and none after it: zoological, or the comma says so
    assert_name_hinted(
        "Cerystion",
        Some("Walbaum 1792 ex Klein"),
        Some(Rank::Genus),
        Some(NomCode::Zoological),
    )
    .monomial_rank("Cerystion", Rank::Genus)
    .comb_authors(Some("1792"), &["Walbaum"])
    .comb_ex_authors(&["Klein"])
    .code(NomCode::Zoological)
    .nothing_else();
    assert_name("Testudo chitra Hamilton, 1831 ex Gray")
        .species("Testudo", "chitra")
        .comb_authors(Some("1831"), &["Hamilton"])
        .comb_ex_authors(&["Gray"])
        .nothing_else();
    // the work of the author before the ex, on a zoological name
    assert_name_hinted(
        "Pristipoma unicolor",
        Some("Bleeker ex Kuhl & van Hasselt in Bleeker 1875"),
        Some(Rank::Species),
        Some(NomCode::Zoological),
    )
    .species("Pristipoma", "unicolor")
    .comb_authors(Some("1875"), &["Bleeker"])
    .comb_ex_authors(&["Kuhl", "van Hasselt"])
    .comb_in_authors(&["Bleeker"])
    .published_in("Bleeker 1875")
    .published_in_year(Some(1875))
    .code(NomCode::Zoological)
    .nothing_else();

    // botanists cite the ex-author's year, and A ex B in A, as written
    assert_name_hinted(
        "Desmidiaceae",
        Some("Kützing 1833 ex Ralfs"),
        Some(Rank::Family),
        Some(NomCode::Botanical),
    )
    .monomial_rank("Desmidiaceae", Rank::Family)
    .comb_authors(Some("1833"), &["Ralfs"])
    .comb_ex_authors(&["Kützing"])
    .code(NomCode::Botanical)
    .nothing_else();
    assert_name_hinted(
        "Telmatophila",
        Some("C.F.P. Martius ex J.G. Baker in C.F.P. Martius, 1873"),
        Some(Rank::Genus),
        Some(NomCode::Botanical),
    )
    .monomial_rank("Telmatophila", Rank::Genus)
    .comb_authors(Some("1873"), &["J.G.Baker"])
    .comb_ex_authors(&["C.F.P.Martius"])
    .comb_in_authors(&["C.F.P.Martius"])
    .published_in("C.F.P. Martius, 1873")
    .published_in_year(Some(1873))
    .code(NomCode::Botanical)
    .nothing_else();
    // and a plain ex, without a cue, the botanists' way
    assert_name("Abies alba Smith ex Jones")
        .species("Abies", "alba")
        .comb_authors(None, &["Jones"])
        .comb_ex_authors(&["Smith"])
        .nothing_else();
}

#[test]
fn a_question_mark_after_an_author_before_the_year_is_uncertain() {
    // #80: 107 CLB authorships with "Author? year" lost the "?" without a trace
    assert_name_auth("Aaages", "Barovski? 1926")
        .monomial("Aaages")
        .comb_authors(Some("1926"), &["Barovski"])
        .doubtful()
        .warning(&[warnings::UNCERTAIN_AUTHORSHIP])
        .nothing_else();
    assert_name_auth("Antheraea kausalia", "Rondot? 1887?")
        .species("Antheraea", "kausalia")
        .comb_authors(Some("1887?"), &["Rondot"])
        .doubtful()
        .warning(&[warnings::UNCERTAIN_AUTHORSHIP])
        .nothing_else();
    // a doubted lone initial after "&" is an author of its own, not an initial of the one before
    assert_name_auth("Anomalomma muju", "Chrysanthus & F? 1967")
        .species("Anomalomma", "muju")
        .comb_authors(Some("1967"), &["Chrysanthus", "F."])
        .doubtful()
        .warning(&[warnings::UNCERTAIN_AUTHORSHIP])
        .nothing_else();
    // …while after a comma it is the doubted initial of the author before
    assert_name_auth("Otiorrhynchus mandibularis", "Redtenbacher, W?, 1842")
        .species("Otiorrhynchus", "mandibularis")
        .comb_authors(Some("1842"), &["W.Redtenbacher"])
        .doubtful()
        .warning(&[warnings::UNCERTAIN_AUTHORSHIP])
        .nothing_else();
}

#[test]
fn co_authors_with_given_names_joined_by_commas_are_no_reference() {
    // #94: the particle "de" read as a title's connector, the rest of the team as a reference
    assert_name("Phialophora ellipsoidea Yali Li, Sybren de Hoog, Ruoyu Li")
        .species("Phialophora", "ellipsoidea")
        .comb_authors(None, &["Yali Li", "Sybren de Hoog", "Ruoyu Li"])
        .nothing_else();
}

#[test]
fn a_pipe_between_authors_is_an_et() {
    // #219: the two read as one author
    assert_name("Panaeolus cyanescens (Berk. | Broome) Sacc.")
        .species("Panaeolus", "cyanescens")
        .bas_authors(None, &["Berk.", "Broome"])
        .comb_authors(None, &["Sacc."])
        .nothing_else();
    assert_name("Macrolepiota olivascens Singer | M.M. Moser")
        .species("Macrolepiota", "olivascens")
        .comb_authors(None, &["Singer", "M.M.Moser"])
        .nothing_else();
    assert_name("Schaefferia profundissima Jordana| Baquero, 2012")
        .species("Schaefferia", "profundissima")
        .comb_authors(Some("2012"), &["Jordana", "Baquero"])
        .nothing_else();
    assert_name("Fomitopsis betulina (Bull.) B.K. Cui, M.L. Han | Y.C. Dai")
        .species("Fomitopsis", "betulina")
        .bas_authors(None, &["Bull."])
        .comb_authors(None, &["B.K.Cui", "M.L.Han", "Y.C.Dai"])
        .nothing_else();
    // no author before it: a word break
    assert_name("Rosa rubiginosa| L. s.l.")
        .species("Rosa", "rubiginosa")
        .comb_authors(None, &["L."])
        .sensu("s.l.")
        .nothing_else();
}

/// #237: "et al." without its first author is the authorship, as it is given apart; `al` became an
/// infraspecific epithet and `et` was dropped.
#[test]
fn et_al_without_a_first_author_is_the_authorship() {
    for input in [
        "Jonesia luteola et al. 2015",
        "Paenibacillus herberti et al. 2015",
    ] {
        let genus = input.split_whitespace().next().unwrap();
        let epithet = input.split_whitespace().nth(1).unwrap();
        assert_name(input)
            .species(genus, epithet)
            .comb_authors(Some("2015"), &["al."])
            .nothing_else();
    }
}

#[test]
fn a_team_joined_by_et_is_no_publication() {
    // "Hal. et Kindb." and "Bonpland et Kunth ex Spreng." were cut off as the title of a work
    for (raw, year, authors) in [
        (
            "C. Müll. Hal. et Kindb.",
            None,
            &["C.Müll.Hal.", "Kindb."][..],
        ),
        (
            "Müll. Arg. et Smith, 1880",
            Some("1880"),
            &["Müll.Arg.", "Smith"],
        ),
        ("Müll. Arg. et al.", None, &["Müll.Arg.", "al."]),
        ("Humb. Bonpl. et Kunth", None, &["Humb.Bonpl.", "Kunth"]),
        (
            "Smith, Jones et al. (1986)",
            Some("1986"),
            &["Smith", "Jones", "al."],
        ),
        (
            "Büdel, Henssen & Wessels (1986)",
            Some("1986"),
            &["Büdel", "Henssen", "Wessels"],
        ),
        (
            "J. Smith, Mendes de Souza, 1950",
            Some("1950"),
            &["J.Smith", "Mendes de Souza"],
        ),
    ] {
        assert_authorship(raw, authors)
            .comb_authors(year, authors)
            .nothing_else();
    }
    assert_authorship(
        "Smith, Jones et Brown, [1950]",
        &["Smith", "Jones", "Brown"],
    )
    .comb_authors(Some("1950"), &["Smith", "Jones", "Brown"])
    .bracketed_year()
    .nothing_else();
    assert_name("Abies alba Humb., Bonpland et Kunth ex Spreng.")
        .species("Abies", "alba")
        .comb_ex_authors(&["Humb.", "Bonpland", "Kunth"])
        .comb_authors(None, &["Spreng."])
        .nothing_else();
    // inside the brackets of a basionym
    assert_authorship("(A. Smith, Jones et al., 1990) Brown, 2000", &["Brown"])
        .bas_authors(Some("1990"), &["A.Smith", "Jones", "al."])
        .comb_authors(Some("2000"), &["Brown"])
        .nothing_else();
    assert_authorship("(C. A. Mey., Ledeb. et Bunge) Trautv.", &["Trautv."])
        .bas_authors(None, &["C.A.Mey.", "Ledeb.", "Bunge"])
        .comb_authors(None, &["Trautv."])
        .nothing_else();
}

#[test]
fn a_title_after_an_author_stays_one() {
    assert_authorship("Smith. Ann. Bot. et Zool. 1950", &["Smith"])
        .comb_authors(Some("1950"), &["Smith"])
        .published_in("Ann. Bot. et Zool. 1950")
        .published_in_year(Some(1950))
        .nothing_else();
    assert_authorship("Smith, Phytotaxa (2010)", &["Smith"])
        .comb_authors(Some("2010"), &["Smith"])
        .published_in("Phytotaxa (2010)")
        .published_in_year(Some(2010))
        .nothing_else();
}

#[test]
fn an_ex_citation_in_the_basionym_brackets_with_an_author_behind_them() {
    // turned round when nobody followed the bracket only
    assert_name("Aus bus (Oken, 1817 ex Cuvier) Smith, 1900")
        .species("Aus", "bus")
        .bas_authors(Some("1817"), &["Oken"])
        .bas_ex_authors(Some("1817"), &["Cuvier"])
        .comb_authors(Some("1900"), &["Smith"])
        .nothing_else();
}

#[test]
fn an_ex_author_in_square_brackets() {
    // as "Oken, 1817 (ex Cuvier)"
    assert_name("Chromis Oken, 1817 [ex Cuvier]")
        .monomial("Chromis")
        .comb_authors(Some("1817"), &["Oken"])
        .comb_ex_authors(&["Cuvier"])
        .nothing_else();
}

#[test]
fn an_ex_citation_with_two_years() {
    // the year is the publishing authors', 1888 is no imprint year of 1803 (ICN Art. 13.1(e))
    assert_name("Nostoc commune Vaucher 1803 ex Bornet & Flahault 1888")
        .species("Nostoc", "commune")
        .comb_authors(Some("1888"), &["Bornet", "Flahault"])
        .comb_ex_authors(&["Vaucher"])
        .warning(&["Removed: 1803"])
        .nothing_else();
    // ICNP Rule 33c, Note 2: the later year tells that the authors come first
    assert_name(
        "Burkholderia cepacia (Palleroni and Holmes 1981 ex Burkholder 1950) Yabuuchi et al. 1993",
    )
    .species("Burkholderia", "cepacia")
    .bas_authors(Some("1981"), &["Palleroni", "Holmes"])
    .bas_ex_authors(Some("1981"), &["Burkholder"])
    .comb_authors(Some("1993"), &["Yabuuchi", "al."])
    .warning(&["Removed: 1950"])
    .nothing_else();
}

#[test]
fn and_others_written_out() {
    for others in ["et alii", "and others", "y col.", "et coll."] {
        assert_name(&format!("Aus bus Smith {others}, 1990"))
            .species("Aus", "bus")
            .comb_authors(Some("1990"), &["Smith", "al."])
            .nothing_else();
    }
}

#[test]
fn authors_opening_in_lower_case() {
    // the first word was an infraspecific epithet
    for (author, parsed) in [
        ("al-Safadi", "al-Safadi"),
        ("van't Hart", "van't Hart"),
        ("op de Beeck", "op de Beeck"),
        ("uit den Boogaart", "uit den Boogaart"),
        ("am Ende", "am Ende"),
        ("ibn Tattou", "ibn Tattou"),
        ("vanderHoeven", "van der Hoeven"),
        ("dOrbigny", "d'Orbigny"),
    ] {
        assert_name(&format!("Aus bus {author}, 1900"))
            .species("Aus", "bus")
            .comb_authors(Some("1900"), &[parsed])
            .nothing_else();
    }
    // an epithet with a capital after the hyphen is none
    assert_name("Aster novae-Angliae L.")
        .species("Aster", "novae-Angliae")
        .comb_authors(None, &["L."])
        .nothing_else();
}

#[test]
fn several_initials_sharing_a_surname() {
    assert_name("Aus bus P.L. & H.M. Crouan")
        .species("Aus", "bus")
        .comb_authors(None, &["P.L.Crouan", "H.M.Crouan"])
        .nothing_else();
    // Humboldt, Bonpland & Kunth
    assert_name("Aus bus H.B.K. & D. Löve")
        .species("Aus", "bus")
        .comb_authors(None, &["H.B.K.", "D.Löve"])
        .nothing_else();
}

#[test]
fn a_bracket_with_an_author_and_an_apostrophe_is_no_subgenus() {
    assert_name("Cerithium (d'Orbigny) Smith, 1900")
        .monomial("Cerithium")
        .bas_authors(None, &["d'Orbigny"])
        .comb_authors(Some("1900"), &["Smith"])
        .nothing_else();
    assert_name("Polyporus (Fr.) d'Archiac")
        .monomial("Polyporus")
        .bas_authors(None, &["Fr."])
        .comb_authors(None, &["d'Archiac"])
        .nothing_else();
    // of two brackets the second is the basionym author's
    assert_name("Artemisia (Junceum) (Poljakov) Filatova")
        .infrageneric_at("Artemisia", Rank::InfragenericName, "Junceum")
        .bas_authors(None, &["Poljakov"])
        .comb_authors(None, &["Filatova"])
        .nothing_else();
}

#[test]
fn the_rank_of_the_name_before_its_author() {
    // was the author "gen.Fabricius"
    assert_name_auth("Aegeria", "gen. Fabricius, 1807")
        .monomial_rank("Aegeria", Rank::Genus)
        .comb_authors(Some("1807"), &["Fabricius"])
        .nothing_else();
}

#[test]
fn a_semicolon_before_the_rank_marker() {
    assert_name("Abies alba; var. alpina Mill.")
        .infra_species("Abies", "alba", Rank::Variety, "alpina")
        .comb_authors(None, &["Mill."])
        .nothing_else();
}

#[test]
fn a_schwa_is_a_letter() {
    // Azerbaijani; it was replaced by the turned e of other alphabets
    assert_name("Aus bus Məmmədov, 1960")
        .species("Aus", "bus")
        .comb_authors(Some("1960"), &["Məmmədov"])
        .nothing_else();
}
