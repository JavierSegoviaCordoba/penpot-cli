// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The properties of the variants of a component: `app.common.types.variant`.

use std::sync::Arc;

use anyhow::{Result, ensure};
use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::value::{Map, Value};

/// `property-max-length`
const LONGEST: usize = 60;

pub fn key(name: &str) -> Keyword {
    Keyword::new(name)
}

/// The name and the value of each one.
pub fn properties(component: &Value) -> Vec<(String, String)> {
    let text = |property: &Value, name: &str| property.get(key(name)).as_text().unwrap_or_default().to_owned();
    let all = component.get(key("variant-properties"));
    let all = all.items().unwrap_or_default();
    all.iter().map(|property| (text(property, "name"), text(property, "value"))).collect()
}

/// A map with some of its values changed.
pub fn with(value: &Value, others: &[(Keyword, Value)]) -> Value {
    let mut map = value.as_map().map_or_else(Map::default, Map::clone);
    for (key, value) in others {
        map.set(*key, value.clone());
    }
    Value::Map(Arc::new(map))
}

fn change(component: &Value, at: usize, name: &str, value: &str) -> Value {
    let mut all = component.get(key("variant-properties")).items().unwrap_or_default().to_vec();
    if let Some(Value::Map(property)) = all.get_mut(at) {
        Arc::make_mut(property).set(key(name), value);
    }
    with(component, &[(key("variant-properties"), Value::vector(all))])
}

/// The component with another value in one of its properties.
pub fn with_value(component: &Value, at: usize, value: &str) -> Value {
    change(component, at, "value", value)
}

/// The component with another name for one of its properties.
pub fn with_name(component: &Value, at: usize, name: &str) -> Value {
    change(component, at, "name", name)
}

/// The component with one more property.
pub fn with_new(component: &Value, name: &str, value: &str) -> Value {
    let mut all = component.get(key("variant-properties")).items().unwrap_or_default().to_vec();
    all.push(Value::map([(key("name"), name.into()), (key("value"), value.into())]));
    with(component, &[(key("variant-properties"), Value::vector(all))])
}

/// A text and the number in parentheses at its end: `split-base-name-and-number`.
pub fn base_and_number(text: &str) -> (&str, u32) {
    let inside = text.strip_suffix(')').and_then(|text| text.rsplit_once('('));
    let number = inside.filter(|(_, number)| !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()));
    match number.and_then(|(base, number)| Some((base, number.parse().ok()?))) {
        Some((base, number)) => (base.trim(), number),
        None => (text.trim(), 0),
    }
}

/// `update-number-in-repeated-item`: a name that nothing else has.
pub fn unique(taken: &[String], name: &str) -> String {
    let (base, mut number) = base_and_number(name);
    let taken: Vec<(&str, u32)> = taken.iter().map(|name| base_and_number(name)).collect();
    while taken.contains(&(base, number)) {
        number += 1;
    }
    if number == 0 { base.to_owned() } else { format!("{base} ({number})") }
}

/// `properties-to-name`
pub fn name_of(component: &Value) -> String {
    let values = properties(component).into_iter().map(|(_, value)| value);
    values.filter(|value| !value.is_empty()).collect::<Vec<_>>().join(", ")
}

/// The value that Penpot gives to the last property of a new variant.
pub fn next_value(variants: &[Value]) -> String {
    let all: Vec<_> = variants.iter().flat_map(properties).collect();
    let mut names: Vec<&str> = Vec::new();
    for (name, _) in &all {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let mut values: Vec<&str> = Vec::new();
    for (name, value) in &all {
        if Some(&name.as_str()) == names.last() && !values.contains(&value.as_str()) {
            values.push(value);
        }
    }
    format!("Value {}", values.len() + 1)
}

/// `sanitize-property-value`: what is too long is cut.
pub fn clipped(value: &str) -> String {
    let value = value.replace([',', '='], "");
    let mut units = 0;
    let short = |letter: &char| {
        units += letter.len_utf16();
        units <= LONGEST
    };
    value.trim().chars().take_while(short).collect::<String>().trim().to_owned()
}

/// `prepare-property-value`
pub fn prepared(value: &str) -> Result<String> {
    let value = value.replace([',', '='], "");
    let value = value.trim();
    ensure!(
        value.encode_utf16().count() <= LONGEST,
        "the name or the value of a property has no more than {LONGEST} letters"
    );
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variant(values: &[(&str, &str)]) -> Value {
        let property = |(name, value): &(&str, &str)| with(&Value::Nil, &[(key("name"), (*name).into()), (key("value"), (*value).into())]);
        let all = Value::vector(values.iter().map(property).collect());
        with(&Value::Nil, &[(key("variant-properties"), all)])
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        let taken = ["size".to_owned(), "size (1)".to_owned()];
        assert_eq!(unique(&taken, "size"), "size (2)");
        assert_eq!(unique(&taken, "state"), "state");
    }

    #[test]
    fn a_new_variant_counts_the_values_of_the_last_property() {
        let all = [
            variant(&[("size", "small"), ("state", "idle")]),
            variant(&[("size", "large"), ("state", "idle")]),
        ];
        assert_eq!(next_value(&all), "Value 2");
        assert_eq!(name_of(&with_value(&all[0], 1, "")), "small");
        assert_eq!(prepared(" a,b= ").unwrap(), "ab");
    }
}
