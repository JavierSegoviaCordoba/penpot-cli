// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `Parser`: puts together what is at each side of a sign. It is done as there, step by step, as it does not always follow the order of the maths.

use super::tokens::{Piece, pieces};

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Number {
        value: f64,
        unit: String,
    },
    /// A word, a text between quotes, or a function that gives no number.
    Other,
    Sign(char),
    Mark(char),
    Group(Vec<Node>),
    Calc(Vec<Node>),
    Maths(Box<Node>, char, Box<Node>),
}

const UNITS: [&str; 30] = [
    "em", "ex", "ch", "rem", "vw", "vh", "vmin", "vmax", "px", "mm", "cm", "in", "pt", "pc", "q", "vm", "deg", "grad", "turn", "rad", "s", "ms",
    "hz", "khz", "dpi", "dpcm", "dppm", "fr", "%", "",
];

fn strength(sign: char) -> u8 {
    if matches!(sign, '*' | '/') { 3 } else { 2 }
}

/// `postcss-value-parser/unit`: the number that a word begins with, and the rest.
fn number_and_unit(word: &str) -> Option<(&str, &str)> {
    let bytes = word.as_bytes();
    let (mut at, mut dot, mut exponent, mut has_number) = (0, false, None, false);
    while let Some(c) = bytes.get(at) {
        match c {
            b'0'..=b'9' => has_number = true,
            b'e' | b'E' if exponent.is_none() => exponent = Some(at),
            b'.' if !dot => dot = true,
            b'+' | b'-' if at == 0 => {}
            _ => break,
        }
        at += 1;
    }
    if exponent.map_or(0, |e| e + 1) == at && at > 0 {
        at -= 1;
    }
    has_number.then(|| word.split_at(at))
}

fn word(text: &str) -> Node {
    let Some((number, unit)) = number_and_unit(text) else {
        return Node::Other;
    };
    let unit = unit.to_lowercase();
    if UNITS.contains(&unit.as_str()) {
        Node::Number {
            value: crate::js::number::parse_float(number),
            unit,
        }
    } else {
        Node::Other
    }
}

fn may_be_function(text: &str) -> bool {
    let mut chars = text.chars();
    let starts = |c: char| !matches!(c, '+' | '0'..='9' | '.');
    match chars.next() {
        Some('-') => chars.next().is_some_and(starts),
        Some(c) => starts(c),
        None => false,
    }
}

fn is_calc(name: &str) -> bool {
    let name = name.to_lowercase();
    ["calc", "-webkit-calc", "-mox-calc"].iter().any(|start| name.starts_with(start))
}

/// Joins the last three. False when they are not two things with a sign in the middle.
fn join(nodes: &mut Vec<Node>) -> bool {
    let is_thing = |node: &Node| !matches!(node, Node::Sign(_) | Node::Mark(_));
    let [.., left, Node::Sign(sign), right] = nodes.as_slice() else {
        return false;
    };
    if !is_thing(left) || !is_thing(right) {
        return false;
    }
    let sign = *sign;
    let right = nodes.pop();
    nodes.pop();
    if let (Some(left), Some(right)) = (nodes.pop(), right) {
        nodes.push(Node::Maths(Box::new(left), sign, Box::new(right)));
    }
    true
}

fn join_before(nodes: &mut Vec<Node>, next: Option<char>) {
    if let [.., _, Node::Sign(sign), _] = nodes.as_slice()
        && next.is_none_or(|next| strength(next) <= strength(*sign))
    {
        join(nodes);
    }
}

enum Open {
    Group,
    Calc,
    Function,
}

fn close(open: Open, nodes: Vec<Node>) -> Node {
    match open {
        Open::Group => Node::Group(nodes),
        Open::Calc => Node::Calc(nodes),
        Open::Function => Node::Other,
    }
}

pub fn parse(text: &str) -> Vec<Node> {
    let mut pieces = pieces(text);
    let mut nodes = Vec::new();
    let mut outside: Vec<(Open, Vec<Node>)> = Vec::new();
    while let Some(piece) = pieces.pop_front() {
        match piece {
            Piece::Word(name) => {
                if may_be_function(&name) && pieces.front() == Some(&Piece::Mark('(')) {
                    pieces.pop_front();
                    outside.push((if is_calc(&name) { Open::Calc } else { Open::Function }, std::mem::take(&mut nodes)));
                } else {
                    nodes.push(word(&name));
                }
            }
            Piece::Text => nodes.push(Node::Other),
            Piece::Sign(sign) => {
                join_before(&mut nodes, Some(sign));
                nodes.push(Node::Sign(sign));
            }
            Piece::Mark('(') | Piece::SpacedParen => {
                join_before(&mut nodes, None);
                outside.push((Open::Group, std::mem::take(&mut nodes)));
            }
            Piece::Mark(mark) => {
                join_before(&mut nodes, None);
                while join(&mut nodes) {}
                match outside.pop() {
                    Some((open, before)) if mark == ')' => {
                        let inside = std::mem::replace(&mut nodes, before);
                        nodes.push(close(open, inside));
                    }
                    other => {
                        outside.extend(other);
                        nodes.push(Node::Mark(mark));
                    }
                }
            }
        }
    }
    while join(&mut nodes) {}
    // what was never closed: only what is inside of the last one is joined
    while let Some((open, before)) = outside.pop() {
        let inside = std::mem::replace(&mut nodes, before);
        nodes.push(close(open, inside));
    }
    nodes
}
