// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The last line: how a command ended.

use serde_json::{Map, Value as Json, json};

use super::plain::plain;
use crate::ending::{State, Stopped};
use crate::ready::Ready;
use crate::write::Written;

/// What there is, without what there is not.
fn there(entries: impl IntoIterator<Item = (&'static str, Json)>) -> Json {
    let is_there = |value: &Json| !value.is_null() && value.as_array().is_none_or(|items| !items.is_empty());
    let entries = entries.into_iter().filter(|(_, value)| is_there(value));
    Json::Object(entries.map(|(key, value)| (key.to_owned(), value)).collect::<Map<_, _>>())
}

pub fn stopped(error: &anyhow::Error) -> Json {
    let Some(stopped) = error.downcast_ref::<Stopped>() else {
        // Every command says itself how it ended once something is sent, so here nothing was.
        return there([("state", json!(State::NothingWritten)), ("why", json!(format!("{error:#}")))]);
    };
    let problems = stopped.problems.iter().map(|problem| plain(&problem.to_value()));
    let conflicts = stopped.conflicts.iter().map(|odd| json!(odd));
    there([
        ("state", json!(stopped.state)),
        ("job", json!(stopped.job)),
        ("why", json!(stopped.why)),
        ("problems", Json::Array(problems.chain(conflicts).collect())),
    ])
}

pub fn written(written: &Written) -> Json {
    let mut answer = there([
        ("state", json!(written.state)),
        ("job", json!(written.job)),
        ("dropped", json!(written.dropped)),
    ]);
    answer["written"] = json!(written.written);
    answer
}

pub fn dry(problems: Vec<Json>, ready: &[Ready]) -> Json {
    let sends = ready.iter().map(|file| {
        there([
            ("id", json!(file.id.to_string())),
            ("name", json!(file.name)),
            ("mb", json!(file.mb())),
            ("parts", json!(file.messages.len())),
            ("whole", json!(file.whole)),
        ])
    });
    json!({ "state": State::DryRun, "problems": problems, "sends": sends.collect::<Vec<_>>() })
}
