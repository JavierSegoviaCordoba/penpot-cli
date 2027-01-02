// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The numbers of invented expressions, compared with the ones that the library of Penpot gave (see recorder/expressions.mjs).

use penpot_tokens::check::expressions::compare;

#[test]
fn numbers_are_the_ones_of_the_library() {
    let report = compare(include_str!("expressions/answers.json")).unwrap();
    assert!(report.different.is_empty(), "{}", report.different.join("\n"));
    assert!(report.refused.is_empty(), "{}", report.refused.join("\n"));
    assert!(report.equal > 500);
}
