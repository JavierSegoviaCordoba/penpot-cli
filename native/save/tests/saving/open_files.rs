// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Somebody has a file open in a page.

use crate::bench::Bench;
use crate::penpot::Fault;
use crate::plain_saves::{assert_same, some_changes};
use crate::sample::{file, id};

#[test]
fn a_file_that_nobody_has_open_is_saved() {
    let bench = Bench::new([file(1), file(2)]).with_session();
    bench.save(&[(1, some_changes(1)), (2, some_changes(2))]).is("SAVED");
}

#[test]
fn a_file_that_is_open_is_not_written() {
    let bench = Bench::new([file(1), file(2)]).with_session();
    bench.open(id(2));
    bench
        .save(&[(1, some_changes(1)), (2, some_changes(2))])
        .is("NOTHING WRITTEN")
        .because("\"File 2\" is open in a page");
    assert!(bench.penpot.world().saves.is_empty());
}

#[test]
fn the_connections_of_who_asks_are_nobody() {
    let bench = Bench::new([file(1)]).with_session();
    bench.open(id(1));
    let (_, session) = *bench.penpot.world().open.iter().next().unwrap();
    let mut job = bench.job(&[(1, some_changes(1))]);
    job["ours"] = serde_json::json!([session.to_string()]);
    bench.run("save", &job).is("SAVED");
}

#[test]
fn a_server_that_does_not_say_who_is_there_is_not_written() {
    let bench = Bench::new([file(1)]).with_session();
    bench.penpot.world().hears = false;
    bench
        .save(&[(1, some_changes(1))])
        .is("NOTHING WRITTEN")
        .because("the server does not say who has the file open");
    assert!(bench.penpot.world().saves.is_empty());
}

#[test]
fn a_server_that_stops_hearing_after_a_save_takes_all_back() {
    let bench = Bench::new([file(1), file(2)]).with_session();
    bench.penpot.fail("update-file", 1, Fault::After(Box::new(|world| world.hears = false)));
    bench
        .save(&[(1, some_changes(1)), (2, some_changes(2))])
        .is("ROLLED BACK")
        .because("after its save the server does not say who has a file open any more");
    for n in [1, 2] {
        assert_same(&bench.file(n), &file(n));
    }
}

#[test]
fn a_new_session_is_used_and_not_said() {
    // The secret is looked for in every line and file by the bench.
    let bench = Bench::new([file(1)]).with_session();
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    assert!(
        bench
            .penpot
            .world()
            .asked
            .iter()
            .all(|head| head.to_ascii_lowercase().contains("cookie:") || head.contains("/readyz"))
    );
}
