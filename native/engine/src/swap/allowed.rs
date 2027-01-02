// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Which attributes a layer can take from another one, by its kind: `is-allowed-switch-keep-attr?` of `app.common.types.shape`.

use crate::cljs::Keyword;

/// Only the ones that a swap can look at: the ones that a copy takes from its component.
const ANY: [&str; 30] = [
    "name",
    "type",
    "selrect",
    "points",
    "transform",
    "transform-inverse",
    "blocked",
    "locked",
    "hidden",
    "masked-group",
    "fills",
    "proportion",
    "proportion-lock",
    "constraints-h",
    "constraints-v",
    "fixed-scroll",
    "r1",
    "r2",
    "r3",
    "r4",
    "rotation",
    "opacity",
    "grids",
    "exports",
    "strokes",
    "blend-mode",
    "shadow",
    "blur",
    "background-blur",
    "grow-type",
];
const SIZES: [&str; 4] = ["x", "y", "width", "height"];
const BOARD: [&str; 16] = [
    "hide-fill-on-export",
    "hide-in-viewer",
    "show-content",
    "layout",
    "layout-flex-dir",
    "layout-gap-type",
    "layout-gap",
    "layout-align-items",
    "layout-justify-content",
    "layout-align-content",
    "layout-wrap-type",
    "layout-padding-type",
    "layout-padding",
    "layout-grid-dir",
    "layout-justify-items",
    "layout-grid-columns",
];

pub fn is_allowed(attribute: Keyword, kind: Option<Keyword>) -> bool {
    let name = attribute.name();
    let own = match kind.map(Keyword::name) {
        Some("frame") => BOARD.contains(&name) || name == "layout-grid-rows",
        Some("bool") => ["bool-type", "content"].contains(&name),
        Some("image") => name == "metadata",
        Some("text" | "path" | "svg-raw") => name == "content",
        _ => false,
    };
    let drawn = matches!(kind.map(Keyword::name), Some("bool" | "path"));
    own || ANY.contains(&name) || (!drawn && SIZES.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_own() {
        let can = |name: &str, kind: &str| is_allowed(Keyword::new(name), Some(Keyword::new(kind)));
        assert!(can("width", "rect") && !can("width", "path"));
        assert!(can("layout-gap", "frame") && !can("layout-gap", "group"));
        assert!(!can("layout-grid-cells", "frame") && !can("layout-item-margin", "rect"));
    }
}
