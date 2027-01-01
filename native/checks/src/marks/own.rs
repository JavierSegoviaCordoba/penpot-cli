// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `@own: width, height, color` in the name of a layer of the main component or, for the whole component, in its annotation: what the place
//! chooses and not the component. `@own: all`: the piece wears what its place gives it, and nothing of it is looked at.

use std::sync::LazyLock;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::{Shape, Value};
use regex::Regex;
use rustc_hash::FxHashSet;

use super::Rules;
use crate::design::Design;
use crate::plain::text;

pub type Marks = FxHashSet<String>;

static OWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@own:\s*([a-z]+(?:\s*,\s*[a-z]+)*)").expect("an expression that is right"));

fn marks(written: &str, found: &mut Marks) {
    if written.contains("@own:") {
        let lists = OWN.captures_iter(written).filter_map(|found| found.get(1));
        found.extend(lists.flat_map(|list| list.as_str().split(',')).map(|mark| mark.trim().to_owned()));
    }
}

/// The marks of a layer: the ones of the layer of the main that it follows and, when it is a copy, the ones of its component.
pub fn chosen(design: &Design, shape: &Shape, main: Option<&Shape>) -> Marks {
    let mut found = Marks::default();
    if let Some(name) = main.map(|main| main.get(kw::NAME)) {
        marks(&text(&name), &mut found);
    }
    if let Some(used) = design.component_of(shape) {
        let written = used.written();
        let annotation: Value = written.get(Keyword::new("annotation"));
        marks(&format!("{} {}", text(&written.get(kw::NAME)), text(&annotation)), &mut found);
    }
    found
}

/// Whether the marks leave an attribute free, with the names that the faults use.
pub fn is_free(marks: &Marks, attribute: Keyword) -> bool {
    let mark = match attribute.name() {
        "width" | "token-width" | "width-mode" => "width",
        "height" | "token-height" | "height-mode" => "height",
        "fill" | "token-fill" | "stroke" | "token-stroke-color" => "color",
        _ => return false,
    };
    marks.contains(mark)
}

/// Whether a swapped piece is left as it is.
pub fn left_as_it_is(design: &Design, shape: &Shape, rules: &Rules) -> bool {
    chosen(design, shape, None).contains("all") || design.component_name(shape).is_some_and(|name| rules.drawn.contains(&name))
}
