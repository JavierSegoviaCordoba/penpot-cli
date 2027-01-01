// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What is read is written again with nothing lost.

#[path = "support/design.rs"]
mod design;

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::transit::{read, read_from, write};
use penpot_sync_engine::value::{Pool, Value};

fn there_and_back(json: &str) -> String {
    write(&read(json, &mut Pool::default()).unwrap()).unwrap()
}

#[test]
fn every_kind_of_value_is_written_as_it_came() {
    let cases = [
        r#"["^ "]"#,
        "[]",
        r##"["~#'","one text"]"##,
        r##"["~#'",null]"##,
        r#"["^ ","~:a",null,"~:flag",true,"~:b",[1,-2.5,1e+21,0.30000000000000004]]"#,
        r#"["~:name","^0","~:x","~:x","name","name"]"#,
        r#"[["^ ","name",1],["^ ","^0",2]]"#,
        r#"["~~home","~^up","~`tick","~^","~~"]"#,
        r#"["a \"b\" \\ \n\t\u0001 ñ 😀"]"#,
        r#"["~u01234567-89ab-cdef-8123-456789abcdef","~m1577836800000","~t2020-01-01T00:00:00.000Z"]"#,
        r#"["^ ","~i1",1,"~d1.5",2,"~?t",3,"~_",4]"#,
        r#"["~zNaN","~zINF","~z-INF","~i9007199254740993"]"#,
        r##"["~#set",["~:a","~:b"]]"##,
        r##"["~#list",[1,["~#set",[]]]]"##,
        r##"["~#cmap",[["^ ","~:id",1],"one",[1,2],"two"]]"##,
        r##"["~#ordered-map",[["a",1],["b",2]]]"##,
        r##"["~#penpot/tokens-lib",["^ ","~:sets",["~#ordered-set",["~:one"]]]]"##,
        r##"["~#point",["^ ","~:x",1,"~:y",null]]"##,
        r##"["~#penpot/path-data","~bAQAAAAAAAAAAAAAAAAAAAAAAAAAAAIA/AAAAQA=="]"##,
        r##"["~#penpot/fills",[["^ ","~:fill-color","#0a141e","~:fill-opacity",0.5]]]"##,
    ];
    for json in cases {
        assert_eq!(there_and_back(json), json);
    }
}

#[test]
fn the_codes_start_again_when_there_are_too_many() {
    let names: Vec<Value> = (0..5_000).map(|n| Keyword::new(&format!("name-{}", n % 2_500)).into()).collect();
    let names = Value::vector(names);
    assert_eq!(read(&write(&names).unwrap(), &mut Pool::default()).unwrap(), names);
}

#[test]
fn a_page_of_a_server_is_read_layer_by_layer() {
    let json = design::page(300, 20);
    let page = read(&json, &mut Pool::default()).unwrap();
    assert_eq!(read_from(json.as_bytes(), &mut Pool::default()).unwrap(), page);
    let written = write(&page).unwrap();
    assert_eq!(read(&written, &mut Pool::default()).unwrap(), page);
    assert_eq!(there_and_back(&written), written);

    let Value::Tagged(objects) = page.get(kw::OBJECTS) else {
        panic!("the layers have no tag")
    };
    let objects = objects.1.as_map().unwrap();
    assert_eq!(objects.len(), 300);
    let (_, last) = objects.iter().last().unwrap();
    assert_eq!(last.get(kw::R1), Value::from(8.0));
    assert_eq!(last.get(kw::POINTS).items().unwrap().len(), 4);
}

#[test]
fn what_is_broken_is_an_error() {
    for json in [
        "",
        "[",
        "[1] 2",
        r#"["^ ","~:a"]"#,
        r##"["~#point"]"##,
        r#"["^5"]"#,
        r##"["~#set",[],[]]"##,
        "{}",
    ] {
        assert!(read(json, &mut Pool::default()).is_err(), "{json}");
    }
}
