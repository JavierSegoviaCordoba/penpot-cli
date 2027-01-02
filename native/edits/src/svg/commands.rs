// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The letters and the numbers of some path data: `Parser` of parser.js, which adds the digits of a number one by one.

use anyhow::{Context, Result, bail, ensure};

/// A letter and its numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub letter: u8,
    pub numbers: Vec<f64>,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

const fn count(letter: u8) -> Option<usize> {
    match letter.to_ascii_uppercase() {
        b'Z' => Some(0),
        b'H' | b'V' => Some(1),
        b'M' | b'L' | b'T' => Some(2),
        b'S' | b'Q' => Some(4),
        b'C' => Some(6),
        b'A' => Some(7),
        _ => None,
    }
}

pub fn read(text: &str) -> Result<Vec<Command>> {
    let mut reader = Reader {
        text: text.as_bytes(),
        at: 0,
    };
    let mut commands: Vec<Command> = Vec::new();
    reader.skip_spaces();
    while let Some(letter) = reader.peek() {
        let at = reader.at;
        let command = reader.command(commands.last().map(|last| last.letter));
        commands.push(command.with_context(|| format!("d is not a path: look at \"{}\", letter {at}", char::from(letter)))?);
    }
    let first = commands.first().map(|first| first.letter.to_ascii_uppercase());
    ensure!(first == Some(b'M'), "d has to start with M");
    Ok(commands)
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn command(&mut self, last: Option<u8>) -> Result<Command> {
        let letter = self.peek().context("nothing there")?;
        let letter = if count(letter).is_some() {
            self.at += 1;
            letter
        } else {
            // More numbers of the same letter. The ones after a start are lines.
            match last {
                Some(b'M') => b'L',
                Some(b'm') => b'l',
                Some(last) if !last.eq_ignore_ascii_case(&b'z') => last,
                _ => bail!("no such letter"),
            }
        };
        let of_an_arc = letter.eq_ignore_ascii_case(&b'a');
        let numbers = (0..count(letter).unwrap_or_default()).map(|number| match number {
            3 | 4 if of_an_arc => self.flag(),
            _ => self.number(),
        });
        let numbers = numbers.collect::<Result<_>>()?;
        if letter.eq_ignore_ascii_case(&b'z') {
            self.skip_spaces();
        }
        Ok(Command { letter, numbers })
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\t' | b'\r' | 0x0c)) {
            self.at += 1;
        }
    }

    fn skip_comma(&mut self) {
        self.skip_spaces();
        if self.peek() == Some(b',') {
            self.at += 1;
            self.skip_spaces();
        }
    }

    fn digits(&mut self) -> Vec<f64> {
        let mut digits = Vec::new();
        while let Some(digit) = self.peek().filter(u8::is_ascii_digit) {
            digits.push(f64::from(digit - b'0'));
            self.at += 1;
        }
        digits
    }

    fn sign(&mut self) -> f64 {
        let sign = self.peek();
        if matches!(sign, Some(b'+' | b'-')) {
            self.at += 1;
        }
        if sign == Some(b'-') { -1.0 } else { 1.0 }
    }

    fn number(&mut self) -> Result<f64> {
        self.skip_spaces();
        let sign = self.sign();
        let is_start = |letter: u8| letter.is_ascii_digit() || letter == b'.';
        ensure!(self.peek().is_some_and(is_start), "a number is missing");
        let (mut whole, mut multiplier) = (0.0, 1.0);
        for digit in self.digits().iter().rev() {
            whole += multiplier * digit;
            multiplier *= 10.0;
        }
        let (mut part, mut divider) = (0.0, 1.0);
        if self.peek() == Some(b'.') {
            self.at += 1;
            let digits = self.digits();
            ensure!(!digits.is_empty(), "a number ends with a dot");
            for digit in digits {
                divider *= 10.0;
                part += digit / divider;
            }
        }
        let mut number = (whole + part) * sign;
        if matches!(self.peek(), Some(b'e' | b'E')) && self.at + 1 < self.text.len() {
            self.at += 1;
            let sign = self.sign();
            let digits = self.digits();
            ensure!(!digits.is_empty(), "a number has no exponent");
            let exponent = digits.iter().fold(0.0, |exponent, digit| exponent * 10.0 + digit);
            number *= libm::pow(10.0, sign * exponent);
        }
        self.skip_comma();
        Ok(number)
    }

    /// The flags of an arc can go together, as in `a4 4 0 018 0`.
    fn flag(&mut self) -> Result<f64> {
        let flag = match self.peek() {
            Some(b'0') => 0.0,
            Some(b'1') => 1.0,
            _ => bail!("a flag of an arc is 0 or 1"),
        };
        self.at += 1;
        self.skip_comma();
        Ok(flag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> Vec<(char, Vec<f64>)> {
        let commands = read(text).unwrap().into_iter();
        commands.map(|command| (char::from(command.letter), command.numbers)).collect()
    }

    #[test]
    fn numbers_go_with_or_without_something_between() {
        let lines = all("M1-2.5.5,3 l 1e1 2z");
        let expected = [('M', vec![1.0, -2.5]), ('L', vec![0.5, 3.0]), ('l', vec![10.0, 2.0]), ('z', Vec::new())];
        assert_eq!(lines, expected);
    }

    #[test]
    fn the_flags_of_an_arc_go_together() {
        let lines = all("m0 0a4 4 0 018 0");
        assert_eq!(lines[1].1, [4.0, 4.0, 0.0, 0.0, 1.0, 8.0, 0.0]);
    }

    #[test]
    fn what_is_not_a_path_is_an_error() {
        for text in ["", "L0 0", "M0", "M0 0 x", "M0 0z5", "M0 0a4 4 0 2 1 8 0"] {
            assert!(read(text).is_err(), "{text}");
        }
    }
}
