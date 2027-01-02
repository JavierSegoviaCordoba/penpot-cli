// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What was saved goes back, to the last decimal.

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::Value;
use serde_json::json;

use crate::bench::Bench;
use crate::plain_saves::{assert_other, assert_same, some_changes};
use crate::sample::{board_of, file, id, page_of, rename, set};

fn change(kind: &str, entries: impl IntoIterator<Item = (Keyword, Value)>) -> Value {
    Value::map(std::iter::once((kw::TYPE, Keyword::new(kind).into())).chain(entries))
}

#[test]
fn an_undo_is_exact() {
    let bench = Bench::new([file(1), file(2)]);
    let ended = bench.save(&[(1, some_changes(1)), (2, some_changes(2))]).is("SAVED");
    let job = ended.answer["job"].clone();
    let undone = bench.run("undo", &json!({ "record": { "ask": "back" } })).is("SAVED");
    assert_eq!(undone.answer["undoes"], job);
    for n in [1, 2] {
        assert_same(&bench.file(n), &file(n));
    }
    let record = bench.record(undone.answer["job"].as_str().unwrap());
    assert_eq!(
        (&record["undoes"], &record["ask"], &record["name"]),
        (&job, &json!("back"), &json!("undo proof"))
    );
    assert_eq!(bench.record(job.as_str().unwrap())["undone"], undone.answer["job"]);
    // And only once.
    bench
        .run("undo", &json!({ "job": job }))
        .is("NOTHING WRITTEN")
        .because("is undone already by");
    bench.run("undo", &json!({})).is("NOTHING WRITTEN").because("there is nothing to undo");
}

#[test]
fn an_undo_can_be_undone() {
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    let saved = bench.file(1);
    let undone = bench.run("undo", &json!({})).is("SAVED");
    bench.run("undo", &json!({ "job": undone.answer["job"] })).is("SAVED");
    assert_same(&bench.file(1), &saved);
}

/// A last decimal goes back too.
#[test]
fn the_last_decimal_goes_back() {
    let bench = Bench::new([file(1)]);
    let (page, layer) = (page_of(1, 1), board_of(1, 1, 2) + 1);
    let changes = vec![set(page, layer, "x", 0.1 + 0.2 + 1e-9), rename(page, layer, "Other")];
    bench.save(&[(1, changes)]).is("SAVED");
    bench.run("undo", &json!({})).is("SAVED");
    assert_same(&bench.file(1), &file(1));
}

#[test]
fn what_somebody_did_after_in_another_place_stays() {
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    let (page, layer) = (page_of(1, 1), board_of(1, 1, 3) + 1);
    bench.penpot.world().somebody_saves(id(1), &[rename(page, layer, "Of John Doe")]);
    bench.run("undo", &json!({})).is("SAVED");
    let mut expected = penpot_save::state::State::read(&file(1)).unwrap();
    expected.apply(&[rename(page, layer, "Of John Doe")], 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}

#[test]
fn pages_and_colours_go_back() {
    let page = Value::map([(kw::ID, id(1900).into()), (kw::NAME, "New page".into()), (kw::OBJECTS, file_page(1))]);
    let changes = vec![
        change("add-page", [(kw::PAGE, page)]),
        change("mov-page", [(kw::ID, id(page_of(1, 2)).into()), (kw::INDEX, 0.0.into())]),
        change("mod-page", [(kw::ID, id(page_of(1, 1)).into()), (kw::NAME, "Renamed".into())]),
        change("del-color", [(kw::ID, id(1001).into())]),
    ];
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, changes)]).is("SAVED");
    assert_other(&bench.file(1), &file(1));
    bench.run("undo", &json!({})).is("SAVED");
    assert_same(&bench.file(1), &file(1));
}

fn file_page(n: u64) -> Value {
    let index = file(n).get(kw::DATA).get(kw::PAGES_INDEX);
    let layers = index.as_map().unwrap().get(id(page_of(n, 1))).get(kw::OBJECTS);
    // Only the root, without anything inside.
    let root = layers.as_map().unwrap().get(penpot_sync_engine::cljs::Uuid::ZERO).clone();
    let Value::Shape(root) = root else { panic!("it is not a layer") };
    let mut root = root.as_ref().clone();
    root.set(kw::SHAPES, Value::vector(Vec::new()));
    let entry = (Value::from(penpot_sync_engine::cljs::Uuid::ZERO), Value::Shape(root.into()));
    Value::Map(std::sync::Arc::new([entry].into_iter().collect()))
}

#[test]
fn a_dry_undo_writes_nothing() {
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    let saved = bench.file(1);
    let ended = bench.run("undo", &json!({ "dry": true })).is("DRY RUN");
    assert_eq!(ended.answer["sends"].as_array().map(Vec::len), Some(1));
    assert_same(&bench.file(1), &saved);
}
