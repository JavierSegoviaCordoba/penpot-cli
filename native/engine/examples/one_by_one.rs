// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `one_by_one <case>`: takes the components of the library of a case one at a time, each one over what the ones before left, and says how
//! long a call takes. With `check`, each answer is compared with the one for the same file written and read again, which has nothing kept.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use penpot_sync_engine::case::read_case;
use penpot_sync_engine::cljs::{Uuid, kw, use_numbered_ids};
use penpot_sync_engine::model::{Container, File};
use penpot_sync_engine::sync::{Assets, Task, sync};
use penpot_sync_engine::value::Value;

/// The file with what changed in it, as if it had just been opened.
fn again(file: &File) -> Result<File, Box<dyn Error>> {
    let containers: Vec<Container> = file.containers().cloned().collect();
    let Value::Map(mut value) = file.value.clone() else {
        return Err("the file is not a map".into());
    };
    Arc::make_mut(&mut value).set(kw::DATA, file.with_objects(&containers, &[], 0));
    Ok(File::new(Value::Map(value))?)
}

fn main() -> Result<(), Box<dyn Error>> {
    use_numbered_ids();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut case = read_case(Path::new(arguments.first().ok_or("say the folder of a case")?))?;
    let check = arguments.iter().any(|argument| argument == "check");
    let library = case.files.get(&case.task.library).ok_or("the library is not there")?;
    let components = library.data(kw::COMPONENTS);
    let ids: Vec<Uuid> = components
        .as_map()
        .into_iter()
        .flat_map(|map| map.iter())
        .filter_map(|(id, _)| id.as_uuid())
        .collect();
    let (mut working, mut applying, mut longest, mut changes, mut refused) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0, 0);
    for id in &ids {
        let task = Task {
            assets: Some(Assets::Components),
            asset: Some(*id),
            ..case.task
        };
        let start = Instant::now();
        let answer = sync(&case.files, &task);
        working += start.elapsed();
        longest = longest.max(start.elapsed());
        let Ok(answer) = answer else {
            refused += 1;
            continue;
        };
        if check {
            let mut files = case.files.clone();
            files.insert(task.file, Arc::new(again(&case.files[&task.file])?));
            assert_eq!(answer.redo.len(), sync(&files, &task)?.redo.len(), "the changes of a component");
        }
        changes += answer.redo.len();
        let start = Instant::now();
        let file = case.files.get_mut(&case.task.file).ok_or("the file is not there")?;
        Arc::make_mut(file).apply(&answer.redo)?;
        applying += start.elapsed();
    }
    println!("{} components, {changes} changes, {refused} refused", ids.len());
    println!("worked out in {working:.2?}, the longest in {longest:.2?}, applied in {applying:.2?}");
    Ok(())
}
