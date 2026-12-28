// SPDX-License-Identifier: Apache-2.0
//! Rank markers rarer than subsp./var./f. and sect./subg.: they used to be read as an epithet or
//! end up inside the authorship.

mod common;
use common::*;
use nameparser::model::{warnings, NamePart, NameType, NomCode, Rank};

#[test]
fn rare_infraspecific_markers() {
    assert_name("Scilla vindobonensis lus. alba (Beck) Kereszty")
        .infra_species("Scilla", "vindobonensis", Rank::Lusus, "alba")
        .comb_authors(None, &["Kereszty"])
        .bas_authors(None, &["Beck"])
        .code(NomCode::Botanical)
        .nothing_else();
    // Sudre's microgène of Rubus
    assert_name("Rubus hirtus Rchb. microg pectinatus Sudre & Gavet")
        .infra_species("Rubus", "hirtus", Rank::InfraspecificName, "pectinatus")
        .comb_authors(None, &["Sudre", "Gavet"])
        .specific_authors(None, &["Rchb."])
        .nothing_else();
    // the "sssp." typo of "ssp."
    assert_name("Centaurea subciliaris Boiss. & Heldr. sssp. acarnanica Matthas")
        .infra_species("Centaurea", "subciliaris", Rank::Subspecies, "acarnanica")
        .comb_authors(None, &["Matthas"])
        .specific_authors(None, &["Boiss.", "Heldr."])
        .nothing_else();
    // a marker word where the epithet belongs is the epithet
    assert_name("Haliotis cracherodii var. lusus Finlay, 1927")
        .infra_species("Haliotis", "cracherodii", Rank::Variety, "lusus")
        .comb_authors(Some("1927"), &["Finlay"])
        .nothing_else();
}

/// `r.` is the race of older zoological literature (Oberthür, Forel, Verity), a geographic race
/// that is read as a subspecies today. It used to be taken for the infraspecific epithet, and the
/// real epithet for an author.
#[test]
fn race_marker() {
    assert_name("Lycaena rippertii r. fabressei Oberthür, 1910")
        .infra_species("Lycaena", "rippertii", Rank::InfraspecificName, "fabressei")
        .comb_authors(Some("1910"), &["Oberthür"])
        .nothing_else();
    // written out, too: Pic's beetles, and the races of French floras (a proles in botany)
    assert_name("Leptura erratica race bottcheri Pic, 1911")
        .infra_species("Leptura", "erratica", Rank::InfraspecificName, "bottcheri")
        .comb_authors(Some("1911"), &["Pic"])
        .nothing_else();
    assert_name("Zygorhynchus vuilleminii race agamus Namysl.")
        .infra_species(
            "Zygorhynchus",
            "vuilleminii",
            Rank::InfraspecificName,
            "agamus",
        )
        .comb_authors(None, &["Namysl."])
        .nothing_else();
    // with no epithet after it, "r." ends an abbreviated author name
    assert_name("Rubus deznensis Ny r.")
        .species("Rubus", "deznensis")
        .comb_authors(None, &["Ny r."])
        .nothing_else();
    // or, before an author, is the epithet itself, abbreviated like the repeated one of a
    // nominotypical subspecies
    assert_name("Diacamma rugosum r. Karavajev & Karawajew 1935")
        .infra_species("Diacamma", "rugosum", Rank::InfraspecificName, "r")
        .comb_authors(Some("1935"), &["Karavajev", "Karawajew"])
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
}

/// `s.` between two epithets is the subspecies of Blackwelder's checklist of Latin American beetles
/// ("Adetus lherminieri s. dominicensis Blackwelder, 1946", rank column "s."). It was taken for a
/// letter subdivision, rank OTHER. Elsewhere `s.` is sensu (#249) or the species epithet abbreviated.
#[test]
fn s_marker_between_epithets() {
    assert_name_hinted(
        "Adetus lherminieri s. dominicensis",
        Some("Blackwelder, 1946"),
        None,
        Some(NomCode::Zoological),
    )
    .infra_species("Adetus", "lherminieri", Rank::Subspecies, "dominicensis")
    .comb_authors(Some("1946"), &["Blackwelder"])
    .code(NomCode::Zoological)
    .nothing_else();
    assert_name("Callichroma auricoma s. cyanescens Blackwelder, 1946")
        .infra_species(
            "Callichroma",
            "auricoma",
            Rank::InfraspecificName,
            "cyanescens",
        )
        .comb_authors(Some("1946"), &["Blackwelder"])
        .nothing_else();
    // "s. sp." and "s. esp." (sous-espèce, subespecie) spell it out
    for name in [
        "Apomecyna arabica s. sp. mateui",
        "Apomecyna arabica s.sp. mateui",
        "Apomecyna arabica s. esp. mateui",
    ] {
        assert_name_hinted(name, Some("Mateu, 1954"), None, Some(NomCode::Zoological))
            .infra_species("Apomecyna", "arabica", Rank::Subspecies, "mateui")
            .comb_authors(Some("1954"), &["Mateu"])
            .code(NomCode::Zoological)
            .nothing_else();
    }
    // before a rank marker it repeats the initial of the species epithet, and that marker counts
    assert_name("Poa secunda s. subsp. juncifolia")
        .infra_species("Poa", "secunda", Rank::Subspecies, "juncifolia")
        .nothing_else();
    assert_name("Amygdalus persica s. duracina")
        .infra_species("Amygdalus", "persica", Rank::InfraspecificName, "duracina")
        .nothing_else();
    // right after the genus it is the species epithet abbreviated
    assert_name("Abax s. Maran 1955")
        .species("Abax", "s")
        .comb_authors(Some("1955"), &["Maran"])
        .warning(&[nameparser::model::warnings::SINGLE_LETTER])
        .nothing_else();
    // before an author or at the end it is sensu, and so are s. str. and s. lat.
    assert_name("Agaricus aethiops s. Fr.")
        .species("Agaricus", "aethiops")
        .sensu("s. Fr.")
        .nothing_else();
    assert_name("Bremia lactucae s. lat.")
        .species("Bremia", "lactucae")
        .sensu("s. lat.")
        .nothing_else();
    assert_name("Caloplaca lobulata (Flörke) Hellb. s. st")
        .species("Caloplaca", "lobulata")
        .comb_authors(None, &["Hellb."])
        .bas_authors(None, &["Flörke"])
        .sensu("s. st")
        .nothing_else();
    assert_name("Cladonia arbuscula s. lato")
        .species("Cladonia", "arbuscula")
        .sensu("s. lato")
        .nothing_else();
    // glued it is no marker: sine numero
    assert_name("Acacia shirleyi Carroll s.n.")
        .species("Acacia", "shirleyi")
        .comb_authors(None, &["Carroll s.n."])
        .nothing_else();
    assert_name("Spirifer saranae s. s.")
        .species("Spirifer", "saranae")
        .sensu("s.s.")
        .nothing_else();
}

/// Markers below the subspecies in older literature: `m.` (morpha, monstrositas or modificatio),
/// `monstr.`, `mod.`, `morpha`. `m.` used to be glued onto the species author as an initial or
/// read as the epithet, the real epithet as an author. A zoological `m.` is the morpha.
#[test]
fn infrasubspecific_markers_of_older_literature() {
    // the stray "?." is dropped
    assert_name("Phalaris canariensis L. m. ?. bracteata Jansen & Wacht.")
        .infra_species(
            "Phalaris",
            "canariensis",
            Rank::InfrasubspecificName,
            "bracteata",
        )
        .specific_authors(None, &["L."])
        .comb_authors(None, &["Jansen", "Wacht."])
        .nothing_else();
    // Breuning's morphae: under the zoological code "m." is the morpha
    assert_name("Eunidia simplex m. bifuscomaculata Breuning, 1957")
        .infra_species(
            "Eunidia",
            "simplex",
            Rank::InfrasubspecificName,
            "bifuscomaculata",
        )
        .comb_authors(Some("1957"), &["Breuning"])
        .nothing_else();
    assert_name_code("Proetus midas m. elongatus", NomCode::Zoological)
        .infra_species("Proetus", "midas", Rank::Morph, "elongatus")
        .code(NomCode::Zoological)
        .nothing_else();
    // with no code it stays the shared rank
    assert_name("Proetus midas m. elongatus")
        .infra_species("Proetus", "midas", Rank::InfrasubspecificName, "elongatus")
        .nothing_else();
    assert_name("Aquilegia vulgaris monstr. corniculata (Vill.) Graebn. & P.Graebn.")
        .infra_species(
            "Aquilegia",
            "vulgaris",
            Rank::InfrasubspecificName,
            "corniculata",
        )
        .comb_authors(None, &["Graebn.", "P.Graebn."])
        .bas_authors(None, &["Vill."])
        .nothing_else();
    assert_name("Cladonia gracilis mod. albinea Sandst.")
        .infra_species(
            "Cladonia",
            "gracilis",
            Rank::InfrasubspecificName,
            "albinea",
        )
        .comb_authors(None, &["Sandst."])
        .nothing_else();
    assert_name("Arvicola terrestris morpha subalpina")
        .infra_species("Arvicola", "terrestris", Rank::Morph, "subalpina")
        .code(NomCode::Zoological)
        .nothing_else();
    // a capital M. stays an initial
    assert_name("Abies alba M. Smith")
        .species("Abies", "alba")
        .comb_authors(None, &["M.Smith"])
        .nothing_else();
}

#[test]
fn rare_infrageneric_markers() {
    // Fries's tribus within a genus
    assert_name("Agaricus tr. Hypholoma Fr.")
        .infrageneric_at("Agaricus", Rank::InfragenericName, "Hypholoma")
        .comb_authors(None, &["Fr."])
        .nothing_else();
    assert_name("Hieracium unr. Verbasciformia Arv.-Touv.")
        .infrageneric_at("Hieracium", Rank::InfragenericName, "Verbasciformia")
        .comb_authors(None, &["Arv.-Touv."])
        .nothing_else();
    // a notho marker after the genus author
    assert_name("Aconitum W. Mucher nothosect. Acopellus")
        .infrageneric_at("Aconitum", Rank::SectionBotany, "Acopellus")
        .notho(&[NamePart::Infrageneric])
        .generic_authors(None, &["W.Mucher"])
        .code(NomCode::Botanical)
        .nothing_else();
}

#[test]
fn a_tribe_within_a_genus_is_an_unranked_subdivision() {
    // ICN Art. F.4.1: Fries's tribus of Agaricus are unranked subdivisions of the genus. The
    // genus was dropped and the epithet became a tribe.
    assert_name("Agaricus trib. Pholiota Fr.")
        .infrageneric_at("Agaricus", Rank::InfragenericName, "Pholiota")
        .comb_authors(None, &["Fr."])
        .nothing_else();
    assert_name("Agaricus subtrib. Calodontes")
        .infrageneric_at("Agaricus", Rank::InfragenericName, "Calodontes")
        .nothing_else();
    assert_name("Hypnum trib Chrysophylla Hampe")
        .infrageneric_at("Hypnum", Rank::InfragenericName, "Chrysophylla")
        .comb_authors(None, &["Hampe"])
        .nothing_else();
    // a family-group name before or after the marker makes it a tribe
    assert_name("Apocynaceae trib. Tabernaemontaneae G. Don")
        .monomial_rank("Tabernaemontaneae", Rank::Tribe)
        .comb_authors(None, &["G.Don"])
        .nothing_else();
    assert_name("Benoistia trib Benoistieae Radcl.-Sm.")
        .monomial_rank("Benoistieae", Rank::Tribe)
        .comb_authors(None, &["Radcl.-Sm."])
        .nothing_else();
    assert_name("Cornaceae tribus Griselinieae Wangerin")
        .monomial_rank("Griselinieae", Rank::Tribe)
        .comb_authors(None, &["Wangerin"])
        .nothing_else();
    // otherwise "tribus" is an epithet
    assert_name("Erionota tribus Evans, 1941")
        .species("Erionota", "tribus")
        .comb_authors(Some("1941"), &["Evans"])
        .nothing_else();
}

#[test]
fn an_unranked_marker_marks_an_unranked_name() {
    // #98: IPNI's "[unranked]" put the epithet into the authorship
    assert_name("Aetheorhiza bulbosa [unranked] montana (Willk.) Gand.")
        .infra_species("Aetheorhiza", "bulbosa", Rank::InfraspecificName, "montana")
        .bas_authors(None, &["Willk."])
        .comb_authors(None, &["Gand."])
        .nothing_else();
    assert_name("Viola [unranked] Mirabiles Nyman")
        .infrageneric_at("Viola", Rank::InfragenericName, "Mirabiles")
        .comb_authors(None, &["Nyman"])
        .nothing_else();
    assert_name_auth("Abelia unranked Biflorae", "Zabel")
        .infrageneric_at("Abelia", Rank::InfragenericName, "Biflorae")
        .comb_authors(None, &["Zabel"])
        .nothing_else();
    assert_name("Poa (unranked) Arctophila")
        .infrageneric_at("Poa", Rank::InfragenericName, "Arctophila")
        .nothing_else();
    // the marker the formatter writes for it reads back
    assert_name("Bromus hordeaceus infrasp. ferronii (Mabille) P.M.Sm.")
        .infra_species("Bromus", "hordeaceus", Rank::InfraspecificName, "ferronii")
        .bas_authors(None, &["Mabille"])
        .comb_authors(None, &["P.M.Sm."])
        .nothing_else();
}

#[test]
fn an_infrageneric_marker_inside_the_brackets() {
    // #88: the epithet was lost, the bracket read as the basionym author "sect.Auriculella"
    assert_name("Achatinella (sect. Auriculella) Pfeiffer 1854")
        .infrageneric_at("Achatinella", Rank::SectionBotany, "Auriculella")
        .comb_authors(Some("1854"), &["Pfeiffer"])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name_auth("Zygopetalum (sect. Cheiradenia)", "(Lindl.) Kuntze")
        .infrageneric_at("Zygopetalum", Rank::SectionBotany, "Cheiradenia")
        .bas_authors(None, &["Lindl."])
        .comb_authors(None, &["Kuntze"])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name_auth("Begonia (sect. Diploclinium) labordei", "H. Lev.")
        .species_ig("Begonia", "Diploclinium", "labordei")
        .comb_authors(None, &["H.Lev."])
        .nothing_else();
}

#[test]
fn a_superspecies_is_a_species_aggregate() {
    // #87: the marker became the epithet, and all superspecies of a genus one name
    assert_name_auth("Eosembia supersp. thoracica", "(Ross, 2007)")
        .binomial("Eosembia", None, "thoracica", Rank::SpeciesAggregate)
        .bas_authors(Some("2007"), &["Ross"])
        .nothing_else();
    assert_name("Acestrura heliodor superspecies")
        .binomial("Acestrura", None, "heliodor", Rank::SpeciesAggregate)
        .nothing_else();
}

#[test]
fn a_lowercase_infrageneric_epithet_after_its_marker_is_capitalised() {
    // #89: it became a species epithet
    assert_name("Hygrocybe sect. obtusae (A.H. Sm. & Hesler) Bon")
        .infrageneric_at("Hygrocybe", Rank::SectionBotany, "Obtusae")
        .bas_authors(None, &["A.H.Sm.", "Hesler"])
        .comb_authors(None, &["Bon"])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("Limacinia subgen limacinula Saccardo & D.Saccardo")
        .infrageneric_at("Limacinia", Rank::Subgenus, "Limacinula")
        .comb_authors(None, &["Saccardo", "D.Saccardo"])
        .nothing_else();
    // an author abbreviated like a marker is none
    assert_name("Pocockia Ser. ex DC.")
        .monomial("Pocockia")
        .comb_authors(None, &["DC."])
        .comb_ex_authors(&["Ser."])
        .nothing_else();
}

#[test]
fn a_greek_letter_in_brackets_numbers_an_infraspecific_name() {
    // #90: written out in brackets, the letter dropped the epithet; as β it was understood
    assert_name_auth("Achnanthes brevipes [beta] salina", "Kützing")
        .infra_species("Achnanthes", "brevipes", Rank::InfraspecificName, "salina")
        .comb_authors(None, &["Kützing"])
        .nothing_else();
    assert_name_auth(
        "Batrachospermum moniliforme (epsilon)viridis",
        "(Bory) J.E. Duby",
    )
    .infra_species(
        "Batrachospermum",
        "moniliforme",
        Rank::InfraspecificName,
        "viridis",
    )
    .bas_authors(None, &["Bory"])
    .comb_authors(None, &["J.E.Duby"])
    .nothing_else();
    // after a rank marker it is a mere label
    assert_name_auth("Epithemia gibba var. .(gamma)parallela", "Grunow")
        .infra_species("Epithemia", "gibba", Rank::Variety, "parallela")
        .comb_authors(None, &["Grunow"])
        .nothing_else();
}

#[test]
fn a_lowercase_cultivar_and_an_abbreviated_cultivar_group() {
    // #92: "cv" became the infraspecific epithet, "Queen Gp" a basionym author
    assert_name_auth("Vanilla planifolia cv. tahiti", "Costantin & Bois, 1916")
        .cultivar_sp("Vanilla", "planifolia", "Tahiti")
        .comb_authors(Some("1916"), &["Costantin", "Bois"])
        .nothing_else();
    assert_name("Lactuca sativa (Capitata Gp)")
        .cultivar_sp_rank("Lactuca", "sativa", Rank::CultivarGroup, "Capitata")
        .nothing_else();
}

#[test]
fn an_unquoted_cultivar_epithet() {
    // #118: "cv" became the infraspecific epithet, the cultivar epithet its author
    assert_name("Abies alba cv. Orfei")
        .cultivar_sp("Abies", "alba", "Orfei")
        .nothing_else();
    assert_name("Abies alba, cv. Orfei")
        .cultivar_sp("Abies", "alba", "Orfei")
        .nothing_else();
    assert_name("Origanum laevigatum cv Aurea")
        .cultivar_sp("Origanum", "laevigatum", "Aurea")
        .nothing_else();
    // it may run over several words
    assert_name("Triticum dicoccum cv. Large White Emmer")
        .cultivar_sp("Triticum", "dicoccum", "Large White Emmer")
        .nothing_else();
    assert_name("Saccharum officinarum cultivar CP 96-1252")
        .cultivar_sp("Saccharum", "officinarum", "CP 96-1252")
        .nothing_else();
    // the author's first initial ends it
    assert_name("Bambusa textilis cv. Maculata L. C. Chia")
        .cultivar_sp("Bambusa", "textilis", "Maculata")
        .comb_authors(None, &["L.C.Chia"])
        .nothing_else();
    assert_name("Bambusa multiplex cv. Golden Goddess L.C.Chia & C.Y.Sia")
        .cultivar_sp("Bambusa", "multiplex", "Golden Goddess")
        .comb_authors(None, &["L.C.Chia", "C.Y.Sia"])
        .nothing_else();
    // or a bracketed basionym author
    assert_name("Weigela praecox cv. Floreal (Lemoine) L.H.Bailey")
        .cultivar_sp("Weigela", "praecox", "Floreal")
        .bas_authors(None, &["Lemoine"])
        .comb_authors(None, &["L.H.Bailey"])
        .nothing_else();
    // and Linnaeus and de Candolle, abbreviated without initials
    assert_name("Abies alba cv. Orfei L.")
        .cultivar_sp("Abies", "alba", "Orfei")
        .comb_authors(None, &["L."])
        .nothing_else();
    assert_name("Abies alba cv. Orfei DC.")
        .cultivar_sp("Abies", "alba", "Orfei")
        .comb_authors(None, &["DC."])
        .nothing_else();
    assert_name("Abies alba cv. Large Orfei L. ex DC.")
        .cultivar_sp("Abies", "alba", "Large Orfei")
        .comb_authors(None, &["DC."])
        .comb_ex_authors(&["L."])
        .nothing_else();
}

/// #93: a stirps with a capitalised epithet, as MycoBank has Bidaud et al.'s Cortinarius atlas,
/// is an unranked infrageneric name; the model has no stirps rank.
#[test]
fn a_stirps_with_a_capitalised_epithet_is_an_unranked_infrageneric_name() {
    assert_name("Cortinarius stirps Balteatus (Bidaud, Moënne-Loccoz & Reumaux) Bidaud, Moënne-Loccoz & Reumaux")
        .infrageneric_at("Cortinarius", Rank::InfragenericName, "Balteatus")
        .bas_authors(None, &["Bidaud", "Moënne-Loccoz", "Reumaux"])
        .comb_authors(None, &["Bidaud", "Moënne-Loccoz", "Reumaux"])
        .nothing_else();
    // ChecklistBank passes the rank stirps as PROLES; the marker wins
    assert_name_hinted(
        "Cortinarius stirps Caesiostraminei",
        None,
        Some(Rank::Proles),
        Some(NomCode::Botanical),
    )
    .infrageneric_at("Cortinarius", Rank::InfragenericName, "Caesiostraminei")
    .code(NomCode::Botanical)
    .nothing_else();
    // the species stirps and its author
    assert_name("Astraea stirps Laws, 1932")
        .species("Astraea", "stirps")
        .comb_authors(Some("1932"), &["Laws"])
        .nothing_else();
}

#[test]
fn ser_is_a_serovar_in_salmonella_and_under_the_bacterial_code() {
    // "ser." abbreviates the serovar of Salmonella, by far the largest genus of serovars (Brenner
    // et al. 2000, Salmonella nomenclature), not the botanical series
    assert_name("Salmonella enterica ser. Typhimurium")
        .infra_species("Salmonella", "enterica", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Salmonella enterica subsp. enterica ser. Typhimurium")
        .infra_species("Salmonella", "enterica", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .warning(&["Removed: subsp. enterica", "name was quadrinomial"])
        .nothing_else();
    // a serovar of the genus, as the short form "Salmonella Typhimurium" means
    assert_name("Salmonella ser. Typhimurium")
        .infra_under_genus("Salmonella", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Salmonella serovar Typhimurium")
        .infra_under_genus("Salmonella", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .nothing_else();
    // under a bacterial code hint in any genus
    assert_name_code("Leptospira interrogans ser. Pomona", NomCode::Bacterial)
        .infra_species("Leptospira", "interrogans", Rank::Serovar, "Pomona")
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name_code("Salmonella ser. Typhimurium", NomCode::Bacterial)
        .infra_under_genus("Salmonella", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .nothing_else();
    // a series elsewhere
    assert_name("Carex ser. Acutae")
        .infrageneric_at("Carex", Rank::SeriesBotany, "Acutae")
        .code(NomCode::Botanical)
        .nothing_else();
}

#[test]
fn a_misspelt_rank_marker_is_the_marker_it_is_one_letter_off() {
    // #115: "va." (Index Nominum Algarum) became the epithet and the epithet an author, or was lost
    // with the authorship given separately
    assert_name("Aulacodiscus margaritaceus va. distincta J. Rattray")
        .infra_species("Aulacodiscus", "margaritaceus", Rank::Variety, "distincta")
        .comb_authors(None, &["J.Rattray"])
        .nothing_else();
    assert_name_auth("Aulacodiscus spectabilis va. depressa", "J. Rattray")
        .infra_species("Aulacodiscus", "spectabilis", Rank::Variety, "depressa")
        .comb_authors(None, &["J.Rattray"])
        .nothing_else();
    assert_name("Campanula balcanica subfo. umbrosa Hruby")
        .infra_species("Campanula", "balcanica", Rank::Subform, "umbrosa")
        .comb_authors(None, &["Hruby"])
        .nothing_else();
    assert_name("Unio kungurensis varr. chlebnikowi")
        .infra_species("Unio", "kungurensis", Rank::Variety, "chlebnikowi")
        .nothing_else();
    assert_name("Hieracium incisum subs. sprecheri Zahn")
        .infra_species("Hieracium", "incisum", Rank::Subspecies, "sprecheri")
        .comb_authors(None, &["Zahn"])
        .nothing_else();
    // without its dot a word may be an epithet
    assert_name("Zacla va")
        .species("Zacla", "va")
        .nothing_else();
}

#[test]
fn a_cultivar_marker_without_its_epithet_is_an_indetermined_cultivar() {
    // #118: `cv` or `cultivar` became the epithet, or an author
    assert_name("Acacia latifolia cv.")
        .indet("Acacia", "latifolia", Rank::Cultivar)
        .code(NomCode::Cultivars)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_informal("Hibiscus cv.")
        .taxon("Hibiscus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Cultivar)
        .no_phrase()
        .code(NomCode::Cultivars)
        .nothing_else();
    // `hybrid` is the epithet, as in "Rosa hybrid 'Peace'", unless there is one
    assert_name("Rosa hybrid cultivar")
        .indet("Rosa", "hybrid", Rank::Cultivar)
        .code(NomCode::Cultivars)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Aspidistra mushaensis hybrid cultivar")
        .indet("Aspidistra", "mushaensis", Rank::Cultivar)
        .code(NomCode::Cultivars)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
}

#[test]
fn a_lower_case_cultivar_epithet_of_several_words() {
    // #118: only the last word was the epithet, of the rank "cv"
    assert_name("Vanilla planifolia cv. oreja de burro")
        .cultivar_sp("Vanilla", "planifolia", "Oreja de Burro")
        .nothing_else();
    assert_name("Phyllostachys viridis cv robert young McClure")
        .cultivar_sp("Phyllostachys", "viridis", "Robert Young")
        .comb_authors(None, &["McClure"])
        .nothing_else();
    assert_name("Bambusa blumeana cv wei-fang lin (W.C. Lin) Chia")
        .cultivar_sp("Bambusa", "blumeana", "Wei-fang Lin")
        .bas_authors(None, &["W.C.Lin"])
        .comb_authors(None, &["Chia"])
        .nothing_else();
    // an author's particle stays with the author
    assert_name("Abies alba cv. alba de Vries")
        .cultivar_sp("Abies", "alba", "Alba")
        .comb_authors(None, &["de Vries"])
        .nothing_else();
    // a quoted epithet before a bracketed author
    assert_name("Cyathea cooperi cv. 'Highland Lace' (Hook. ex F.Muell.) Domin")
        .cultivar_sp("Cyathea", "cooperi", "Highland Lace")
        .bas_authors(None, &["F.Muell."])
        .bas_ex_authors(None, &["Hook."])
        .comb_authors(None, &["Domin"])
        .nothing_else();
}

#[test]
fn misspelt_cultivar_markers() {
    // #118: the plural, a doubled dot or no space after the marker
    assert_name("Malva verticillata cvs. Ikva")
        .cultivar_sp("Malva", "verticillata", "Ikva")
        .nothing_else();
    assert_name("Cyperus esculentus cv. s. Faraon-FKO")
        .cultivar_sp("Cyperus", "esculentus", "Faraon-FKO")
        .nothing_else();
    assert_name("Cotoneaster horizontales cv. . Hodginsii")
        .cultivar_sp("Cotoneaster", "horizontales", "Hodginsii")
        .nothing_else();
    assert_name("Arachis hypogaea cv.Tigrovyi")
        .cultivar_sp("Arachis", "hypogaea", "Tigrovyi")
        .nothing_else();
    // a Cultivar Group in lower case
    assert_name("Oryza sativa (japonica cultivar-group)")
        .cultivar_sp_rank("Oryza", "sativa", Rank::CultivarGroup, "Japonica")
        .nothing_else();
    assert_name("Oryza sativa tropical japonica cultivar-group")
        .cultivar_sp_rank("Oryza", "sativa", Rank::CultivarGroup, "Tropical Japonica")
        .nothing_else();
    assert_name("Cucumis sativus cv.-gr. pickling cucumber")
        .cultivar_sp_rank(
            "Cucumis",
            "sativus",
            Rank::CultivarGroup,
            "Pickling Cucumber",
        )
        .nothing_else();
}

#[test]
fn subp_is_a_misspelt_subspecies_marker() {
    // #215: the subspecies was left unparsed
    assert_name("Youngia japonica (L.) DC. subp. japonica")
        .infra_species("Youngia", "japonica", Rank::Subspecies, "japonica")
        .specific_bas_authors(None, &["L."])
        .specific_authors(None, &["DC."])
        .autonym()
        .nothing_else();
    assert_name("Carex canescens subp. disjuncta")
        .infra_species("Carex", "canescens", Rank::Subspecies, "disjuncta")
        .nothing_else();
}

/// A rank written out, or with the marker the formatter writes, became an epithet and the epithet
/// an author.
#[test]
fn ranks_written_out() {
    for (name, rank) in [
        ("Homo sapiens subspecies neanderthalensis", Rank::Subspecies),
        ("Homo sapiens varietas neanderthalensis", Rank::Variety),
        (
            "Homo sapiens supervar. neanderthalensis",
            Rank::Supervariety,
        ),
        ("Homo sapiens superf. neanderthalensis", Rank::Superform),
    ] {
        assert_name(name)
            .infra_species("Homo", "sapiens", rank, "neanderthalensis")
            .nothing_else();
    }
    assert_name("Rubus alpinus L. subspecies montanus Mill.")
        .infra_species("Rubus", "alpinus", Rank::Subspecies, "montanus")
        .comb_authors(None, &["Mill."])
        .specific_authors(None, &["L."])
        .nothing_else();
    assert_name("Vibrio alginolyticus chemovar iophagus")
        .infra_species("Vibrio", "alginolyticus", Rank::Chemovar, "iophagus")
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Drosophila subgenus Sophophora")
        .infrageneric_at("Drosophila", Rank::Subgenus, "Sophophora")
        .nothing_else();
    assert_name("Rosa L. subgenus Caninae DC.")
        .infrageneric_at("Rosa", Rank::Subgenus, "Caninae")
        .comb_authors(None, &["DC."])
        .generic_authors(None, &["L."])
        .nothing_else();
    for (name, rank) in [
        ("Rosa section Caninae Lindl.", Rank::SectionBotany),
        ("Rosa sectio Caninae Lindl.", Rank::SectionBotany),
        ("Rosa subsection Caninae Lindl.", Rank::SubsectionBotany),
        ("Rosa series Caninae Lindl.", Rank::SeriesBotany),
        ("Rosa superser. Caninae Lindl.", Rank::SuperseriesBotany),
    ] {
        assert_name(name)
            .infrageneric_at("Rosa", rank, "Caninae")
            .comb_authors(None, &["Lindl."])
            .code(NomCode::Botanical)
            .nothing_else();
    }
    // an epithet before an author with a year
    assert_name("Pheidole series Wilson, 2003")
        .species("Pheidole", "series")
        .comb_authors(Some("2003"), &["Wilson"])
        .nothing_else();
}

/// The hybrid ranks of ICN Art. H.3.1 and H.12.2.
#[test]
fn nothotaxon_ranks() {
    assert_name("Ptilostemon nsect. Platon Greuter")
        .infrageneric_at("Ptilostemon", Rank::SectionBotany, "Platon")
        .comb_authors(None, &["Greuter"])
        .notho(&[NamePart::Infrageneric])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("Mentha nothosp. smithiana R.A.Graham")
        .species("Mentha", "smithiana")
        .comb_authors(None, &["R.A.Graham"])
        .notho(&[NamePart::Specific])
        .code(NomCode::Botanical)
        .nothing_else();
    // published as a nothomorph, treated as a variety; it was a zoological morph
    for marker in ["nothomorph.", "nm."] {
        assert_name(&format!("Mentha ×piperita {marker} citrata (Ehrh.) Boivin"))
            .infra_species("Mentha", "piperita", Rank::Variety, "citrata")
            .bas_authors(None, &["Ehrh."])
            .comb_authors(None, &["Boivin"])
            .notho(&[NamePart::Specific, NamePart::Infraspecific])
            .code(NomCode::Botanical)
            .nothing_else();
    }
}

#[test]
fn klepton_before_the_epithet() {
    for name in [
        "Pelophylax kl. esculentus (Linnaeus, 1758)",
        "Pelophylax klepton esculentus (Linnaeus, 1758)",
    ] {
        assert_name(name)
            .species("Pelophylax", "esculentus")
            .bas_authors(Some("1758"), &["Linnaeus"])
            .code(NomCode::Zoological)
            .nothing_else();
    }
}

/// The agamospecies and microspecies of apomictic plants are species, and a warning tells the marker.
/// It was a species missing its epithet, or the epithet itself.
#[test]
fn agamospecies_and_microspecies() {
    for (marker, warning) in [
        ("agamosp.", warnings::AGAMO_MARKER),
        ("agamospecies", warnings::AGAMO_MARKER),
        ("microsp.", warnings::MICROSPECIES_MARKER),
        ("microspecies", warnings::MICROSPECIES_MARKER),
    ] {
        assert_name(&format!("Taraxacum {marker} alatum H.Lindb."))
            .species("Taraxacum", "alatum")
            .comb_authors(None, &["H.Lindb."])
            .warning(&[warning])
            .nothing_else();
        // within a species, a trinomial of unknown rank
        assert_name(&format!(
            "Rubus fruticosus {marker} chloocladus W.C.R.Watson"
        ))
        .infra_species(
            "Rubus",
            "fruticosus",
            Rank::InfraspecificName,
            "chloocladus",
        )
        .comb_authors(None, &["W.C.R.Watson"])
        .warning(&[warning])
        .nothing_else();
    }
    // a new one
    for (marker, warning) in [
        ("agamosp.", warnings::AGAMO_MARKER),
        ("microsp.", warnings::MICROSPECIES_MARKER),
    ] {
        assert_name(&format!("Taraxacum alatum {marker} nov."))
            .species("Taraxacum", "alatum")
            .nom_note("sp. nov.")
            .warning(&[warning])
            .nothing_else();
    }
    assert_name("Taraxacum sect. Ruderalia agamosp. alatum")
        .species_ig("Taraxacum", "Ruderalia", "alatum")
        .warning(&[warnings::AGAMO_MARKER])
        .nothing_else();
    // undetermined, like `sp.`
    assert_informal("Rubus agamosp. A")
        .taxon("Rubus")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. A")
        .warning(&[warnings::AGAMO_MARKER])
        .nothing_else();
    // `microspora` abbreviated, no marker
    assert_name("Athelia microsp. Karst.")
        .species("Athelia", "microsp")
        .comb_authors(None, &["Karst."])
        .nothing_else();
}

/// An apomictic taxon below the species has the rank of the plain marker, and the same warning. Most
/// spellings were unknown: `agamof.` became the epithet, `agamosubsp.` was left unparsed.
#[test]
fn apomictic_infraspecific_markers() {
    for (marker, rank) in [
        ("agamossp.", Rank::Subspecies),
        ("agamosubsp.", Rank::Subspecies),
        ("agamosubspecies", Rank::Subspecies),
        ("agamovar.", Rank::Variety),
        ("agamovarietas", Rank::Variety),
        ("agamosubvar.", Rank::Subvariety),
        ("agamof.", Rank::Form),
        ("agamoforma", Rank::Form),
    ] {
        assert_name(&format!(
            "Rubus fruticosus L. {marker} graecensis (W.Maurer) Weber"
        ))
        .infra_species("Rubus", "fruticosus", rank, "graecensis")
        .specific_authors(None, &["L."])
        .bas_authors(None, &["W.Maurer"])
        .comb_authors(None, &["Weber"])
        .warning(&[warnings::AGAMO_MARKER])
        .nothing_else();
    }
    // two levels
    assert_name("Rubus fruticosus agamossp. discolor agamovar. graecensis")
        .infra_species("Rubus", "fruticosus", Rank::Variety, "graecensis")
        .warning(&[
            warnings::AGAMO_MARKER,
            "Removed: subsp. discolor",
            warnings::QUADRINOMIAL,
        ])
        .nothing_else();
    // an epithet and a genus that open alike
    assert_name("Agamopus agamovarius Smith")
        .species("Agamopus", "agamovarius")
        .comb_authors(None, &["Smith"])
        .nothing_else();
}

/// The races of a plant pathogen are told by the host cultivars they infect and carry a number, which
/// was lost: "race" was left unparsed, or became an epithet.
#[test]
fn physiological_races() {
    for (name, rank, epithet, code, phrase) in [
        (
            "Puccinia graminis f. sp. tritici race 5",
            Rank::FormaSpecialis,
            "tritici",
            NomCode::Botanical,
            "race 5",
        ),
        (
            "Puccinia graminis f. sp. tritici race TTKSK (Ug99)",
            Rank::FormaSpecialis,
            "tritici",
            NomCode::Botanical,
            "race TTKSK (Ug99)",
        ),
        (
            "Puccinia graminis f. sp. tritici strain 5",
            Rank::FormaSpecialis,
            "tritici",
            NomCode::Botanical,
            "strain 5",
        ),
        (
            "Puccinia graminis f. sp. tritici (race 15B-1)",
            Rank::FormaSpecialis,
            "tritici",
            NomCode::Botanical,
            "race 15B-1",
        ),
        (
            "Puccinia graminis pv. tomato race 1",
            Rank::Pathovar,
            "tomato",
            NomCode::Bacterial,
            "race 1",
        ),
        (
            "Puccinia graminis f. sp. cubense tropical race 4",
            Rank::FormaSpecialis,
            "cubense",
            NomCode::Botanical,
            "tropical race 4",
        ),
    ] {
        assert_name(name)
            .infra_species("Puccinia", "graminis", rank, epithet)
            .code(code)
            .type_(NameType::Informal)
            .phrase(phrase)
            .nothing_else();
    }
    assert_name("Puccinia graminis f. sp. tritici Erikss. & Henning race 5")
        .infra_species("Puccinia", "graminis", Rank::FormaSpecialis, "tritici")
        .comb_authors(None, &["Erikss.", "Henning"])
        .code(NomCode::Botanical)
        .type_(NameType::Informal)
        .phrase("race 5")
        .nothing_else();
    assert_name("Bremia lactucae race 5")
        .species("Bremia", "lactucae")
        .type_(NameType::Informal)
        .phrase("race 5")
        .nothing_else();
}

/// `Var.` and `SUBSP.` were taken for authors.
#[test]
fn capitalised_ranks() {
    assert_name("Eburodacrys mexicana Var. interrupta")
        .infra_species("Eburodacrys", "mexicana", Rank::Variety, "interrupta")
        .nothing_else();
    assert_name("Quercus robur L. Var. fastigiata Lam.")
        .infra_species("Quercus", "robur", Rank::Variety, "fastigiata")
        .comb_authors(None, &["Lam."])
        .specific_authors(None, &["L."])
        .nothing_else();
    assert_name("Rosa Sect. Caninae Lindl.")
        .infrageneric_at("Rosa", Rank::SectionBotany, "Caninae")
        .comb_authors(None, &["Lindl."])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_name("QUERCUS ROBUR SUBSP. ROBUR")
        .infra_species("Quercus", "robur", Rank::Subspecies, "robur")
        .autonym()
        .nothing_else();
    assert_name("CAREX CF. FLAVA")
        .species("Carex", "flava")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
    // Seringe is an author, as is anyone followed by a year
    assert_name("Rosa Ser.")
        .monomial("Rosa")
        .comb_authors(None, &["Ser."])
        .nothing_else();
    assert_name("Aus bus Forma, 1900")
        .species("Aus", "bus")
        .comb_authors(Some("1900"), &["Forma"])
        .nothing_else();
}

/// In a name all in capitals an author became the last epithet.
#[test]
fn shouted_authors() {
    assert_name("FELIS CATUS LINNAEUS, 1758")
        .species("Felis", "catus")
        .comb_authors(Some("1758"), &["Linnaeus"])
        .nothing_else();
    assert_name("FELIS CATUS SMITH & JONES, 1900")
        .species("Felis", "catus")
        .comb_authors(Some("1900"), &["Smith", "Jones"])
        .nothing_else();
    assert_name("PARUS MAJOR NEWTONI PRAZAK, 1894")
        .infra_species("Parus", "major", Rank::InfraspecificName, "newtoni")
        .comb_authors(Some("1894"), &["Prazak"])
        .nothing_else();
    assert_name("FELIDAE FISCHER, 1817")
        .monomial("Felidae")
        .comb_authors(Some("1817"), &["Fischer"])
        .nothing_else();
    assert_name("CHIONE ELEVATA VULGARIS")
        .infra_species("Chione", "elevata", Rank::InfraspecificName, "vulgaris")
        .nothing_else();
}

/// Of two infrageneric ranks the second became the species epithet.
#[test]
fn the_lowest_infrageneric_rank_names_the_taxon() {
    assert_name("Carex subg. Vignea sect. Ovales Kunth")
        .infrageneric_at("Carex", Rank::SectionBotany, "Ovales")
        .comb_authors(None, &["Kunth"])
        .code(NomCode::Botanical)
        .warning(&["Removed: subg. Vignea"])
        .nothing_else();
    assert_name("Rosa (subg. Rosa) sect. Caninae DC.")
        .infrageneric_at("Rosa", Rank::SectionBotany, "Caninae")
        .comb_authors(None, &["DC."])
        .code(NomCode::Botanical)
        .warning(&["Removed: subg. Rosa"])
        .nothing_else();
    assert_name("Astragalus L. subg. Phaca (L.) Bunge sect. Cenantrum Koch")
        .infrageneric_at("Astragalus", Rank::SectionBotany, "Cenantrum")
        .comb_authors(None, &["Koch"])
        .generic_authors(None, &["L."])
        .code(NomCode::Botanical)
        .warning(&["Removed: subg. Phaca (L.) Bunge"])
        .nothing_else();
}

#[test]
fn aggregates_above_and_below_a_group() {
    for name in [
        "Drosophila melanogaster species subgroup",
        "Drosophila melanogaster subgroup",
        "Drosophila melanogaster subcomplex",
        "Drosophila melanogaster supercomplex",
    ] {
        assert_name(name)
            .binomial("Drosophila", None, "melanogaster", Rank::SpeciesAggregate)
            .nothing_else();
    }
}

/// With a space after the hybrid sign the name was an unparsable hybrid formula.
#[test]
fn a_cross_between_rank_and_epithet() {
    for name in [
        "Mentha × piperita var. × citrata",
        "Mentha ×piperita var. ×citrata",
    ] {
        assert_name(name)
            .infra_species("Mentha", "piperita", Rank::Variety, "citrata")
            .notho(&[NamePart::Specific, NamePart::Infraspecific])
            .code(NomCode::Botanical)
            .nothing_else();
    }
    // what the formatter writes for one without a marker reads back
    let n = nameparser::parse_name("Pyrocrataegus willei ×libidi L.L.Daniel", None, None, None)
        .expect("a name");
    let canonical = n.canonical_name().expect("a canonical name");
    assert_eq!(canonical, "Pyrocrataegus willei ×libidi L.L.Daniel");
    assert_name(&canonical)
        .infra_species("Pyrocrataegus", "willei", Rank::InfraspecificName, "libidi")
        .notho(&[NamePart::Infraspecific])
        .comb_authors(None, &["L.L.Daniel"])
        .code(NomCode::Botanical)
        .nothing_else();
    assert_unparsable("Abies alba var. nigra × Abies nigra", NameType::Formula);
}

/// The Greek letter of a variety after the author of the species: the epithet was left over, or it
/// was an author, "Smith dumetorum".
#[test]
fn a_greek_letter_after_the_species_author() {
    for name in [
        "Rosa canina Smith β dumetorum",
        "Rosa canina Smith β. dumetorum",
        "Rosa canina Smith, β dumetorum",
    ] {
        assert_name(name)
            .infra_species("Rosa", "canina", Rank::InfraspecificName, "dumetorum")
            .specific_authors(None, &["Smith"])
            .nothing_else();
    }
}

#[test]
fn family_group_names_with_a_short_stem() {
    // the family was taken for a genus and the tribe for its subdivision
    for (name, uninomial, rank) in [
        ("Apidae tribe Apini", "Apini", Rank::Tribe),
        ("Suidae trib. Suini", "Suini", Rank::Tribe),
        ("Poeae subtrib. Poinae", "Poinae", Rank::Subtribe),
        ("Boidae subfam. Boinae", "Boinae", Rank::Subfamily),
    ] {
        assert_name(name)
            .monomial_rank(uninomial, rank)
            .nothing_else();
    }
}

#[test]
fn family_group_ranks_written_out() {
    // in lower case the rank was the epithet of a missing genus, in capitals a genus
    for (name, uninomial, rank) in [
        ("tribe Poeae", "Poeae", Rank::Tribe),
        ("tribus Poeae", "Poeae", Rank::Tribe),
        ("Poaceae supertribe Poodae", "Poodae", Rank::Supertribe),
        ("Poaceae subfamilia Pooideae", "Pooideae", Rank::Subfamily),
        ("Poaceae subtribus Poinae", "Poinae", Rank::Subtribe),
        ("family Palmae", "Palmae", Rank::Family),
    ] {
        assert_name(name)
            .monomial_rank(uninomial, rank)
            .nothing_else();
    }
    assert_name("Family Carabidae Latreille, 1802")
        .monomial_rank("Carabidae", Rank::Family)
        .comb_authors(Some("1802"), &["Latreille"])
        .nothing_else();
    assert_name("superfamily Apoidea Latreille")
        .monomial_rank("Apoidea", Rank::Superfamily)
        .comb_authors(None, &["Latreille"])
        .nothing_else();
}
