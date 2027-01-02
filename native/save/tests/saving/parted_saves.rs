// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A save that is too big goes in parts.

use penpot_save::state::State;
use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::Value;
use serde_json::json;

use crate::bench::Bench;
use crate::penpot::Fault;
use crate::plain_saves::assert_same;
use crate::sample::{board_of, file, id, page_of, rename, set};

/// So that each part is of some boards, of six.
pub const SMALL: &str = "0.0025";

/// Something in every layer of the file.
pub fn many_changes(n: u64) -> Vec<Value> {
    let boards = [1, 2]
        .into_iter()
        .flat_map(|page| (1..=3).map(move |board| (page_of(n, page), board_of(n, page, board))));
    let of_board = |(page, board): (u64, u64)| {
        (0..=3).flat_map(move |at| {
            [
                rename(page, board + at, "Another name"),
                set(page, board + at, "opacity", 0.1 + at as f64 / 7.0),
            ]
        })
    };
    boards.flat_map(of_board).collect()
}

fn small() -> Bench {
    Bench::new([file(1)]).with("PENPOT_CLI_MB", SMALL)
}

#[track_caller]
fn is_saved(bench: &Bench) {
    let mut expected = State::read(&file(1)).unwrap();
    expected.apply(&many_changes(1), 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}

#[test]
fn the_parts_together_are_the_whole() {
    let bench = small();
    let ended = bench.save(&[(1, many_changes(1))]).is("SAVED");
    let sent = bench.penpot.world().saves.len();
    assert!(sent > 1, "{}", ended.answer);
    assert_eq!(ended.answer["written"][0]["parts"].as_array().unwrap().len(), sent);
    assert!(ended.answer["written"][0].get("note").is_none(), "{}", ended.answer);
    is_saved(&bench);
    bench.run("undo", &json!({})).is("SAVED");
    assert_same(&bench.file(1), &file(1));
}

#[test]
fn a_part_whose_answer_is_lost_is_not_sent_twice() {
    let bench = small();
    bench.penpot.fail("update-file", 2, Fault::DoesAndHangsUp);
    bench.save(&[(1, many_changes(1))]).is("SAVED");
    is_saved(&bench);
}

#[test]
fn a_part_that_is_refused_takes_back_the_ones_before() {
    let bench = small();
    bench.penpot.fail("update-file", 3, Fault::Says(400));
    bench.save(&[(1, many_changes(1))]).is("ROLLED BACK").because("File 1: part 3 of");
    assert_same(&bench.file(1), &file(1));
    // With its version, whole on the server.
    assert_eq!(bench.penpot.world().faults.count("restore-file-snapshot"), 1);
}

#[test]
fn one_that_dies_between_two_parts_goes_back() {
    let bench = small();
    for hook in ["die-before-part:1.2", "die-after-part:1.2"] {
        let job = bench.job(&[(1, many_changes(1))]);
        assert_eq!(bench.broken("save", &job, hook).code, Some(9));
        let ended = bench.run("finish", &json!({}));
        assert_eq!(ended.answer["returned"][0]["state"], "ROLLED BACK", "{hook}: {}", ended.answer);
        assert_same(&bench.file(1), &file(1));
    }
}

#[test]
fn a_version_is_never_put_over_the_save_of_somebody() {
    let bench = small();
    let quiet = Value::map([(kw::TYPE, Keyword::new("del-color").into()), (kw::ID, id(1001).into())]);
    bench.penpot.fail(
        "update-file",
        2,
        Fault::After(Box::new(move |world| world.somebody_saves(id(1), &[quiet]))),
    );
    bench.penpot.fail("update-file", 3, Fault::Says(400));
    bench.save(&[(1, many_changes(1))]).is("ROLLED BACK");
    assert_eq!(bench.penpot.world().faults.count("restore-file-snapshot"), 0);
    let mut expected = State::read(&file(1)).unwrap();
    let gone = Value::map([(kw::TYPE, Keyword::new("del-color").into()), (kw::ID, id(1001).into())]);
    expected.apply(&[gone], 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}

#[test]
fn somebody_who_opens_it_between_two_parts_stops_it() {
    let bench = small().with_session();
    bench
        .penpot
        .fail("update-file", 1, Fault::After(Box::new(|world| world.somebody_opens(id(1)))));
    bench.save(&[(1, many_changes(1))]).is("ROLLED BACK").because("is open in a page");
    assert_same(&bench.file(1), &file(1));
}

#[test]
fn what_cannot_be_cut_goes_whole_and_says_it() {
    let bench = Bench::new([file(1)]).with("PENPOT_CLI_MB", "0.0001");
    let change = vec![rename(page_of(1, 1), board_of(1, 1, 1), "Another name")];
    let ended = bench.save(&[(1, change)]).is("SAVED");
    assert!(
        ended.answer["written"][0]["note"]
            .as_str()
            .unwrap()
            .contains("it could not be cut (it is one change)"),
        "{}",
        ended.answer
    );
}
