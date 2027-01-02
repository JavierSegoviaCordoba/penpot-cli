// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of invented booleans, against what the page of Penpot gave for the same ones (`native/tokens/recorder`, `booleans`).
//! `PENPOT_BOOLEANS=<file>` is another list of them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use penpot_renderer::page::Stage;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Map, Pool, Value};

use crate::{CATALOG, CODE, page};

/// The layers of each one, whose first one is the boolean, and its lines.
fn recorded() -> Vec<(Objects, Uuid, Value)> {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/booleans.transit");
    let text = std::fs::read_to_string(std::env::var_os("PENPOT_BOOLEANS").map_or(own, PathBuf::from)).unwrap();
    let all = transit::read(&text, &mut Pool::default()).unwrap();
    let one = |one: &Value| {
        let [layers, lines] = one.items().unwrap() else {
            panic!("layers and lines")
        };
        let id = |layer: &Value| match layer {
            Value::Shape(shape) => shape.id(),
            other => panic!("not a layer: {other:?}"),
        };
        let layers = layers.items().unwrap();
        let page: Map = layers.iter().map(|layer| (id(layer).into(), layer.clone())).collect();
        (Objects::new(Arc::new(page)).unwrap(), id(&layers[0]), lines.clone())
    };
    all.items().unwrap().iter().map(one).collect()
}

/// Without what means nothing, which in the page is what was in the memory: the two bytes after the kind of a segment and the places of a close.
fn meant(lines: &Value) -> Vec<u8> {
    let Value::Path(bytes) = lines else { panic!("not lines: {lines:?}") };
    let mut bytes = bytes.to_vec();
    for segment in bytes.chunks_mut(28) {
        let end = if segment[0] == 4 { 28 } else { 4 };
        segment[2..end].fill(0);
    }
    bytes
}

#[test]
fn the_lines_are_the_ones_of_the_page() {
    let mut stage = Stage::new(&CODE, &CATALOG).unwrap();
    let all = recorded();
    assert!(all.iter().filter(|(_, _, lines)| !meant(lines).is_empty()).count() > 20);
    for (at, (page, id, lines)) in all.iter().enumerate() {
        let ours = stage.boolean(page, page.get(*id).unwrap()).unwrap();
        let Value::Path(ours) = ours else { panic!("not lines: {ours:?}") };
        assert_eq!(ours.to_vec(), meant(lines), "the boolean {at}");
    }
}

#[test]
fn the_page_in_the_renderer_stays() {
    let page = page();
    let mut stage = Stage::new(&CODE, &CATALOG).unwrap();
    stage.load(&page).unwrap();
    let ids = tree::with_children_ids(&page, Uuid::ZERO);
    let sizes = |stage: &mut Stage| ids.iter().map(|id| stage.measure(*id).unwrap()).collect::<Vec<_>>();
    let before = sizes(&mut stage);
    let (other, id, _) = &recorded()[0];
    stage.boolean(other, other.get(*id).unwrap()).unwrap();
    assert_eq!(sizes(&mut stage), before);
}
