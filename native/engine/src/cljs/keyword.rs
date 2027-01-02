// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Keywords as small numbers. The ones that the engine reads by name have a constant, and any other gets the next number.

use std::sync::{LazyLock, RwLock};

use rustc_hash::FxHashMap;

use super::hash;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Keyword(u32);

struct Table {
    names: Vec<(&'static str, i32)>,
    numbers: FxHashMap<&'static str, u32>,
}

impl Table {
    fn add(&mut self, name: &'static str) -> Keyword {
        let number = self.names.len() as u32;
        self.names.push((name, hash::keyword(name)));
        self.numbers.insert(name, number);
        Keyword(number)
    }
}

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| {
    let mut table = Table {
        names: Vec::new(),
        numbers: FxHashMap::default(),
    };
    for name in KNOWN {
        table.add(name);
    }
    RwLock::new(table)
});

impl Keyword {
    /// The keyword with this name. Names are few and live as long as the program.
    pub fn new(name: &str) -> Self {
        let found = TABLE.read().expect("keywords").numbers.get(name).copied();
        if let Some(number) = found {
            return Self(number);
        }
        let mut table = TABLE.write().expect("keywords");
        match table.numbers.get(name) {
            Some(number) => Self(*number),
            None => table.add(Box::leak(name.to_owned().into_boxed_str())),
        }
    }

    pub fn name(self) -> &'static str {
        TABLE.read().expect("keywords").names[self.0 as usize].0
    }

    pub fn hash_code(self) -> i32 {
        TABLE.read().expect("keywords").names[self.0 as usize].1
    }
}

impl std::fmt::Debug for Keyword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, ":{}", self.name())
    }
}

macro_rules! known {
    ($($constant:ident $name:literal)*) => {
        const KNOWN: &[&str] = &[$($name),*];

        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Number { $($constant),* }

        /// The keywords that the engine knows.
        pub mod kw {
            use super::{Keyword, Number};
            $(pub const $constant: Keyword = Keyword(Number::$constant as u32);)*
        }
    };
}

known! {
    ID "id" NAME "name" TYPE "type" X "x" Y "y" WIDTH "width" HEIGHT "height" ROTATION "rotation" SELRECT "selrect" POINTS "points"
    TRANSFORM "transform" TRANSFORM_INVERSE "transform-inverse" PARENT_ID "parent-id" FRAME_ID "frame-id" FLIP_X "flip-x" FLIP_Y "flip-y"
    SHAPES "shapes" SHAPE_REF "shape-ref" COMPONENT_ID "component-id" COMPONENT_FILE "component-file" COMPONENT_ROOT "component-root"
    MAIN_INSTANCE "main-instance" TOUCHED "touched" REMOTE_SYNCED "remote-synced" APPLIED_TOKENS "applied-tokens"
    X1 "x1" Y1 "y1" X2 "x2" Y2 "y2" A "a" B "b" C "c" D "d" E "e" F "f"

    FILLS "fills" HIDE_FILL_ON_EXPORT "hide-fill-on-export" CONTENT "content" POSITION_DATA "position-data" HIDDEN "hidden"
    BLOCKED "blocked" GROW_TYPE "grow-type" FONT_FAMILY "font-family" FONT_SIZE "font-size" FONT_STYLE "font-style"
    FONT_WEIGHT "font-weight" LETTER_SPACING "letter-spacing" LINE_HEIGHT "line-height" TEXT_ALIGN "text-align" STROKES "strokes"
    STROKE_WIDTH "stroke-width" FILL_COLOR "fill-color" FILL_OPACITY "fill-opacity" R1 "r1" R2 "r2" R3 "r3" R4 "r4" LOCKED "locked"
    PROPORTION "proportion" PROPORTION_LOCK "proportion-lock" OPACITY "opacity" BLEND_MODE "blend-mode" SHADOW "shadow" BLUR "blur"
    BACKGROUND_BLUR "background-blur" MASKED_GROUP "masked-group" CONSTRAINTS_H "constraints-h" CONSTRAINTS_V "constraints-v"
    FIXED_SCROLL "fixed-scroll" BOOL_TYPE "bool-type" BOOL_CONTENT "bool-content" EXPORTS "exports" GRIDS "grids"
    SHOW_CONTENT "show-content" LAYOUT "layout" LAYOUT_ALIGN_CONTENT "layout-align-content" LAYOUT_ALIGN_ITEMS "layout-align-items"
    LAYOUT_FLEX_DIR "layout-flex-dir" LAYOUT_GAP "layout-gap" LAYOUT_GAP_TYPE "layout-gap-type"
    LAYOUT_JUSTIFY_CONTENT "layout-justify-content" LAYOUT_JUSTIFY_ITEMS "layout-justify-items" LAYOUT_WRAP_TYPE "layout-wrap-type"
    LAYOUT_PADDING_TYPE "layout-padding-type" LAYOUT_PADDING "layout-padding" LAYOUT_GRID_DIR "layout-grid-dir"
    LAYOUT_GRID_ROWS "layout-grid-rows" LAYOUT_GRID_COLUMNS "layout-grid-columns" LAYOUT_GRID_CELLS "layout-grid-cells"
    LAYOUT_ITEM_MARGIN "layout-item-margin" LAYOUT_ITEM_MARGIN_TYPE "layout-item-margin-type"
    LAYOUT_ITEM_H_SIZING "layout-item-h-sizing" LAYOUT_ITEM_V_SIZING "layout-item-v-sizing" LAYOUT_ITEM_MAX_H "layout-item-max-h"
    LAYOUT_ITEM_MIN_H "layout-item-min-h" LAYOUT_ITEM_MAX_W "layout-item-max-w" LAYOUT_ITEM_MIN_W "layout-item-min-w"
    LAYOUT_ITEM_ABSOLUTE "layout-item-absolute" LAYOUT_ITEM_Z_INDEX "layout-item-z-index" LAYOUT_ITEM_ALIGN_SELF "layout-item-align-self"

    NAME_GROUP "name-group" FILL_GROUP "fill-group" GEOMETRY_GROUP "geometry-group" CONTENT_GROUP "content-group"
    VISIBILITY_GROUP "visibility-group" MODIFIABLE_GROUP "modifiable-group" TEXT_FONT_GROUP "text-font-group"
    TEXT_DISPLAY_GROUP "text-display-group" STROKE_GROUP "stroke-group" RADIUS_GROUP "radius-group"
    LAYER_EFFECTS_GROUP "layer-effects-group" SHADOW_GROUP "shadow-group" BLUR_GROUP "blur-group" MASK_GROUP "mask-group"
    CONSTRAINTS_GROUP "constraints-group" EXPORTS_GROUP "exports-group" GRIDS_GROUP "grids-group" LAYOUT_CONTAINER "layout-container"
    SHAPES_GROUP "shapes-group" TEXT_CONTENT_TEXT "text-content-text" TEXT_CONTENT_ATTRIBUTE "text-content-attribute"
    TEXT_CONTENT_STRUCTURE "text-content-structure"

    FRAME "frame" GROUP "group" BOOL "bool" SVG_RAW "svg-raw" PATH "path" TEXT "text" FLEX "flex" GRID "grid" AUTO "auto" FIX "fix" FILL "fill"
    AUTO_WIDTH "auto-width" AUTO_HEIGHT "auto-height" LEFT "left" RIGHT "right" TOP "top" BOTTOM "bottom" LEFTRIGHT "leftright"
    TOPBOTTOM "topbottom" CENTER "center" SCALE "scale" SVG_VIEWBOX "svg-viewbox" ROW "row" COLUMN "column" ROW_SPAN "row-span"
    COLUMN_SPAN "column-span" POSITION "position" MANUAL "manual" AREA "area" AREA_NAME "area-name"

    DATA "data" PAGES "pages" PAGES_INDEX "pages-index" COMPONENTS "components" COLORS "colors" TYPOGRAPHIES "typographies"
    OBJECTS "objects" DELETED "deleted" MAIN_INSTANCE_ID "main-instance-id" MAIN_INSTANCE_PAGE "main-instance-page"
    MODIFIED_AT "modified-at" PAGE "page" COMPONENT "component" INTERACTIONS "interactions"

    CHILDREN "children" KEY "key" TYPOGRAPHY_REF_ID "typography-ref-id" TYPOGRAPHY_REF_FILE "typography-ref-file" FONT_ID "font-id"
    FONT_VARIANT_ID "font-variant-id" TEXT_DECORATION "text-decoration" TEXT_TRANSFORM "text-transform" TEXT_DIRECTION "text-direction"

    FILL_COLOR_GRADIENT "fill-color-gradient" FILL_IMAGE "fill-image" FILL_COLOR_REF_ID "fill-color-ref-id"
    FILL_COLOR_REF_FILE "fill-color-ref-file" STROKE_COLOR "stroke-color" STROKE_OPACITY "stroke-opacity"
    STROKE_COLOR_GRADIENT "stroke-color-gradient" STROKE_IMAGE "stroke-image" STROKE_COLOR_REF_ID "stroke-color-ref-id"
    STROKE_COLOR_REF_FILE "stroke-color-ref-file" COLOR "color" GRADIENT "gradient" IMAGE "image" REF_ID "ref-id" REF_FILE "ref-file"
    PARAMS "params" FILE_ID "file-id" START_X "start-x" START_Y "start-y" END_X "end-x" END_Y "end-y" STOPS "stops" OFFSET "offset"
    LINEAR "linear" RADIAL "radial" MTYPE "mtype" KEEP_ASPECT_RATIO "keep-aspect-ratio"

    TYPOGRAPHY "typography" M1 "m1" M2 "m2" M3 "m3" M4 "m4" P1 "p1" P2 "p2" P3 "p3" P4 "p4" ROW_GAP "row-gap" COLUMN_GAP "column-gap"
    STROKE_WIDTH_TOP "stroke-width-top" STROKE_WIDTH_RIGHT "stroke-width-right" STROKE_WIDTH_BOTTOM "stroke-width-bottom"
    STROKE_WIDTH_LEFT "stroke-width-left" TEXT_CASE "text-case"

    REDO_CHANGES "redo-changes" UNDO_CHANGES "undo-changes" PAGE_ID "page-id" OPERATIONS "operations" ATTR "attr" VAL "val" SET "set"
    SET_TOUCHED "set-touched" IGNORE_TOUCHED "ignore-touched" IGNORE_GEOMETRY "ignore-geometry" MOD_OBJ "mod-obj" REORDER_CHILDREN "reorder-children" AFTER_SHAPE "after-shape" ADD_OBJ "add-obj"
    DEL_OBJ "del-obj" MOV_OBJECTS "mov-objects" REG_OBJECTS "reg-objects" OBJ "obj" INDEX "index"
    ALLOW_ALTERING_COPIES "allow-altering-copies"

    PLUGIN_DATA "plugin-data"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_always_the_same_keyword() {
        assert_eq!(Keyword::new("id"), kw::ID);
        assert_eq!(Keyword::new("something-else"), Keyword::new("something-else"));
        assert_eq!(kw::TEXT_CASE.name(), "text-case");
        assert_eq!(KNOWN.len(), KNOWN.iter().collect::<std::collections::HashSet<_>>().len());
    }
}
