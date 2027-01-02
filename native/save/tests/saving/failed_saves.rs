// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The server fails, or does not answer.

use penpot_save::state::State;
use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::value::Value;

use crate::bench::{Bench, Ended};
use crate::penpot::Fault;
use crate::plain_saves::{assert_other, assert_same, some_changes};
use crate::sample::{board_of, file, id, page_of, set};

const UPDATE: &str = "update-file";

fn two() -> Bench {
    Bench::new([file(1), file(2)])
}

fn save_two(bench: &Bench) -> Ended {
    bench.save(&[(1, some_changes(1)), (2, some_changes(2))])
}

#[track_caller]
fn all_is_as_before(bench: &Bench) {
    for n in [1, 2] {
        assert_same(&bench.file(n), &file(n));
    }
}

#[test]
fn one_that_is_refused_takes_the_others_back() {
    let bench = two();
    bench.penpot.fail(UPDATE, 2, Fault::Says(400));
    let ended = save_two(&bench)
        .is("ROLLED BACK")
        .because("File 2: the server did not take it: update-file 400");
    all_is_as_before(&bench);
    let record = bench.record(ended.answer["job"].as_str().unwrap());
    assert_eq!(record["state"], "ROLLED BACK");
    assert_eq!(record["files"][0]["state"], "as before");
}

#[test]
fn the_first_one_that_is_refused_leaves_nothing_written() {
    let bench = two();
    bench.penpot.fail(UPDATE, 1, Fault::Says(500));
    save_two(&bench).is("NOTHING WRITTEN");
    all_is_as_before(&bench);
    // It said no, so nothing is on its way and no version has to go over the file.
    assert_eq!(bench.penpot.world().faults.count("restore-file-snapshot"), 0);
}

#[test]
fn an_answer_that_is_lost_is_not_sent_twice() {
    for (fault, name) in [
        (Fault::DoesAndHangsUp, "no answer"),
        (Fault::DoesAndSays(502), "502"),
        (Fault::DoesAndSays(500), "500"),
    ] {
        let bench = two();
        bench.penpot.fail(UPDATE, 1, fault);
        let ended = save_two(&bench);
        assert_eq!(ended.state(), "SAVED", "{name}: {}", ended.answer);
        let world = bench.penpot.world();
        assert_eq!(world.saves.len(), 2, "{name}");
        assert_eq!(world.faults.count(UPDATE), 2, "{name}");
    }
}

#[test]
fn a_door_without_anybody_behind_is_waited_for_and_then_said() {
    let bench = two();
    bench.penpot.fail(UPDATE, 1, Fault::Says(502));
    save_two(&bench)
        .is("NOTHING WRITTEN")
        .because("the server did not take it: update-file 502");
    all_is_as_before(&bench);
}

#[test]
fn what_is_read_is_asked_again_while_nobody_answers() {
    let bench = two();
    bench.penpot.fail("get-page", 1, Fault::Says(503));
    bench.penpot.fail("get-page", 2, Fault::Says(502));
    save_two(&bench).is("SAVED");
}

#[test]
fn a_server_that_goes_down_ends_with_its_reason() {
    let bench = two();
    bench.penpot.fail(UPDATE, 2, Fault::GoesDown);
    let ended = save_two(&bench).is("ROLLBACK FAILED").because("the server does not answer");
    assert!(ended.steps.iter().any(|step| step.contains("Penpot may be down")), "{:?}", ended.steps);
    // The write is known, and undo puts it back when the server is there again.
    bench.penpot.world().is_down = false;
    bench.run("undo", &serde_json::json!({ "job": ended.answer["job"] })).is("SAVED");
    all_is_as_before(&bench);
}

#[test]
fn a_server_that_takes_long_is_waited_for() {
    let bench = Bench::new([file(1)]);
    bench.penpot.fail(
        "get-file",
        1,
        Fault::Before(Box::new(|_| std::thread::sleep(std::time::Duration::from_millis(100)))),
    );
    let ended = bench.save(&[(1, some_changes(1))]).is("SAVED");
    assert!(
        ended.steps.iter().any(|step| step.contains("Penpot works in get-file")),
        "{:?}",
        ended.steps
    );
}

/// The smallest thing that the server has in another way is a fault.
#[test]
fn what_is_read_back_has_to_be_the_very_same() {
    let bench = two();
    let (page, board) = (page_of(1, 1), board_of(1, 1, 1));
    let almost = Fault::After(Box::new(move |world| {
        let kept = world.files.get_mut(&id(1)).unwrap();
        let there = kept
            .state
            .page(id(page))
            .unwrap()
            .layers
            .get(id(board + 2))
            .unwrap()
            .get(kw::X)
            .as_number()
            .unwrap();
        kept.state
            .apply(&[set(page, board + 2, "x", f64::from_bits(there.to_bits() + 1))], 1)
            .unwrap();
    }));
    bench.penpot.fail(UPDATE, 1, almost);
    save_two(&bench)
        .is("ROLLED BACK")
        .because("1 layers are not on the server as they were sent");
    // What is not ours stays where the write did not touch it, and here it is a last decimal.
    let there = State::read(&bench.file(1)).unwrap();
    assert!(there.page(id(page)).unwrap().layers.contains(id(board + 3)), "what it took away is back");
}

#[test]
fn what_is_not_of_layers_is_read_back_whole() {
    let color = Value::map([
        (kw::ID, id(1001).into()),
        (kw::NAME, "Main".into()),
        (kw::COLOR, "#ff0000".into()),
        (Keyword::new("opacity"), 0.1.into()),
    ]);
    let change = Value::map([(kw::TYPE, Keyword::new("mod-color").into()), (kw::COLOR, color)]);
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, vec![change.clone()])]).is("SAVED");
    assert_eq!(bench.penpot.world().faults.count("get-page"), 0);
    assert_other(&bench.file(1), &file(1));

    let bench = Bench::new([file(1)]);
    let loses_it = Fault::After(Box::new(|world| {
        world.files.get_mut(&id(1)).unwrap().state = State::read(&file(1)).unwrap()
    }));
    bench.penpot.fail(UPDATE, 1, loses_it);
    bench.save(&[(1, vec![change])]).is("ROLLED BACK").because("Main colors");
}
