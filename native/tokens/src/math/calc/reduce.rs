// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `reduceExpression`: the number that the maths give, if their units can be put together.

use super::parser::Node;

pub struct Number<'a> {
    pub value: f64,
    unit: &'a str,
}

/// What kind of thing a unit measures is not looked at: two units are the same one or cannot be put together.
fn reduce(node: &Node) -> Option<Number<'_>> {
    match node {
        Node::Number { value, unit } => Some(Number { value: *value, unit }),
        Node::Group(nodes) => root(nodes),
        Node::Calc(nodes) => match nodes.as_slice() {
            [only] => reduce(only),
            _ => None,
        },
        Node::Maths(left, sign, right) => {
            let (left, right) = (reduce(left)?, reduce(right)?);
            let (unit, value) = match sign {
                '+' | '-' if left.unit != right.unit => return None,
                '+' => (left.unit, left.value + right.value),
                '-' => (left.unit, left.value - right.value),
                '/' if right.unit.is_empty() => (left.unit, left.value / right.value),
                '*' if left.unit.is_empty() => (right.unit, left.value * right.value),
                '*' if right.unit.is_empty() => (left.unit, left.value * right.value),
                _ => return None,
            };
            Some(Number { value, unit })
        }
        Node::Other | Node::Sign(_) | Node::Mark(_) => None,
    }
}

pub fn root(nodes: &[Node]) -> Option<Number<'_>> {
    if let [only] = nodes { reduce(only) } else { None }
}
