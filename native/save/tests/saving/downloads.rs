// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Files that go to a folder, for another program and for the save that comes after.

use std::path::Path;

use penpot_save::files::read;
use serde_json::{Value as Json, json};

use crate::bench::Bench;
use crate::plain_saves::{assert_same, some_changes};
use crate::sample::{PROJECT, TEAM, file, id};

fn downloaded(bench: &Bench, files: &[u64]) -> Json {
    let ids: Vec<_> = files.iter().map(|n| id(*n).to_string()).collect();
    bench.run("download", &json!({ "files": ids, "to": bench.folder.join("files") })).answer
}

fn asked(bench: &Bench, command: &str) -> usize {
    bench.penpot.world().asked.iter().filter(|head| head.contains(command)).count()
}

#[test]
fn each_file_is_left_in_the_folder_with_what_it_says_of_itself() {
    let bench = Bench::new([file(1), file(2)]);
    let answer = downloaded(&bench, &[2, 1]);
    for (at, n) in [2, 1].into_iter().enumerate() {
        let said = &answer["files"][at];
        assert_eq!(said["name"], format!("File {n}"));
        assert_eq!(said["revn"], 7);
        assert_eq!(said["is-shared"], false);
        assert_eq!(said["team-id"], id(TEAM).to_string());
        assert_eq!(said["project-id"], id(PROJECT).to_string());
        assert_same(&read(Path::new(said["path"].as_str().unwrap())).unwrap(), &file(n));
    }
    assert_eq!(answer["missing"], json!([]));
    assert_eq!(
        std::fs::read_dir(bench.folder.join("files")).unwrap().count(),
        2,
        "nothing by halves stays"
    );
}

#[test]
fn a_copy_that_is_kept_is_not_asked_again() {
    let bench = Bench::new([file(1)]);
    let cache = bench.folder.join("cache");
    let bench = bench.with("PENPOT_CLI_CACHE", cache.to_string_lossy());
    let first = downloaded(&bench, &[1]);
    assert_eq!(asked(&bench, "get-file "), 1);
    assert_eq!(downloaded(&bench, &[1])["files"], first["files"]);
    assert_eq!(asked(&bench, "get-file "), 1);
    assert_same(&read(&bench.folder.join(format!("files/{}.transit", id(1)))).unwrap(), &file(1));
    // One that is changed is.
    bench.save(&[(1, some_changes(1))]).is("SAVED");
    assert_eq!(downloaded(&bench, &[1])["files"][0]["revn"], 8);
}

#[test]
fn one_that_is_not_there_is_said() {
    let bench = Bench::new([file(1)]);
    let answer = downloaded(&bench, &[3, 1]);
    assert_eq!(answer["missing"], json!([id(3).to_string()]));
    assert_eq!(answer["files"].as_array().unwrap().len(), 1);
}

#[test]
fn one_that_somebody_has_open_is_known_before_it_is_downloaded() {
    let bench = Bench::new([file(1), file(2)]).with_session();
    bench.open(id(2));
    let free = json!({ (id(1).to_string()): "File 1", (id(2).to_string()): "File 2" });
    let job = json!({ "files": [id(1).to_string()], "free": free });
    bench.run("download", &job).is("NOTHING WRITTEN").because("\"File 2\" is open in a page");
    assert_eq!(asked(&bench, "get-file "), 0);
}

#[test]
fn a_write_that_was_cut_goes_back_before_its_file_is_downloaded() {
    let bench = Bench::new([file(1)]);
    bench.broken("save", &bench.job(&[(1, some_changes(1))]), "die-after-write:1");
    assert_eq!(bench.penpot.world().saves.len(), 1);
    let to = bench.folder.join("files");
    let free = json!({ (id(1).to_string()): "File 1" });
    let ended = bench.run("download", &json!({ "files": [id(1).to_string()], "to": to, "free": free }));
    let path = ended.answer["files"][0]["path"].as_str().unwrap().to_owned();
    assert_same(&read(Path::new(&path)).unwrap(), &file(1));
    // The save that comes after takes it as it is there.
    let mut job = bench.job(&[(1, some_changes(1))]);
    job["files"][0]["before"] = json!(path);
    bench.run("save", &job).is("SAVED");
}
