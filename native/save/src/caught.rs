// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A fault of this program in the middle of a write is an error as any other: what was sent goes back, and how it is left is said.

use std::panic::{AssertUnwindSafe, catch_unwind};

use anyhow::{Result, anyhow};

/// What is used after it broke is only read again from the server and from the history.
pub fn caught<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|said| {
        let text = said.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| said.downcast_ref::<&str>().copied()).unwrap_or("it does not say why");
        Err(anyhow!("penpot-save broke, and that is a fault of it to report: {text}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_breaks_is_an_error_with_its_reason() {
        assert_eq!(caught(|| Ok(1)).unwrap(), 1);
        let (one, other) = (caught::<()>(|| panic!("a place")), caught::<()>(|| panic!("the {}th", 5)));
        assert!(one.unwrap_err().to_string().ends_with("to report: a place"));
        assert!(other.unwrap_err().to_string().ends_with("to report: the 5th"));
    }
}
