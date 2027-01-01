// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The tokens of a library after each change of a token, compared with the ones that Penpot left (see recorder/).

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use penpot_tokens::library::set_token;

/// The same library, without the times of its changes.
fn without_times(value: &Value) -> Value {
    match value {
        Value::Tagged(tagged) => Value::Tagged((tagged.0.clone(), without_times(&tagged.1)).into()),
        Value::Vector(items) => Value::vector(items.iter().map(without_times).collect()),
        Value::Map(map) => {
            let entries = map.iter().filter(|(key, _)| *key != Keyword::new("modified-at").into());
            Value::Map(std::sync::Arc::new(
                entries.map(|(key, value)| (key.clone(), without_times(value))).collect(),
            ))
        }
        other => other.clone(),
    }
}

#[test]
fn a_token_changes_is_renamed_added_and_deleted() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/layers/changes.transit");
    let case = read_from(std::fs::File::open(path).unwrap(), &mut Pool::default()).unwrap();
    let mut library = case.get(Keyword::new("library"));
    let steps = case.get(Keyword::new("steps"));
    for (n, step) in steps.items().unwrap().iter().enumerate() {
        let before = library.clone();
        let change = step.get(Keyword::new("change"));
        set_token(&mut library, &change).unwrap();
        let theirs = step.get(Keyword::new("library"));
        assert_eq!(
            without_times(&library),
            without_times(&theirs),
            "the change {n}, {:?}",
            change.get(kw::NAME)
        );
        if n != 8 {
            assert_ne!(without_times(&library), without_times(&before), "the change {n} does nothing");
        }
    }
}
