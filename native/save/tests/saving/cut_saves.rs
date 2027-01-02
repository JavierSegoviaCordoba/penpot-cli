// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The program is killed in the middle of a write, and the next one puts it back.

use serde_json::json;

use crate::bench::Bench;
use crate::penpot::Fault;
use crate::plain_saves::{assert_same, some_changes};
use crate::sample::file;

/// How the program dies.
const DEAD: Option<i32> = Some(9);

fn cut(hooks: &str) -> Bench {
    let bench = Bench::new([file(1), file(2)]);
    if hooks.starts_with("die-while-write") {
        bench.penpot.fail("update-file", 2, Fault::DoesAndIsSlow);
    }
    let job = bench.job(&[(1, some_changes(1)), (2, some_changes(2))]);
    assert_eq!(bench.broken("save", &job, hooks).code, DEAD);
    assert_eq!(bench.last_record()["state"], "WRITING");
    bench
}

#[track_caller]
fn all_is_as_before(bench: &Bench) {
    for n in [1, 2] {
        assert_same(&bench.file(n), &file(n));
    }
}

#[test]
fn a_write_that_was_cut_goes_back() {
    for hooks in ["die-before-write:2", "die-while-write:2", "die-after-write:1", "die-after-write:2"] {
        let bench = cut(hooks);
        let ended = bench.run("finish", &json!({}));
        assert_eq!(ended.answer["returned"][0]["state"], "ROLLED BACK", "{hooks}: {}", ended.answer);
        all_is_as_before(&bench);
        assert_eq!(bench.run("finish", &json!({})).answer["returned"], json!([]));
    }
}

#[test]
fn a_write_that_was_cut_before_anything_is_nothing() {
    let bench = cut("die-before-write:1");
    let ended = bench.run("finish", &json!({}));
    assert_eq!(ended.answer["returned"][0]["state"], "NOTHING WRITTEN", "{}", ended.answer);
    all_is_as_before(&bench);
}

#[test]
fn one_that_dies_while_it_goes_back_goes_back_later() {
    let bench = cut("die-after-write:2");
    assert_eq!(bench.broken("finish", &json!({}), "die-while-return:1").code, DEAD);
    let ended = bench.run("finish", &json!({}));
    assert_eq!(ended.answer["returned"][0]["state"], "ROLLED BACK", "{}", ended.answer);
    all_is_as_before(&bench);
}

#[test]
fn the_next_save_puts_back_the_one_that_was_cut() {
    let bench = cut("die-after-write:1");
    let cut = bench.last_record()["id"].clone();
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    assert_eq!(bench.record(cut.as_str().unwrap())["state"], "ROLLED BACK");
}

/// The second file, with a save that is still on its way when the program ends.
fn cut_on_its_way() -> Bench {
    let bench = Bench::new([file(1), file(2)]);
    bench.penpot.fail("update-file", 2, Fault::IsOnItsWay);
    let job = bench.job(&[(1, some_changes(1)), (2, some_changes(2))]);
    assert_eq!(bench.broken("save", &job, "die-while-write:2").code, DEAD);
    bench
}

#[track_caller]
fn finishes_back(bench: &Bench) {
    let ended = bench.run("finish", &json!({}));
    assert_eq!(ended.answer["returned"][0]["state"], "ROLLED BACK", "{}", ended.answer);
}

#[test]
fn a_save_that_arrives_once_all_went_back_is_refused() {
    let bench = cut_on_its_way();
    finishes_back(&bench);
    assert!(!bench.penpot.world().arrives());
    all_is_as_before(&bench);
}

#[test]
fn a_save_that_arrives_just_before_the_way_is_closed_goes_back() {
    let bench = cut_on_its_way();
    let arrives = Fault::Before(Box::new(|world| assert!(world.arrives())));
    bench.penpot.fail("restore-file-snapshot", 1, arrives);
    finishes_back(&bench);
    all_is_as_before(&bench);
}

#[test]
fn a_save_that_arrives_while_the_way_is_closed_goes_back() {
    let bench = cut_on_its_way();
    // Penpot does not put a version back when a save came in the middle.
    bench.penpot.fail("restore-file-snapshot", 1, Fault::ArrivesAndSays(409));
    finishes_back(&bench);
    all_is_as_before(&bench);
}

#[test]
fn a_way_that_the_server_did_not_close_is_closed_later() {
    let bench = cut_on_its_way();
    bench.penpot.fail("restore-file-snapshot", 1, Fault::Says(409));
    finishes_back(&bench);
    assert!(!bench.penpot.world().arrives());
    all_is_as_before(&bench);
}
