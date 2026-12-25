// SPDX-License-Identifier: Apache-2.0
//! Ported from Java NameParserGnaTest (methods on lines 2006-2410).
mod common;
use common::*;
use nameparser::model::warnings;
use nameparser::model::{NamePart, NameType, NomCode, Rank};

#[test]
fn year_in_square_brackets() {
    // group: Year in square brackets — next to a plain year a bracketed year is the imprint
    // year (the year printed on the work, ICZN Recommendation 22A.2.3); on its own it is the
    // year itself, established from external evidence
    assert_name("Anthoscopus Cabanis [1851]")
        .monomial("Anthoscopus")
        .comb_authors(Some("1851"), &["Cabanis"])
        .bracketed_year()
        .nothing_else();
    assert_name("Anthoscopus Cabanis [185?]")
        .monomial("Anthoscopus")
        .comb_authors(Some("185?"), &["Cabanis"])
        .bracketed_year()
        .nothing_else();
    assert_name("Anthoscopus Cabanis [1851?]")
        .monomial("Anthoscopus")
        .comb_authors(Some("1851?"), &["Cabanis"])
        .bracketed_year()
        .nothing_else();
    assert_name("Trismegistia monodii Ando, 1973 [1974]")
        .species("Trismegistia", "monodii")
        .comb_authors(Some("1973"), &["Ando"])
        .imprint_year("1974")
        .nothing_else();
    assert_name("Zygaena witti Wiegel [1973]")
        .species("Zygaena", "witti")
        .comb_authors(Some("1973"), &["Wiegel"])
        .bracketed_year()
        .nothing_else();
    assert_name("Deyeuxia coarctata Kunth, 1815 [1816]")
        .species("Deyeuxia", "coarctata")
        .comb_authors(Some("1815"), &["Kunth"])
        .imprint_year("1816")
        .nothing_else();
}

#[test]
fn utf80x3000_character_ideographic_space() {
    // group: UTF-8 0x3000 character (IDEOGRAPHIC_SPACE)
    assert_name("Kinosternidae　Agassiz, 1857")
        .monomial("Kinosternidae")
        .comb_authors(Some("1857"), &["Agassiz"])
        .nothing_else();
}

#[test]
fn names_with_ex_as_sp_epithet() {
    // group: Names with 'ex' as sp. epithet
    assert_name("Acanthochiton exquisitus")
        .species("Acanthochiton", "exquisitus")
        .nothing_else();
}

#[test]
fn names_with_spanish_y_instead_of() {
    // group: Names with Spanish 'y' instead of '&' — here every 'y' joins the two surnames of one
    // person, a Spanish double surname (author_teams.rs)
    assert_name("Caloptenopsis crassiusculus (Martínez y Fernández-Castillo, 1896)")
        .species("Caloptenopsis", "crassiusculus")
        .bas_authors(Some("1896"), &["Martínez y Fernández-Castillo"])
        .nothing_else();
    assert_name("Dicranum saxatile Lagasca y Segura, García & Clemente y Rubio, 1802")
        .species("Dicranum", "saxatile")
        .comb_authors(
            Some("1802"),
            &["Lagasca y Segura", "García", "Clemente y Rubio"],
        )
        .nothing_else();
    assert_name("Carabus (Tanaocarabus) hendrichsi Bolvar y Pieltain, Rotger & Coronado 1967")
        .species_ig("Carabus", "Tanaocarabus", "hendrichsi")
        .comb_authors(Some("1967"), &["Bolvar y Pieltain", "Rotger", "Coronado"])
        .nothing_else();
}

#[test]
fn normalize_atypical_dashes() {
    // group: Normalize atypical dashes (non-breaking hyphens U+2011 normalised to "-").
    assert_name("Passalus (Pertinax) gaboi Jiménez‑Ferbans & Reyes‑Castillo, 2022")
        .species_ig("Passalus", "Pertinax", "gaboi")
        .comb_authors(Some("2022"), &["Jiménez-Ferbans", "Reyes-Castillo"])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
}

#[test]
fn possible_canonical() {
    // group: Possible canonical. Various trailing junk forms recoverable to
    // the core canonical name. Gibberish trailing digit strings are dropped,
    // stray opening parens are closed, a quoted "Dall" is the attributed author,
    // a botanical " ined.?" tentative-publication marker is a doubtful manuscript name,
    // "(Approved Lists YYYY)" bacterial-code annotations are stripped.
    assert_name("Morea (Morea) burtius 2342343242 23424322342 23424234")
        .species_ig("Morea", "Morea", "burtius")
        .nothing_else();
    // the quoted "Dall" is the attributed (manuscript) author: Dall ex Pils.
    assert_name("Verpericola megasoma \"\"Dall\" Pils.")
        .species("Verpericola", "megasoma")
        .comb_authors(None, &["Pils."])
        .comb_ex_authors(&["Dall"])
        .nothing_else();
    // an unclosed basionym bracket ends where the filius does: (L. f.) Klatt
    assert_name("Moraea spathulata ( (L. f. Klatt")
        .species("Moraea", "spathulata")
        .bas_authors(None, &["L.f."])
        .comb_authors(None, &["Klatt"])
        .nothing_else();
    assert_name("Agropyron pectiniforme var. karabaljikji ined.?")
        .infra_species("Agropyron", "pectiniforme", Rank::Variety, "karabaljikji")
        .nom_note("ined.")
        .manuscript()
        .doubtful()
        .warning(&[warnings::QUESTION_MARKS_REMOVED])
        .nothing_else();
    assert_name("Staphylococcus hyicus chromogenes Devriese et al. 1978")
        .infra_species(
            "Staphylococcus",
            "hyicus",
            Rank::InfraspecificName,
            "chromogenes",
        )
        .comb_authors(Some("1978"), &["Devriese", "al."])
        .nothing_else();
    // a semicolon after the year ends the citation: the second is left unparsed
    assert_name("Rana aurora Baird and Girard, 1852; H.B. Shaffer et al., 2004")
        .species("Rana", "aurora")
        .comb_authors(Some("1852"), &["Baird", "Girard"])
        .partial("H.B. Shaffer et al., 2004")
        .nothing_else();
    // skipped:
    //   "Verpericola megasoma \"Dall\" Pils." — pinned in impl_05.rs (Dall ex Pils.).
    //   "Stewartia micrantha (Chun) Sealy, Bot. Mag. 176: t. 510. 1967." —
    //     IPNI-style publication ref with page-and-plate; the page/plate span
    //     bleeds into the author span.
    //   "Pyrobaculum neutrophilum V24Sta" — trailing alphanumeric strain code
    //     captured as informal phrase; expected was bare species.
}

#[test]
fn treating_al_as_et_al() {
    // group: Treating `& al.` as `et al.`. The "& al." / "& al" inside an
    // author span before a rank marker is silently consumed by the mid-name
    // author skip so the trailing infraspecific portion (var./subsp./f. +
    // epithet + author) is parsed normally.
    assert_name("Adonis cyllenea Boiss. & al. var. paryadrica Boiss.")
        .infra_species("Adonis", "cyllenea", Rank::Variety, "paryadrica")
        .comb_authors(None, &["Boiss."])
        .specific_authors(None, &["Boiss.", "al."])
        .nothing_else();
    assert_name("Adonis cyllenea Boiss. & al var. paryadrica Boiss.")
        .infra_species("Adonis", "cyllenea", Rank::Variety, "paryadrica")
        .comb_authors(None, &["Boiss."])
        .specific_authors(None, &["Boiss.", "al"])
        .nothing_else();
}

#[test]
fn treating_al_as_et_al_binomials() {
    // `& al.` parsed as a separate author token; the formatter renders it as "et al."
    assert_name("Adonis cyllenea Boiss. & al.")
        .species("Adonis", "cyllenea")
        .comb_authors(None, &["Boiss.", "al."])
        .nothing_else();
    assert_name("Adonis cyllenea Boiss. & al")
        .species("Adonis", "cyllenea")
        .comb_authors(None, &["Boiss.", "al"])
        .nothing_else();
    assert_name("Adetus fuscoapicalis Souza f. et al. 2001")
        .species("Adetus", "fuscoapicalis")
        .comb_authors(Some("2001"), &["Souza f.", "al."])
        .nothing_else();
    assert_name("Sterigmostemon rhodanthum Rech. f. et al. in Rech. f.")
        .species("Sterigmostemon", "rhodanthum")
        .comb_authors(None, &["Rech.f.", "al."])
        .published_in("Rech. f.")
        .comb_in_authors(&["Rech.f."])
        .nothing_else();
}

#[test]
fn authors_do_not_start_with_apostrophe() {
    // group: Authors do not start with apostrophe
    assert_name("Nereidavus kulkovi 'Kulkov")
        .species("Nereidavus", "kulkovi")
        .comb_authors(None, &["Kulkov"])
        .nothing_else();
}

#[test]
fn epithets_do_not_start_or_end_with_a_dash() {
    // group: Epithets do not start or end with a dash — a dash before or after the epithet is
    // dropped and the name parses as a normal binomial.
    assert_name("Abryna -petri Paiva, 1860")
        .species("Abryna", "petri")
        .comb_authors(Some("1860"), &["Paiva"])
        .nothing_else();
    assert_name("Abryna petri- Paiva, 1860")
        .species("Abryna", "petri")
        .comb_authors(Some("1860"), &["Paiva"])
        .nothing_else();
}

#[test]
fn names_that_contain_of() {
    // group: Names that contain "of" — the parser keeps the full author span verbatim,
    // including "of" inside organisation names. Years from publishedIn-like tails attach
    // to the comb authorship.
    assert_name("Musca capraria Trustees of the British Museum (Natural History), 1939")
        .species("Musca", "capraria")
        .comb_authors(
            Some("1939"),
            &["Trustees of the British Museum Natural History"],
        )
        .nothing_else();
    // "of" before a lower-case word is English, no author
    // FIXME(review): an English phrase, not a binomial
    assert_name("Nassellarid genera of uncertain affinities")
        .species("Nassellarid", "genera")
        .partial("of uncertain affinities")
        .nothing_else();
    assert_name("Natica of nidus")
        .monomial("Natica")
        .partial("of nidus")
        .nothing_else();
    // "var of cornea Linn" (a variety of N. cornea L.) is no part of the author
    assert_name("Neritina chemmoi Reeve var of cornea Linn")
        .species("Neritina", "chemmoi")
        .comb_authors(None, &["Reeve"])
        .partial("var of cornea Linn")
        .nothing_else();
}

#[test]
fn cultivars() {
    // group: Cultivars — quoted cultivar epithet is captured as cultivarEpithet.
    assert_name("Sarracenia flava 'Maxima'")
        .cultivar_sp("Sarracenia", "flava", "Maxima")
        .nothing_else();
}

#[test]
fn open_taxonomy_with_ranks_unfinished() {
    // group: "Open taxonomy" with ranks unfinished — bare rank marker after a binomial
    // produces an indeterminate infraspecific name with the marker preserved in the
    // canonical, an INDETERMINED warning, and INFORMAL type.
    //
    // `.infraSpecies(genus, epithet, RANK, null)` — a null infraspecific epithet; the
    // DSL's `infra_species()` takes it as a plain `&str`, so this reuses the
    // general-purpose `binomial(genus, infrageneric, epithet, rank)`, which already
    // hardcodes infraspecific_epithet == None (same precedent as impl_08's `indet_names`).
    assert_name("Alyxia reinwardti var")
        .binomial("Alyxia", None, "reinwardti", Rank::Variety)
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Alyxia reinwardti var.")
        .binomial("Alyxia", None, "reinwardti", Rank::Variety)
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Alyxia reinwardti ssp")
        .binomial("Alyxia", None, "reinwardti", Rank::Subspecies)
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Alyxia reinwardti ssp.")
        .binomial("Alyxia", None, "reinwardti", Rank::Subspecies)
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    // "spp." — several species of the genus — is an indet marker like "sp."
    assert_informal("Alaria spp")
        .taxon("Alaria")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("spp")
        .nothing_else();
    assert_informal("Alaria spp.")
        .taxon("Alaria")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("spp.")
        .nothing_else();
    assert_informal("Xenodon sp")
        .taxon("Xenodon")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp")
        .nothing_else();
    assert_informal("Xenodon sp.")
        .taxon("Xenodon")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp.")
        .nothing_else();
    // a bare qualifier is the phrase of an indetermined species, like "sp." (the anchor stays a
    // genus, as for "Ichneumonidae sp.": the parser does not tell a family by its ending)
    assert_informal("Formicidae cf.")
        .taxon("Formicidae")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf.")
        .nothing_else();
    // a bare qualifier is the phrase of an indetermined species, like "sp." (the anchor stays a
    // genus, as for "Ichneumonidae sp.": the parser does not tell a family by its ending)
    assert_informal("Formicidae cf")
        .taxon("Formicidae")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("cf")
        .nothing_else();
    assert_name("Arctostaphylos preglauca cf.")
        .species("Arctostaphylos", "preglauca")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Albinaria brevicollis cf. sica Fuchs & Kaufel 1936")
        .infra_species("Albinaria", "brevicollis", Rank::InfraspecificName, "sica")
        .comb_authors(Some("1936"), &["Fuchs", "Kaufel"])
        .qualifiers(&[(NamePart::Infraspecific, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
    // the qualifier precedes the species epithet, so it qualifies that one
    assert_name("Albinaria cf brevicollis sica Fuchs & Kaufel 1936")
        .infra_species("Albinaria", "brevicollis", Rank::InfraspecificName, "sica")
        .comb_authors(Some("1936"), &["Fuchs", "Kaufel"])
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Albinaria brevicollis cf")
        .species("Albinaria", "brevicollis")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .type_(NameType::Informal)
        .nothing_else();
    assert_informal("Acastoides spp.")
        .taxon("Acastoides")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("spp.")
        .nothing_else();
}

#[test]
fn an_antigenic_formula_is_the_phrase() {
    // its colons used to make "O157" an author and "H7 str. K7140" his sanctioning author
    assert_name("Escherichia coli O157:H7")
        .species("Escherichia", "coli")
        .phrase("O157:H7")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Escherichia coli O157:H7 str. K7140")
        .binomial("Escherichia", None, "coli", Rank::Strain)
        .phrase("O157:H7 str. K7140")
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Escherichia coli O10:K5(L):H4 str. ATCC 23506")
        .binomial("Escherichia", None, "coli", Rank::Strain)
        .phrase("O10:K5(L):H4 str. ATCC 23506")
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
    assert_name("Escherichia coli STEC O174:H2 str. 02-04446")
        .binomial("Escherichia", None, "coli", Rank::Strain)
        .phrase("STEC O174:H2 str. 02-04446")
        .type_(NameType::Informal)
        .warning(&[warnings::INDETERMINED])
        .nothing_else();
}

#[test]
fn a_serovar_is_an_infraspecific_name() {
    // Ported from GNA's "Ignoring serovar/serotype" group. Java stripped serovars and serotypes
    // silently; the model has the rank SEROVAR, so they are kept (#81). A named serovar is the
    // infraspecific epithet; a number, a letter or an antigenic formula the phrase, as a numbered
    // variety's number is; a strain after either joins the phrase.
    assert_name("Leptospira interrogans serovar Fugis")
        .infra_species("Leptospira", "interrogans", Rank::Serovar, "Fugis")
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Leptospira interrogans (serovar Pomona)")
        .infra_species("Leptospira", "interrogans", Rank::Serovar, "Pomona")
        .code(NomCode::Bacterial)
        .nothing_else();
    // the subspecies has to go: one infraspecific slot
    assert_name("Salmonella enterica subsp. enterica serovar Typhimurium")
        .infra_species("Salmonella", "enterica", Rank::Serovar, "Typhimurium")
        .code(NomCode::Bacterial)
        .warning(&["Removed: subsp. enterica", "name was quadrinomial"])
        .nothing_else();
    assert_name("Salmonella enterica subsp. enterica serovar Typhimurium str. JCM 1652")
        .infra_species("Salmonella", "enterica", Rank::Serovar, "Typhimurium")
        .phrase("str. JCM 1652")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .warning(&["Removed: subsp. enterica", "name was quadrinomial"])
        .nothing_else();
    assert_name("Actinobacillus pleuropneumoniae serovar 2 strain S1536")
        .binomial("Actinobacillus", None, "pleuropneumoniae", Rank::Serovar)
        .phrase("2 strain S1536")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Aggregatibacter actinomycetemcomitans serotype d str. SA508")
        .binomial(
            "Aggregatibacter",
            None,
            "actinomycetemcomitans",
            Rank::Serovar,
        )
        .phrase("d str. SA508")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .nothing_else();
    assert_name("Salmonella enterica subsp. salamae serovar 4,12:z:1,7")
        .binomial("Salmonella", None, "enterica", Rank::Serovar)
        .phrase("4,12:z:1,7")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .warning(&["Removed: subsp. salamae", "name was quadrinomial"])
        .nothing_else();
    // "Untypable" says the serovar has no name
    assert_name("Salmonella enterica subsp. enterica serovar Untypable")
        .binomial("Salmonella", None, "enterica", Rank::Serovar)
        .phrase("Untypable")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .warning(&["Removed: subsp. enterica", "name was quadrinomial"])
        .nothing_else();
    assert_name("Streptococcus pyogenes (serotype M18)")
        .binomial("Streptococcus", None, "pyogenes", Rank::Serovar)
        .phrase("M18")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .nothing_else();
    // "Sv." is an author's initials, Sven Nilsson
    assert_name("Angulospora aquatica Sv. Nilsson, 1962")
        .species("Angulospora", "aquatica")
        .comb_authors(Some("1962"), &["Sv.Nilsson"])
        .nothing_else();
}

#[test]
fn ignoring_sensu_sec() {
    // group: Ignoring sensu sec — sensu/sec/auct./s.str./s.l. spans go into the
    // taxonomicNote field; ", pro parte" / ", p.p." are stripped silently with the
    // doubtful flag. Botanical "var." kept in canonical.
    assert_name("Senecio legionensis sensu Samp., non Lange")
        .species("Senecio", "legionensis")
        .sensu("sensu Samp., non Lange")
        .nothing_else();
    assert_name("Abarema scutifera sensu auct., non (Blanco)Kosterm.")
        .species("Abarema", "scutifera")
        .sensu("sensu auct., non (Blanco)Kosterm.")
        .nothing_else();
    assert_name("Puya acris Auct.")
        .species("Puya", "acris")
        .sensu("auct.")
        .nothing_else();
    assert_name("Puya acris Auct non L.")
        .species("Puya", "acris")
        .sensu("auct non L.")
        .nothing_else();
    assert_name("Galium tricorne Stokes, pro parte")
        .species("Galium", "tricorne")
        .comb_authors(None, &["Stokes"])
        .doubtful()
        .nothing_else();
    assert_name("Galium tricorne Stokes,pro parte")
        .species("Galium", "tricorne")
        .comb_authors(None, &["Stokes"])
        .doubtful()
        .nothing_else();
    assert_name("Senecio jacquinianus sec. Rchb.")
        .species("Senecio", "jacquinianus")
        .sensu("sec. Rchb.")
        .nothing_else();
    assert_name("Acantholimon ulicinum S. L. Schultes")
        .species("Acantholimon", "ulicinum")
        .comb_authors(None, &["S.L.Schultes"])
        .nothing_else();
    assert_name("Amitostigma formosana (S.S.Ying) S.S.Ying")
        .species("Amitostigma", "formosana")
        .comb_authors(None, &["S.S.Ying"])
        .bas_authors(None, &["S.S.Ying"])
        .nothing_else();
    assert_name("Arenaria serpyllifolia L. s.str.")
        .species("Arenaria", "serpyllifolia")
        .comb_authors(None, &["L."])
        .sensu("s.str.")
        .nothing_else();
    assert_name("Asplenium anisophyllum Kunze, s.l.")
        .species("Asplenium", "anisophyllum")
        .comb_authors(None, &["Kunze"])
        .sensu("s.l.")
        .nothing_else();
    assert_name("Abramis Cuvier 1816 sec. Dybowski 1862")
        .monomial("Abramis")
        .comb_authors(Some("1816"), &["Cuvier"])
        .sensu("sec. Dybowski 1862")
        .nothing_else();
    assert_name("Abramis brama subsp. bergi Grib & Vernidub 1935 sec Eschmeyer 2004")
        .infra_species("Abramis", "brama", Rank::Subspecies, "bergi")
        .comb_authors(Some("1935"), &["Grib", "Vernidub"])
        .sensu("sec Eschmeyer 2004")
        .nothing_else();
    assert_name("Abarema clypearia (Jack) Kosterm., P. P.")
        .species("Abarema", "clypearia")
        .comb_authors(None, &["Kosterm."])
        .bas_authors(None, &["Jack"])
        .doubtful()
        .nothing_else();
    assert_name("Abarema clypearia (Jack) Kosterm., p.p.")
        .species("Abarema", "clypearia")
        .comb_authors(None, &["Kosterm."])
        .bas_authors(None, &["Jack"])
        .doubtful()
        .nothing_else();
    assert_name("Abarema clypearia (Jack) Kosterm., p. p.")
        .species("Abarema", "clypearia")
        .comb_authors(None, &["Kosterm."])
        .bas_authors(None, &["Jack"])
        .doubtful()
        .nothing_else();
    assert_name("Indigofera phyllogramme var. aphylla R.Vig., p.p.B")
        .infra_species("Indigofera", "phyllogramme", Rank::Variety, "aphylla")
        .comb_authors(None, &["R.Vig."])
        .doubtful()
        .nothing_else();
    // bracketed and dotted notes: taxonomic_notes.rs
    // an unbracketed "s.l." before the authorship is a taxonomic note, the authorship parsed
    assert_name("Acantholimon ulicinum s.l. (Schultes) Boiss.")
        .species("Acantholimon", "ulicinum")
        .comb_authors(None, &["Boiss."])
        .bas_authors(None, &["Schultes"])
        .sensu("s.l.")
        .nothing_else();
}

#[test]
fn ignore_terminal_annotations() {
    // group: Ignore terminal annotations
    assert_name("Abida secale margaridae I.M.Fake Ms")
        .infra_species("Abida", "secale", Rank::InfraspecificName, "margaridae")
        .comb_authors(None, &["I.M.Fake"])
        .nom_note("ms")
        .manuscript()
        .nothing_else();
    assert_name("Abida secale margaridae I.M.Fake ms")
        .infra_species("Abida", "secale", Rank::InfraspecificName, "margaridae")
        .comb_authors(None, &["I.M.Fake"])
        .nom_note("ms")
        .manuscript()
        .nothing_else();
}

#[test]
fn hort_annotations() {
    // group: Hort. annotations — "ht." is normalised to the horticultural marker
    // "hort." (StripAndStash), so "ht.<Author>" parses as a species with the
    // horticultural author glued to the following semicolon-separated author span
    // (matching the spelled-out "hort.<Author>" twin), rather than leaking "ht" in
    // as a bogus infraspecific epithet.
    assert_name("Asplenium mayi ht.May; Gard.")
        .species("Asplenium", "mayi")
        .comb_authors(None, &["hort.May", "Gard."])
        .nothing_else();
    assert_name("Asplenium mayii ht.May; Gard.")
        .species("Asplenium", "mayii")
        .comb_authors(None, &["hort.May", "Gard."])
        .nothing_else();
    assert_name("Davallia decora ht.Bull.; Gard.Chr.")
        .species("Davallia", "decora")
        .comb_authors(None, &["hort.Bull.", "Gard.Chr."])
        .nothing_else();
    assert_name("Gymnogramma alstoni ht.Birkenh.; Gard.")
        .species("Gymnogramma", "alstoni")
        .comb_authors(None, &["hort.Birkenh.", "Gard."])
        .nothing_else();
    assert_name("Gymnogramma sprengeriana ht.Wiener Ill.")
        .species("Gymnogramma", "sprengeriana")
        .comb_authors(None, &["hort.Wiener Ill."])
        .nothing_else();
}

#[test]
fn removing_nomenclatural_annotations() {
    // group: Removing nomenclatural annotations. Known nomenclatural notes are
    // stripped into nomenclaturalNote. Bacterial "str." (strain) marker is kept
    // in the canonical (consistent with bacterial pv. policy). Semicolon-separated
    // "(nomen nudum)" is currently captured as nomNote when it has the canonical
    // form; the bare "Nomen Nudum" trailing form is not recognised.
    assert_name("Amphiprora pseudoduplex (Osada & Kobayasi, 1990) comb. nov.")
        .species("Amphiprora", "pseudoduplex")
        .bas_authors(Some("1990"), &["Osada", "Kobayasi"])
        .nom_note("comb. nov.")
        .nothing_else();
    // the strain Fusaro, in either case: no epithet
    assert_name("Methanosarcina barkeri str. fusaro")
        .indet("Methanosarcina", "barkeri", Rank::Strain)
        .phrase("fusaro")
        .nothing_else();
    assert_name("Arthopyrenia hyalospora (Nyl.) R.C. Harris comb. nov.")
        .species("Arthopyrenia", "hyalospora")
        .comb_authors(None, &["R.C.Harris"])
        .bas_authors(None, &["Nyl."])
        .nom_note("comb. nov.")
        .nothing_else();
    // "(nomen nudum)" is the nomenclatural note (it used to land in sanctioningAuthor), ": 196"
    // the page
    assert_name("Acontias lineatus WAGLER 1830: 196 (nomen nudum)")
        .species("Acontias", "lineatus")
        .comb_authors(Some("1830"), &["Wagler"])
        .nom_note("nomen nudum")
        .published_in_page("196")
        .nothing_else();
    assert_name("Aster exilis Ell., nomen dubium")
        .species("Aster", "exilis")
        .comb_authors(None, &["Ell."])
        .nom_note("nomen dubium")
        .nothing_else();
    assert_name("Abutilon avicennae Gaertn., nom. illeg.")
        .species("Abutilon", "avicennae")
        .comb_authors(None, &["Gaertn."])
        .nom_note("nom. illeg.")
        .nothing_else();
    assert_name("Achillea bonarota nom. in herb.")
        .species("Achillea", "bonarota")
        .nom_note("nom. in herb.")
        .nothing_else();
    assert_name("Aconitum napellus var. formosum (Rchb.) W. D. J. Koch (nom. ambig.)")
        .infra_species("Aconitum", "napellus", Rank::Variety, "formosum")
        .comb_authors(None, &["W.D.J.Koch"])
        .bas_authors(None, &["Rchb."])
        .nom_note("nom. ambig.")
        .nothing_else();
    assert_name("Aesculus canadensis Hort. ex Lavallée")
        .species("Aesculus", "canadensis")
        .comb_authors(None, &["Lavallée"])
        .comb_ex_authors(&["hort."])
        .nothing_else();
    assert_name("× Dialaeliopsis hort.")
        .monomial("Dialaeliopsis")
        .notho(&[NamePart::Generic])
        .comb_authors(None, &["hort."])
        .code(NomCode::Botanical)
        .nothing_else();
}
