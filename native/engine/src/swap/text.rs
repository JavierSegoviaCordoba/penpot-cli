// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The words and the style of a text after a swap: `switch-text-change-value` of `app.common.logic.libraries`.

use crate::cljs::kw;
use crate::component::touched;
use crate::refused::Result;
use crate::text::{copy_attrs_keys, copy_text_keys, equal_attrs, get_diff_type, get_first_paragraph_text_attrs};
use crate::value::Value;

/// `old`: what the person had. `main`: what its component said. `groups`: what the person changed.
pub fn content(old: &Value, now: &Value, main: &Value, groups: &Value) -> Result<Value> {
    let different = get_diff_type(main, now)?;
    let same_words = !different.contains(&kw::TEXT_CONTENT_TEXT);
    let same_style = !different.contains(&kw::TEXT_CONTENT_ATTRIBUTE);
    let of = |content: &Value| {
        let style = get_first_paragraph_text_attrs(content)?;
        let one_style = equal_attrs(content, &style)?;
        Ok::<_, crate::refused::Refused>((style, one_style))
    };
    let ((of_now, now_plain), (of_old, old_plain), (of_main, main_plain)) = (of(now)?, of(old)?, of(main)?);
    let is_touched = |group| touched(groups, group);
    if different.contains(&kw::TEXT_CONTENT_STRUCTURE) {
        return if now_plain && main_plain && old_plain && of_main == of_now {
            copy_attrs_keys(now, &of_old)
        } else {
            Ok(now.clone())
        };
    }
    match (same_words, same_style) {
        (true, true) => return Ok(old.clone()),
        (false, false) => return Ok(now.clone()),
        _ => {}
    }
    if is_touched(kw::TEXT_CONTENT_STRUCTURE) {
        return match now_plain && old_plain {
            true if same_words => copy_attrs_keys(old, &of_now),
            true => copy_attrs_keys(now, &of_old),
            false => Ok(now.clone()),
        };
    }
    if is_touched(kw::TEXT_CONTENT_TEXT) && same_words {
        return copy_text_keys(old, now);
    }
    if is_touched(kw::TEXT_CONTENT_ATTRIBUTE) && same_style {
        return copy_text_keys(now, old);
    }
    Ok(now.clone())
}
