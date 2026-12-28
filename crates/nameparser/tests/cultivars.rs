// SPDX-License-Identifier: Apache-2.0
//! Cultivar epithets and Groups with something behind or in front of them, in the forms of the
//! ICNCP. Read as `org.gbif:name-parser` read them, the epithet or the Group became an author.

mod common;
use common::*;
use nameparser::model::{NomCode, Rank};

#[test]
fn a_note_behind_a_cultivar() {
    for (name, note) in [
        ("Rosa alba 'Rosea' (nom. nud.)", "nom. nud."),
        ("Rosa alba 'Rosea', nom. nud.", "nom. nud."),
        ("Rosa alba \"Rosea\" nom. nud.", "nom. nud."),
    ] {
        assert_name(name)
            .cultivar_sp("Rosa", "alba", "Rosea")
            .nom_note(note)
            .nothing_else();
    }
    assert_name("Rosa alba 'Rosea' auct.")
        .cultivar_sp("Rosa", "alba", "Rosea")
        .sensu("auct.")
        .nothing_else();
    assert_name("Rosa alba 'Rosea' hort.")
        .cultivar_sp("Rosa", "alba", "Rosea")
        .comb_authors(None, &["hort."])
        .nothing_else();
    // the author before the epithet stays the species'
    assert_name("Rosa alba L. 'Rosea' (nom. nud.)")
        .cultivar_sp("Rosa", "alba", "Rosea")
        .specific_authors(None, &["L."])
        .nom_note("nom. nud.")
        .nothing_else();
}

/// ICNCP Art. 15.3 and 16.1: the Group or grex may stand before the epithet of the cultivar.
#[test]
fn a_group_before_a_cultivar() {
    assert_name("Dracaena fragrans (Deremensis Group) 'Christianne'")
        .cultivar_sp("Dracaena", "fragrans", "Christianne")
        .warning(&["Removed: Deremensis Group"])
        .nothing_else();
    assert_name("Solanum tuberosum Maincrop Group 'Désirée'")
        .cultivar_sp("Solanum", "tuberosum", "Désirée")
        .warning(&["Removed: Maincrop Group"])
        .nothing_else();
    for grex in ["gx", "grex"] {
        assert_name(&format!("Cymbidium Alexanderi {grex} 'Westonbirt'"))
            .cultivar("Cymbidium", "Westonbirt")
            .warning(&[&format!("Removed: Alexanderi {grex}")])
            .nothing_else();
    }
}

#[test]
fn a_bracketed_author_behind_a_cultivar() {
    // what the formatter writes for "Weigela praecox cv. Floreal (Lemoine) L.H.Bailey"
    assert_name("Weigela praecox 'Floreal' (Lemoine) L.H.Bailey")
        .cultivar_sp("Weigela", "praecox", "Floreal")
        .bas_authors(None, &["Lemoine"])
        .comb_authors(None, &["L.H.Bailey"])
        .nothing_else();
}

#[test]
fn a_group_of_several_words_or_before_an_author() {
    assert_name("Lilium Darkest of All Group")
        .cultivar_rank("Lilium", Rank::CultivarGroup, "Darkest of All")
        .nothing_else();
    assert_name("Brassica oleracea Capitata Group (L.) DC.")
        .cultivar_sp_rank("Brassica", "oleracea", Rank::CultivarGroup, "Capitata")
        .bas_authors(None, &["L."])
        .comb_authors(None, &["DC."])
        .nothing_else();
}

/// ICNCP Art. 24: the plus sign is a graft-chimaera's in either place, no hybrid's.
#[test]
fn a_plus_sign_behind_the_genus() {
    let n = nameparser::parse_name(
        "Laburnocytisus + adamii (Poit.) C.K.Schneid.",
        None,
        None,
        None,
    )
    .expect("a name");
    assert!(n.graft_chimaera);
    assert_eq!(n.notho, None);
    assert_eq!(n.code, Some(NomCode::Cultivars));
    assert_eq!(
        n.canonical_name().as_deref(),
        Some("+ Laburnocytisus adamii (Poit.) C.K.Schneid.")
    );
}
