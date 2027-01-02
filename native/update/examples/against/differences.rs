// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is not the same in two pages.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Shape, Value};

#[derive(Default)]
pub struct Differences {
    layers: usize,
    compared: usize,
    /// How many layers, the greatest difference of a number, and the first ones.
    attributes: BTreeMap<&'static str, (usize, f64, Vec<String>)>,
}

/// The greatest difference between the numbers of two values, or nothing when something else is different.
fn apart(one: &Value, other: &Value) -> Option<f64> {
    if one == other {
        return Some(0.0);
    }
    fn most(pairs: impl Iterator<Item = (Value, Value)>) -> Option<f64> {
        pairs
            .map(|(one, other)| apart(&one, &other))
            .try_fold(0.0, |most, by| Some(f64::max(most, by?)))
    }
    match (one, other) {
        (Value::Number(a), Value::Number(b)) => Some((a - b).abs()),
        (Value::Point(a), Value::Point(b)) => Some((a.x - b.x).abs().max((a.y - b.y).abs())),
        (Value::Rect(a), Value::Rect(b)) => Some(a.numbers().into_iter().zip(b.numbers()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)),
        (Value::Matrix(a), Value::Matrix(b)) => Some(
            [a.a - b.a, a.b - b.b, a.c - b.c, a.d - b.d, a.e - b.e, a.f - b.f]
                .map(f64::abs)
                .into_iter()
                .fold(0.0, f64::max),
        ),
        (Value::Path(a), Value::Path(b)) if a.len() == b.len() => {
            let number = |bytes: &[u8]| f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            let pairs = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
            Some(
                pairs
                    .filter(|(a, b)| a != b)
                    .map(|(a, b)| (number(a) - number(b)).abs())
                    .fold(0.0, f64::max),
            )
        }
        (Value::Map(a), Value::Map(b)) if a.len() == b.len() => most(
            a.iter()
                .map(|(key, value)| (value.clone(), b.find(key).cloned().unwrap_or(Value::Bool(value.is_nil())))),
        ),
        (one, other) => {
            let (one, other) = (one.items()?, other.items()?);
            (one.len() == other.len()).then_some(())?;
            most(one.iter().cloned().zip(other.iter().cloned()))
        }
    }
}

/// Where two values stop being the same, and what each one has there.
fn first_apart(one: &Value, other: &Value) -> String {
    let inside = |key: String, one: &Value, other: &Value| format!("{key} {}", first_apart(one, other));
    if let (Value::Map(a), Value::Map(b)) = (one, other)
        && let Some((key, _)) = a.iter().chain(b.iter()).find(|(key, _)| a.find(key) != b.find(key))
    {
        let of = |map: &Map| map.find(key).cloned().unwrap_or_default();
        return inside(format!("{key:?}"), &of(a), &of(b));
    }
    if let (Some(a), Some(b)) = (one.items(), other.items())
        && a.len() == b.len()
        && let Some(at) = (0..a.len()).find(|at| a[*at] != b[*at])
    {
        return inside(at.to_string(), &a[at], &b[at]);
    }
    let short = |value: &Value| format!("{value:?}").chars().take(160).collect::<String>();
    format!("ours {} theirs {}", short(one), short(other))
}

/// The ids of the shadows that come from a token are made on the spot.
fn without_ids(shadows: &Value) -> Value {
    let plain = shadows.items().unwrap_or_default().iter().map(|shadow| {
        let mut shadow = shadow.clone();
        if let Value::Map(map) = &mut shadow {
            Arc::make_mut(map).remove(&kw::ID.into());
        }
        shadow
    });
    Value::vector(plain.collect())
}

fn compare_layer(id: Uuid, ours: &Shape, theirs: &Shape, all: &mut Differences) {
    let mut keys: Vec<Keyword> = ours.attributes().iter().chain(theirs.attributes().iter()).map(|(key, _)| *key).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut different = false;
    for key in keys {
        let (mut one, mut other) = (ours.get(key), theirs.get(key));
        if key.name() == "shadow" {
            (one, other) = (without_ids(&one), without_ids(&other));
        }
        let by = apart(&one, &other);
        if by == Some(0.0) {
            continue;
        }
        different = true;
        let (count, most, first) = all.attributes.entry(key.name()).or_default();
        *count += 1;
        *most = most.max(by.unwrap_or(f64::INFINITY));
        if first.len() < 3 {
            first.push(format!("{id} {}", first_apart(&one, &other)));
        }
    }
    all.layers += usize::from(different);
}

impl Differences {
    pub fn is_none(&self) -> bool {
        self.attributes.is_empty()
    }

    /// Whether only numbers are different, and by less than two runs of the page in the same file: up to 0.0176 were measured.
    #[allow(dead_code)]
    pub fn is_noise(&self) -> bool {
        let layers = |name: &&str| matches!(*name, "missing" | "not there");
        !self.attributes.keys().any(layers) && self.attributes.values().all(|(_, most, _)| *most < 0.02)
    }
}

pub fn compare(ours: &Objects, theirs: &Objects, all: &mut Differences) {
    for id in theirs.ids() {
        all.compared += 1;
        match (ours.get(id), theirs.get(id)) {
            (Some(ours), Some(theirs)) => compare_layer(id, ours, theirs, all),
            _ => all.attributes.entry("missing").or_default().0 += 1,
        }
    }
    let more = ours.ids().filter(|id| !theirs.contains(*id)).count();
    if more > 0 {
        all.attributes.entry("not there").or_default().0 += more;
    }
}

impl fmt::Display for Differences {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} of {} layers different", self.layers, self.compared)?;
        for (name, (count, most, first)) in &self.attributes {
            write!(out, "\n   {name}: {count}, at most {most:.3e}")?;
            if std::env::var_os("SHOW").is_some() {
                first.iter().try_for_each(|one| write!(out, "\n      {one}"))?;
            }
        }
        Ok(())
    }
}
