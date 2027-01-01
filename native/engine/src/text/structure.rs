// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `equal-structure?`.

use super::tree::children;
use crate::refused::{Refused, Result};
use crate::value::Value;

/// `equal-structure?`: whether every `:children` has as many things in both.
pub fn equal_structure(a: &Value, b: &Value) -> Result<bool> {
    if [a, b].iter().any(|value| matches!(value, Value::Shape(_) | Value::Tagged(_))) {
        return Err(Refused::new("a part of a text is not a plain map"));
    }
    if a.as_map().is_none() || b.as_map().is_none() {
        return Ok(same_type(a, b));
    }
    let (a, b) = (children(a)?, children(b)?);
    if a.len() != b.len() {
        return Ok(false);
    }
    for (a, b) in a.iter().zip(b) {
        if !equal_structure(a, b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `(= (type a) (type b))`. A list with nothing has a type of its own.
fn same_type(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(a), Value::List(b)) => a.is_empty() == b.is_empty(),
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::kw;

    fn with(children: Vec<Value>) -> Value {
        Value::map([(kw::CHILDREN, Value::vector(children))])
    }

    #[test]
    fn only_the_number_of_children_counts() {
        let piece = |text: &str| Value::map([(kw::TEXT, text.into())]);
        assert!(equal_structure(&with(vec![piece("John")]), &with(vec![piece("Doe")])).unwrap());
        assert!(!equal_structure(&with(vec![piece("John")]), &with(vec![])).unwrap());
        assert!(equal_structure(&with(vec![]), &piece("John")).unwrap());
        assert!(!equal_structure(&Value::Nil, &with(vec![])).unwrap());
    }
}
