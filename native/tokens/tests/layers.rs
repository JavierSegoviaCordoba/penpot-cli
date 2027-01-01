// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the tokens write in the layers of small invented files, compared with what Penpot wrote (see recorder/).

use std::path::Path;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::model::{File, Files, Objects};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use penpot_tokens::check::Report;
use penpot_tokens::check::layers::{compare, read_fonts};
use penpot_tokens::fonts::Fonts;
use penpot_tokens::write::{Active, write};

fn read(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/layers")
        .join(name)
        .with_extension("transit");
    read_from(std::fs::File::open(path).unwrap(), &mut Pool::default()).unwrap()
}

/// What was said of a case, against what Penpot left, and against the layers as they were.
fn compared(name: &str) -> [Report; 2] {
    let case = read(name);
    let file = File::new(case.get(Keyword::new("before"))).unwrap();
    let mut files = Files::default();
    files.insert(file.id, file.clone().into());
    if let Some(libraries) = case.get(Keyword::new("libs")).items() {
        for library in libraries {
            let library = File::new(library.clone()).unwrap();
            files.insert(library.id, library.into());
        }
    }
    let after = case.get(Keyword::new("after"));
    let page = |id| match after.as_map()?.get(id).get(kw::OBJECTS) {
        Value::Map(objects) => Objects::new(objects).ok(),
        _ => None,
    };
    let fonts = read_fonts(&read("fonts")).unwrap();
    let mut reports = [Report::default(), Report::default()];
    compare(&files, &file, &fonts, page, &mut reports[0]).unwrap();
    compare(&files, &file, &fonts, |id| Some(file.page(id)?.objects.clone()), &mut reports[1]).unwrap();
    reports
}

fn check(name: &str) {
    let [report, untouched] = compared(name);
    assert!(report.different.is_empty(), "{}", report.different.join("\n"));
    assert!(report.refused.is_empty(), "{}", report.refused.join("\n"));
    assert!(report.equal > 1);
    assert!(!untouched.different.is_empty(), "the case writes nothing");
}

macro_rules! cases {
    ($($name:ident)*) => { $(#[test] fn $name() { check(stringify!($name)); })* };
}

cases! { radius colours numbers shadows texts layouts mixed grouped sizes many rows styles sets }

#[test]
fn a_page_gets_its_colour() {
    let case = read("background");
    let file = File::new(case.get(Keyword::new("before"))).unwrap();
    let files = Files::from_iter([(file.id, file.clone().into())]);
    let active = Active::of(&files, file.id, &Fonts::default()).unwrap().unwrap();
    for (id, after) in case.get(Keyword::new("after")).as_map().unwrap().iter() {
        let id = id.as_uuid().unwrap();
        let mut objects = file.page(id).unwrap().objects.clone();
        let written = write(&active, id, &objects.clone(), &mut objects).unwrap();
        assert_eq!(written.background.as_deref(), after.get(Keyword::new("background")).as_text());
        assert!(written.changed.is_empty());
    }
}

#[test]
fn a_place_and_a_turn_are_refused() {
    let [report, _] = compared("moved");
    assert_eq!(report.refused.len(), 1);
}
