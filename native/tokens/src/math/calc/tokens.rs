// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `Tokenizer`: the pieces of a text with maths of CSS. Spaces and notes are left out, as they only matter to write it again.

use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Word(String),
    Text,
    Sign(char),
    Mark(char),
    /// A `(` with a space or a note before it: it is never the one of a function.
    SpacedParen,
}

#[derive(Clone, Copy)]
enum State {
    Scan,
    Word,
    Minus,
    Plus,
    Slash,
}

/// What the piece before was. Spaces count, as `1 -2` are two numbers and `1-2` is a difference.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    Word,
    Other,
}

struct Tokens {
    text: Vec<char>,
    at: usize,
    start: usize,
    last: Last,
    spaced: bool,
    pieces: VecDeque<Piece>,
}

fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0c' | '\r' | ' ')
}

fn is_number(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit() || c == '.')
}

fn closing(c: char) -> char {
    match c {
        '(' => ')',
        '{' => '}',
        _ => ']',
    }
}

impl Tokens {
    fn get(&self, at: usize) -> Option<char> {
        self.text.get(at).copied()
    }

    /// The piece ends before `at`.
    fn end(&mut self, piece: Option<Piece>) {
        self.last = if matches!(piece, Some(Piece::Word(_))) {
            Last::Word
        } else {
            Last::Other
        };
        let spaced = std::mem::replace(&mut self.spaced, piece.is_none());
        self.pieces.extend(piece.map(|piece| {
            if spaced && piece == Piece::Mark('(') {
                Piece::SpacedParen
            } else {
                piece
            }
        }));
        self.start = self.at;
    }

    fn end_word(&mut self) {
        let word = self.text[self.start..self.at].iter().collect();
        self.end(Some(Piece::Word(word)));
    }

    /// Goes to the bracket that closes, `at` being inside.
    fn skip_brackets(&mut self, mut end: char) {
        let mut open = Vec::new();
        while let Some(c) = self.get(self.at) {
            if c == end {
                match open.pop() {
                    Some(before) => end = before,
                    None => return,
                }
            } else if matches!(c, '{' | '[' | '(') {
                open.push(end);
                end = closing(c);
            }
            self.at += 1;
        }
    }

    fn skip_text(&mut self, quote: char) {
        self.at += 1;
        while let Some(c) = self.get(self.at) {
            if c == '\\' {
                self.at += 1;
            } else if c == quote {
                self.at += 1;
                break;
            }
            self.at += 1;
        }
        self.at = self.at.min(self.text.len());
        self.end(Some(Piece::Text));
    }

    fn skip_note(&mut self) {
        while let Some(c) = self.get(self.at) {
            self.at += 1;
            if c == '*' {
                let next = self.get(self.at);
                self.at += usize::from(next.is_some());
                if next == Some('/') {
                    break;
                }
            }
        }
        self.end(None);
    }

    fn scan(&mut self) -> State {
        let Some(c) = self.get(self.at) else { return State::Scan };
        self.at += 1;
        match c {
            _ if is_space(c) => {
                while self.get(self.at).is_some_and(is_space) {
                    self.at += 1;
                }
                self.end(None);
            }
            '"' | '\'' => {
                self.at -= 1;
                self.skip_text(c);
            }
            '/' => return State::Slash,
            '-' => return State::Minus,
            '+' => return State::Plus,
            '*' => self.end(Some(Piece::Sign('*'))),
            '(' | ')' | ',' => self.end(Some(Piece::Mark(c))),
            '[' | '{' => {
                self.skip_brackets(closing(c));
                self.at = (self.at + 1).min(self.text.len());
                return State::Word;
            }
            _ => return State::Word,
        }
        State::Scan
    }

    fn word(&mut self) -> State {
        while let Some(c) = self.get(self.at) {
            match c {
                '(' | ')' | ',' | '+' | '*' | '/' | '"' | '\'' => break,
                _ if is_space(c) => break,
                '-' => {
                    let first = self.get(self.start);
                    if is_number(first) || matches!(first, Some('-' | '+')) && is_number(self.get(self.start + 1)) {
                        self.end_word();
                        self.at += 1;
                        return State::Minus;
                    }
                }
                '{' | '[' => {
                    self.at += 1;
                    self.skip_brackets(closing(c));
                }
                _ => {}
            }
            self.at = (self.at + 1).min(self.text.len());
        }
        self.end_word();
        State::Scan
    }

    fn step(&mut self, state: State) -> State {
        let next = self.get(self.at);
        match state {
            State::Scan => return self.scan(),
            State::Word => return self.word(),
            State::Minus => {
                if self.last != Last::Word && next.is_some_and(|c| c == '-' || is_number(Some(c)) || c.is_ascii_alphabetic()) {
                    self.at += 1;
                    return State::Word;
                }
                self.end(Some(Piece::Sign('-')));
            }
            State::Plus => {
                if self.last != Last::Word && is_number(next) {
                    self.at += 1;
                    return State::Word;
                }
                self.end(Some(Piece::Sign('+')));
            }
            State::Slash => {
                if next == Some('*') {
                    self.at += 1;
                    self.skip_note();
                } else {
                    self.end(Some(Piece::Sign('/')));
                }
            }
        }
        State::Scan
    }
}

pub fn pieces(text: &str) -> VecDeque<Piece> {
    let mut tokens = Tokens {
        text: text.chars().collect(),
        at: 0,
        start: 0,
        last: Last::Other,
        spaced: false,
        pieces: VecDeque::new(),
    };
    let mut state = State::Scan;
    while tokens.at < tokens.text.len() || !matches!(state, State::Scan) {
        state = tokens.step(state);
    }
    tokens.pieces
}
