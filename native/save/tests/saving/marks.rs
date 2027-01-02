// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The libraries that are marked as taken, and the writes that go back after it.

use penpot_sync_engine::value::Value;
use serde_json::{Value as Json, json};

use crate::bench::Bench;
use crate::penpot::{Fault, World};
use crate::plain_saves::{assert_same, some_changes};
use crate::sample::{PROJECT, board_of, file, id, page_of, rename};

const MARK: &str = "update-file-library-sync-status";
const REVN: u64 = 7;

/// The files 1 and 3 take the library 2, that was read with this number.
fn taking(bench: &Bench, files: &[(u64, Vec<Value>)]) -> Json {
    let mut job = bench.job(files);
    let taken = |n| json!({ "file": id(n).to_string(), "library": id(2).to_string(), "revn": REVN, "project": id(PROJECT).to_string() });
    job["taken"] = json!([taken(1), taken(3)]);
    job
}

fn three() -> Bench {
    Bench::new([file(1), file(2), file(3)])
}

fn somebody_saves_the_library() -> Box<dyn FnOnce(&mut World) + Send> {
    let change = rename(page_of(2, 2), board_of(2, 2, 3) + 1, "Of John Doe");
    Box::new(move |world| world.somebody_saves(id(2), &[change]))
}

#[test]
fn a_library_that_nobody_saved_meanwhile_is_marked() {
    let bench = three();
    let ended = bench.run("save", &taking(&bench, &[(1, some_changes(1))])).is("SAVED");
    assert!(ended.answer["written"][0].get("note").is_none(), "{}", ended.answer);
    assert_eq!(bench.penpot.world().taken, [(id(1), id(2)), (id(3), id(2))]);
}

/// Penpot would mark it with the time of now, and what somebody did after it was read would never be offered.
#[test]
fn a_library_that_somebody_saved_meanwhile_is_not_marked() {
    let bench = three();
    bench.penpot.fail("update-file", 1, Fault::After(somebody_saves_the_library()));
    let ended = bench.run("save", &taking(&bench, &[(1, some_changes(1))])).is("SAVED");
    let note = ended.answer["written"][0]["note"].as_str().unwrap_or_default();
    assert!(note.contains("somebody saved the library \"File 2\" meanwhile"), "{}", ended.answer);
    assert!(bench.penpot.world().taken.is_empty());
}

#[test]
fn a_library_of_the_same_write_is_marked_as_it_was_written() {
    let bench = three();
    let job = taking(&bench, &[(2, some_changes(2)), (1, some_changes(1))]);
    bench.run("save", &job).is("SAVED");
    assert_eq!(bench.penpot.world().taken.len(), 2);
    let bench = three();
    bench.penpot.fail("update-file", 2, Fault::After(somebody_saves_the_library()));
    let job = taking(&bench, &[(2, some_changes(2)), (1, some_changes(1))]);
    bench.run("save", &job).is("SAVED");
    assert!(bench.penpot.world().taken.is_empty());
}

/// Penpot cannot take a mark back, so the history says when it stopped being true.
#[test]
fn a_write_that_goes_back_after_its_marks_says_when() {
    let bench = three();
    bench.penpot.fail(MARK, 2, Fault::Says(500));
    bench
        .run("save", &taking(&bench, &[(1, some_changes(1))]))
        .is("ROLLED BACK")
        .because("the library could not be marked as taken");
    assert_eq!(bench.penpot.world().taken.len(), 1);
    assert_same(&bench.file(1), &file(1));
    let record = bench.last_record();
    assert!(record["back"].as_str().unwrap() > record["at"].as_str().unwrap(), "{record}");

    let bench = three();
    bench.penpot.fail("update-file", 1, Fault::Says(500));
    bench.run("save", &taking(&bench, &[(1, some_changes(1))])).is("NOTHING WRITTEN");
    assert!(bench.last_record().get("back").is_none(), "nothing was marked");
}

/// It was put back by hand: an undo finds nothing, and the file can be updated again.
#[test]
fn an_undo_that_finds_nothing_settles_what_was_left() {
    let bench = three();
    bench.penpot.fail("update-file", 2, Fault::GoesDown);
    let ended = bench.save(&[(1, some_changes(1)), (3, some_changes(3))]).is("ROLLBACK FAILED");
    let job = ended.answer["job"].as_str().unwrap().to_owned();
    let ended = ended.because(&format!("`penpot-cli undo {job}` puts back what is left"));
    drop(ended);
    {
        let mut world = bench.penpot.world();
        world.is_down = false;
        world.files.get_mut(&id(1)).unwrap().state = penpot_save::state::State::read(&file(1)).unwrap();
    }
    bench.run("undo", &json!({ "job": job })).is("NOTHING TO CHANGE");
    assert_eq!(bench.record(&job)["settled"], true);
}
