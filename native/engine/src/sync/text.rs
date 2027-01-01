// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The texts: what a copy keeps of its own when only its words or only its style were touched, and the typographies of a library.

use super::builder::Changes;
use crate::assets::typographies::sync_content;
use crate::cljs::kw;
use crate::component::touched;
use crate::model::{Action, File, Operation};
use crate::refused::Result;
use crate::text::{copy_attrs_keys, copy_text_keys, equal_attrs, get_diff_type, get_first_paragraph_text_attrs};
use crate::value::{Shape, Value};

/// `text-change-value`.
pub fn half_text(copy: &Value, main: &Value, groups: &Value) -> Result<Value> {
    let (words, style) = (touched(groups, kw::TEXT_CONTENT_TEXT), touched(groups, kw::TEXT_CONTENT_ATTRIBUTE));
    let (of_copy, of_main) = (get_first_paragraph_text_attrs(copy)?, get_first_paragraph_text_attrs(main)?);
    let uniform = equal_attrs(copy, &of_copy)? && equal_attrs(main, &of_main)?;
    if words && style {
        return Ok(copy.clone());
    }
    if touched(groups, kw::TEXT_CONTENT_STRUCTURE) {
        return if !style && uniform {
            copy_attrs_keys(copy, &of_main)
        } else {
            Ok(copy.clone())
        };
    }
    if words {
        return copy_text_keys(copy, main);
    }
    if !style {
        return Ok(main.clone());
    }
    if !get_diff_type(copy, main)?.contains(&kw::TEXT_CONTENT_STRUCTURE) {
        return copy_text_keys(main, copy);
    }
    if uniform { copy_attrs_keys(main, &of_copy) } else { Ok(copy.clone()) }
}

/// The `:typographies` of `generate-sync-shape`.
pub fn sync_typographies(changes: &mut Changes, shape: &Shape, library: &File) -> Result<()> {
    let before = shape.get(kw::CONTENT);
    let Some(after) = sync_content(&before, &library.data(kw::TYPOGRAPHIES))? else {
        return Ok(());
    };
    let set = |content| {
        let plain = |attribute, value| Operation::Set {
            attribute,
            value,
            ignore_touched: None,
            ignore_geometry: None,
        };
        Action::Modify {
            id: shape.id(),
            operations: vec![plain(kw::CONTENT, content), plain(kw::POSITION_DATA, Value::Nil)],
        }
    };
    changes.redo(set(after));
    changes.undo(set(before));
    changes.apply()
}
