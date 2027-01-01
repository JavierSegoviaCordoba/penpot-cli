// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A text of transit: plain, or a value written as text.

use std::sync::Arc;

use crate::cljs::{Keyword, Uuid};
use crate::value::{Pool, Value};

/// From here on JavaScript cannot tell a whole number from the next one.
const MAX_WHOLE: i64 = 1 << 53;

#[derive(Clone)]
pub enum Text {
    Value(Value),
    Tag(Arc<str>),
}

pub fn parse(text: &str, pool: &mut Pool) -> Result<Text, String> {
    let mut chars = text.chars();
    let (Some('~'), Some(kind)) = (chars.next(), chars.next()) else {
        return Ok(Text::Value(pool.text(text)));
    };
    let rest = chars.as_str();
    let value = match kind {
        '~' | '^' | '`' => pool.text(&text[1..]),
        '#' => return Ok(Text::Tag(rest.into())),
        ':' => Value::Keyword(Keyword::new(rest)),
        'u' => Uuid::parse(rest).map_or_else(|| unknown(kind, rest), Value::Uuid),
        '_' => Value::Nil,
        '?' => Value::Bool(rest == "t"),
        'i' | 'n' => match rest.parse::<i64>() {
            Ok(number) if number.abs() <= MAX_WHOLE => Value::Number(number as f64),
            _ => unknown(kind, rest),
        },
        'd' => Value::Number(rest.parse().map_err(|_| format!("~d{rest} is not a number"))?),
        'z' => match rest {
            "NaN" => Value::Number(f64::NAN),
            "INF" => Value::Number(f64::INFINITY),
            "-INF" => Value::Number(f64::NEG_INFINITY),
            _ => return Err(format!("~z{rest} is not a number")),
        },
        'm' => Value::Date(rest.parse().map_err(|_| format!("~m{rest} is not a date"))?),
        '\'' => pool.text(rest),
        _ => unknown(kind, rest),
    };
    Ok(Text::Value(value))
}

fn unknown(kind: char, rest: &str) -> Value {
    Value::Tagged(Arc::new((kind.to_string().into(), Value::text(rest))))
}
