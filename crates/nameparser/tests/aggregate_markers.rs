// SPDX-License-Identifier: Apache-2.0
//! The many ways occurrence data marks a species aggregate (#263): besides `agg.`, `group` and
//! `complex`, the abbreviations `aggr.`, `coll.` (collective species, the German Sammelart), `grp`
//! and `gr.`, the French `groupe` and the German `Gruppe`, and the same words in brackets. They
//! used to end up as an authorship ("Groupe" as a basionym author), an infraspecific epithet or
//! unparsed text.

mod common;
use common::*;
use nameparser::model::{NameType, Rank};

fn assert_aggregate(input: &str, genus: &str, epithet: &str) {
    assert_name(input)
        .binomial(genus, None, epithet, Rank::SpeciesAggregate)
        .nothing_else();
}

#[test]
fn trailing_abbreviations() {
    assert_aggregate("Galium aparine aggr.", "Galium", "aparine");
    assert_aggregate("Galium mollugo aggr", "Galium", "mollugo");
    assert_aggregate("Melitaea athalia aggr.", "Melitaea", "athalia");
    assert_aggregate("Pelophylax esculentus aggr.", "Pelophylax", "esculentus");
    assert_aggregate("Galium aparine coll.", "Galium", "aparine");
    assert_aggregate("Bombus lucorum coll.", "Bombus", "lucorum");
    assert_aggregate("Turritella tokodensis coll", "Turritella", "tokodensis");
    assert_aggregate("Tvetenia bavarica grp", "Tvetenia", "bavarica");
    assert_aggregate(
        "Eukiefferiella claripennis grp.",
        "Eukiefferiella",
        "claripennis",
    );
    assert_aggregate("Tvetenia bavarica gr.", "Tvetenia", "bavarica");
    assert_aggregate("Aus bus cplx", "Aus", "bus");
}

#[test]
fn trailing_groupe_and_gruppe() {
    assert_aggregate("Galium aparine groupe", "Galium", "aparine");
    assert_aggregate("Galium aparine Groupe", "Galium", "aparine");
    assert_aggregate("Sorbus austriaca Gruppe", "Sorbus", "austriaca");
    assert_aggregate("Oenothera biennis gruppe", "Oenothera", "biennis");
}

#[test]
fn bracketed_markers() {
    assert_aggregate("Galium aparine (Groupe)", "Galium", "aparine");
    assert_aggregate("Rosa canina (Groupe)", "Rosa", "canina");
    assert_aggregate("Polypodium vulgare (Groupe)", "Polypodium", "vulgare");
    assert_aggregate("Galium aparine (Gruppe)", "Galium", "aparine");
    assert_aggregate("Galium aparine (group)", "Galium", "aparine");
    assert_aggregate("Galium aparine (agg.)", "Galium", "aparine");
    assert_aggregate("Setaria verticillata (agg.)", "Setaria", "verticillata");
    assert_aggregate("Galium aparine (aggr.)", "Galium", "aparine");
    assert_aggregate("Phyllotreta nemorum (grp)", "Phyllotreta", "nemorum");
    assert_aggregate("Chrysis ignita (coll.)", "Chrysis", "ignita");
}

#[test]
fn a_marker_before_the_authorship() {
    assert_name("Latridius minutus (grp) (L.)")
        .binomial("Latridius", None, "minutus", Rank::SpeciesAggregate)
        .bas_authors(None, &["L."])
        .nothing_else();
    assert_name("Quedius boops (grp) (Gravenhorst, 1802)")
        .binomial("Quedius", None, "boops", Rank::SpeciesAggregate)
        .bas_authors(Some("1802"), &["Gravenhorst"])
        .nothing_else();
    assert_name("Tachinus apterus (grp) Mäklin, 1853")
        .binomial("Tachinus", None, "apterus", Rank::SpeciesAggregate)
        .comb_authors(Some("1853"), &["Mäklin"])
        .nothing_else();
    assert_name("Galium aparine aggr. L.")
        .binomial("Galium", None, "aparine", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
    assert_name("Galium aparine coll. L.")
        .binomial("Galium", None, "aparine", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
    assert_name("Galium aparine grp L.")
        .binomial("Galium", None, "aparine", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
}

#[test]
fn a_marker_after_the_authorship() {
    assert_name("Galium aparine L. coll.")
        .binomial("Galium", None, "aparine", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
    assert_name("Rumex acetosella L. coll")
        .binomial("Rumex", None, "acetosella", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
    assert_name("Galium aparine L. aggr.")
        .binomial("Galium", None, "aparine", Rank::SpeciesAggregate)
        .comb_authors(None, &["L."])
        .nothing_else();
}

/// Before the epithet `gr.`, `grp.` and `groupe` name the group of that species, as
/// `superspecies` does (`Rana gr. esculenta`). `ex gr.` stays the qualifier "out of the group of".
#[test]
fn a_marker_before_the_epithet() {
    assert_aggregate("Rana gr. esculenta", "Rana", "esculenta");
    assert_aggregate("Scinax gr. ruber", "Scinax", "ruber");
    assert_aggregate("Ursus gr. spelaeus", "Ursus", "spelaeus");
    assert_aggregate("Aus grp. bus", "Aus", "bus");
    assert_name("Lutzomyia groupe davisi Léger, Abonnenc & Claustre, 1980")
        .binomial("Lutzomyia", None, "davisi", Rank::SpeciesAggregate)
        .comb_authors(Some("1980"), &["Léger", "Abonnenc", "Claustre"])
        .nothing_else();
}

/// After a marker, `sp.` opens the designation of a provisional species in the aggregate, as it
/// does after `complex` (#84).
#[test]
fn a_designation_after_the_marker() {
    assert_name("Cyphomyrmex strigatus grp. sp. n. NJM-2012")
        .binomial("Cyphomyrmex", None, "strigatus", Rank::SpeciesAggregate)
        .phrase("sp. n. NJM-2012")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Lebertia porosa aggr. sp. E TE-2023a")
        .binomial("Lebertia", None, "porosa", Rank::SpeciesAggregate)
        .phrase("sp. E TE-2023a")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Scatopsciara atomaria gr. sp. SS-2012")
        .binomial("Scatopsciara", None, "atomaria", Rank::SpeciesAggregate)
        .phrase("sp. SS-2012")
        .type_(NameType::Informal)
        .nothing_else();
}

/// After a genus alone, `aggr.` and `coll.` read as `agg.` does, the group words as `group` does.
#[test]
fn a_marker_after_the_genus_alone() {
    for (input, phrase) in [("Taraxacum aggr.", "aggr."), ("Taraxacum coll.", "coll.")] {
        assert_informal(input)
            .taxon("Taraxacum")
            .taxon_rank(Rank::Genus)
            .rank(Rank::SpeciesAggregate)
            .phrase(phrase)
            .nothing_else();
    }
    for (input, phrase) in [("Astyanax gr.", "gr."), ("Astyanax grp", "grp")] {
        assert_informal(input)
            .taxon("Astyanax")
            .taxon_rank(Rank::Genus)
            .rank(Rank::Unranked)
            .phrase(phrase)
            .nothing_else();
    }
}

#[test]
fn a_capitalised_species_group() {
    assert_aggregate(
        "Camponotus aureopilus Species-Group",
        "Camponotus",
        "aureopilus",
    );
}

/// The same words are authors, too: Collins (`Coll.`), Gray (`Gr.`), Aggeenko (`Agg.`) and Axel
/// Gruppe, and `gr.` after a capitalised word is a grex.
#[test]
fn authors_that_look_like_markers() {
    assert_name("Streblonema investiens (Coll.) Setch. & Gardn.")
        .species("Streblonema", "investiens")
        .bas_authors(None, &["Coll."])
        .comb_authors(None, &["Setch.", "Gardn."])
        .nothing_else();
    assert_name("Acrochaetium tenuissimum Coll.")
        .species("Acrochaetium", "tenuissimum")
        .comb_authors(None, &["Coll."])
        .nothing_else();
    assert_name("Porphyra spiralis J. Coll & J. Cox")
        .species("Porphyra", "spiralis")
        .comb_authors(None, &["J.Coll", "J.Cox"])
        .nothing_else();
    assert_name("Triton porphyriticus (Gr.)")
        .species("Triton", "porphyriticus")
        .bas_authors(None, &["Gr."])
        .nothing_else();
    assert_name("Festuca rubra Gr.")
        .species("Festuca", "rubra")
        .comb_authors(None, &["Gr."])
        .nothing_else();
    assert_name("Ophrys taurica (Agg.) Nevski")
        .species("Ophrys", "taurica")
        .bas_authors(None, &["Agg."])
        .comb_authors(None, &["Nevski"])
        .nothing_else();
    assert_name("Coniopteryx burmeisteri Gruppe & U.Aspock, 2020")
        .species("Coniopteryx", "burmeisteri")
        .comb_authors(Some("2020"), &["Gruppe", "U.Aspock"])
        .nothing_else();
    assert_name("Nusalala peruana Aspöck, Aspöck & Gruppe")
        .species("Nusalala", "peruana")
        .comb_authors(None, &["Aspöck", "Aspöck", "Gruppe"])
        .nothing_else();
    assert_name("Nusalala peruana Aspöck, Aspöck and Gruppe")
        .species("Nusalala", "peruana")
        .comb_authors(None, &["Aspöck", "Aspöck", "Gruppe"])
        .nothing_else();
    assert_name("Stictia arcuata (Gruppe Taschenberg, 1870)")
        .species("Stictia", "arcuata")
        .bas_authors(Some("1870"), &["Gruppe Taschenberg"])
        .nothing_else();
    // before the epithet `Gruppe` is a made-up rank
    assert_name("Veronica Gruppe Pellidosperma")
        .infrageneric_at("Veronica", Rank::InfragenericName, "Pellidosperma")
        .nothing_else();
    // `gr.` after a capitalised word is no aggregate marker
    assert_ne!(
        parse_simple("Paphiopedilum gr. Maudiae").rank,
        Rank::SpeciesAggregate
    );
}

/// The marker after the designation of an unnamed species stays in its phrase.
#[test]
fn a_marker_ending_an_indet_phrase() {
    for (input, phrase) in [
        ("Torymus sp. laetus gr.", "sp. laetus gr."),
        ("Chrysotus n. sp. choricus grp", "n. sp. choricus grp"),
        ("Chrysotus sp. choricus group", "sp. choricus group"),
    ] {
        assert_informal(input)
            .taxon(input.split_whitespace().next().unwrap())
            .taxon_rank(Rank::Genus)
            .rank(Rank::Species)
            .phrase(phrase)
            .nothing_else();
    }
    // right after `sp.` the marker still makes the aggregate
    assert_aggregate("Galium aparine sp. agg.", "Galium", "aparine");
}

/// Before an infraspecific epithet `gruppe` is a made-up rank, no aggregate marker.
#[test]
fn gruppe_before_an_epithet() {
    let ParseResultName { rank, .. } =
        parse_simple("Coregonus lavaretus gruppe danica Kulmatycki, 1928");
    assert_eq!(rank, Rank::InfrasubspecificName);
}

/// `coll.` after a rank marker without its epithet: all of that rank together, an informal
/// species aggregate.
#[test]
fn a_marker_after_a_rank_marker() {
    for input in [
        "Pilosella abakurae subsp. coll",
        "Aspergillus glaucus subsp. grp",
    ] {
        let ParseResultName { rank, type_, .. } = parse_simple(input);
        assert_eq!(rank, Rank::SpeciesAggregate, "{input}");
        assert_eq!(type_, NameType::Informal, "{input}");
    }
}

#[test]
fn ex_grege_stays_a_qualifier() {
    let ParseResultName {
        rank,
        type_,
        epithet,
    } = parse_simple("Acastella ex gr. rouaulti");
    assert_eq!(rank, Rank::Species);
    assert_eq!(type_, NameType::Informal);
    assert_eq!(epithet.as_deref(), Some("rouaulti"));
    // `gr.` after `ex` is never an aggregate marker
    for input in [
        "Isastraea ex gr.",
        "Palmatolepis ex. gr.",
        "Calliops ex gr C maximovae",
    ] {
        assert_ne!(parse_simple(input).rank, Rank::SpeciesAggregate, "{input}");
    }
}

struct ParseResultName {
    rank: Rank,
    type_: NameType,
    epithet: Option<String>,
}

fn parse_simple(input: &str) -> ParseResultName {
    let nameparser::ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
        panic!("{input} parsed");
    };
    ParseResultName {
        rank: pn.rank,
        type_: pn.type_,
        epithet: pn.specific_epithet,
    }
}

/// A capitalised word after `group` is the epithet of a Cultivar Group written with its marker in
/// front, not an aggregate with an author (#263 comment): GBIF occurrences have `Triticum aestivum
/// group Aestivum` some 7,000 times. The authorship after it belongs to the species, as in
/// `Triticum aestivum L. Aestivum Group`.
#[test]
fn group_before_a_capitalised_epithet_is_a_cultivar_group() {
    assert_name("Triticum aestivum group Aestivum")
        .cultivar_sp_rank("Triticum", "aestivum", Rank::CultivarGroup, "Aestivum")
        .nothing_else();
    assert_name("Triticum aestivum Group Aestivum")
        .cultivar_sp_rank("Triticum", "aestivum", Rank::CultivarGroup, "Aestivum")
        .nothing_else();
    for input in [
        "Triticum aestivum group Aestivum L.",
        "Triticum aestivum L. Aestivum Group",
    ] {
        assert_name(input)
            .cultivar_sp_rank("Triticum", "aestivum", Rank::CultivarGroup, "Aestivum")
            .comb_authors(None, &["L."])
            .nothing_else();
    }
    assert_name("Brassica oleracea group Capitata (L.) DC.")
        .cultivar_sp_rank("Brassica", "oleracea", Rank::CultivarGroup, "Capitata")
        .bas_authors(None, &["L."])
        .comb_authors(None, &["DC."])
        .nothing_else();
    // a trailing `group` and a lower-case epithet after `gr.` stay aggregates
    assert_aggregate("Triticum aestivum group", "Triticum", "aestivum");
    assert_aggregate("Rana gr. esculenta", "Rana", "esculenta");
}

/// Not a Cultivar Group: an author with a year, a code, or a capitalised phrase that runs on in
/// lower case after `group`.
#[test]
fn group_before_an_author_or_a_label_is_no_cultivar_group() {
    for input in [
        "Geodromicus crassipalpis group Shavrin 2019",
        "Colocasiomyia gigantea group Fartyal et al., 2013",
        "Diolcogaster basimacula group Sff1",
        "Anopheles leucosphyrus group Nusa Tenggara Barat species",
        "Penstemon species group Bridgesiani",
    ] {
        let nameparser::ParseResult::Parsed(pn) = nameparser::parse(input, None, None, None) else {
            continue;
        };
        assert_ne!(pn.rank, Rank::CultivarGroup, "{input}");
    }
}

/// After a genus alone the marker was dropped, and the genus was left.
#[test]
fn a_marker_after_a_genus() {
    let n = nameparser::parse_name("Taraxacum species group", None, None, None).expect("a name");
    assert_eq!(n.type_, nameparser::model::NameType::Informal);
    assert_eq!(n.genus.as_deref(), Some("Taraxacum"));
    assert_eq!(n.phrase.as_deref(), Some("species group"));
    // the marker too, but with an author an epithet
    assert_informal("Callitriche aggregate")
        .taxon("Callitriche")
        .taxon_rank(Rank::Genus)
        .rank(Rank::SpeciesAggregate)
        .phrase("aggregate")
        .nothing_else();
    assert_name_auth("Rumphella aggregate", "Bayer, 1955")
        .species("Rumphella", "aggregate")
        .comb_authors(Some("1955"), &["Bayer"])
        .nothing_else();
}
