// SPDX-License-Identifier: Apache-2.0
//! Characters a name carries in from its source file or keyboard that are not part of it: a byte
//! order mark, invisible format characters, fullwidth ASCII forms, decomposed accents, a scanned
//! zero for an O.

mod common;
use common::*;
use nameparser::model::{warnings, NamePart, NomCode, Rank};

#[test]
fn a_byte_order_mark_is_ignored() {
    // the first cell of a UTF-8 file with a BOM
    assert_name("\u{feff}Abies alba Mill.")
        .species("Abies", "alba")
        .comb_authors(None, &["Mill."])
        .nothing_else();
}

#[test]
fn invisible_format_characters_are_ignored() {
    // zero-width spaces and joiners (the soft hyphen has a test of its own)
    assert_name("Abies\u{200b} alba\u{200d} Mill.\u{2060}")
        .species("Abies", "alba")
        .comb_authors(None, &["Mill."])
        .nothing_else();
}

/// A soft hyphen marks where a word may break: it splits nothing, and between a lower-case and a
/// capital letter it is the hyphen of a double name.
#[test]
fn a_soft_hyphen_splits_no_word() {
    assert_name("Oedogonium platygynum var. novae\u{ad}zelandiae Hirn")
        .infra_species("Oedogonium", "platygynum", Rank::Variety, "novaezelandiae")
        .comb_authors(None, &["Hirn"])
        .nothing_else();
    assert_name("Basilia speiseri (Miranda\u{ad}Ribeiro) Miranda-Ribeiro")
        .species("Basilia", "speiseri")
        .comb_authors(None, &["Miranda-Ribeiro"])
        .bas_authors(None, &["Miranda-Ribeiro"])
        .nothing_else();
}

#[test]
fn fullwidth_forms_are_their_ascii_counterparts() {
    // East Asian keyboards type fullwidth letters and punctuation; the homoglyph table alone read
    // the fullwidth `ｌ` as the digit `1` ("Mi11.")
    assert_name("Abies alba Ｍｉｌｌ．")
        .species("Abies", "alba")
        .comb_authors(None, &["Mill."])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
    assert_name_auth("Prosthodendrium luzonicum", "（Tubangui，1928）")
        .species("Prosthodendrium", "luzonicum")
        .bas_authors(Some("1928"), &["Tubangui"])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
}

#[test]
fn decomposed_accents_are_composed() {
    // NFD input, each accent a combining mark after its letter: Java split the word at each mark
    assert_name("Crisia romanica Za\u{301}gors\u{30c}ek & Szabo\u{301} 2008")
        .species("Crisia", "romanica")
        .comb_authors(Some("2008"), &["Zágoršek", "Szabó"])
        .nothing_else();
}

#[test]
fn a_zero_opening_a_word_is_a_scanned_capital_o() {
    assert_name("Phyllodoce mucosa 0ersted, 1843")
        .species("Phyllodoce", "mucosa")
        .comb_authors(Some("1843"), &["Oersted"])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
    assert_name("Attelabus 0l.")
        .monomial("Attelabus")
        .comb_authors(None, &["Ol."])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
    // a code with more digits is no word
    assert_informal("Shewanella sp. 0m-11")
        .taxon("Shewanella")
        .taxon_rank(nameparser::model::Rank::Genus)
        .rank(nameparser::model::Rank::Species)
        .phrase("sp. 0m-11")
        .nothing_else();
}

#[test]
fn a_replacement_character_inside_a_word_is_a_missing_letter() {
    // a broken encoding leaves U+FFFD for the letter; it no longer splits the word
    assert_name("Fusinus eucos\u{FFFD}nius")
        .species("Fusinus", "eucosnius")
        .doubtful()
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    // in an author it is kept: "Guene" is no author (#104)
    assert_name("Macrotes cordovaria Guen\u{FFFD}e 1857")
        .species("Macrotes", "cordovaria")
        .comb_authors(Some("1857"), &["Guen\u{FFFD}e"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
}

#[test]
fn a_cyrillic_o_is_a_letter_o_not_a_zero() {
    // the homoglyph table lists it on the row of the digit 0
    assert_name("Anabarhynchus longepil\u{03BF}sus Lyneborg, 1992")
        .species("Anabarhynchus", "longepilosus")
        .comb_authors(Some("1992"), &["Lyneborg"])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
}

/// A word written wholly in Cyrillic or Greek is no look-alike of a Latin one and is kept; the
/// cultivar epithet of a buffalo breed (FAO DAD-IS) became `Aɜep6aйджaHcĸий (ĸaBĸaɜcĸий) 6yйBoл`
/// (#257). Look-alikes slipped into a Latin name are still replaced.
#[test]
fn a_word_in_another_script_keeps_its_letters() {
    assert_name("Bubalus bubalis 'Азербайджанский (кавказский) буйвол'")
        .cultivar_sp("Bubalus", "bubalis", "Азербайджанский (кавказский) буйвол")
        .nothing_else();
    // made of look-alikes only, alone or beside a Cyrillic word
    assert_name("Bos taurus 'Москва'")
        .cultivar_sp("Bos", "taurus", "Москва")
        .nothing_else();
    assert_name("Bos taurus 'ВВС Москва'")
        .cultivar_sp("Bos", "taurus", "ВВС Москва")
        .nothing_else();
    assert_name("Abies alba Иванов")
        .species("Abies", "alba")
        .comb_authors(None, &["Иванов"])
        .nothing_else();

    // the Cyrillic С and З of a Latin code, and a Cyrillic а in a Latin word
    let n = nameparser::parse_name(
        "Gallus gallus domesticus 'LINE СЗ – 80 B'",
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(n.cultivar_epithet.as_deref(), Some("LINE C3 - 80 B"));
    assert!(n.warnings.iter().any(|w| w == warnings::HOMOGLYHPS));
    assert_name("Aus \u{0430}bus L.")
        .species("Aus", "abus")
        .comb_authors(None, &["L."])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
}

/// The Turkish dotless ı is a letter of its own in a surname (`Altıner`, `Yıldırım`), not a
/// look-alike of `i`; in the genus or an epithet it still is one (ChecklistBank dataset 1157).
#[test]
fn a_turkish_dotless_i_stays_in_a_surname() {
    assert_authorship("Altıner, 1988", &["Altıner"])
        .comb_authors(Some("1988"), &["Altıner"])
        .nothing_else();
    assert_name("Pseudovidalinidae Altıner, 1988")
        .monomial("Pseudovidalinidae")
        .comb_authors(Some("1988"), &["Altıner"])
        .nothing_else();
    assert_name("Abies alba Yıldırım & Kılıç")
        .species("Abies", "alba")
        .comb_authors(None, &["Yıldırım", "Kılıç"])
        .nothing_else();
    assert_name("Abies alıba Mill.")
        .species("Abies", "aliba")
        .comb_authors(None, &["Mill."])
        .warning(&[warnings::HOMOGLYHPS])
        .nothing_else();
}

#[test]
fn a_letter_lost_to_a_broken_encoding_stays_in_the_author() {
    // #104: the "?" or U+FFFD stands for a letter; glued, it made up an author "Srensen"
    assert_name("Anelasmocephalus lycosinus (S?rensen, 1873)")
        .species("Anelasmocephalus", "lycosinus")
        .bas_authors(Some("1873"), &["S?rensen"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    assert_name("Adaina microdactyla (H\u{FFFD}bner, 1813)")
        .species("Adaina", "microdactyla")
        .bas_authors(Some("1813"), &["H\u{FFFD}bner"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    assert_name_auth("Absconditella fossarum", "V?zda & Pišút, 1985")
        .species("Absconditella", "fossarum")
        .comb_authors(Some("1985"), &["V?zda", "Pišút"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    // a lost apostrophe is put back, "dOrbigny" was read as an epithet
    assert_name("Aus bus d?Orbigny, 1839")
        .species("Aus", "bus")
        .comb_authors(Some("1839"), &["d'Orbigny"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    // in an epithet the letter stays glued, flagged as before
    assert_name("Fusinus eucos?nius")
        .species("Fusinus", "eucosnius")
        .doubtful()
        .warning(&[warnings::QUESTION_MARKS_REMOVED])
        .nothing_else();
}

#[test]
fn mojibake_in_an_author_is_repaired() {
    // #188: UTF-8 read as Windows-1252
    assert_name("Trollius europaeus var. transsylvanicus (Schur) GÃ¼rke")
        .infra_species("Trollius", "europaeus", Rank::Variety, "transsylvanicus")
        .bas_authors(None, &["Schur"])
        .comb_authors(None, &["Gürke"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
    assert_name_auth("Tectaria gemmifera", "(FÃ©e) Alston")
        .species("Tectaria", "gemmifera")
        .bas_authors(None, &["Fée"])
        .comb_authors(None, &["Alston"])
        .warning(&[warnings::UNUSUAL_CHARACTERS])
        .nothing_else();
}

/// A digit or a character no scientific name uses is flagged by the part it stands in (#244, #236),
/// so that a genus can be trusted when only an epithet is broken. A word with a digit on its own
/// stays no name.
#[test]
fn a_digit_or_an_odd_character_in_a_genus_or_epithet_is_flagged() {
    use nameparser::model::NameType;
    assert_name("Imsh8ia aleurites")
        .species("Imsh8ia", "aleurites")
        .warning(&[warnings::UNUSUAL_GENUS])
        .nothing_else();
    assert_name("Imshia aleu3ites")
        .species("Imshia", "aleu3ites")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    assert_name("Lepidostoma unidentified_sp1_ab9tf03")
        .species("Lepidostoma", "unidentified_sp1_ab9tf03")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    assert_informal("Imsh8ia sp.")
        .taxon("Imsh8ia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp.")
        .warning(&[warnings::UNUSUAL_GENUS])
        .nothing_else();
    assert_unparsable_no_code("Lepidostoma1", NameType::Other);
    assert_unparsable_no_code("Imsh8ia", NameType::Other);
    // a German sharp s in an epithet, not in an author
    assert_name("Ephedra przewalskiiß")
        .species("Ephedra", "przewalskiiß")
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
    assert_name("Amantichitinum ursilacus Moß et al. 2013")
        .species("Amantichitinum", "ursilacus")
        .comb_authors(Some("2013"), &["Moß", "al."])
        .nothing_else();
    // accents, ligatures, hyphens and the dot of an abbreviated genus are no odd characters
    assert_name("Cephaëlis ipecacuanha")
        .species("Cephaëlis", "ipecacuanha")
        .nothing_else();
    assert_name("Pseudo-nitzschia novae-angliae")
        .species("Pseudo-nitzschia", "novae-angliae")
        .nothing_else();
    // nor is the suffix GTDB gives a split genus or species, which makes the name informal (#244)
    assert_name("Haemophilus_A parahaemolyticus_B")
        .species("Haemophilus_A", "parahaemolyticus_B")
        .type_(nameparser::model::NameType::Informal)
        .nothing_else();
    assert_name("Streptococcus mitis_I")
        .species("Streptococcus", "mitis_I")
        .type_(nameparser::model::NameType::Informal)
        .nothing_else();
    // a lower-case label after the underscore is
    assert_name("Culicoides clavipalpis group_sp08")
        .infra_species(
            "Culicoides",
            "clavipalpis",
            Rank::InfraspecificName,
            "group_sp08",
        )
        .warning(&[warnings::UNUSUAL_EPITHET])
        .nothing_else();
}

#[test]
fn ligatures_and_crosses_from_print() {
    // "ﬁ" copied from a PDF stayed in the epithet
    assert_name("Centaurea ﬁssa Boiss.")
        .species("Centaurea", "fissa")
        .comb_authors(None, &["Boiss."])
        .nothing_else();
    // ✕ and ✖, with a variation selector or without, for the hybrid sign: the species was lost
    for name in ["Abies ✕ alba Mill.", "Abies ✖\u{FE0F} alba Mill."] {
        assert_name(name)
            .species("Abies", "alba")
            .notho(&[NamePart::Specific])
            .comb_authors(None, &["Mill."])
            .code(NomCode::Botanical)
            .nothing_else();
    }
    // the ß digitised floras print for β, written "var. ss" before
    let name = nameparser::parse_name("Alangium sundanum Miq. var. ß", None, None, None).unwrap();
    assert_eq!(name.infraspecific_epithet.as_deref(), Some("β"));
}
