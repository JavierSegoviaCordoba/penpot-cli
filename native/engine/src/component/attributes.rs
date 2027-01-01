// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The attributes that go from a main to its copies, and the group of each one: `sync-attrs`. A group that somebody touched in a copy stays as it is.

use std::sync::LazyLock;

use rustc_hash::FxHashMap;

use crate::cljs::{Keyword, hash, kw};

const GROUPS: &[(Keyword, &[Keyword])] = &[
    (kw::NAME_GROUP, &[kw::NAME]),
    (kw::FILL_GROUP, &[kw::FILLS, kw::HIDE_FILL_ON_EXPORT, kw::FILL_COLOR, kw::FILL_OPACITY]),
    (kw::CONTENT_GROUP, &[kw::POSITION_DATA, kw::BOOL_TYPE, kw::BOOL_CONTENT]),
    (kw::VISIBILITY_GROUP, &[kw::HIDDEN]),
    (kw::MODIFIABLE_GROUP, &[kw::BLOCKED]),
    (
        kw::TEXT_FONT_GROUP,
        &[kw::GROW_TYPE, kw::FONT_FAMILY, kw::FONT_SIZE, kw::FONT_STYLE, kw::FONT_WEIGHT],
    ),
    (kw::TEXT_DISPLAY_GROUP, &[kw::LETTER_SPACING, kw::LINE_HEIGHT, kw::TEXT_ALIGN]),
    (kw::STROKE_GROUP, &[kw::STROKES, kw::STROKE_WIDTH]),
    (kw::RADIUS_GROUP, &[kw::R1, kw::R2, kw::R3, kw::R4]),
    (
        kw::GEOMETRY_GROUP,
        &[
            kw::TYPE,
            kw::SELRECT,
            kw::POINTS,
            kw::LOCKED,
            kw::PROPORTION,
            kw::PROPORTION_LOCK,
            kw::X,
            kw::Y,
            kw::WIDTH,
            kw::HEIGHT,
            kw::ROTATION,
            kw::TRANSFORM,
            kw::TRANSFORM_INVERSE,
        ],
    ),
    (kw::LAYER_EFFECTS_GROUP, &[kw::OPACITY, kw::BLEND_MODE]),
    (kw::SHADOW_GROUP, &[kw::SHADOW]),
    (kw::BLUR_GROUP, &[kw::BLUR, kw::BACKGROUND_BLUR]),
    (kw::MASK_GROUP, &[kw::MASKED_GROUP]),
    (kw::CONSTRAINTS_GROUP, &[kw::CONSTRAINTS_H, kw::CONSTRAINTS_V, kw::FIXED_SCROLL]),
    (kw::EXPORTS_GROUP, &[kw::EXPORTS]),
    (kw::GRIDS_GROUP, &[kw::GRIDS]),
    (kw::LAYOUT_CONTAINER, &[kw::LAYOUT]),
    (kw::LAYOUT_GAP, &[kw::LAYOUT_GAP, kw::LAYOUT_GAP_TYPE]),
    (kw::LAYOUT_PADDING, &[kw::LAYOUT_PADDING, kw::LAYOUT_PADDING_TYPE]),
    (kw::LAYOUT_ITEM_MARGIN, &[kw::LAYOUT_ITEM_MARGIN, kw::LAYOUT_ITEM_MARGIN_TYPE]),
];

/// The ones that are a group by themselves.
const ALONE: &[Keyword] = &[
    kw::SHOW_CONTENT,
    kw::LAYOUT_ALIGN_CONTENT,
    kw::LAYOUT_ALIGN_ITEMS,
    kw::LAYOUT_FLEX_DIR,
    kw::LAYOUT_JUSTIFY_CONTENT,
    kw::LAYOUT_JUSTIFY_ITEMS,
    kw::LAYOUT_WRAP_TYPE,
    kw::LAYOUT_GRID_DIR,
    kw::LAYOUT_GRID_ROWS,
    kw::LAYOUT_GRID_COLUMNS,
    kw::LAYOUT_GRID_CELLS,
    kw::LAYOUT_ITEM_H_SIZING,
    kw::LAYOUT_ITEM_V_SIZING,
    kw::LAYOUT_ITEM_MAX_H,
    kw::LAYOUT_ITEM_MIN_H,
    kw::LAYOUT_ITEM_MAX_W,
    kw::LAYOUT_ITEM_MIN_W,
    kw::LAYOUT_ITEM_ABSOLUTE,
    kw::LAYOUT_ITEM_Z_INDEX,
    kw::LAYOUT_ITEM_ALIGN_SELF,
];

/// `flex-child-attrs`: what a layer says of its place in the layout of its parent, which is `swap-keep-attrs` without `:interactions`.
pub const FLEX_CHILD: [Keyword; 11] = [
    kw::LAYOUT_ITEM_MARGIN,
    kw::LAYOUT_ITEM_MARGIN_TYPE,
    kw::LAYOUT_ITEM_H_SIZING,
    kw::LAYOUT_ITEM_V_SIZING,
    kw::LAYOUT_ITEM_MAX_H,
    kw::LAYOUT_ITEM_MIN_H,
    kw::LAYOUT_ITEM_MAX_W,
    kw::LAYOUT_ITEM_MIN_W,
    kw::LAYOUT_ITEM_ABSOLUTE,
    kw::LAYOUT_ITEM_Z_INDEX,
    kw::LAYOUT_ITEM_ALIGN_SELF,
];

static GROUP_OF: LazyLock<FxHashMap<Keyword, Keyword>> = LazyLock::new(|| {
    let grouped = GROUPS
        .iter()
        .flat_map(|(group, attributes)| attributes.iter().map(move |attribute| (*attribute, *group)));
    grouped.chain(ALONE.iter().map(|attribute| (*attribute, *attribute))).collect()
});

/// In the order of `keys` of `sync-attrs`.
static ALL: LazyLock<Vec<Keyword>> = LazyLock::new(|| {
    let mut all: Vec<Keyword> = GROUP_OF.keys().copied().chain([kw::CONTENT]).collect();
    all.sort_by_key(|attribute| hash::walk_order(attribute.hash_code()));
    all
});

static UPDATABLE: LazyLock<Vec<Keyword>> = LazyLock::new(|| {
    let kept = |attribute: &Keyword| !FLEX_CHILD.contains(attribute) && *attribute != kw::LAYOUT_GRID_CELLS;
    ALL.iter().copied().filter(kept).collect()
});

/// `(keys sync-attrs)`.
pub fn all_synced() -> &'static [Keyword] {
    &ALL
}

/// `updatable-attrs` of `app.common.logic.libraries`.
pub fn updatable() -> &'static [Keyword] {
    &UPDATABLE
}

/// Whether it is in `sync-attrs`.
pub fn synced(attribute: Keyword) -> bool {
    attribute == kw::CONTENT || GROUP_OF.contains_key(&attribute)
}

/// `resolve-sync-group`.
pub fn sync_group(kind: Option<Keyword>, attribute: Keyword) -> Option<Keyword> {
    if attribute == kw::CONTENT {
        return match kind {
            Some(kw::PATH) => Some(kw::GEOMETRY_GROUP),
            Some(kw::TEXT) => Some(kw::CONTENT_GROUP),
            _ => None,
        };
    }
    GROUP_OF.get(&attribute).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_groups_of_penpot() {
        assert_eq!(all_synced().len(), 76);
        assert_eq!(updatable().len(), 64);
        assert_eq!(sync_group(Some(kw::TEXT), kw::CONTENT), Some(kw::CONTENT_GROUP));
        assert_eq!(sync_group(Some(kw::BOOL), kw::CONTENT), None);
        assert_eq!(sync_group(None, kw::LAYOUT_GAP_TYPE), Some(kw::LAYOUT_GAP));
        assert_eq!(sync_group(None, kw::INTERACTIONS), None);
    }
}
