// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether every copy is as its component when the update ends: `faults` of `penpot-cli.following`.

use std::collections::HashMap;

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::marks::Rules;
use penpot_checks::verify::{Declared, Look, Paint, Report, Tokens, faults};
use penpot_sync_engine::cljs::{Keyword, Uuid};
use penpot_sync_engine::model::Files;
use penpot_sync_engine::value::{Map, Value};
use penpot_tokens::color::Color;
use penpot_tokens::library::active_tokens;
use penpot_tokens::resolve::{Outcome, resolve};
use serde::Deserialize;

use crate::open::Open;
use crate::stopped::Stopped;

/// What a design says of itself, in a file of its own: its rules, and the attributes that somebody gave to some layers on purpose.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Said {
    pub rules: serde_json::Value,
    pub declared: HashMap<String, Vec<String>>,
}

pub struct Verify {
    rules: Rules,
    declared: Declared,
}

impl Verify {
    pub fn new(said: &Said) -> Result<Self> {
        let declared = said.declared.iter().filter_map(|(layer, attributes)| {
            let attributes = attributes.iter().map(|name| Keyword::new(name)).collect();
            Some((Uuid::parse(layer)?, attributes))
        });
        Ok(Self {
            rules: Rules::read(&value(&said.rules))?,
            declared: declared.collect(),
        })
    }
}

/// As `js->clj` with the keys as keywords.
fn value(json: &serde_json::Value) -> Value {
    use serde_json::Value as Json;
    match json {
        Json::Null => Value::Nil,
        Json::Bool(value) => (*value).into(),
        Json::Number(number) => number.as_f64().unwrap_or(f64::NAN).into(),
        Json::String(text) => text.as_str().into(),
        Json::Array(items) => Value::vector(items.iter().map(value).collect()),
        Json::Object(all) => Value::map(all.iter().map(|(key, one)| (Keyword::new(key), value(one)))),
    }
}

/// `{name {:resolved-value value}}`, or nil when the file has no tokens.
fn values_of_tokens(files: &Files, file: Uuid) -> Result<Value> {
    let Some(tokens) = active_tokens(files, file)? else {
        return Ok(Value::Nil);
    };
    let mut all = Map::default();
    for (name, outcome) in resolve(&tokens)? {
        match outcome {
            Outcome::Value(parsed) => {
                let token = Value::map([(Keyword::new("resolved-value"), parsed.value)]);
                all.insert(name.as_str().into(), token);
            }
            Outcome::Errors(_) => {}
            Outcome::Refused(why) => return Err(Stopped::unsupported(format!("the token \"{name}\": {why}"))),
        }
    }
    Ok(Value::Map(all.into()))
}

fn paint(written: &str) -> Option<Paint> {
    let color = Color::read_valid(written)?;
    Some(Paint {
        color: color.to_hex(),
        opacity: color.alpha,
    })
}

impl Verify {
    /// What is wrong in a file as `design` has it. `files`: what its tokens are worked out with.
    pub fn faults(&self, design: &Design, files: &Files, file: Uuid) -> Result<Report> {
        self.look(design, files, file, &self.declared)
    }

    /// The same when nobody has said yet that a layer is so on purpose.
    pub fn faults_of_before(&self, design: &Design, files: &Files, file: Uuid) -> Result<Report> {
        self.look(design, files, file, &Declared::default())
    }

    fn look(&self, design: &Design, files: &Files, file: Uuid, declared: &Declared) -> Result<Report> {
        let report = faults(Look {
            design,
            tokens: &Tokens::new(values_of_tokens(files, file)?, paint),
            declared,
            rules: &self.rules,
        })?;
        Ok(report)
    }
}

impl Open<'_> {
    pub fn faults(&self, verify: &Verify) -> Result<Report> {
        verify.faults(&self.design()?, &self.files, self.id)
    }
}
