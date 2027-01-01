// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Why a value is not worked out.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// Only this token, and the ones that refer to it, are not known.
    Token(String),
    /// Penpot fails with it, and then no token has a value.
    All(String),
}
