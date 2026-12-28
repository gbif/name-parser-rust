// SPDX-License-Identifier: Apache-2.0
//! The anonymous author and manuscript markers in a separately supplied authorship.
//!
//! `org.gbif:name-parser` 4.2.0 normalised "Anon"/"Anon." to the author "anon." and stripped a
//! trailing manuscript marker ("ined.", "ms.") into the `manuscript` flag only on the name string.
//! A separately supplied authorship — how ChecklistBank parses almost every name — skipped both,
//! so the same author came out as "Anon." or "anon." depending on the column, and "(Fr.) anon.
//! ined." gave the author "anon.ined." without the flag. Both paths now agree, and an anonymous
//! author alone — any spelling, "Anonymous" included — is `Authorship::anonymous`, not an author
//! string (see `anonymous_authorship.rs`). Deliberate changes against Java parity.

mod common;
use common::*;
use nameparser::model::{warnings, Rank};

#[test]
fn anon_is_normalised_in_both_paths() {
    for (name, authorship) in [
        ("Eurilenus", "Anon., 1829"),
        ("Aus bus", "Anon"),
        ("Physalospora sepincoliformis", "(De Not.) Anon."),
        ("Depierrea", "Anon. ex Schltdl."),
        ("Cercis arizonica", "Anon ex Patraw, 1932"),
        ("Pohlia pallens", "(Sw. ex Anon.) J.J.Amann"),
    ] {
        assert_paths_agree(name, authorship);
    }
    assert_name_auth("Physalospora sepincoliformis", "(De Not.) Anon.")
        .species("Physalospora", "sepincoliformis")
        .comb_anon(None, &[])
        .bas_authors(None, &["De Not."])
        .nothing_else();
    // the spelled-out forms are the anonymous flag too
    assert_name_auth("Aus bus", "Anonymous")
        .species("Aus", "bus")
        .comb_anon(None, &[])
        .nothing_else();
}

#[test]
fn a_trailing_manuscript_marker_sets_the_flag_in_both_paths() {
    for (name, authorship) in [
        ("Hygrocybe pratensis var. roseipes", "anon. ined."),
        ("Acetabula acetabulum", "(L.) anon. ined."),
        ("Abies alba", "Mill. ined."),
        ("Acosmeta", "Moeschler, MS."),
        ("Mycetia macrocarpa", "F.C.How ex ined."),
    ] {
        assert_paths_agree(name, authorship);
    }
    assert_name_auth("Acetabula acetabulum", "(L.) anon. ined.")
        .species("Acetabula", "acetabulum")
        .comb_anon(None, &[])
        .bas_authors(None, &["L."])
        .nom_note("ined.")
        .manuscript()
        .nothing_else();
    assert_name_auth("Acosmeta", "Moeschler, MS.")
        .monomial("Acosmeta")
        .comb_authors(None, &["Moeschler"])
        .nom_note("ms.")
        .manuscript()
        .nothing_else();
    // the unpublished name is How's: a dangling "ex" must not drop him
    assert_name_auth("Mycetia macrocarpa", "F.C.How ex ined.")
        .species("Mycetia", "macrocarpa")
        .comb_authors(None, &["F.C.How"])
        .nom_note("ined.")
        .manuscript()
        .nothing_else();
    // repeated in both columns, the marker is recorded once
    assert_name_auth("Weiseria palustris anon. ined.", "anon. ined.")
        .species("Weiseria", "palustris")
        .comb_anon(None, &[])
        .nom_note("ined.")
        .manuscript()
        .nothing_else();
    assert_name_auth("Hygrocybe pratensis var. roseipes", "anon. ined.")
        .infra_species("Hygrocybe", "pratensis", Rank::Variety, "roseipes")
        .comb_anon(None, &[])
        .nom_note("ined.")
        .manuscript()
        .nothing_else();
}

#[test]
fn an_in_citation_of_an_anonymous_work() {
    // "anon." is a lower-case host, which the in-citation split did not accept
    assert_paths_agree("Solen truncatus", "Swainson in Anon. 1837");
    assert_name("Solen truncatus Swainson in Anon. 1837")
        .species("Solen", "truncatus")
        .comb_authors(Some("1837"), &["Swainson"])
        .published_in("anon. 1837")
        .published_in_year(Some(1837))
        .nothing_else();
}

/// A question mark glued to the manuscript marker is doubt, like a free-standing one; it kept the
/// marker from being read, and "ined" became an infraspecific epithet.
#[test]
fn a_question_mark_glued_to_the_manuscript_marker() {
    assert_name("Oxalis_barrelieri ined.?")
        .species("Oxalis", "barrelieri")
        .nom_note("ined.")
        .manuscript()
        .doubtful()
        .warning(&[warnings::QUESTION_MARKS_REMOVED])
        .nothing_else();
    assert_name("Betula pubescens subsp. suecica Gunnarss. ined.?")
        .infra_species("Betula", "pubescens", Rank::Subspecies, "suecica")
        .comb_authors(None, &["Gunnarss."])
        .nom_note("ined.")
        .manuscript()
        .doubtful()
        .warning(&[warnings::QUESTION_MARKS_REMOVED])
        .nothing_else();
}

/// "MS" after an author inside a bracket is that author's manuscript marker, as it is outside one,
/// not the initials of "M.S.Parreyss".
#[test]
fn a_manuscript_marker_inside_a_bracket() {
    assert_name_auth("Unio byzuntinus", "(Parreyss, MS.)")
        .species("Unio", "byzuntinus")
        .bas_authors(None, &["Parreyss"])
        .nom_note("ms.")
        .manuscript()
        .nothing_else();
    // a manuscript name another author published is an ex citation, not unpublished
    assert_name("Haustellum kiiensis (Kuroda MS in Kira, 1959)")
        .species("Haustellum", "kiiensis")
        .bas_authors(Some("1959"), &["Kira"])
        .bas_ex_authors(Some("1959"), &["Kuroda"])
        .nothing_else();
    assert_name_auth("Haustellum kiiensis", "Kuroda MS in Kira, 1959")
        .species("Haustellum", "kiiensis")
        .comb_authors(Some("1959"), &["Kira"])
        .comb_ex_authors(&["Kuroda"])
        .nothing_else();
    // a provisional name's phrase keeps it verbatim
    assert_informal("Celmisia sp. (pulchella ms)")
        .taxon("Celmisia")
        .taxon_rank(Rank::Genus)
        .rank(Rank::Species)
        .phrase("sp. (pulchella ms)")
        .nothing_else();
}

/// #231: a quoted epithet before a note of a new or unpublished species is a manuscript name, no
/// cultivar; the quoted word with the note became an author.
#[test]
fn a_quoted_epithet_before_a_manuscript_note() {
    for (input, note) in [
        ("Lepidobolus 'quadratus' (sp. nov. ined.", "sp. nov. ined."),
        ("Lepidobolus 'quadratus' (sp. nov. ined.)", "sp. nov. ined."),
        ("Lepidobolus 'quadratus' ms.", "ms."),
        ("Coccomyces \"lignicola\" ined.", "ined."),
    ] {
        let genus = input.split_whitespace().next().unwrap();
        let epithet = input.split(['\'', '"']).nth(1).unwrap();
        assert_name(input)
            .species(genus, epithet)
            .manuscript()
            .nom_note(note)
            .nothing_else();
    }
    // a quoted word alone stays a cultivar
    assert_name("Lepidobolus 'quadratus'")
        .cultivar("Lepidobolus", "quadratus")
        .nothing_else();
}

#[test]
fn names_in_preparation_in_press_or_only_on_labels() {
    // each only without brackets, only in them or not at all, else part of the author: "Smith in prep."
    for (note, stored) in [
        ("in press", "in press"),
        ("(in press)", "in press"),
        ("[in press]", "in press"),
        ("in prep.", "in prep."),
        ("(in prep.)", "in prep."),
        (", in prep", "in prep"),
        ("unpubl.", "unpubl."),
        ("(unpubl.)", "unpubl."),
        ("(in sched.)", "in sched."),
        ("in herb.", "in herb."),
        // in the collection; "coll." alone marks an aggregate
        ("in coll.", "in coll."),
    ] {
        assert_name(&format!("Aus bus Smith {note}").replace(" ,", ","))
            .species("Aus", "bus")
            .comb_authors(None, &["Smith"])
            .manuscript()
            .nom_note(stored)
            .nothing_else();
    }
}

#[test]
fn in_part_without_brackets() {
    for note in ["in part", ", in part", "partim", "pro parte"] {
        assert_name(&format!("Aus bus Smith {note}").replace(" ,", ","))
            .species("Aus", "bus")
            .comb_authors(None, &["Smith"])
            .doubtful()
            .nothing_else();
    }
}
