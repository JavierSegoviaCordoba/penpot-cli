// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `evaluate`: does the steps of an expression.

use std::collections::HashMap;
use std::rc::Rc;

use super::parser::Step;
use super::signs::binary;
use super::thing::Thing;
use super::{Stop, library, object};

/// The names that an expression gives to things, in the place where they are seen.
type Scope<'a> = HashMap<String, Thing<'a>>;

/// A function that the expression makes: it sees the names of the place where it was made.
#[derive(Clone)]
struct Own<'a> {
    names: Rc<[String]>,
    body: Thing<'a>,
    scope: usize,
}

const MOST_STEPS: usize = 1_000_000;
const MOST_DEPTH: usize = 200;

#[derive(Default)]
struct Machine<'a> {
    scopes: Vec<Scope<'a>>,
    own: Vec<Own<'a>>,
    steps: usize,
    depth: usize,
}

type Answer<'a> = Result<Thing<'a>, Stop>;

impl<'a> Machine<'a> {
    /// `resolveExpression`: what was left for later is done with the names of where it is used.
    fn done(&mut self, thing: Thing<'a>, scope: usize) -> Answer<'a> {
        let Thing::Later(steps) = thing else { return Ok(thing) };
        if self.depth == MOST_DEPTH {
            return Err(Stop::Unported("too many functions inside of others"));
        }
        self.depth += 1;
        let answer = self.evaluate(steps, scope);
        self.depth -= 1;
        answer
    }

    /// `isAllowedFunc`: a function of the library, the last one that the expression made, or one of `Math` that is in a list with a name.
    fn may_call(&self, thing: &Thing, scope: usize) -> bool {
        let listed = || {
            self.scopes[scope]
                .values()
                .any(|value| matches!(value, Thing::List(items) if items.contains(thing)))
        };
        match thing {
            Thing::Function(name) => library::is_registered(name) || library::is_maths(name) && listed(),
            Thing::Own(at) => at + 1 == self.own.len(),
            _ => false,
        }
    }

    fn named(&self, name: &str, scope: usize) -> Answer<'a> {
        if object::is_forbidden(name) {
            return Err(Stop::Thrown);
        }
        if name == "lambda_NaN" || name == "__counter" {
            return Err(Stop::Unported("a name of the library"));
        }
        if let Some(function) = library::find(name) {
            return Ok(function);
        }
        if object::has(name) {
            return Ok(Thing::Native);
        }
        match self.scopes[scope].get(name) {
            None | Some(Thing::Undefined) => Err(Stop::Thrown),
            Some(thing) if thing.is_function() && !self.may_call(thing, scope) => Err(Stop::Thrown),
            Some(thing) => Ok(thing.clone()),
        }
    }

    fn call(&mut self, f: &Thing<'a>, given: &[Thing<'a>]) -> Answer<'a> {
        match f {
            Thing::Function(name) => library::call(name, given, &mut |f, given| self.call(f, given)),
            Thing::Own(at) => {
                let own = self.own[*at].clone();
                let mut scope = self.scopes[own.scope].clone();
                let given = given.iter().cloned().chain(std::iter::repeat(Thing::Undefined));
                scope.extend(own.names.iter().cloned().zip(given));
                self.scopes.push(scope);
                self.done(own.body, self.scopes.len() - 1)
            }
            _ => Err(Stop::Unported("a function of JavaScript")),
        }
    }

    fn set(&mut self, name: String, thing: &Thing<'a>, scope: usize) -> Result<(), Stop> {
        if name == "__proto__" {
            return Err(Stop::Unported("a change of what every object has"));
        }
        self.scopes[scope].insert(name, thing.clone());
        Ok(())
    }

    /// The signs that do not always look at what comes after them.
    fn lazy(&mut self, sign: &str, first: &Thing<'a>, other: Thing<'a>, scope: usize) -> Answer<'a> {
        if sign == "=" {
            let value = self.done(other, scope)?;
            self.set(first.to_text()?, &value, scope)?;
            return Ok(value);
        }
        let is_or = sign == "or";
        Ok(Thing::Bool(if first.truthy() == is_or {
            is_or
        } else {
            self.done(other, scope)?.truthy()
        }))
    }

    fn step(&mut self, step: &'a Step, stack: &mut Vec<Thing<'a>>, scope: usize) -> Answer<'a> {
        let mut pop = || stack.pop().unwrap_or(Thing::Undefined);
        Ok(match step {
            Step::Number(n) => Thing::Number(*n),
            Step::Bool(b) => Thing::Bool(*b),
            Step::Text(text) => Thing::Text(text.clone()),
            Step::Name(name) => self.named(name, scope)?,
            Step::Later(steps) => Thing::Later(steps),
            Step::Unary(sign) => {
                let thing = self.done(pop(), scope)?;
                if object::WORDS.contains(&sign.as_str()) {
                    return object::before(sign, &thing);
                }
                let function = library::find(sign).ok_or(Stop::Thrown)?;
                self.call(&function, &[thing])?
            }
            Step::Binary(sign) => {
                let (b, a) = (pop(), pop());
                if matches!(sign.as_str(), "and" | "or" | "=") {
                    return self.lazy(sign, &a, b, scope);
                }
                let (a, b) = (self.done(a, scope)?, self.done(b, scope)?);
                let thing = binary(sign, &a, &b)?;
                self.steps += match &thing {
                    Thing::List(items) => items.len(),
                    Thing::Text(text) => text.len(),
                    _ => 0,
                };
                thing
            }
            Step::Choice => {
                let (no, yes, which) = (pop(), pop(), pop());
                self.done(if which.truthy() { yes } else { no }, scope)?
            }
            Step::Call(count) => {
                let mut given = Vec::new();
                for _ in 0..*count {
                    given.push(self.done(pop(), scope)?);
                }
                given.reverse();
                let f = pop();
                if !self.may_call(&f, scope) {
                    return Err(Stop::Thrown);
                }
                self.call(&f, &given)?
            }
            Step::Function(count) => {
                let body = pop();
                let mut names = (0..*count).map(|_| pop().to_text()).collect::<Result<Vec<_>, _>>()?;
                names.reverse();
                if names.iter().any(|name| name == "__proto__") {
                    return Err(Stop::Unported("a change of what every object has"));
                }
                let function = Thing::Own(self.own.len());
                let name = pop().to_text()?;
                self.own.push(Own {
                    names: names.into(),
                    body,
                    scope,
                });
                self.set(name, &function, scope)?;
                function
            }
            Step::Member(name) => object::member(&pop(), name)?,
            Step::List(count) => {
                let mut items: Vec<_> = (0..*count).map(|_| pop()).collect();
                items.reverse();
                Thing::List(Rc::new(items))
            }
            Step::Forget => return Err(Stop::Thrown),
        })
    }

    fn evaluate(&mut self, steps: &'a [Step], scope: usize) -> Answer<'a> {
        let mut stack = Vec::new();
        for step in steps {
            self.steps += 1;
            if self.steps > MOST_STEPS {
                return Err(Stop::Unported("too many steps"));
            }
            if matches!(step, Step::Forget) {
                stack.pop();
                continue;
            }
            let thing = self.step(step, &mut stack, scope)?;
            stack.push(thing);
        }
        let thing = stack.pop().unwrap_or(Thing::Undefined);
        if stack.is_empty() { self.done(thing, scope) } else { Err(Stop::Thrown) }
    }
}

/// The number that is left at the end, if it is one.
pub fn run(steps: &[Step]) -> Result<Option<f64>, Stop> {
    let mut machine = Machine {
        scopes: vec![Scope::new()],
        ..Machine::default()
    };
    Ok(match machine.evaluate(steps, 0)? {
        Thing::Number(0.0) => Some(0.0),
        Thing::Number(n) => Some(n),
        _ => None,
    })
}
