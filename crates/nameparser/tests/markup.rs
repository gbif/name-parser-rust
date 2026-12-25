// SPDX-License-Identifier: Apache-2.0
//! Formatting tags and the extinct dagger change nothing in what a name is: a placeholder, an
//! informal name or a hybrid is recognised with them as without.

mod common;
use common::*;
use nameparser::model::{warnings, NameType};
use nameparser::parse_name;

#[test]
fn a_dagger_only_marks_the_taxon_extinct() {
    for name in [
        "Asteraceae incertae sedis",
        "Ammonoidea indet.",
        "Allosaurus indet.",
        "Allosaurus sp. 2",
        "Daphnia (Daphnia) x krausi Flossner 1993",
        "Cordia (Adans.) Kuntze sect. Salimori",
    ] {
        let mut expected = parse_name(name, None, None, None).expect(name);
        assert!(!expected.extinct);
        expected.extinct = true;
        let extinct = parse_name(&format!("†{name}"), None, None, None).expect(name);
        assert_eq!(extinct, expected, "†{name}");
    }
}

#[test]
fn formatting_tags_only_leave_a_warning() {
    for (tagged, name) in [
        ("<i>Abies</i> incertae sedis", "Abies incertae sedis"),
        // was the species "unnamed"
        ("<i>Cisticola</i> unnamed", "Cisticola unnamed"),
        ("<em>Aus</em> sp. 1", "Aus sp. 1"),
        ("Aus <i>bus</i> Smith", "Aus bus Smith"),
    ] {
        let mut expected = parse_name(name, None, None, None).expect(name);
        expected.warnings.insert(0, warnings::XML_TAGS.to_string());
        assert_eq!(
            parse_name(tagged, None, None, None).expect(tagged),
            expected
        );
    }
    // two species, not one with the author "Alca torda"
    assert_unparsable("<i>Uria aalge</i>/<i>Alca torda</i>", NameType::Other);
    // no tag
    assert_unparsable("<Unspecified Agent>", NameType::Other);
}
