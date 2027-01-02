// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A token that names a font. Without the fonts of the team nobody knows whether it is one of them, which gets its id, or one that does not exist.

use anyhow::Result;
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::model::Files;
use penpot_sync_engine::value::Value;

use crate::open::Open;
use crate::stopped::Stopped;

/// What Penpot writes as the id of a font that it does not find.
const NOBODY: &str = "00000000-0000-0000-0000-000000000000";

pub fn check(open: &Open, before: &Files) -> Result<()> {
    let file = &before[&open.id];
    for page in open.pages.iter().filter(|page| page.changed) {
        let Some(old) = file.page(page.id) else { continue };
        for id in page.objects.ids() {
            let (old, Some(new)) = (old.objects.get(id), page.objects.get(id)) else {
                continue;
            };
            if new.kind() != Some(kw::TEXT) {
                continue;
            }
            let (was, now) = (old.map(|old| old.get(kw::CONTENT)).unwrap_or_default(), new.get(kw::CONTENT));
            if was != now && !unknown(&was) && unknown(&now) {
                return Err(Stopped::unsupported(format!(
                    "a token gives the text {id} a font that is neither of Penpot nor of Google, and the job does not say the ones of the team"
                )));
            }
        }
    }
    Ok(())
}

/// Whether some part of a text has a font that is not known.
fn unknown(node: &Value) -> bool {
    let children = node.get(kw::CHILDREN);
    node.get(kw::FONT_ID).as_text() == Some(NOBODY) || children.items().unwrap_or_default().iter().any(unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_that_nobody_knows_is_found_inside_of_a_text() {
        let text = |font: &str| {
            let span = Value::map([(kw::FONT_ID, Value::from(font))]);
            Value::map([(kw::CHILDREN, Value::vector(vec![span]))])
        };
        assert!(unknown(&text(NOBODY)));
        assert!(!unknown(&text("gfont-acme")));
    }
}
