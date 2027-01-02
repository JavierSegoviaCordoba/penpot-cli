// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `TokenStream`: the pieces of an expression.

use super::{Stop, object, quotes};

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    End,
    Sign(String),
    Number(f64),
    Bool(bool),
    Text(String),
    Paren(char),
    Bracket(char),
    Comma,
    Name(String),
    Semicolon,
}

pub const UNARY: [&str; 33] = [
    "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "sqrt", "cbrt", "log", "log2", "ln", "lg",
    "log10", "expm1", "log1p", "abs", "ceil", "floor", "round", "trunc", "-", "+", "exp", "not", "length", "!", "sign",
];
const NAMED_BINARY: [&str; 3] = ["and", "or", "in"];

pub struct Stream {
    text: Vec<char>,
    pub at: usize,
}

/// If JavaScript writes it in another way in upper and in lower case. It looks at each half of the characters that are two, which never change.
fn is_letter(c: char) -> bool {
    u32::from(c) < 0x10000 && !c.to_uppercase().eq(c.to_lowercase())
}

impl Stream {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            at: 0,
        }
    }

    fn get(&self, at: usize) -> Option<char> {
        self.text.get(at).copied()
    }

    fn slice(&self, from: usize, to: usize) -> String {
        self.text[from..to].iter().collect()
    }

    fn spaces(&mut self) -> bool {
        let from = self.at;
        while matches!(self.get(self.at), Some(' ' | '\t' | '\n' | '\r')) {
            self.at += 1;
        }
        self.at > from
    }

    fn note(&mut self) -> bool {
        if self.get(self.at) != Some('/') || self.get(self.at + 1) != Some('*') {
            return false;
        }
        // it looks for the end from the `/`, and the `*` of the beginning is never the one of the end
        let end = (self.at..self.text.len()).find(|i| self.get(*i) == Some('*') && self.get(i + 1) == Some('/'));
        self.at = end.map_or(self.text.len(), |i| i + 2);
        true
    }

    fn radix(&mut self) -> Option<Piece> {
        let from = self.at;
        if from + 2 >= self.text.len() || self.get(from) != Some('0') {
            return None;
        }
        let radix = match self.get(from + 1) {
            Some('x') => 16,
            Some('b') => 2,
            _ => return None,
        };
        let digits: Vec<u32> = self.text[from + 2..].iter().map_while(|c| c.to_digit(radix)).collect();
        if digits.is_empty() {
            return None;
        }
        self.at = from + 2 + digits.len();
        Some(Piece::Number(digits.iter().fold(0.0, |n, d| n * f64::from(radix) + f64::from(*d))))
    }

    fn number(&mut self) -> Option<Piece> {
        let from = self.at;
        let (mut at, mut dot, mut digits) = (from, false, false);
        while let Some(c) = self.get(at) {
            match c {
                '0'..='9' => digits = true,
                '.' if !dot => dot = true,
                _ => break,
            }
            at += 1;
        }
        if !digits {
            return None;
        }
        if matches!(self.get(at), Some('e' | 'E')) {
            let sign = usize::from(matches!(self.get(at + 1), Some('+' | '-')));
            let length = self.text[(at + 1 + sign).min(self.text.len())..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .count();
            if length > 0 {
                at += 1 + sign + length;
            }
        }
        self.at = at;
        Some(Piece::Number(crate::js::number::parse_float(&self.slice(from, at))))
    }

    fn sign(&mut self) -> Option<Piece> {
        let c = self.get(self.at)?;
        let next = self.get(self.at + 1);
        let sign = match c {
            '+' | '-' | '*' | '/' | '%' | '^' | '?' | ':' | '.' => c.to_string(),
            '∙' | '•' => "*".into(),
            '>' | '<' | '=' | '!' if next == Some('=') => format!("{c}="),
            '>' | '<' | '=' | '!' => c.to_string(),
            '|' if next == Some('|') => "||".into(),
            _ => return None,
        };
        self.at += if matches!(c, '∙' | '•') { 1 } else { sign.len() };
        Some(Piece::Sign(sign))
    }

    fn quoted(&mut self) -> Result<Option<Piece>, Stop> {
        let Some(quote @ ('"' | '\'')) = self.get(self.at) else {
            return Ok(None);
        };
        let from = self.at + 1;
        // one that nobody closes leaves the place after the last quote that was passed by
        while let Some(end) = (self.at + 1..self.text.len()).find(|i| self.get(*i) == Some(quote)) {
            self.at = end + 1;
            if self.get(end - 1) != Some('\\') {
                return Ok(Some(Piece::Text(quotes::read(&self.text[from..end])?)));
            }
            self.at = end;
        }
        if self.at >= from {
            self.at += 1;
        }
        Ok(None)
    }

    /// A word that begins with a letter and goes on with letters or with what `more` takes.
    fn word(&self, more: fn(char) -> bool) -> Option<String> {
        let length = self.text[self.at..]
            .iter()
            .enumerate()
            .take_while(|(i, c)| is_letter(**c) || *i > 0 && more(**c))
            .count();
        (length > 0).then(|| self.slice(self.at, self.at + length))
    }

    fn named_sign(&mut self) -> Option<Piece> {
        let word = self.word(|c| c == '_' || c.is_ascii_digit())?;
        let known = [&UNARY[..], &NAMED_BINARY, &object::WORDS]
            .iter()
            .any(|names| names.contains(&word.as_str()));
        known.then(|| {
            self.at += word.len();
            Piece::Sign(word)
        })
    }

    fn constant(&mut self) -> Option<Piece> {
        let word = self.word(|c| c == '_' || c == '.' || c.is_ascii_digit())?;
        let piece = match word.as_str() {
            "E" => Piece::Number(std::f64::consts::E),
            "PI" => Piece::Number(std::f64::consts::PI),
            "true" => Piece::Bool(true),
            "false" => Piece::Bool(false),
            _ => return None,
        };
        self.at += word.len();
        Some(piece)
    }

    fn name(&mut self) -> Option<Piece> {
        let from = self.at;
        let (mut at, mut has_letter) = (from, false);
        while let Some(c) = self.get(at) {
            if is_letter(c) {
                has_letter = true;
            } else if at == from && matches!(c, '$' | '_') {
                has_letter = c == '_';
            } else if at == from || !has_letter || c != '_' && !c.is_ascii_digit() {
                break;
            }
            at += 1;
        }
        has_letter.then(|| {
            self.at = at;
            Piece::Name(self.slice(from, at))
        })
    }

    pub fn next(&mut self) -> Result<Piece, Stop> {
        while self.at < self.text.len() && (self.spaces() || self.note()) {}
        if self.at >= self.text.len() {
            return Ok(Piece::End);
        }
        if let Some(piece) = self.radix().or_else(|| self.number()).or_else(|| self.sign()) {
            return Ok(piece);
        }
        if let Some(piece) = self.quoted()? {
            return Ok(piece);
        }
        let alone = match self.get(self.at) {
            Some(c @ ('(' | ')')) => Some(Piece::Paren(c)),
            Some(c @ ('[' | ']')) => Some(Piece::Bracket(c)),
            Some(',') => Some(Piece::Comma),
            Some(';') => Some(Piece::Semicolon),
            _ => None,
        };
        if let Some(piece) = alone {
            self.at += 1;
            return Ok(piece);
        }
        self.named_sign().or_else(|| self.constant()).or_else(|| self.name()).ok_or(Stop::Thrown)
    }
}
