// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A fault of the program itself in the middle of a write, and a server that says nothing more, with a clock that goes on as the real one.

use serde_json::json;

use crate::bench::{Bench, Ended};
use crate::penpot::Fault;
use crate::plain_saves::{assert_other, assert_same, some_changes};
use crate::sample::file;

const UPDATE: &str = "update-file";

fn two() -> Bench {
    Bench::new([file(1), file(2)])
}

fn save_two(bench: &Bench, hooks: &str) -> Ended {
    bench.broken("save", &bench.job(&[(1, some_changes(1)), (2, some_changes(2))]), hooks)
}

#[track_caller]
fn all_is_as_before(bench: &Bench) {
    for n in [1, 2] {
        assert_same(&bench.file(n), &file(n));
    }
}

#[test]
fn a_program_that_breaks_while_it_saves_takes_all_back() {
    for hooks in ["break-after-write:1", "break-after-write:2"] {
        let bench = two();
        let ended = save_two(&bench, hooks).is("ROLLED BACK").because("penpot-save broke");
        assert_eq!(bench.record(ended.answer["job"].as_str().unwrap())["state"], "ROLLED BACK", "{hooks}");
        all_is_as_before(&bench);
    }
}

#[test]
fn a_program_that_breaks_while_it_goes_back_says_which_file_is_left() {
    let bench = two();
    let ended = save_two(&bench, "break-after-write:2,break-while-return:1")
        .is("ROLLBACK FAILED")
        .because("Could not put back: File 1 (penpot-save broke");
    assert_other(&bench.file(1), &file(1));
    assert_same(&bench.file(2), &file(2));
    bench.run("undo", &json!({ "job": ended.answer["job"] })).is("SAVED");
    all_is_as_before(&bench);
}

#[test]
fn a_server_that_says_nothing_for_a_while_is_waited_for() {
    let bench = two();
    // Ten seconds of the clock of the program.
    let slow = Fault::Before(Box::new(|_| std::thread::sleep(std::time::Duration::from_millis(100))));
    bench.penpot.fail(UPDATE, 2, slow);
    save_two(&bench, "quick").is("SAVED");
}

#[test]
fn a_server_that_says_nothing_more_is_said_and_what_is_left_can_be_undone() {
    for fault in [Fault::DoesAndGoesSilent, Fault::GoesSilent] {
        let bench = two();
        bench.penpot.fail(UPDATE, 2, fault);
        let ended = save_two(&bench, "quick").is("ROLLBACK FAILED").because("the server does not answer");
        for name in ["File 1", "File 2"] {
            assert!(ended.why().contains(name), "{}", ended.answer);
        }
        assert!(ended.steps.iter().any(|step| step.contains("Penpot may be down")), "{:?}", ended.steps);
        bench.penpot.world().is_silent = false;
        bench.run("undo", &json!({ "job": ended.answer["job"] })).is("SAVED");
        all_is_as_before(&bench);
    }
}

#[test]
fn a_server_that_comes_back_in_time_has_all_back() {
    let bench = two();
    bench.penpot.fail(UPDATE, 2, Fault::GoesSilent);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // When the program goes back it is silent still, and answers before it stops asking.
            while !bench.penpot.world().is_silent {
                std::thread::yield_now();
            }
            std::thread::sleep(std::time::Duration::from_millis(600));
            bench.penpot.world().is_silent = false;
        });
        save_two(&bench, "quick").is("ROLLED BACK");
    });
    all_is_as_before(&bench);
}

#[test]
fn undo_of_one_that_was_cut_puts_it_back() {
    let bench = two();
    save_two(&bench, "die-after-write:2");
    let job = bench.last_record()["id"].clone();
    bench
        .run("undo", &json!({ "job": job }))
        .is("NOTHING WRITTEN")
        .because("ended in ROLLED BACK: there is nothing to undo");
    all_is_as_before(&bench);
}
