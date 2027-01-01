// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The outline of a boolean from the layers that it joins: `app.common.types.path.bool`, and who works it out.

mod crossing;
mod cut;
mod inside;
mod outline;
mod pair;
mod subpaths;
mod tidy;

pub use cut::cut;
pub use outline::outline;
pub use tidy::{without_closes, without_repeated};

use std::sync::{Arc, RwLock};

use crate::model::Objects;
use crate::refused::{Refused, Result};
use crate::value::{Shape, Value};

/// Gives the lines of a boolean as path data.
pub type Outline = Arc<dyn Fn(&Shape, &Objects) -> Result<Value> + Send + Sync>;

static OUTLINE: RwLock<Option<Outline>> = RwLock::new(None);

/// Says who works out the lines of booleans from now on, `wasm:calc-bool-content` in Penpot.
/// It can be called from several threads at once: one that has a state guards it by itself.
///
/// Penpot has two ways that do not give the same lines: its renderer, which is the one of the page, and `outline`, which is
/// the one of a program without it. There is none by default, because a wrong choice would not be seen.
pub fn outline_with(outline: impl Fn(&Shape, &Objects) -> Result<Value> + Send + Sync + 'static) {
    *OUTLINE.write().expect("the way to draw booleans") = Some(Arc::new(outline));
}

pub fn lines(boolean: &Shape, objects: &Objects) -> Result<Value> {
    let outline = OUTLINE.read().expect("the way to draw booleans").clone();
    outline.ok_or_else(|| Refused::new("a boolean has to be drawn again and nobody said who draws them"))?(boolean, objects)
}
