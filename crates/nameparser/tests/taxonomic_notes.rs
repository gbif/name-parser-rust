// SPDX-License-Identifier: Apache-2.0
//! Taxonomic notes (`non …`, `auct.`, `auctorum`, `sensu …`) that `org.gbif:name-parser` 4.2.0
//! lost or misread as authors. All of these are deliberate changes against Java parity.
//!
//! Most come from ChecklistBank, which passes the authorship separately and often repeats the
//! note there: `Heliotropium aff. wagneri [non Vierh.]` + `[non Vierh.]`. The separate
//! authorship lacked the name string's bracketed-note step, so the brackets were dropped and the
//! note reached the authorship parser as an author.

mod common;
use common::*;
use nameparser::model::{NamePart, NameType, NomCode, Rank};

#[test]
fn bracketed_non_note_as_separate_authorship() {
    // As CLB passes the record: the note repeated in the separate authorship field, plus a rank
    // hint. The bracketed note must not become a combination author "non Vierh.".
    assert_name_hinted(
        "Heliotropium aff. wagneri [non Vierh.]",
        Some("[non Vierh.]"),
        Some(Rank::Species),
        None,
    )
    .species("Heliotropium", "wagneri")
    .qualifiers(&[(NamePart::Specific, "aff.")])
    .sensu("non Vierh.")
    .type_(NameType::Informal)
    .nothing_else();
    // a real author before the bracket is kept
    assert_name_auth("Rubus fragrans", "Focke [non Salisb.]")
        .species("Rubus", "fragrans")
        .comb_authors(None, &["Focke"])
        .sensu("non Salisb.")
        .nothing_else();
    // a note in front of the bracket keeps its place
    assert_name_auth("Fossombronia pusilla", "auct. amer. [non (L.) Nees]")
        .species("Fossombronia", "pusilla")
        .sensu("auct. amer. non (L.) Nees")
        .nothing_else();
}

#[test]
fn a_bare_note_in_front_of_a_bracketed_one_keeps_both() {
    // The bracket is stripped first; the bare note in front of it used to overwrite it.
    assert_name("Fossombronia pusilla auct. amer. [non (L.) Nees]")
        .species("Fossombronia", "pusilla")
        .sensu("auct. amer. non (L.) Nees")
        .nothing_else();
    assert_name("Andrena labiata auct. (nec Fabricius, 1781)")
        .species("Andrena", "labiata")
        .sensu("auct. nec Fabricius, 1781")
        .nothing_else();
    assert_name("Boletus chioneus sensu auct. [non Fr.]")
        .species("Boletus", "chioneus")
        .sensu("sensu auct. non Fr.")
        .nothing_else();
}

#[test]
fn auctorum_is_a_note() {
    // the spelled-out "auctorum" ("of authors") is auct., not an author
    assert_name("Astacilla bonnieri Auctorum")
        .species("Astacilla", "bonnieri")
        .sensu("auctorum")
        .nothing_else();
    // ... and not an infraspecific epithet after a species
    assert_name("Cucullia ledereri auctorum")
        .species("Cucullia", "ledereri")
        .sensu("auctorum")
        .nothing_else();
    assert_name("Caradrina (Boursinidrina) jacobsi auctorum")
        .species_ig("Caradrina", "Boursinidrina", "jacobsi")
        .sensu("auctorum")
        .nothing_else();
    // in a separate authorship, bare, bracketed or followed by a homonym citation
    for authorship in ["auctorum", "Auctorum", "[auctorum]"] {
        assert_name_auth("Idotea viridis", authorship)
            .species("Idotea", "viridis")
            .sensu("auctorum")
            .nothing_else();
    }
    assert_name_auth("Bombyx religiosae", "auctorum non Westwood, 1847")
        .species("Bombyx", "religiosae")
        .sensu("auctorum non Westwood, 1847")
        .nothing_else();
    assert_name_auth("Minuspio", "[auctorum]")
        .monomial("Minuspio")
        .sensu("auctorum")
        .nothing_else();
}

#[test]
fn auctorum_stays_an_epithet() {
    // real species: right after the genus, or after a rank marker, it is the epithet
    assert_name("Lobotes auctorum Günther, 1859")
        .species("Lobotes", "auctorum")
        .comb_authors(Some("1859"), &["Günther"])
        .nothing_else();
    assert_name("Pannaria auctorum Bory")
        .species("Pannaria", "auctorum")
        .comb_authors(None, &["Bory"])
        .nothing_else();
    assert_name("Harnischia (Cryptocladopelma) viridula subsp. auctorum")
        .infra_species("Harnischia", "viridula", Rank::Subspecies, "auctorum")
        .infrageneric("Cryptocladopelma")
        .nothing_else();
    // ... unless a genus rank hint says the name is a monomial
    assert_name_rank("Colobodus auctorum", Rank::Genus)
        .monomial_rank("Colobodus", Rank::Genus)
        .sensu("auctorum")
        .nothing_else();
}

#[test]
fn a_bracketed_note_keyword_takes_its_author_along() {
    // "[sensu] Schmidt, 1878": only the keyword is bracketed, the author follows outside
    assert_name_auth("Coscinodiscus asteromphalus", "[sensu] Schmidt, 1878")
        .species("Coscinodiscus", "asteromphalus")
        .sensu("sensu Schmidt, 1878")
        .nothing_else();
    assert_name("Tubularia penicillus [sensu] Müller, 1776")
        .species("Tubularia", "penicillus")
        .sensu("sensu Müller, 1776")
        .nothing_else();
}

#[test]
fn not_is_a_note_like_non() {
    assert_name_auth("Eurytoma maculipes", "Ashmead 1887 not Motschulsky 1863")
        .species("Eurytoma", "maculipes")
        .comb_authors(Some("1887"), &["Ashmead"])
        .sensu("not Motschulsky 1863")
        .nothing_else();
    assert_name("Apseudes minutus Brown, 1956 not Claus, 1888")
        .species("Apseudes", "minutus")
        .comb_authors(Some("1956"), &["Brown"])
        .sensu("not Claus, 1888")
        .nothing_else();
    // in square brackets, a homonym citation or a remark
    assert_name(
        "Amphisbetia pulchella (Thompson, 1879) [not Amphisbetia pulchella Vannucci-Mendes 1954]",
    )
    .species("Amphisbetia", "pulchella")
    .bas_authors(Some("1879"), &["Thompson"])
    .sensu("not Amphisbetia pulchella Vannucci-Mendes 1954")
    .nothing_else();
    assert_name("Aotus lemurinus hirsutus (J. E. Gray, 1871) [not used as valid]")
        .infra_species("Aotus", "lemurinus", Rank::InfraspecificName, "hirsutus")
        .bas_authors(Some("1871"), &["J.E.Gray"])
        .sensu("not used as valid")
        .nothing_else();
    // ... but Erwin's Agra not is a species, whitelisted despite its blacklisted epithet (#116)
    assert_name("Agra not Erwin, 2002")
        .species("Agra", "not")
        .comb_authors(Some("2002"), &["Erwin"])
        .nothing_else();
}

#[test]
fn a_parenthesised_homonym_citation_after_the_author() {
    assert_name_auth("Rubus fragrans", "Focke (non Salisb.)")
        .species("Rubus", "fragrans")
        .comb_authors(None, &["Focke"])
        .sensu("non Salisb.")
        .nothing_else();
    assert_name_auth("Prionus heros", "Fall, 1905 (nec Semenov, 1900)")
        .species("Prionus", "heros")
        .comb_authors(Some("1905"), &["Fall"])
        .sensu("nec Semenov, 1900")
        .nothing_else();
}

#[test]
fn a_note_repeated_in_the_separate_authorship_is_kept_once() {
    // sources repeat the note in both columns, not always identically
    assert_name_auth(
        "Hemicycla gaudryi auctt. (non d'Orbigny, 1839)",
        "auctt. (non d'Orbigny, 1839)",
    )
    .species("Hemicycla", "gaudryi")
    .sensu("auctt. non d'Orbigny, 1839")
    .nothing_else();
    assert_name_auth(
        "Centropyge fisheri (non Snyder, 1904)",
        "(non Snyder, 1904)",
    )
    .species("Centropyge", "fisheri")
    .sensu("non Snyder, 1904")
    .nothing_else();
    // a shorter copy is already part of the name's note
    assert_name_auth(
        "Aulicus episcopalis sensu Blackburn, 1900 (not Spinola, 1844)",
        "sensu Blackburn",
    )
    .species("Aulicus", "episcopalis")
    .sensu("sensu Blackburn, 1900 not Spinola, 1844")
    .nothing_else();
    // two different notes within one authorship both stay
    assert_name_auth("Boletus circinans", "sensu Pers. [non sensu Pers.]")
        .species("Boletus", "circinans")
        .sensu("sensu Pers. non sensu Pers.")
        .nothing_else();
}

#[test]
fn sensu_stricto_or_lato_in_brackets_is_a_note_wherever_it_stands() {
    // after the authors, before them, and between two epithets
    assert_name("Amaurorhinus bewichianus (Wollaston,1860) (s.str.)")
        .species("Amaurorhinus", "bewichianus")
        .bas_authors(Some("1860"), &["Wollaston"])
        .sensu("s.str.")
        .nothing_else();
    assert_name("Aus bus (s.str.) Smith")
        .species("Aus", "bus")
        .comb_authors(None, &["Smith"])
        .sensu("s.str.")
        .nothing_else();
    assert_name("Ammodramus caudacutus (s.s.) diversus")
        .infra_species(
            "Ammodramus",
            "caudacutus",
            Rank::InfraspecificName,
            "diversus",
        )
        .sensu("s.s.")
        .nothing_else();
    // an author's capital initials are no note
    assert_name("Aus bus (S. L. Schultes)")
        .species("Aus", "bus")
        .bas_authors(None, &["S.L.Schultes"])
        .nothing_else();
}

#[test]
fn a_note_keyword_with_a_stray_dot_is_still_the_note() {
    assert_name("Aus bus (Smith, 1900) sensu. Dworkin and Foster 1956")
        .species("Aus", "bus")
        .bas_authors(Some("1900"), &["Smith"])
        .sensu("sensu. Dworkin and Foster 1956")
        .nothing_else();
    // "nomen nudum" in title case, as 15 ChecklistBank rows write it
    assert_name("Akeratidae Nomen Nudum")
        .monomial("Akeratidae")
        .nom_note("Nomen Nudum")
        .nothing_else();
}

#[test]
fn nova_abbreviated_with_n_is_a_note() {
    // "n. sp." / "sp. n." spell "sp. nov." too
    assert_name("Anomia atacamensis n.sp. HERM 1969")
        .species("Anomia", "atacamensis")
        .comb_authors(Some("1969"), &["Herm"])
        .nom_note("n. sp.")
        .nothing_else();
    assert_name("Cryptopimpla carinifacialis Sheng, sp. n.")
        .species("Cryptopimpla", "carinifacialis")
        .comb_authors(None, &["Sheng"])
        .nom_note("sp. n.")
        .nothing_else();
    // a provisional name keeps it in its phrase
    assert_informal("Heteropriapulus sp. n. AAA-2017")
        .taxon("Heteropriapulus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. n. AAA-2017")
        .nothing_else();
}

#[test]
fn more_note_spellings() {
    // pro parte without its comma, and as "pro max. parte": flagged doubtful only, as with it
    assert_name("Aconitum gracile Rchb. pro parte")
        .species("Aconitum", "gracile")
        .comb_authors(None, &["Rchb."])
        .doubtful()
        .nothing_else();
    assert_name("Collema alpinum Th.Fr. pro max. parte")
        .species("Collema", "alpinum")
        .comb_authors(None, &["Th.Fr."])
        .doubtful()
        .nothing_else();
    // "sens. str." for "s. str."
    assert_name("Rubus fruticosus L. sens.str.")
        .species("Rubus", "fruticosus")
        .comb_authors(None, &["L."])
        .sensu("sens.str.")
        .nothing_else();
    // "ampl.", the amplified circumscription, like "emend."
    assert_name("Cerastium octandrum Hochst. ex A.Rich. ampl. Möschl")
        .species("Cerastium", "octandrum")
        .comb_authors(None, &["A.Rich."])
        .comb_ex_authors(&["Hochst."])
        .sensu("ampl. Möschl")
        .nothing_else();
    // bracketed "ined." and "in sched." are nomenclatural notes
    assert_name("Leveillula catalpae U. Braun (ined.)")
        .species("Leveillula", "catalpae")
        .comb_authors(None, &["U.Braun"])
        .nom_note("ined.")
        .manuscript()
        .nothing_else();
    assert_name("Crypsis alpicola Hochst. (in sched. rite publ.)")
        .species("Crypsis", "alpicola")
        .comb_authors(None, &["Hochst."])
        .nom_note("in sched. rite publ.")
        .nothing_else();
}

#[test]
fn a_bracketed_quoted_spelling_is_a_nomenclatural_note() {
    // the spelling it was published or also cited in, never part of the author
    assert_name("Heterosperma depressa Griseb. (\"depressum\")")
        .species("Heterosperma", "depressa")
        .comb_authors(None, &["Griseb."])
        .nom_note("\"depressum\"")
        .nothing_else();
    assert_name("Xerochlorella olmiae ('olmae')")
        .species("Xerochlorella", "olmiae")
        .nom_note("'olmae'")
        .nothing_else();
}

/// "not of X" is one note: the "of X" was taken first and "not" stayed behind as an author.
#[test]
fn not_of_is_one_note() {
    assert_name_hinted(
        "Amblodon",
        Some("not of Rafinesque, 1819"),
        Some(Rank::Genus),
        Some(NomCode::Zoological),
    )
    .monomial_rank("Amblodon", Rank::Genus)
    .sensu("not of Rafinesque, 1819")
    .code(NomCode::Zoological)
    .nothing_else();
    assert_name_auth("Amblodon", "Agassiz, 1829 not of Rafinesque, 1819")
        .monomial("Amblodon")
        .comb_authors(Some("1829"), &["Agassiz"])
        .sensu("not of Rafinesque, 1819")
        .nothing_else();
}

/// A bracketed homonym note before the year: `Lea (non Faust), 1913`. The note was read as part
/// of the author, "Lea non Faust".
#[test]
fn a_bracketed_note_before_the_year() {
    assert_name_auth("Mechistocerus similis", "Lea (non Faust), 1913")
        .species("Mechistocerus", "similis")
        .comb_authors(Some("1913"), &["Lea"])
        .sensu("non Faust")
        .nothing_else();
    assert_name_auth("Mechistocerus similis", "Lea [non Faust] 1913")
        .species("Mechistocerus", "similis")
        .comb_authors(Some("1913"), &["Lea"])
        .sensu("non Faust")
        .nothing_else();
    assert_name_auth("Rhyssomatus parvulus", "Champion (nec Casey), 1902")
        .species("Rhyssomatus", "parvulus")
        .comb_authors(Some("1902"), &["Champion"])
        .sensu("nec Casey")
        .nothing_else();
}

/// A lone "auct." with a stray comma is still the note, not an author "auctt.".
#[test]
fn auct_with_a_trailing_comma() {
    assert_name_auth("Arixyleborus rugosipes", "auctt.,")
        .species("Arixyleborus", "rugosipes")
        .sensu("auctt.")
        .nothing_else();
    assert_name_auth("Amblodon", "auct.,")
        .monomial("Amblodon")
        .sensu("auct.")
        .nothing_else();
}

/// A bracketed note opening with "lapsus" is a note as a whole: `[lapsus, non-existent
/// combination, not Kolmer, 1985]` gave the authors "lapsus" and "non-existent combination" and the
/// note `not Kolmer, 1985]`, half a bracket. A lapsus is a nomenclatural note (#112).
#[test]
fn a_bracketed_lapsus_note() {
    assert_name_auth(
        "Flabelligera biscayensis",
        "[lapsus, non-existent combination, not Kolmer, 1985]",
    )
    .species("Flabelligera", "biscayensis")
    .nom_note("lapsus, non-existent combination, not Kolmer, 1985")
    .nothing_else();
}

#[test]
fn a_misspelling_note_is_a_nomenclatural_note() {
    // #112: an incorrect spelling is a matter of the name; nothing was misapplied, as "auct."
    // says. WoRMS writes "[auct. misspelling]" and "[auct. lapsus]" as the authorship.
    for (authorship, note) in [
        ("[auct. misspelling]", "auct. misspelling"),
        ("[auct. lapsus]", "auct. lapsus"),
        (
            "[auct. misspelling for 'immatura']",
            "auct. misspelling for 'immatura'",
        ),
        ("auct. err.", "auct. err."),
        ("[misspelling]", "misspelling"),
        ("[lapsus]", "lapsus"),
    ] {
        assert_name_auth("Abarenicola claparedei", authorship)
            .species("Abarenicola", "claparedei")
            .nom_note(note)
            .nothing_else();
    }
    assert_name_auth("Abarenicola claparedei", "Smith, 1900 [misspelling]")
        .species("Abarenicola", "claparedei")
        .comb_authors(Some("1900"), &["Smith"])
        .nom_note("misspelling")
        .nothing_else();
    // a bracket saying so is a note as a whole, whatever comes first; it gave authors
    for (authorship, note) in [
        ("[database misspelling]", "database misspelling"),
        (
            "[Filograna auct. misspelling]",
            "Filograna auct. misspelling",
        ),
        (
            "[subsequent misspelling of 'edwardsii']",
            "subsequent misspelling of 'edwardsii'",
        ),
    ] {
        assert_name_auth("Abarenicola claparedei", authorship)
            .species("Abarenicola", "claparedei")
            .nom_note(note)
            .nothing_else();
    }
    // a misapplication stays a taxonomic note, also one that mentions a misspelling
    assert_name_auth(
        "Serpula vermicalluris",
        "[non Linnaeus, vermicularis auct. misspelling]",
    )
    .species("Serpula", "vermicalluris")
    .sensu("non Linnaeus, vermicularis auct. misspelling")
    .nothing_else();
    assert_name_auth("Abarenicola claparedei", "[auct.]")
        .species("Abarenicola", "claparedei")
        .sensu("auct.")
        .nothing_else();
    assert_name_auth("Abarenicola claparedei", "auct. non Smith")
        .species("Abarenicola", "claparedei")
        .sensu("auct. non Smith")
        .nothing_else();
}

/// A remark and then a homonym note, in one bracket: the bracket is the note.
#[test]
fn a_bracketed_remark_with_a_homonym_note() {
    assert_name_auth(
        "Anthicus elegans",
        "(Lea, 1895) [junior secondary homonym, nec Anthicus elegans Steven, 1806]",
    )
    .species("Anthicus", "elegans")
    .bas_authors(Some("1895"), &["Lea"])
    .sensu("junior secondary homonym, nec Anthicus elegans Steven, 1806")
    .nothing_else();
}

/// Two alternative (sub)genera in the bracket after the genus are a note, never the basionym
/// author and never a subgenus.
#[test]
fn alternative_subgenera_in_brackets_are_a_note() {
    assert_name("Cyclostoma (Cyclophorus vel Leptopoma) thersites Shuttleworth 1852")
        .species("Cyclostoma", "thersites")
        .comb_authors(Some("1852"), &["Shuttleworth"])
        .sensu("Cyclophorus vel Leptopoma")
        .nothing_else();
    // one word stays the subgenus
    assert_name("Cyclostoma (Cyclophorus) thersites Shuttleworth 1852")
        .species_ig("Cyclostoma", "Cyclophorus", "thersites")
        .comb_authors(Some("1852"), &["Shuttleworth"])
        .nothing_else();
}

#[test]
fn an_author_starting_like_a_note_keyword_is_an_author() {
    // #83: "Not" before the non-ASCII "ø" ended a word for the ASCII word boundary, so the
    // separate authorship "(Notø) Zahn" was taken for a "not" note as a whole
    assert_name_auth("Hieracium alpinum subsp. comptellum", "(Notø) Zahn")
        .infra_species("Hieracium", "alpinum", Rank::Subspecies, "comptellum")
        .bas_authors(None, &["Notø"])
        .comb_authors(None, &["Zahn"])
        .nothing_else();
    assert_name_auth("Hieracium durans", "(Notø) Notø")
        .species("Hieracium", "durans")
        .bas_authors(None, &["Notø"])
        .comb_authors(None, &["Notø"])
        .nothing_else();
}

#[test]
fn a_note_inside_the_basionym_bracket_leaves_the_bracket_whole() {
    // #95: the note took the closing bracket along, and the basionym author became the
    // combination author
    assert_name_auth(
        "Heteraphorura orientalis",
        "(Martynova, 1976 nec Stach, 1954)",
    )
    .species("Heteraphorura", "orientalis")
    .bas_authors(Some("1976"), &["Martynova"])
    .sensu("nec Stach, 1954")
    .nothing_else();
    assert_name_auth("Asynapta flava", "(Kieffer, 1894 sensu Spungis 1988)")
        .species("Asynapta", "flava")
        .bas_authors(Some("1894"), &["Kieffer"])
        .sensu("sensu Spungis 1988")
        .nothing_else();
    assert_name_auth(
        "Nassa japonica",
        "(A. Ad., 1851, nec Reeve, nec Lischke, 1870)",
    )
    .species("Nassa", "japonica")
    .bas_authors(Some("1851"), &["A.Ad."])
    .sensu("nec Reeve, nec Lischke, 1870")
    .nothing_else();
    // a bracket holding only a note is the note
    assert_name_auth(
        "Arrhopalites binoculatus",
        "(Of American Authors, not Börner, 1901)",
    )
    .species("Arrhopalites", "binoculatus")
    .sensu("Of American Authors, not Börner, 1901")
    .nothing_else();
}

#[test]
fn a_note_inside_a_square_bracketed_authorship_leaves_the_bracket_whole() {
    // #111: as #95 for a square bracket around the whole authorship (WoRMS), whose note took the
    // closing bracket along: "sensu stricto]"
    assert_name_auth("Aricidea (Aricidea)", "[Webster, 1879, sensu stricto]")
        .infrageneric_at("Aricidea", Rank::Subgenus, "Aricidea")
        .comb_authors(Some("1879"), &["Webster"])
        .sensu("sensu stricto")
        .code(NomCode::Zoological)
        .nothing_else();
    assert_name("Aricidea (Aricidea) [Webster, 1879, sensu stricto]")
        .infrageneric_at("Aricidea", Rank::Subgenus, "Aricidea")
        .comb_authors(Some("1879"), &["Webster"])
        .sensu("sensu stricto")
        .code(NomCode::Zoological)
        .nothing_else();
    assert_name_auth("Aus bus", "[Smith, 1879, sensu lato]")
        .species("Aus", "bus")
        .comb_authors(Some("1879"), &["Smith"])
        .sensu("sensu lato")
        .nothing_else();
    assert_name_auth("Aus bus", "[Smith, 1879 nec Jones, 1900]")
        .species("Aus", "bus")
        .comb_authors(Some("1879"), &["Smith"])
        .sensu("nec Jones, 1900")
        .nothing_else();
}

#[test]
fn a_quoted_note_is_a_note() {
    // #97: The Plant List quotes its notes; "sensu Blanco" became an author, and in the name
    // string the whole a cultivar epithet
    assert_name_auth("Cassia fistula", "\"sensu Blanco, non Merr.\"")
        .species("Cassia", "fistula")
        .sensu("sensu Blanco, non Merr.")
        .nothing_else();
    assert_name("Cassia fistula \"sensu Blanco, non Merr.\"")
        .species("Cassia", "fistula")
        .sensu("sensu Blanco, non Merr.")
        .nothing_else();
}

#[test]
fn text_after_the_year_is_no_author() {
    // #106: the year closes the author team. A status of the name after it is the nomenclatural
    // note; it was one more author, "Lesson & incorrect subsequent spelling, 1842".
    assert_name("Abrocoma bennettii bennetii Lesson, 1842 [incorrect subsequent spelling]")
        .infra_species("Abrocoma", "bennettii", Rank::InfraspecificName, "bennetii")
        .comb_authors(Some("1842"), &["Lesson"])
        .nom_note("incorrect subsequent spelling")
        .nothing_else();
    // after a basionym it was the author of the combination
    assert_name_auth(
        "Abrothrix olivacea germaini",
        "(R. A. Philippi, 1900) [preoccupied]",
    )
    .infra_species("Abrothrix", "olivacea", Rank::InfraspecificName, "germaini")
    .bas_authors(Some("1900"), &["R.A.Philippi"])
    .nom_note("preoccupied")
    .nothing_else();
    // "rejected" is the ICZN's word, no botanical status
    assert_name("Burramys parvus hosersbogensis Hoser, 2020 [rejected by fiat]")
        .infra_species(
            "Burramys",
            "parvus",
            Rank::InfraspecificName,
            "hosersbogensis",
        )
        .comb_authors(Some("2020"), &["Hoser"])
        .nom_note("rejected by fiat")
        .nothing_else();
    // a bracket left open
    assert_name("Artibeus fimbriatus grandis Dobson, 1878 [nomen nudum")
        .infra_species("Artibeus", "fimbriatus", Rank::InfraspecificName, "grandis")
        .comb_authors(Some("1878"), &["Dobson"])
        .nom_note("nomen nudum")
        .nothing_else();
    // a note on the concept, or a flag
    assert_name_auth("Gecko similignum", "SMITH 1923 (fide KLUGE 1993)")
        .species("Gecko", "similignum")
        .comb_authors(Some("1923"), &["Smith"])
        .sensu("fide KLUGE 1993")
        .nothing_else();
    assert_name_auth("Conilurus albipes", "(Lichtenstein, 1829) (extinct)")
        .species("Conilurus", "albipes")
        .bas_authors(Some("1829"), &["Lichtenstein"])
        .extinct()
        .nothing_else();
    assert_name_auth("Elaphe taeniura", "BARBOUR 1912 (partim)")
        .species("Elaphe", "taeniura")
        .comb_authors(Some("1912"), &["Barbour"])
        .doubtful()
        .nothing_else();
    // anything else is left unparsed: a life stage, a month, another citation
    assert_name("Abrolophus bohdani (Haitlinger, 2003) [L]")
        .species("Abrolophus", "bohdani")
        .bas_authors(Some("2003"), &["Haitlinger"])
        .partial("[L]")
        .nothing_else();
    assert_name_auth("Aptornis", "Owen 1848 (Apr.)")
        .monomial("Aptornis")
        .comb_authors(Some("1848"), &["Owen"])
        .partial("(Apr.)")
        .nothing_else();
    assert_name_auth(
        "Axonchium (Syncheilaxonchium) baldum",
        "Thorne, 1964 (Coomans & Nair, 1975)",
    )
    .species_ig("Axonchium", "Syncheilaxonchium", "baldum")
    .comb_authors(Some("1964"), &["Thorne"])
    .partial("(Coomans & Nair, 1975)")
    .nothing_else();
    // a family group after the year, or any word after a comma and the year
    assert_name("Adelges prelli Grosmann, 1935 Phylloxeroidea")
        .species("Adelges", "prelli")
        .comb_authors(Some("1935"), &["Grosmann"])
        .partial("Phylloxeroidea")
        .nothing_else();
    assert_name_auth("Dolichopus plumipes", "(Scopoli 1763) Dolichopodinae")
        .species("Dolichopus", "plumipes")
        .bas_authors(Some("1763"), &["Scopoli"])
        .partial("Dolichopodinae")
        .nothing_else();
    assert_name_auth("Alpaida moka", "Levi, 1988 New")
        .species("Alpaida", "moka")
        .comb_authors(Some("1988"), &["Levi"])
        .partial("New")
        .nothing_else();
    // after a basionym's bracket any other word is the author of the combination
    assert_name_auth("Aus bus", "(Linnaeus 1753) Willd.")
        .species("Aus", "bus")
        .bas_authors(Some("1753"), &["Linnaeus"])
        .comb_authors(None, &["Willd."])
        .nothing_else();
    // a provisional name's phrase takes it all
    assert_informal("Cruznema sp. Davies, 2011 (Waite Nematode Collection WNC 519)")
        .taxon("Cruznema")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. Davies, 2011 (Waite Nematode Collection WNC 519)")
        .nothing_else();
}

#[test]
fn incl_lists_the_names_a_concept_covers() {
    // #118: "incl." is the circumscription note "excl." is the counterpart of
    assert_name("Mycena galericulata, incl. cylichnium")
        .species("Mycena", "galericulata")
        .sensu("incl. cylichnium")
        .nothing_else();
    assert_name("Mycena galericulata incl. cylichnium")
        .species("Mycena", "galericulata")
        .sensu("incl. cylichnium")
        .nothing_else();
}

#[test]
fn a_sensu_note_before_sp_leaves_an_indetermined_species() {
    // #251: the dotless "sl." became the epithet, `Mangelia sl` Risso, 1826; after "s.l." the "sp."
    // was left unparsed
    for input in [
        "Mangelia sl. sp.",
        "Mangelia s.l. sp.",
        "Mangelia s. l. sp.",
    ] {
        assert_name_rank(input, Rank::Species)
            .genus_rank("Mangelia", Rank::Species)
            .phrase("sp.")
            .type_(NameType::Informal)
            .sensu("s.l.")
            .warning(&[nameparser::model::warnings::INDETERMINED])
            .nothing_else();
    }
    // with the authorship ChecklistBank passes, as `Mangelia sp.` takes it
    let sl = nameparser::parse(
        "Mangelia sl. sp.",
        Some("Risso, 1826"),
        Some(Rank::Species),
        None,
    );
    let sp = nameparser::parse(
        "Mangelia sp.",
        Some("Risso, 1826"),
        Some(Rank::Species),
        None,
    );
    let (nameparser::ParseResult::Parsed(mut sl), nameparser::ParseResult::Parsed(sp)) = (sl, sp)
    else {
        panic!("parsed");
    };
    assert_eq!(sl.taxonomic_note.take().as_deref(), Some("s.l."));
    assert_eq!(sl, sp);
    // sensu stricto too
    assert_name("Mangelia s.s. sp.1")
        .genus_rank("Mangelia", Rank::Species)
        .phrase("sp.1")
        .type_(NameType::Informal)
        .sensu("s.s.")
        .nothing_else();
}

#[test]
fn bare_sl_is_sensu_lato() {
    // #118: undotted "sl" is no infraspecific epithet
    assert_name("Culex pipiens sl")
        .species("Culex", "pipiens")
        .sensu("sl")
        .nothing_else();
    assert_name("Anopheles maculipennis sl.")
        .species("Anopheles", "maculipennis")
        .sensu("sl.")
        .nothing_else();
    // followed by a second note, dotted or not
    assert_name("Xerocomus chrysenteron sl, incl. bubalinus, cisalpinus")
        .species("Xerocomus", "chrysenteron")
        .sensu("sl incl. bubalinus, cisalpinus")
        .nothing_else();
    assert_name("Xerocomus chrysenteron s.l., incl. bubalinus, cisalpinus")
        .species("Xerocomus", "chrysenteron")
        .sensu("s.l. incl. bubalinus, cisalpinus")
        .nothing_else();
}

#[test]
fn the_surname_orth_is_no_note() {
    // #222: taken for the abbreviated "orth." of an orthographic variant
    assert_name("Limnia sandovalensis Fisher & Orth, 1978")
        .species("Limnia", "sandovalensis")
        .comb_authors(Some("1978"), &["Fisher", "Orth"])
        .nothing_else();
    assert_name("Dictya fisheri Orth, 1991")
        .species("Dictya", "fisheri")
        .comb_authors(Some("1991"), &["Orth"])
        .nothing_else();
    assert_name("Antichaeta vernalis (Fisher & Orth, 1971)")
        .species("Antichaeta", "vernalis")
        .bas_authors(Some("1971"), &["Fisher", "Orth"])
        .nothing_else();
    assert_name_auth("Anticheta vernalis", "Fisher & Orth, 1971")
        .species("Anticheta", "vernalis")
        .comb_authors(Some("1971"), &["Fisher", "Orth"])
        .nothing_else();
    // no surname: a capitalised "Nomen" is still the note
    assert_name("Saphonecrus excisus (Kieffer, 1904) Nomen")
        .species("Saphonecrus", "excisus")
        .bas_authors(Some("1904"), &["Kieffer"])
        .nom_note("Nomen")
        .nothing_else();
    // the note keeps its dot or its second word
    assert_name("Aus bus L. Orth. var.")
        .species("Aus", "bus")
        .comb_authors(None, &["L."])
        .nom_note("Orth. var.")
        .nothing_else();
}

#[test]
fn a_nova_note_with_more_behind_it_is_no_author() {
    // #220: "sp." became an author, "nov. 2013" was left unparsed
    for input in [
        "Heliconia waoraniana W.J. Kress, sp. nov. ined. 2013",
        "Heliconia waoraniana W.J. Kress, sp. nov., ined. 2013",
    ] {
        assert_name(input)
            .species("Heliconia", "waoraniana")
            .comb_authors(Some("2013"), &["W.J.Kress"])
            .manuscript()
            .nom_note("sp. nov. ined.")
            .nothing_else();
    }
    assert_name("Heliconia waoraniana W.J. Kress, sp. nov.")
        .species("Heliconia", "waoraniana")
        .comb_authors(None, &["W.J.Kress"])
        .nom_note("sp. nov.")
        .nothing_else();
    // a number after the note of a bare genus is its designation
    assert_informal("Lysipomia sp. nov. 1163")
        .taxon("Lysipomia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. nov. 1163")
        .nothing_else();
    assert_name("Heliconia waoraniana W.J. Kress, sp. nov. 2013")
        .species("Heliconia", "waoraniana")
        .comb_authors(Some("2013"), &["W.J.Kress"])
        .nom_note("sp. nov.")
        .nothing_else();
}

#[test]
fn a_comma_after_a_nova_note_leads_to_its_authors() {
    // read as the subspecies "nov" with the authors
    assert_name(
        "Heptapterus carmelitanorum sp. nov., Azevedo-Santos, Deprá, Aguilera, Faustino-Fuster & Katz",
    )
    .species("Heptapterus", "carmelitanorum")
    .comb_authors(
        None,
        &["Azevedo-Santos", "Deprá", "Aguilera", "Faustino-Fuster", "Katz"],
    )
    .nom_note("sp. nov.")
    .nothing_else();
    // after an authorship what follows the comma may be anything: it stays unparsed with the note
    let input = "Asicimbex malaisei (Gussakovskij, 1947) comb. nov., New record for China";
    let nameparser::ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
        panic!("`{input}` is parsed");
    };
    assert_eq!(pn.nomenclatural_note, None);
    assert!(pn.combination_authorship.authors.is_empty());
    assert_eq!(
        pn.unparsed.as_deref(),
        Some("comb. nov., New record for China")
    );
}

#[test]
fn a_note_glued_to_the_author_is_split_off() {
    // #217: the author and the note were one author
    assert_name("Arenaria ciliata L.s.l.")
        .species("Arenaria", "ciliata")
        .comb_authors(None, &["L."])
        .sensu("s.l.")
        .nothing_else();
    assert_name("Viola montana L.s.str.")
        .species("Viola", "montana")
        .comb_authors(None, &["L."])
        .sensu("s.str.")
        .nothing_else();
    assert_name("Jurinea cyanoides (L.) Rchb.s.l.")
        .species("Jurinea", "cyanoides")
        .bas_authors(None, &["L."])
        .comb_authors(None, &["Rchb."])
        .sensu("s.l.")
        .nothing_else();
    assert_name("Placynthium pulvinatum Øvst.ined")
        .species("Placynthium", "pulvinatum")
        .comb_authors(None, &["Øvst."])
        .manuscript()
        .nom_note("ined")
        .nothing_else();
    // no note: a capital initial, and a lower-case word running on
    assert_name("Aus bus J.S.Smith")
        .species("Aus", "bus")
        .comb_authors(None, &["J.S.Smith"])
        .nothing_else();
}

#[test]
fn lower_case_s_dot_is_sensu() {
    // #249: Dyntaxa abbreviates sensu as "s.", often glued to "auct.". It was read as an author,
    // or as the initial of the author after it.
    assert_name_auth("Hygrophorus cossus", "s.auct. non (Fr) Rea")
        .species("Hygrophorus", "cossus")
        .sensu("s.auct. non (Fr) Rea")
        .nothing_else();
    assert_name("Hygrophorus cossus s.auct. non (Fr) Rea")
        .species("Hygrophorus", "cossus")
        .sensu("s.auct. non (Fr) Rea")
        .nothing_else();
    assert_name_auth("Arthopyrenia litoralis", "s.auct.")
        .species("Arthopyrenia", "litoralis")
        .sensu("s.auct.")
        .nothing_else();
    assert_name_auth("Bovista pusilla", "s. auct.")
        .species("Bovista", "pusilla")
        .sensu("s. auct.")
        .nothing_else();
    assert_name_auth("Cortinarius caesiogriseus", "s. ss. auct.")
        .species("Cortinarius", "caesiogriseus")
        .sensu("s. ss. auct.")
        .nothing_else();
    assert_name_auth(
        "Cortinarius cinnamomeoluteus",
        "s. Lange & Lange non P.D.Orton",
    )
    .species("Cortinarius", "cinnamomeoluteus")
    .sensu("s. Lange & Lange non P.D.Orton")
    .nothing_else();
    assert_name("Cortinarius cinnamomeoluteus s. Lange & Lange non P.D.Orton")
        .species("Cortinarius", "cinnamomeoluteus")
        .sensu("s. Lange & Lange non P.D.Orton")
        .nothing_else();
    assert_name_auth("Cortinarius holophaeus", "s. Brandrud et al.")
        .species("Cortinarius", "holophaeus")
        .sensu("s. Brandrud et al.")
        .nothing_else();
    assert_name_auth("Boletus aurantiacus", "s.Reid")
        .species("Boletus", "aurantiacus")
        .sensu("s.Reid")
        .nothing_else();
    assert_name_auth("Agaricus aethiops", "s.")
        .species("Agaricus", "aethiops")
        .sensu("s.")
        .nothing_else();
    assert_name_auth(
        "Cortinarius calochrous var. coniferarum",
        "(M. M. Moser) Quadr. s.",
    )
    .infra_species("Cortinarius", "calochrous", Rank::Variety, "coniferarum")
    .bas_authors(None, &["M.M.Moser"])
    .comb_authors(None, &["Quadr."])
    .sensu("s.")
    .nothing_else();
    assert_name_auth("Russula olivascens", "Fr. s. Romagnesi, non Fries")
        .species("Russula", "olivascens")
        .comb_authors(None, &["Fr."])
        .sensu("s. Romagnesi, non Fries")
        .nothing_else();
}

#[test]
fn lower_case_s_dot_that_is_no_sensu() {
    // #249: an abbreviated epithet straight after the genus, and a lower-case initial
    assert_name("Abax s. Maran 1955")
        .species("Abax", "s")
        .comb_authors(Some("1955"), &["Maran"])
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
    assert_name("Ilex sublongecaudata C. J. Tseng et s. Liu ex Y. R. Li")
        .species("Ilex", "sublongecaudata")
        .comb_authors(None, &["Y.R.Li"])
        .comb_ex_authors(&["C.J.Tseng", "s.Liu"])
        .nothing_else();
    assert_name("Micrasterias denticulata var. angulosa (Hantzsch) W., g. s. West")
        .infra_species("Micrasterias", "denticulata", Rank::Variety, "angulosa")
        .bas_authors(None, &["Hantzsch"])
        .comb_authors(None, &["W.", "g.s.West"])
        .nothing_else();
    assert_name_auth("Cosmarium pyramidatum var. angustatum", "W. & G. s. West")
        .infra_species("Cosmarium", "pyramidatum", Rank::Variety, "angustatum")
        .comb_authors(None, &["W.", "G.s.West"])
        .nothing_else();
    // an abbreviated epithet after a qualifier or a repeated genus
    assert_name("Phacops cf. s.")
        .species("Phacops", "s")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
    assert_name("Flexicalymene cf. Flexicalymene s.")
        .species("Flexicalymene", "s")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
    // a strain code
    assert_informal("Mycobacterium sp. s.MYCO.102.26sc1")
        .taxon("Mycobacterium")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. s.MYCO.102.26sc1")
        .nothing_else();
    // "n. s.", nova series, in a reference
    assert_name_auth(
        "Greenwayodendron suaveolens",
        "(Engl. & Diels) Verdc., Adansonia, n. s. 9: 90 1969",
    )
    .species("Greenwayodendron", "suaveolens")
    .bas_authors(None, &["Engl.", "Diels"])
    .comb_authors(Some("1969"), &["Verdc."])
    .published_in("Adansonia, n. s. 9: 90 1969")
    .published_in_year(Some(1969))
    .nothing_else();
}

/// #241: a bracket holding "=" anywhere is a note on an accepted or synonymous name, set aside as
/// the trailing `[= Grislea L. 1753]` is; it was read as the subgenus, an author or an epithet.
#[test]
fn a_bracket_holding_equals_is_set_aside() {
    assert_name("Pleurosorus (= Asplenium) rutifolius (R.Br.) Fee")
        .species("Pleurosorus", "rutifolius")
        .bas_authors(None, &["R.Br."])
        .comb_authors(None, &["Fee"])
        .doubtful()
        .partial("(= Asplenium)")
        .nothing_else();
    assert_name("Tillandsia schreiteri Lillo & Castellanos (=T.sphaerocephala Baker?)")
        .species("Tillandsia", "schreiteri")
        .comb_authors(None, &["Lillo", "Castellanos"])
        .doubtful()
        .partial("(=T.sphaerocephala Baker?)")
        .nothing_else();
    assert_name("Sulcorebutia albida (alba Rausch ? = canigueralii)")
        .species("Sulcorebutia", "albida")
        .doubtful()
        .partial("(alba Rausch ? = canigueralii)")
        .nothing_else();
    // a synonym reference alone names nothing
    assert_unparsable("=ixioides?", NameType::Other);
    // after an indet marker it is the voucher of the unnamed species
    assert_informal("Euodia sp. (= RFK/3921)")
        .taxon("Euodia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. (= RFK/3921)")
        .nothing_else();
}

/// The authorship after `s.s.` was left unparsed, while the one after `s.str.` was read.
#[test]
fn an_authorship_after_sensu_stricto() {
    for marker in ["s.s.", "s.str."] {
        assert_name(&format!("Festuca ovina {marker} (L.) Mill."))
            .species("Festuca", "ovina")
            .bas_authors(None, &["L."])
            .comb_authors(None, &["Mill."])
            .sensu(marker)
            .nothing_else();
    }
}

#[test]
fn pro_parte_before_a_note() {
    // "L.p.p." was the author
    for name in ["Aus bus L. p.p. non Mill.", "Aus bus L., p.p., non Mill."] {
        assert_name(name)
            .species("Aus", "bus")
            .comb_authors(None, &["L."])
            .sensu("non Mill.")
            .doubtful()
            .nothing_else();
    }
}

#[test]
fn an_aggregate_marker_in_the_authorship() {
    assert_name_auth("Aus bus", "L. agg.")
        .binomial("Aus", None, "bus", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
}

/// A name with its author is a name, its uncertain placement a note. It was no name at all, a
/// placeholder, or with the authorship apart left the words unparsed.
#[test]
fn incertae_sedis_after_the_author() {
    for tail in [
        " incertae sedis",
        ", incertae sedis",
        " (incertae sedis)",
        " [Incertae Sedis]",
    ] {
        assert_name(&format!("Aus bus Jones, 1900{tail}"))
            .species("Aus", "bus")
            .comb_authors(Some("1900"), &["Jones"])
            .sensu("incertae sedis")
            .nothing_else();
        assert_name_auth("Aus bus", &format!("Jones, 1900{tail}"))
            .species("Aus", "bus")
            .comb_authors(Some("1900"), &["Jones"])
            .sensu("incertae sedis")
            .nothing_else();
    }
    assert_name("Aus bus (Smith) Jones incertae sedis")
        .species("Aus", "bus")
        .bas_authors(None, &["Smith"])
        .comb_authors(None, &["Jones"])
        .sensu("incertae sedis")
        .nothing_else();
    assert_name("Aus Jones, 1900 incertae sedis")
        .monomial("Aus")
        .comb_authors(Some("1900"), &["Jones"])
        .sensu("incertae sedis")
        .nothing_else();
    assert_name_auth("Aus bus", "incertae sedis")
        .species("Aus", "bus")
        .sensu("incertae sedis")
        .nothing_else();
    // without an author it stands for the unplaced members of the taxon
    assert_placeholder("Aus incertae sedis")
        .taxon("Aus")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("incertae sedis")
        .nothing_else();
}
