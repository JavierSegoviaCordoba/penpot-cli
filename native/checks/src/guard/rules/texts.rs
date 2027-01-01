// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Other words in a text.

use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::value::Value;

use crate::guard::pair::Pair;
use crate::guard::{Kind, Problem};
use crate::plain::{brief, letters};

pub fn problem(pair: &Pair) -> Option<Problem> {
    let (was, now) = (letters(pair.was), letters(pair.now));
    if was == now || pair.asked(Kind::Texts) || !pair.by_hand(&[kw::TEXT_CONTENT_TEXT, kw::TEXT_CONTENT_STRUCTURE]) {
        return None;
    }
    let said = |words: Option<String>| brief(&words.map_or(Value::Nil, |words| words.as_str().into()));
    Some(pair.both.say(pair.was, Kind::Texts, format!("{} -> {}", said(was), said(now))))
}
