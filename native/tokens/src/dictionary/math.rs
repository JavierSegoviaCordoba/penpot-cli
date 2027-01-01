// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `checkAndEvaluateMath`: in which parts of a value the maths are done.

use penpot_sync_engine::refused::Result;

use crate::js::Js;

fn resolve_text(value: &mut Js) -> Result<()> {
    if let Js::Text(text) = value {
        *value = crate::math::resolve(text)?;
    }
    Ok(())
}

fn resolve_parts(value: &mut Js) -> Result<()> {
    match value {
        Js::Object(entries) => entries.iter_mut().try_for_each(|(_, part)| resolve_text(part)),
        Js::List(items) => items.iter_mut().try_for_each(resolve_text),
        _ => Ok(()),
    }
}

pub fn resolve(kind: &str, value: &mut Js) -> Result<()> {
    match (kind, &mut *value) {
        // what is not an object is left as it is
        ("typography", _) => resolve_parts(value),
        ("shadow", Js::List(items)) => {
            items.iter_mut().try_for_each(resolve_parts)?;
            resolve_parts(value)
        }
        ("shadow", _) => resolve_parts(value),
        _ => resolve_text(value),
    }
}
