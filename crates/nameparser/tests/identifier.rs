// SPDX-License-Identifier: Apache-2.0
//! 5.0.0 `NameType::Identifier` — anchorless, scheme-prefixed *machine identifiers* (UNITE SH,
//! BOLD BINs, OTU/ASV/… operational units, standalone culture-collection accessions), reclassified
//! out of the catch-all `Other`; plus Part B — a culture-collection accession *trailing a
//! determined name* is captured as the `phrase` instead of being misread as an author. See
//! `docs/nametype-identifier-design.md`.

mod common;
use common::*;
use nameparser::model::NameType;
use nameparser::model::{NamePart, NomCode, Rank};

// ---- Part A: anchorless machine identifiers -> NameType::Identifier ---------------------------

#[test]
fn unite_sh_and_bold_bins_are_identifiers() {
    assert_unparsable("SH1957732.10FU", NameType::Identifier);
    assert_unparsable("BOLD:AAA0001", NameType::Identifier);
    // a lowercase SH still canonicalises to uppercase AND is now an Identifier (was OTHER)
    assert_unparsable("sh460441.07fu", NameType::Identifier);
}

#[test]
fn lowercase_identifiers_are_uppercased() {
    // #119: BOLD BINs are case-insensitive like SH codes, canonical in uppercase
    assert_unparsable_name(
        "bold:aax3687",
        Rank::Unranked,
        NameType::Identifier,
        "BOLD:AAX3687",
    );
    assert_unparsable_name(
        "Bold:AAV0432",
        Rank::Unranked,
        NameType::Identifier,
        "BOLD:AAV0432",
    );
    assert_unparsable_name(
        "sh205817.07fu",
        Rank::Unranked,
        NameType::Identifier,
        "SH205817.07FU",
    );
    // ...with a colon after BOLD
    assert_unparsable_name(
        "bold_aax3687",
        Rank::Unranked,
        NameType::Identifier,
        "BOLD:AAX3687",
    );
    assert_unparsable_name(
        "BOLD-AAX3687",
        Rank::Unranked,
        NameType::Identifier,
        "BOLD:AAX3687",
    );
    // ...also when trailing a name
    assert_name("Aus bus BOLD_AAF5952")
        .species("Aus", "bus")
        .phrase("BOLD:AAF5952")
        .type_(NameType::Informal)
        .nothing_else();
    assert_informal("Decapoda sp. bold:aaf5952")
        .taxon("Decapoda")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. BOLD:AAF5952")
        .nothing_else();
    assert_name("Aus bus sh1957732.10fu")
        .species("Aus", "bus")
        .phrase("SH1957732.10FU")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn a_bold_bin_or_sh_after_a_name_is_its_phrase() {
    // #101: the taxon the barcode cluster was identified to is kept, the code is the designation
    assert_informal("Decapoda sp. BOLD:AAF5952")
        .taxon("Decapoda")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. BOLD:AAF5952")
        .nothing_else();
    assert_informal("Russula sp. SH1957732.10FU")
        .taxon("Russula")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. SH1957732.10FU")
        .nothing_else();
    assert_informal("Tachinidae BOLD:AAA1234")
        .taxon("Tachinidae")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("BOLD:AAA1234")
        .nothing_else();
    assert_name("Aus bus BOLD:AAF5952")
        .species("Aus", "bus")
        .phrase("BOLD:AAF5952")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Labeo cf. bata BOLD:AAA1234")
        .species("Labeo", "bata")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .phrase("BOLD:AAA1234")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn otu_asv_and_assembly_units_are_identifiers() {
    for s in [
        "OTU-17",
        "OTU 34",
        "ASV_103",
        "zOTU44",
        "MAG-24",
        "UBA12345",
        "GCA_000123",
    ] {
        assert_unparsable(s, NameType::Identifier);
    }
}

#[test]
fn standalone_culture_collection_accessions_are_identifiers() {
    for s in [
        "DSM 10",
        "ATCC 11775",
        "ATCC BAA-123",
        "CBS 123.89",
        "LMG 6923T",
        "ATCC-11775",
        "JCM 1002",
    ] {
        assert_unparsable(s, NameType::Identifier);
    }
}

// ---- Boundary: NOT identifiers ---------------------------------------------------------------

#[test]
fn a_genus_starting_with_an_identifier_prefix_stays_a_name() {
    // "Uba" is a real beetle genus, not the UBA scheme (the whole-string + trailing-digit guard).
    assert_name("Uba fallai Fletcher, 1938")
        .species("Uba", "fallai")
        .comb_authors(Some("1938"), &["Fletcher"])
        .nothing_else();
}

#[test]
fn descriptive_junk_stays_other_not_identifier() {
    // prose descriptors are not machine identifiers — they stay OTHER (or another non-Identifier).
    assert_unparsable("Clade A", NameType::Other);
}

// ---- Part B: a trailing culture accession is captured as the phrase --------------------------

#[test]
fn trailing_culture_accession_on_a_binomial_becomes_the_phrase() {
    // "DSM 19832" / "ATCC 11775" is a strain annotation, not an author — captured verbatim
    // (acronym included) as the phrase; the binomial core stays Parsed with type INFORMAL.
    assert_name("Aquimarina muelleri DSM 19832")
        .species("Aquimarina", "muelleri")
        .type_(NameType::Informal)
        .phrase("DSM 19832")
        .nothing_else();
    assert_name("Escherichia coli ATCC 11775")
        .species("Escherichia", "coli")
        .type_(NameType::Informal)
        .phrase("ATCC 11775")
        .nothing_else();
}

#[test]
fn a_code_after_an_infraspecific_name_is_its_phrase() {
    // as after a binomial; the code became an author, its number dropped (#174)
    for (input, rank, code, phrase) in [
        (
            "Pseudomonas syringae pv. actinidiae ICMP 18807",
            Rank::Pathovar,
            Some(NomCode::Bacterial),
            "ICMP 18807",
        ),
        (
            "Pseudomonas syringae pv. atrofaciens LMG 5095T",
            Rank::Pathovar,
            Some(NomCode::Bacterial),
            "LMG 5095T",
        ),
        (
            "Xanthomonas campestris pv. campestris NCPPB 528",
            Rank::Pathovar,
            Some(NomCode::Bacterial),
            "NCPPB 528",
        ),
        (
            "Pseudomonas syringae pv. tomato DC3000",
            Rank::Pathovar,
            Some(NomCode::Bacterial),
            "DC3000",
        ),
        (
            "Escherichia coli subsp. coli ATCC 1234",
            Rank::Subspecies,
            None,
            "ATCC 1234",
        ),
        (
            "Campylobacter jejuni subsp. jejuni 2008-872",
            Rank::Subspecies,
            None,
            "2008-872",
        ),
        (
            "Cryptococcus neoformans var. grubii Bt30",
            Rank::Variety,
            None,
            "Bt30",
        ),
    ] {
        let words: Vec<&str> = input.split(' ').collect();
        let a = assert_name(input)
            .infra_species(words[0], words[1], rank, words[3])
            .type_(NameType::Informal)
            .phrase(phrase);
        match code {
            Some(c) => a.code(c),
            None => a,
        }
        .nothing_else();
    }
    // a capitalised author with a year stays the author
    assert_name("Abies alba subsp. alba SMITH 1900")
        .infra_species("Abies", "alba", Rank::Subspecies, "alba")
        .comb_authors(Some("1900"), &["Smith"])
        .nothing_else();
}

#[test]
fn a_real_trailing_author_is_not_mistaken_for_an_accession() {
    // "Mill." is an author, not a curated collection acronym -> stays SCIENTIFIC with authorship.
    assert_name("Abies alba Mill.")
        .species("Abies", "alba")
        .comb_authors(None, &["Mill."])
        .type_(NameType::Scientific)
        .nothing_else();
}

#[test]
fn a_strain_or_voucher_code_after_a_name_is_its_phrase() {
    // #84: never an author, and never title-cased (`Scgc Aaa011-E11`)
    assert_name("Candidatus Liberibacter americanus PW_SP")
        .species("Liberibacter", "americanus")
        .candidatus()
        .phrase("PW_SP")
        .code(NomCode::Bacterial)
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Candidatus Iainarchaeum andersonii SCGC AAA011-E11")
        .species("Iainarchaeum", "andersonii")
        .candidatus()
        .phrase("SCGC AAA011-E11")
        .code(NomCode::Bacterial)
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Candidatus Caldatribacterium saccharofermentans OP9-77CS")
        .species("Caldatribacterium", "saccharofermentans")
        .candidatus()
        .phrase("OP9-77CS")
        .code(NomCode::Bacterial)
        .type_(NameType::Informal)
        .nothing_else();
    // an acronym and a number that is no year: a voucher, not the author RLB of 7550
    assert_name("Acacia cf. asperulacea RLB 7550")
        .species("Acacia", "asperulacea")
        .qualifiers(&[(NamePart::Specific, "cf.")])
        .phrase("RLB 7550")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Acetobacter aceti IFO 3283")
        .species("Acetobacter", "aceti")
        .phrase("IFO 3283")
        .type_(NameType::Informal)
        .nothing_else();
    // an author in capitals with a year stays an author
    assert_name("Aus bus SMITH 1900")
        .species("Aus", "bus")
        .comb_authors(Some("1900"), &["Smith"])
        .nothing_else();
}

#[test]
fn everything_after_the_sp_of_an_aggregate_is_the_phrase() {
    // #84: the voucher was read as the author "E.S.2.Ufsm" and "sp." dropped
    assert_name("Aegla longirostri complex sp. UFSM ES2")
        .binomial("Aegla", None, "longirostri", Rank::SpeciesAggregate)
        .phrase("sp. UFSM ES2")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Acropora hyacinthus complex sp. A JTL-2012")
        .binomial("Acropora", None, "hyacinthus", Rank::SpeciesAggregate)
        .phrase("sp. A JTL-2012")
        .type_(NameType::Informal)
        .nothing_else();
    assert_name("Mycobacterium tuberculosis complex sp. 3511-120")
        .binomial(
            "Mycobacterium",
            None,
            "tuberculosis",
            Rank::SpeciesAggregate,
        )
        .phrase("sp. 3511-120")
        .type_(NameType::Informal)
        .nothing_else();
}

#[test]
fn a_bin_label_before_the_code_is_no_author() {
    // #187
    assert_informal("Bledius BIN BOLD:ACU5439")
        .taxon("Bledius")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("BOLD:ACU5439")
        .nothing_else();
}

#[test]
fn a_bracketed_bin_is_no_author() {
    // #216: a basionym author "BIN Bold"
    assert_informal("Aegialites saintgeorgensis (BIN BOLD:ADH6988)")
        .taxon("Aegialites saintgeorgensis")
        .taxon_rank(Rank::Species)
        .rank(Rank::Species)
        .phrase("BOLD:ADH6988")
        .nothing_else();
    assert_informal("Aegialites debilis (BOLD:ADH3884)")
        .taxon("Aegialites debilis")
        .taxon_rank(Rank::Species)
        .rank(Rank::Species)
        .phrase("BOLD:ADH3884")
        .nothing_else();
    assert_informal("Aegialites sp. (BIN BOLD:ADH6989)")
        .taxon("Aegialites")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. BOLD:ADH6989")
        .nothing_else();
    assert_informal("Agathidium BIN BOLD:ACM6630")
        .taxon("Agathidium")
        .taxon_rank(Rank::Unranked)
        .rank(Rank::Unranked)
        .phrase("BOLD:ACM6630")
        .nothing_else();
}

/// What follows `str.` or `strain` is the strain, whatever it looks like: a person, a collection's
/// accession or several words became the author, and a number behind them was lost.
#[test]
fn a_named_strain_has_no_author() {
    for (name, genus, epithet, strain) in [
        (
            "Bacillus anthracis str. Ames",
            "Bacillus",
            "anthracis",
            "Ames",
        ),
        (
            "Bacillus anthracis str. 'Ames Ancestor'",
            "Bacillus",
            "anthracis",
            "Ames Ancestor",
        ),
        (
            "Methanosarcina barkeri str. Fusaro",
            "Methanosarcina",
            "barkeri",
            "Fusaro",
        ),
        (
            "Escherichia coli strain Nissle 1917",
            "Escherichia",
            "coli",
            "Nissle 1917",
        ),
        (
            "Escherichia coli strain ATCC 23506",
            "Escherichia",
            "coli",
            "ATCC 23506",
        ),
        (
            "Aspergillus niger strain CBS 513.88",
            "Aspergillus",
            "niger",
            "CBS 513.88",
        ),
        ("Escherichia coli str. K-12", "Escherichia", "coli", "K-12"),
        (
            "Escherichia coli str. K-12 substr. MG1655",
            "Escherichia",
            "coli",
            "K-12 substr. MG1655",
        ),
        (
            "Buchnera aphidicola str. APS (Acyrthosiphon pisum)",
            "Buchnera",
            "aphidicola",
            "APS (Acyrthosiphon pisum)",
        ),
    ] {
        assert_name(name)
            .indet(genus, epithet, Rank::Strain)
            .phrase(strain)
            .nothing_else();
    }
    // after an infraspecific epithet, which was dropped for the strain
    for (name, genus, species, rank, epithet, strain, code) in [
        (
            "Pseudomonas syringae pv. tomato str. DC3000",
            "Pseudomonas",
            "syringae",
            Rank::Pathovar,
            "tomato",
            "str. DC3000",
            Some(NomCode::Bacterial),
        ),
        (
            "Bacillus subtilis subsp. subtilis str. 168",
            "Bacillus",
            "subtilis",
            Rank::Subspecies,
            "subtilis",
            "str. 168",
            None,
        ),
        (
            "Staphylococcus aureus subsp. aureus str. Newman",
            "Staphylococcus",
            "aureus",
            Rank::Subspecies,
            "aureus",
            "str. Newman",
            None,
        ),
    ] {
        let a = assert_name(name)
            .infra_species(genus, species, rank, epithet)
            .phrase(strain)
            .type_(NameType::Informal);
        match code {
            Some(code) => a.code(code).nothing_else(),
            None => a.nothing_else(),
        };
    }
    // with no word for it, or another one
    for (name, phrase) in [
        (
            "Escherichia coli K-12 substr. MG1655",
            "K-12 substr. MG1655",
        ),
        ("Escherichia coli isolate CBS 513.88", "isolate CBS 513.88"),
    ] {
        assert_name(name)
            .species("Escherichia", "coli")
            .phrase(phrase)
            .type_(NameType::Informal)
            .nothing_else();
    }
    // "s. str." is sensu stricto
    assert_name("Achillea millefolium s. str.")
        .species("Achillea", "millefolium")
        .sensu("s. str.")
        .nothing_else();
}

/// The IJSEM writes Candidatus names in quotes; the closing one went to the author.
#[test]
fn a_quoted_candidatus_name() {
    for quotes in ["''", "\"\"", "“”", "‘’"] {
        let mut q = quotes.chars();
        let (open, close) = (q.next().unwrap(), q.next().unwrap());
        assert_name(&format!(
            "{open}Candidatus Liberibacter asiaticus{close} Jagoueix et al. 1994"
        ))
        .species("Liberibacter", "asiaticus")
        .candidatus()
        .comb_authors(Some("1994"), &["Jagoueix", "al."])
        .code(NomCode::Bacterial)
        .nothing_else();
        assert_name(&format!(
            "{open}Candidatus Liberibacter americanus{close} PW_SP"
        ))
        .species("Liberibacter", "americanus")
        .candidatus()
        .phrase("PW_SP")
        .type_(NameType::Informal)
        .code(NomCode::Bacterial)
        .nothing_else();
    }
}

#[test]
fn a_genus_in_bacterium_in_lower_case() {
    // rejected as a label of a bacterium, while "escherichia coli" parsed
    assert_name("mycobacterium tuberculosis")
        .species("Mycobacterium", "tuberculosis")
        .nothing_else();
    assert_name("flavobacterium aquatile (Frankland & Frankland 1889) Bergey et al. 1923")
        .species("Flavobacterium", "aquatile")
        .bas_authors(Some("1889"), &["Frankland", "Frankland"])
        .comb_authors(Some("1923"), &["Bergey", "al."])
        .nothing_else();
    // labels stay labels
    for (label, type_) in [
        ("actinobacterium SCGC AAA027-L06", NameType::Identifier),
        (
            "gammaproteobacterium endosymbiont of Aus bus",
            NameType::Other,
        ),
        ("flavobacterium symbiont of Aus bus", NameType::Other),
        ("soil bacterium", NameType::Other),
    ] {
        assert_unparsable(label, type_);
    }
}

/// The identifier of a name in a database is no name: `gbif:12345` was the genus "Gbif", its number lost.
#[test]
fn database_identifiers() {
    for input in [
        "gbif:12345",
        "irmng:1017387",
        "WoRMS:12345",
        "urn:lsid:marinespecies.org:taxname:12345",
        "https://www.gbif.org/species/5231190",
    ] {
        assert_unparsable(input, NameType::Identifier);
    }
}
