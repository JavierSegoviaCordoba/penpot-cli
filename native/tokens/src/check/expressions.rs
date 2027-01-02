// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The numbers of expressions, compared with the ones that the library of Penpot gave in recorder/expressions.mjs.

use penpot_sync_engine::refused::{Refused, Result};

use super::Report;
use crate::js::number::to_text;
use crate::math::eval::evaluate;

/// `[["expression", "its number" or null]]`
pub fn compare(answers: &str) -> Result<Report> {
    let answers: Vec<(String, Option<String>)> = serde_json::from_str(answers).map_err(|e| Refused::new(e.to_string()))?;
    let mut report = Report::default();
    for (expression, expected) in answers {
        match evaluate(&expression).map(|number| number.map(to_text)) {
            Ok(got) if got == expected => report.equal += 1,
            Ok(got) => report.different.push(format!("{expression}\n  Penpot {expected:?}\n  here   {got:?}")),
            Err(Refused(why)) => report.refused.push(format!("{why}: {expected:?}")),
        }
    }
    Ok(report)
}
