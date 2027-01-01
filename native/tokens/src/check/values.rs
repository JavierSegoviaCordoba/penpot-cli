// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The values of the tokens: `cases` is what recorder/src/penpot_tokens_recorder/values.cljs reads, and `answers` what it writes.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::Value;
use serde_json::{Map, Value as Json, json};

use super::Report;
use crate::js::number::to_text;
use crate::resolve::{Outcome, Token, resolve};

fn from_json(json: &Json) -> Value {
    match json {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::from(n.as_f64()),
        Json::String(text) => Value::text(text),
        Json::Array(items) => Value::vector(items.iter().map(from_json).collect()),
        Json::Object(entries) => Value::map(entries.iter().map(|(key, value)| (Keyword::new(key), from_json(value)))),
    }
}

fn number(n: f64) -> Json {
    if n.is_finite() {
        json!(n)
    } else {
        json!(format!("number {}", to_text(n)))
    }
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Nil => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Number(n) => number(*n),
        Value::Text(text) => json!(&***text),
        Value::Keyword(name) => json!(format!(":{}", name.name())),
        Value::Map(map) => Json::Object(
            map.iter()
                .filter_map(|(k, v)| Some((k.as_keyword()?.name().into(), to_json(v))))
                .collect(),
        ),
        other => other.items().map_or(Json::Null, |items| items.iter().map(to_json).collect()),
    }
}

/// The value with its numbers as JSON of this crate writes them, and the errors in one order.
fn same_form(answer: &Json) -> Json {
    match answer {
        Json::Number(n) => n.as_f64().map_or(Json::Null, number),
        Json::Array(items) => items.iter().map(same_form).collect(),
        Json::Object(entries) => entries
            .iter()
            .map(|(k, v)| (k.clone(), if k == "errors" { sorted(v) } else { same_form(v) }))
            .collect::<Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

fn sorted(errors: &Json) -> Json {
    let mut errors: Vec<&str> = errors.as_array().into_iter().flatten().filter_map(Json::as_str).collect();
    errors.sort_unstable();
    json!(errors)
}

fn answer(outcome: &Outcome) -> Json {
    match outcome {
        Outcome::Value(parsed) => {
            let mut answer = json!({ "value": to_json(&parsed.value) });
            if let Some(unit) = parsed.unit {
                answer["unit"] = json!(unit);
            }
            answer
        }
        Outcome::Errors(errors) => json!({ "errors": sorted(&errors.iter().map(|error| json!(format!(":{error}"))).collect()) }),
        Outcome::Refused(why) => json!({ "refused": why }),
    }
}

fn tokens(case: &Map<String, Json>) -> Vec<Token> {
    let token = |(name, token): (&String, &Json)| Token {
        name: name.clone(),
        kind: Keyword::new(token[0].as_str().unwrap_or_default()),
        value: from_json(&token[1]),
    };
    case.iter().map(token).collect()
}

fn check_case(name: &str, case: &Map<String, Json>, expected: &Json, report: &mut Report) {
    let fails = expected.get("failed").filter(|why| why.is_string());
    let got = match (resolve(&tokens(case)), fails) {
        // what Penpot does not do has to be refused
        (Err(_), Some(_)) => return report.equal += 1,
        (Err(Refused(why)), None) => return report.refused.push(format!("{name}: {why}")),
        (Ok(_), Some(why)) => return report.different.push(format!("{name}: Penpot fails: {why}")),
        (Ok(got), None) => got,
    };
    let empty = Map::new();
    let expected = expected.as_object().unwrap_or(&empty);
    for token in case.keys() {
        let (got, expected) = (got.get(token).map(answer), expected.get(token).map(same_form));
        match got {
            Some(got) if got.get("refused").is_some() => report.refused.push(format!("{name} {token} {}: {got} {expected:?}", case[token])),
            got if got == expected => report.equal += 1,
            Some(got) if got.get("errors").is_some() && expected.as_ref().is_some_and(|expected| expected.get("errors").is_some()) => {
                report.other_errors += 1
            }
            got => report.different.push(format!(
                "{name} {token} {}\n  Penpot {}\n  here   {}",
                case[token],
                expected.unwrap_or_default(),
                got.unwrap_or_default()
            )),
        }
    }
}

/// `{"case": {"token.name": ["type", value]}}` and `{"case": {"token.name": {"value", "unit", "errors"}}}`.
pub fn compare(cases: &str, answers: &str) -> Result<Report> {
    let read = |text: &str| serde_json::from_str::<Map<String, Json>>(text).map_err(|e| Refused::new(e.to_string()));
    let (cases, answers, mut report) = (read(cases)?, read(answers)?, Report::default());
    for (name, case) in &cases {
        let case = case.as_object().ok_or_else(|| Refused::new(format!("{name} is not a case")))?;
        check_case(name, case, answers.get(name).unwrap_or(&Json::Null), &mut report);
    }
    Ok(report)
}
