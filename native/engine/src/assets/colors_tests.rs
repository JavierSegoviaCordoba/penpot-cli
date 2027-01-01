// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use std::sync::Arc;

use super::*;
use crate::value::Fills;

fn library() -> Uuid {
    Uuid::numbered(1)
}

fn color() -> Uuid {
    Uuid::numbered(2)
}

fn colors() -> Value {
    let found = Value::map([(kw::ID, color().into()), (kw::NAME, "Card".into()), (kw::COLOR, "#112233".into())]);
    Value::Map(Arc::new([(Value::Uuid(color()), found)].into_iter().collect()))
}

fn linked_fill(id: Uuid) -> Value {
    Value::map([
        (kw::FILL_COLOR, "#000000".into()),
        (kw::FILL_OPACITY, 0.5.into()),
        (kw::FILL_COLOR_REF_FILE, library().into()),
        (kw::FILL_COLOR_REF_ID, id.into()),
    ])
}

fn shape(key: Keyword, value: Value) -> Shape {
    [(kw::TYPE, kw::FRAME.into()), (key, value)].into_iter().collect()
}

fn synced(key: Keyword, value: Value) -> Value {
    sync_colors(&shape(key, value), library(), &colors()).unwrap().get(key)
}

#[test]
fn a_fill_takes_the_colour_and_loses_what_the_colour_has_not() {
    let expected = Value::map([
        (kw::FILL_COLOR, "#112233".into()),
        (kw::FILL_COLOR_REF_FILE, library().into()),
        (kw::FILL_COLOR_REF_ID, color().into()),
    ]);
    assert_eq!(
        synced(kw::FILLS, Value::vector(vec![linked_fill(color())])),
        Value::vector(vec![expected])
    );
}

#[test]
fn a_colour_that_is_gone_leaves_only_its_values() {
    let gone = Uuid::numbered(9);
    let expected = Value::map([(kw::FILL_COLOR, "#000000".into()), (kw::FILL_OPACITY, 0.5.into())]);
    assert_eq!(synced(kw::FILLS, Value::vector(vec![linked_fill(gone)])), Value::vector(vec![expected]));
}

#[test]
fn fills_kept_as_bytes_lose_the_link_and_are_never_detached() {
    let fills = |id: Uuid| Value::Fills(Arc::new(Fills::from_plain(&Value::vector(vec![linked_fill(id)])).unwrap()));
    let plain = Value::vector(vec![Value::map([(kw::FILL_COLOR, "#112233".into())])]);
    assert_eq!(
        synced(kw::FILLS, fills(color())),
        Value::Fills(Arc::new(Fills::from_plain(&plain).unwrap()))
    );
    let gone = fills(Uuid::numbered(9));
    assert_eq!(synced(kw::FILLS, gone.clone()), gone);
}

#[test]
fn a_grid_says_its_library_with_other_names() {
    let grid = |color: Vec<(Keyword, Value)>| Value::vector(vec![Value::map([(kw::PARAMS, Value::map([(kw::COLOR, Value::map(color))]))])]);
    let link = [(kw::ID, Value::from(color())), (kw::FILE_ID, library().into())];
    let expected = grid(link.iter().cloned().chain([(kw::COLOR, "#112233".into())]).collect());
    assert_eq!(synced(kw::GRIDS, grid(link.into())), expected);
    assert!(uses_library_color(&shape(kw::GRIDS, expected), library(), color()));
}

#[test]
fn a_part_of_a_text_is_a_use_only_in_a_text() {
    let part = Value::map([(kw::TEXT, "John".into()), (kw::FILLS, Value::vector(vec![linked_fill(color())]))]);
    let mut layer = shape(kw::CONTENT, part);
    assert!(!uses_library_colors(&layer, library()));
    layer.set(kw::TYPE, kw::TEXT);
    assert!(uses_library_colors(&layer, library()));
    assert!(!uses_library_colors(&layer, color()));
    assert!(!uses_library_color(&layer, library(), library()));
}

#[test]
fn a_colour_without_a_value_cannot_be_in_fills() {
    let empty = Value::map([(kw::ID, color().into())]);
    let colors = Value::Map(Arc::new([(Value::Uuid(color()), empty)].into_iter().collect()));
    let fills = Fills::from_plain(&Value::vector(vec![linked_fill(color())])).unwrap();
    let layer = shape(kw::FILLS, Value::Fills(Arc::new(fills)));
    assert!(sync_colors(&layer, library(), &colors).is_err());
}
