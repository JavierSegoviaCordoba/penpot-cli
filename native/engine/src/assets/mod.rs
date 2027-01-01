// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a layer takes from the colours and the typographies of a library.

pub mod colors;
mod colors_set;
pub mod typographies;

use crate::refused::{Refused, Result};
use crate::value::Value;

/// `(get assets id)`, where the assets are `:colors` or `:typographies` of a library. None when it is not there or is nil.
fn find<'a>(assets: &'a Value, id: &Value) -> Result<Option<&'a Value>> {
    let found = match assets {
        Value::Nil => None,
        Value::Map(assets) => assets.find(id),
        _ => return Err(Refused::new("the colours or typographies of the library are not a map")),
    };
    Ok(found.filter(|asset| asset.truthy()))
}
