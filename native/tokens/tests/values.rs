// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values of invented tokens, compared with the ones that Penpot gave (see recorder/).

use penpot_tokens::check::values::compare;

#[test]
fn values_are_the_ones_of_penpot() {
    let report = compare(include_str!("values/cases.json"), include_str!("values/answers.json")).unwrap();
    assert!(report.different.is_empty(), "{}", report.different.join("\n"));
    assert!(report.refused.is_empty(), "{}", report.refused.join("\n"));
    assert!(report.equal > 200);
}

#[test]
fn names_that_the_libraries_take_as_theirs_are_lost_as_in_penpot() {
    let report = compare(include_str!("names/cases.json"), include_str!("names/answers.json")).unwrap();
    assert!(report.different.is_empty(), "{}", report.different.join("\n"));
    assert!(report.refused.is_empty(), "{}", report.refused.join("\n"));
    assert!(report.equal > 900);
}
