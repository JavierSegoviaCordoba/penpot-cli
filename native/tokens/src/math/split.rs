// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `splitMultiIntoSingleValues`: "8 / 4 * 7px 8 * 5px" are two values.

use crate::js::is_line_end;

const SIGNS: [char; 4] = ['+', '-', '*', '/'];

fn is_sign(part: &str) -> bool {
    matches!(part, "+" | "-" | "*" | "/")
}

/// If there is a `(` before `part` and a `)` after it, in the same line, anywhere that `part` is.
fn inside_group(part: &str, whole: &str) -> bool {
    if part.contains('(') {
        return true;
    }
    let found = |at: usize| {
        whole.get(at..).is_some_and(|rest| rest.starts_with(part))
            && whole[..at].chars().rev().take_while(|c| !is_line_end(*c)).any(|c| c == '(')
            && whole[at + part.len()..].chars().take_while(|c| !is_line_end(*c)).any(|c| c == ')')
    };
    whole.contains('(') && (0..=whole.len()).any(found)
}

pub fn split(text: &str) -> Vec<String> {
    let parts: Vec<&str> = text.split(' ').collect();
    let mut ends = Vec::new();
    let mut skip = false;
    for (i, part) in parts.iter().enumerate() {
        let left = if i > 0 { parts[i - 1] } else { "" };
        let right = parts.get(i + 1).copied().unwrap_or("");
        let one_value = is_sign(part)
            || is_sign(right) && is_sign(left)
            || left.is_empty() && is_sign(right)
            || right.is_empty() && is_sign(left)
            || parts.len() <= 1
            || part.ends_with(')') && is_sign(right)
            || inside_group(part, text);
        if one_value {
            continue;
        }
        if skip {
            skip = false;
        } else {
            ends.push(i);
            skip = !part.contains(SIGNS);
        }
    }
    if ends.is_empty() {
        return vec![text.into()];
    }
    ends.push(parts.len());
    let mut from = 0;
    let mut values = Vec::new();
    for end in ends {
        let value = parts[from.min(parts.len())..(end + 1).min(parts.len())].join(" ");
        if !value.is_empty() {
            values.push(value);
        }
        from = end + 1;
    }
    values
}
