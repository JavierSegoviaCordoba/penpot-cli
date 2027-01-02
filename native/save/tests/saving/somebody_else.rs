// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Somebody else saves the same file.

use penpot_save::state::State;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use crate::bench::Bench;
use crate::parted_saves::{SMALL, many_changes};
use crate::penpot::{Fault, World};
use crate::plain_saves::{assert_other, assert_same, some_changes};
use crate::sample::{board_of, file, id, page_of, rename, set};

const UPDATE: &str = "update-file";

/// A layer that the changes do not touch.
fn quiet() -> u64 {
    board_of(1, 2, 3) + 1
}

fn somebody(changes: Vec<Value>) -> Box<dyn FnOnce(&mut World) + Send> {
    Box::new(move |world| world.somebody_saves(id(1), &changes))
}

fn name_of(bench: &Bench, page: u64, layer: u64) -> String {
    let file = State::read(&bench.file(1)).unwrap();
    let layer: Uuid = id(layer);
    file.page(id(page))
        .unwrap()
        .layers
        .get(layer)
        .unwrap()
        .get(kw::NAME)
        .as_text()
        .unwrap()
        .to_owned()
}

#[test]
fn a_file_that_changed_meanwhile_is_not_written() {
    let bench = Bench::new([file(1), file(2)]);
    bench
        .penpot
        .fail("get-file", 2, Fault::After(somebody(vec![rename(page_of(1, 2), quiet(), "Of John Doe")])));
    bench
        .save(&[(1, some_changes(1)), (2, some_changes(2))])
        .is("NOTHING WRITTEN")
        .because("\"File 1\" was saved by somebody else meanwhile");
    assert_eq!(bench.penpot.world().saves.len(), 1);
    assert_same(&bench.file(2), &file(2));
}

#[test]
fn both_changes_stay_when_they_are_in_other_places() {
    for is_before in [true, false] {
        let bench = Bench::new([file(1)]);
        let other = somebody(vec![rename(page_of(1, 2), quiet(), "Of John Doe")]);
        bench
            .penpot
            .fail(UPDATE, 1, if is_before { Fault::Before(other) } else { Fault::After(other) });
        let ended = bench.save(&[(1, some_changes(1))]).is("SAVED");
        let note = ended.answer["written"][0]["note"].as_str().unwrap_or_default().to_owned();
        assert!(note.contains("somebody else saved the same file"), "{}", ended.answer);
        assert_eq!(name_of(&bench, page_of(1, 2), quiet()), "Of John Doe");
        assert_eq!(name_of(&bench, page_of(1, 1), board_of(1, 1, 1) + 1), "Another name");
    }
}

#[test]
fn what_somebody_did_after_stays_when_the_write_goes_back() {
    let bench = Bench::new([file(1), file(2)]);
    bench
        .penpot
        .fail(UPDATE, 1, Fault::After(somebody(vec![rename(page_of(1, 2), quiet(), "Of John Doe")])));
    bench.penpot.fail(UPDATE, 2, Fault::Says(400));
    bench.save(&[(1, some_changes(1)), (2, some_changes(2))]).is("ROLLED BACK");
    assert_eq!(name_of(&bench, page_of(1, 2), quiet()), "Of John Doe");
    assert_eq!(
        name_of(&bench, page_of(1, 1), board_of(1, 1, 1) + 1),
        format!("Box {}", board_of(1, 1, 1) + 1)
    );
}

#[test]
fn a_change_of_somebody_in_the_same_place_is_never_trodden_on() {
    let bench = Bench::new([file(1), file(2)]);
    let same = board_of(1, 1, 1) + 1;
    bench
        .penpot
        .fail(UPDATE, 1, Fault::After(somebody(vec![rename(page_of(1, 1), same, "Of John Doe")])));
    bench
        .save(&[(1, some_changes(1)), (2, some_changes(2))])
        .is("ROLLBACK FAILED")
        .because("somebody changed the same after us");
    assert_eq!(name_of(&bench, page_of(1, 1), same), "Of John Doe");
    assert_same(&bench.file(2), &file(2));
}

#[test]
fn an_undo_says_where_somebody_changed_after() {
    let bench = Bench::new([file(1)]);
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    let (page, layer) = (page_of(1, 1), board_of(1, 1, 1) + 2);
    bench.penpot.world().somebody_saves(id(1), &[set(page, layer, "opacity", 0.7)]);
    let before = bench.file(1);
    let ended = bench
        .run("undo", &serde_json::json!({}))
        .is("NOTHING WRITTEN")
        .because("were changed by somebody after it");
    assert_eq!(ended.answer["problems"][0]["what"], "somebody changed it after: opacity");
    assert_eq!(ended.answer["problems"][0]["file"], "File 1");
    assert_same(&bench.file(1), &before);
    assert_other(&bench.file(1), &file(1));
}

/// What the server does not say by itself: the save of somebody came between our last look and the copy that it makes before it puts a version back.
#[test]
fn a_save_just_before_a_version_goes_back_is_not_lost() {
    let bench = Bench::new([file(1)]);
    bench.penpot.fail(UPDATE, 1, Fault::IsOnItsWay);
    let other = vec![rename(page_of(1, 2), quiet(), "Of John Doe")];
    bench.penpot.fail("restore-file-snapshot", 1, Fault::Before(somebody(other.clone())));
    let ended = bench
        .save(&[(1, some_changes(1))])
        .is("NOTHING WRITTEN")
        .because("with what somebody else saved meanwhile: File 1");
    assert!(!ended.why().contains("As it was before"), "{}", ended.answer);
    let mut expected = State::read(&file(1)).unwrap();
    expected.apply(&other, 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
    // The way is closed also after what they did came back.
    assert!(!bench.penpot.world().arrives());
    assert_same(&bench.file(1), &expected.to_value());
}

#[test]
fn a_save_just_before_the_parts_go_back_is_not_lost() {
    let bench = Bench::new([file(1)]).with("PENPOT_CLI_MB", SMALL);
    bench.penpot.fail(UPDATE, 3, Fault::Says(400));
    let other = vec![Value::map([(kw::TYPE, Keyword::new("del-color").into()), (kw::ID, id(1001).into())])];
    bench.penpot.fail("restore-file-snapshot", 1, Fault::Before(somebody(other.clone())));
    let ended = bench
        .save(&[(1, many_changes(1))])
        .is("ROLLED BACK")
        .because("with what somebody else saved meanwhile: File 1");
    assert!(!ended.why().contains("As it was before"), "{}", ended.answer);
    let mut expected = State::read(&file(1)).unwrap();
    expected.apply(&other, 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}

/// A second one comes while what the first one did is put back: nothing more is moved, and it is said where it is.
#[test]
fn two_saves_around_a_version_are_said_with_the_version_that_has_them() {
    let bench = Bench::new([file(1)]);
    bench.penpot.fail(UPDATE, 1, Fault::IsOnItsWay);
    let name = |name| vec![rename(page_of(1, 2), quiet(), name)];
    bench
        .penpot
        .fail("restore-file-snapshot", 1, Fault::Before(somebody(name("Of John Doe"))));
    bench
        .penpot
        .fail("restore-file-snapshot", 2, Fault::Before(somebody(name("Of Jane Doe"))));
    let ended = bench
        .save(&[(1, some_changes(1))])
        .is("ROLLBACK FAILED")
        .because("what the first one did is in the version");
    let world = bench.penpot.world();
    let copies = world.files[&id(1)].versions.iter().filter(|version| version.is_copy);
    let said: Vec<_> = copies.map(|copy| ended.why().contains(&copy.id.to_string())).collect();
    assert_eq!(said, [true, true], "{}", ended.answer);
}

/// Ours has no answer, and the save that is seen there is of somebody else: ours may still arrive.
#[test]
fn a_save_of_somebody_is_not_taken_for_ours_that_is_on_its_way() {
    let bench = Bench::new([file(1)]);
    let other = vec![rename(page_of(1, 2), quiet(), "Of John Doe")];
    bench.penpot.fail("create-file-snapshot", 1, Fault::After(somebody(other.clone())));
    bench.penpot.fail(UPDATE, 1, Fault::IsOnItsWay);
    bench
        .save(&[(1, some_changes(1))])
        .is("NOTHING WRITTEN")
        .because("with what somebody else saved meanwhile: File 1");
    assert!(!bench.penpot.world().arrives());
    let mut expected = State::read(&file(1)).unwrap();
    expected.apply(&other, 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}

/// The server says no, and the save that is seen there is of somebody else.
#[test]
fn a_save_of_somebody_beside_one_that_was_refused_stays_and_is_said() {
    let bench = Bench::new([file(1)]);
    let other = vec![rename(page_of(1, 2), quiet(), "Of John Doe")];
    bench.penpot.fail("create-file-snapshot", 1, Fault::After(somebody(other.clone())));
    bench.penpot.fail(UPDATE, 1, Fault::Says(500));
    let ended = bench
        .save(&[(1, some_changes(1))])
        .is("NOTHING WRITTEN")
        .because("with what somebody else saved meanwhile: File 1");
    assert!(!ended.why().contains("As it was before"), "{}", ended.answer);
    assert_eq!(bench.penpot.world().faults.count("restore-file-snapshot"), 0);
    let mut expected = State::read(&file(1)).unwrap();
    expected.apply(&other, 1).unwrap();
    assert_same(&bench.file(1), &expected.to_value());
}
