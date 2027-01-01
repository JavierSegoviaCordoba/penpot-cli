// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Why a file is not updated, for who has to say it to a person or try another way.

use std::fmt;

use penpot_checks::guard::Problem;
use penpot_renderer::fonts::UnknownFont;
use penpot_sync_engine::refused::Refused;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It would do something that nobody asked for.
    Guard,
    /// Something that has to be on the disk is not.
    Missing,
    /// Penpot can do it, and this program does not.
    Unsupported,
    /// A fault of this program, or of the file.
    Broken,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Guard => "guard",
            Self::Missing => "missing",
            Self::Unsupported => "unsupported",
            Self::Broken => "broken",
        }
    }

    pub fn of(error: &anyhow::Error) -> Self {
        let of_one = |cause: &(dyn std::error::Error + 'static)| {
            if let Some(stopped) = cause.downcast_ref::<Stopped>() {
                Some(stopped.kind)
            } else if cause.is::<Refused>() || cause.is::<UnknownFont>() {
                Some(Self::Unsupported)
            } else {
                let file = cause.downcast_ref::<std::io::Error>()?;
                (file.kind() == std::io::ErrorKind::NotFound).then_some(Self::Missing)
            }
        };
        error.chain().find_map(of_one).unwrap_or(Self::Broken)
    }
}

#[derive(Debug)]
pub struct Stopped {
    pub kind: Kind,
    pub why: String,
    /// What the guard found.
    pub problems: Vec<Problem>,
}

impl Stopped {
    pub fn error(kind: Kind, why: impl Into<String>) -> anyhow::Error {
        let why = why.into();
        let problems = Vec::new();
        Self { kind, why, problems }.into()
    }

    pub fn unsupported(why: impl Into<String>) -> anyhow::Error {
        Self::error(Kind::Unsupported, why)
    }
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Stopped {}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;

    #[test]
    fn the_kind_is_found_under_what_was_said_after() {
        let error = Err::<(), _>(Refused::new("a grid")).context("a page").unwrap_err();
        assert_eq!(Kind::of(&error), Kind::Unsupported);
        let error = std::fs::read("nothing-here").context("a font").unwrap_err();
        assert_eq!(Kind::of(&error), Kind::Missing);
        assert_eq!(Kind::of(&anyhow::anyhow!("odd")), Kind::Broken);
    }
}
