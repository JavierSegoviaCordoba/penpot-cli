// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Saves where nothing goes wrong.

use penpot_save::delta::Delta;
use penpot_save::state::State;
use penpot_sync_engine::value::Value;
use serde_json::json;

use crate::bench::Bench;
use crate::sample::{add, board_of, file, id, page_of, remove, rename, set};

/// Nothing is another thing, to the last decimal, but for the dates.
#[track_caller]
pub fn assert_same(one: &Value, other: &Value) {
    let [one, other] = [one, other].map(|file| State::read(file).unwrap());
    let delta = Delta::between(&one, &other);
    assert!(delta.is_exact(), "{delta:?}");
}

#[track_caller]
pub fn assert_other(one: &Value, other: &Value) {
    let [one, other] = [one, other].map(|file| State::read(file).unwrap());
    assert!(!Delta::between(&one, &other).is_exact());
}

pub fn some_changes(n: u64) -> Vec<Value> {
    let (page, board) = (page_of(n, 1), board_of(n, 1, 1));
    vec![
        rename(page, board + 1, "Another name"),
        set(page, board + 2, "opacity", 0.1 + 0.2),
        remove(page, board + 3),
        add(page_of(n, 2), board_of(n, 2, 1) + 7, board_of(n, 2, 1)),
    ]
}

#[test]
fn it_says_its_protocol_without_an_account() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_penpot-save"))
        .arg("--version")
        .env_remove("PENPOT_CLI_SERVER")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "{\"protocol\":1}\n");
}

#[test]
fn several_files_are_saved_as_one_thing() {
    let bench = Bench::new([file(1), file(2)]);
    let ended = bench.save(&[(1, some_changes(1)), (2, some_changes(2))]).is("SAVED");
    assert_eq!(ended.code, Some(0));
    for n in [1, 2] {
        let mut state = State::read(&file(n)).unwrap();
        state.apply(&some_changes(n), 1).unwrap();
        assert_same(&bench.file(n), &state.to_value());
    }
    let record = bench.record(ended.answer["job"].as_str().unwrap());
    assert_eq!(record["state"], "SAVED");
    assert_eq!(record["files"][0]["state"], "saved");
    assert_eq!(record["files"][0]["revn"], 7);
    assert_eq!(record["files"][0]["now"], 8);
    assert_eq!(bench.penpot.world().saves.len(), 2);
}

#[test]
fn what_changes_nothing_is_not_sent() {
    let bench = Bench::new([file(1)]);
    bench
        .save(&[(1, vec![set(page_of(1, 1), board_of(1, 1, 1), "opacity", 1.0)])])
        .is("NOTHING TO CHANGE");
    assert!(bench.penpot.world().saves.is_empty());
}

#[test]
fn a_dry_run_writes_nothing() {
    let bench = Bench::new([file(1)]);
    let mut job = bench.job(&[(1, some_changes(1))]);
    job["dry"] = true.into();
    let ended = bench.run("save", &job).is("DRY RUN");
    assert_eq!(ended.answer["sends"][0]["name"], "File 1");
    assert_same(&bench.file(1), &file(1));
}

#[test]
fn what_nobody_asked_for_is_not_written() {
    let bench = Bench::new([file(1), file(2)]);
    let mut job = bench.job(&[(1, some_changes(1)), (2, some_changes(2))]);
    job["allow"] = json!([]);
    let ended = bench.run("save", &job).is("NOTHING WRITTEN").because("that nobody asked for");
    assert!(ended.answer["problems"].as_array().is_some_and(|problems| !problems.is_empty()));
    assert!(bench.penpot.world().saves.is_empty());
}

#[test]
fn a_library_is_marked_as_taken_once_all_is_saved() {
    let bench = Bench::new([file(1)]);
    let mut job = bench.job(&[(1, some_changes(1))]);
    job["taken"] = json!([{ "file": id(1).to_string(), "library": id(2).to_string() }]);
    bench.run("save", &job).is("SAVED");
    assert_eq!(bench.penpot.world().taken, [(id(1), id(2))]);
}

#[test]
fn a_job_that_is_not_known_is_refused() {
    let bench = Bench::new([file(1)]);
    let ended = bench.run("save", &json!({ "token": "something" }));
    assert_eq!(ended.code, Some(2));
    assert!(!ended.answer.to_string().contains("something"), "{}", ended.answer);
}
