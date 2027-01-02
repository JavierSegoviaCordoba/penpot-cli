// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `ParserState`: the steps of an expression, in the order in which they are done.

use std::rc::Rc;

use super::stream::{Piece, Stream, UNARY};
use super::{Stop, object};

#[derive(Clone, Debug)]
pub enum Step {
    Number(f64),
    Bool(bool),
    Text(Rc<str>),
    /// What a name has.
    Name(String),
    Unary(String),
    Binary(String),
    Choice,
    Call(usize),
    /// Steps that are only done if they are needed.
    Later(Vec<Step>),
    List(usize),
    Member(String),
    /// A function with so many names, which the expression makes.
    Function(usize),
    /// The end of a sentence: what it gave is not used.
    Forget,
}

type Done = Result<(), Stop>;

struct Parser {
    stream: Stream,
    current: Piece,
    next: Piece,
    saved: (usize, Piece, Piece),
}

pub fn parse(text: &str) -> Result<Vec<Step>, Stop> {
    let mut stream = Stream::new(text);
    let next = stream.next()?;
    let mut parser = Parser {
        stream,
        current: Piece::End,
        next,
        saved: (0, Piece::End, Piece::End),
    };
    let mut steps = Vec::new();
    parser.expression(&mut steps)?;
    parser.expect(&Piece::End)?;
    Ok(steps)
}

fn is_prefix(piece: &Piece) -> bool {
    matches!(piece, Piece::Sign(sign) if UNARY.contains(&sign.as_str()) || object::WORDS.contains(&sign.as_str()))
}

impl Parser {
    fn advance(&mut self) -> Done {
        let next = self.stream.next()?;
        self.current = std::mem::replace(&mut self.next, next);
        Ok(())
    }

    fn accept_if(&mut self, accepts: impl Fn(&Piece) -> bool) -> Result<bool, Stop> {
        if accepts(&self.next) {
            self.advance()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn accept(&mut self, piece: &Piece) -> Result<bool, Stop> {
        self.accept_if(|next| next == piece)
    }

    fn accept_sign(&mut self, signs: &[&str]) -> Result<bool, Stop> {
        self.accept_if(|next| matches!(next, Piece::Sign(sign) if signs.contains(&sign.as_str())))
    }

    fn expect(&mut self, piece: &Piece) -> Done {
        if self.accept(piece)? { Ok(()) } else { Err(Stop::Thrown) }
    }

    fn current_sign(&self) -> String {
        if let Piece::Sign(sign) = &self.current {
            sign.clone()
        } else {
            String::new()
        }
    }

    fn atom(&mut self, steps: &mut Vec<Step>) -> Done {
        if self.accept_if(|next| matches!(next, Piece::Name(_)) || is_prefix(next))? {
            let (Piece::Name(name) | Piece::Sign(name)) = self.current.clone() else {
                return Err(Stop::Thrown);
            };
            steps.push(Step::Name(name));
        } else if self.accept_if(|next| matches!(next, Piece::Number(_) | Piece::Bool(_) | Piece::Text(_)))? {
            steps.push(match &self.current {
                Piece::Number(n) => Step::Number(*n),
                Piece::Bool(b) => Step::Bool(*b),
                Piece::Text(text) => Step::Text(text.as_str().into()),
                _ => return Err(Stop::Thrown),
            });
        } else if self.accept(&Piece::Paren('('))? {
            self.expression(steps)?;
            self.expect(&Piece::Paren(')'))?;
        } else if self.accept(&Piece::Bracket('['))? {
            let count = self.list(steps, &Piece::Bracket(']'))?;
            steps.push(Step::List(count));
        } else {
            return Err(Stop::Thrown);
        }
        Ok(())
    }

    fn expression(&mut self, steps: &mut Vec<Step>) -> Done {
        let mut own = Vec::new();
        if self.sentences(steps, &mut own)? {
            return Ok(());
        }
        self.assignment(&mut own)?;
        if !self.sentences(steps, &mut own)? {
            steps.append(&mut own);
        }
        Ok(())
    }

    /// `parseUntilEndStatement`: what goes before a `;` and what goes after it are done together, later.
    fn sentences(&mut self, steps: &mut Vec<Step>, own: &mut Vec<Step>) -> Result<bool, Stop> {
        if !self.accept(&Piece::Semicolon)? {
            return Ok(false);
        }
        if self.next != Piece::End {
            if self.next != Piece::Paren(')') {
                own.push(Step::Forget);
            }
            self.expression(own)?;
        }
        steps.push(Step::Later(std::mem::take(own)));
        Ok(true)
    }

    /// The things between commas, until `end`.
    fn list(&mut self, steps: &mut Vec<Step>, end: &Piece) -> Result<usize, Stop> {
        let mut count = 0;
        while !self.accept(end)? {
            self.expression(steps)?;
            count += 1;
            while self.accept(&Piece::Comma)? {
                self.expression(steps)?;
                count += 1;
            }
        }
        Ok(count)
    }

    fn assignment(&mut self, steps: &mut Vec<Step>) -> Done {
        self.conditional(steps)?;
        while self.accept_sign(&["="])? {
            let (mut body, target) = (Vec::new(), steps.pop());
            match target {
                Some(Step::Call(count)) => {
                    // the names of the function and of what it is given, which were read as what they have
                    for step in steps.iter_mut().rev().take(count + 1) {
                        if let Step::Name(name) = step {
                            *step = Step::Text(name.as_str().into());
                        }
                    }
                    self.assignment(&mut body)?;
                    steps.extend([Step::Later(body), Step::Function(count)]);
                }
                Some(Step::Name(name) | Step::Member(name)) => {
                    self.assignment(&mut body)?;
                    steps.extend([Step::Text(name.into()), Step::Later(body), Step::Binary("=".into())]);
                }
                _ => return Err(Stop::Thrown),
            }
        }
        Ok(())
    }

    fn conditional(&mut self, steps: &mut Vec<Step>) -> Done {
        self.or(steps)?;
        while self.accept_sign(&["?"])? {
            let (mut yes, mut no) = (Vec::new(), Vec::new());
            self.conditional(&mut yes)?;
            self.expect(&Piece::Sign(":".into()))?;
            self.conditional(&mut no)?;
            steps.extend([Step::Later(yes), Step::Later(no), Step::Choice]);
        }
        Ok(())
    }

    fn or(&mut self, steps: &mut Vec<Step>) -> Done {
        self.and(steps)?;
        while self.accept_sign(&["or"])? {
            let mut other = Vec::new();
            self.and(&mut other)?;
            steps.extend([Step::Later(other), Step::Binary("or".into())]);
        }
        Ok(())
    }

    fn and(&mut self, steps: &mut Vec<Step>) -> Done {
        self.comparison(steps)?;
        while self.accept_sign(&["and"])? {
            let mut other = Vec::new();
            self.comparison(&mut other)?;
            steps.extend([Step::Later(other), Step::Binary("and".into())]);
        }
        Ok(())
    }

    fn binary(&mut self, steps: &mut Vec<Step>, signs: &[&str], side: fn(&mut Self, &mut Vec<Step>) -> Done) -> Done {
        side(self, steps)?;
        while self.accept_sign(signs)? {
            let sign = self.current_sign();
            side(self, steps)?;
            steps.push(Step::Binary(sign));
        }
        Ok(())
    }

    fn comparison(&mut self, steps: &mut Vec<Step>) -> Done {
        self.binary(steps, &["==", "!=", "<", "<=", ">=", ">", "in"], Self::sum)
    }

    fn sum(&mut self, steps: &mut Vec<Step>) -> Done {
        self.binary(steps, &["+", "-", "||"], Self::term)
    }

    fn term(&mut self, steps: &mut Vec<Step>) -> Done {
        self.binary(steps, &["*", "/", "%"], Self::factor)
    }

    fn restore(&mut self) {
        (self.stream.at, self.current, self.next) = self.saved.clone();
    }

    fn factor(&mut self, steps: &mut Vec<Step>) -> Done {
        self.saved = (self.stream.at, self.current.clone(), self.next.clone());
        if !self.accept_if(is_prefix)? {
            return self.exponential(steps);
        }
        let sign = self.current_sign();
        if sign != "-" && sign != "+" {
            match self.next {
                Piece::Paren('(') => {
                    self.restore();
                    return self.exponential(steps);
                }
                Piece::Semicolon | Piece::Comma | Piece::End | Piece::Paren(')') => {
                    self.restore();
                    return self.atom(steps);
                }
                _ => {}
            }
        }
        self.factor(steps)?;
        steps.push(Step::Unary(sign));
        Ok(())
    }

    fn exponential(&mut self, steps: &mut Vec<Step>) -> Done {
        self.call(steps)?;
        while self.accept_sign(&["!"])? {
            steps.push(Step::Unary("!".into()));
        }
        while self.accept_sign(&["^"])? {
            self.factor(steps)?;
            steps.push(Step::Binary("^".into()));
        }
        Ok(())
    }

    fn call(&mut self, steps: &mut Vec<Step>) -> Done {
        if self.accept_if(is_prefix)? {
            let sign = self.current_sign();
            self.atom(steps)?;
            steps.push(Step::Unary(sign));
            return Ok(());
        }
        self.member(steps)?;
        while self.accept(&Piece::Paren('('))? {
            let count = self.list(steps, &Piece::Paren(')'))?;
            steps.push(Step::Call(count));
        }
        Ok(())
    }

    fn member(&mut self, steps: &mut Vec<Step>) -> Done {
        self.atom(steps)?;
        loop {
            if self.accept_sign(&["."])? {
                let Piece::Name(name) = self.next.clone() else {
                    return Err(Stop::Thrown);
                };
                self.advance()?;
                steps.push(Step::Member(name));
            } else if self.accept(&Piece::Bracket('['))? {
                self.expression(steps)?;
                self.expect(&Piece::Bracket(']'))?;
                steps.push(Step::Binary("[".into()));
            } else {
                return Ok(());
            }
        }
    }
}
