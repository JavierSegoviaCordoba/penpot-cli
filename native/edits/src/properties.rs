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

/// The component with another value in one of its properties.
pub fn with_value(component: &Value, at: usize, value: &str) -> Value {
    let mut all = component.get(key("variant-properties")).items().unwrap_or_default().to_vec();
    if let Some(Value::Map(property)) = all.get_mut(at) {
        Arc::make_mut(property).set(key("value"), value);
    }
    with(component, &[(key("variant-properties"), Value::vector(all))])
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

/// `prepare-property-value`
pub fn prepared(value: &str) -> Result<String> {
    let value = value.replace([',', '='], "");
    let value = value.trim();
    ensure!(
        value.encode_utf16().count() <= LONGEST,
        "a value of a property has no more than {LONGEST} letters"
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
