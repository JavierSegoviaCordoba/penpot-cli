// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `replay <file.transit> <commits.transit> <out.transit>`: does again what a page process of Penpot did, commit by commit, and asks the
//! engine for the sync of each component at the moment in which the page asked for it. Each answer is compared with the commit of the page,
//! with its undo. At the end it writes the file with every commit applied, to compare it with the one of the page.
//! The page says that a component was touched and then syncs it. When there is no commit of a sync after that, it had nothing to change.

use std::error::Error;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustc_hash::FxHashMap;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Change, Container, File, Files, Operation};
use penpot_sync_engine::sync::{Assets, Task, sync};
use penpot_sync_engine::transit::{read_from, write_to};
use penpot_sync_engine::value::{Pool, Value};

type Failure = Box<dyn Error>;

fn read(path: &str, pool: &mut Pool) -> Result<Value, Failure> {
    Ok(read_from(fs::File::open(path)?, pool)?)
}

fn list(commit: &Value, key: &str) -> Vec<Value> {
    commit.get(Keyword::new(key)).items().unwrap_or_default().to_vec()
}

/// The new layers have other ids, which go in pairs by their place.
fn pairs(ours: &[Change], theirs: &[Change]) -> FxHashMap<String, String> {
    let added = |changes: &[Change]| -> Vec<String> {
        let ids = changes.iter().filter_map(|change| match &change.action {
            Action::Add { id, .. } => Some(id.to_string()),
            _ => None,
        });
        ids.collect()
    };
    added(ours).into_iter().zip(added(theirs)).collect()
}

/// A change as text, with the operations of a layer in order, as theirs has no meaning.
fn plain(change: &Change, names: &FxHashMap<String, String>) -> Result<String, Failure> {
    let mut change = change.clone();
    if let Action::Modify { operations, .. } = &mut change.action {
        operations.sort_by_key(|operation| match operation {
            Operation::Set { attribute, .. } => attribute.name(),
            Operation::SetTouched(_) => "",
        });
    }
    let mut text = Vec::new();
    write_to(&change.to_value(), &mut text)?;
    let mut text = String::from_utf8(text)?;
    for (ours, theirs) in names {
        text = text.replace(ours, theirs);
    }
    Ok(text)
}

/// The first change that is not the same.
fn difference(ours: &[Change], theirs: &[Change], names: &FxHashMap<String, String>) -> Result<Option<String>, Failure> {
    for (at, (our, their)) in ours.iter().zip(theirs).enumerate() {
        if plain(our, names)? != plain(their, names)? {
            return Ok(Some(format!("change {at}\n  ours   {our:?}\n  theirs {their:?}")));
        }
    }
    Ok((ours.len() != theirs.len()).then(|| format!("{} changes of ours and {} of theirs", ours.len(), theirs.len())))
}

#[derive(Default)]
struct Counts {
    calls: usize,
    with_changes: usize,
    changes: usize,
    different: usize,
    undo_different: usize,
    refused: usize,
    working: Duration,
    longest: Duration,
}

impl Counts {
    fn compare(&mut self, files: &Files, task: &Task, page: Option<&Value>) -> Result<(), Failure> {
        let read = |key| list_of_changes(page, key);
        let (redo, undo) = (read("redo")?, read("undo")?);
        let start = Instant::now();
        let answer = sync(files, task);
        let took = start.elapsed();
        self.calls += 1;
        self.working += took;
        self.longest = self.longest.max(took);
        self.with_changes += usize::from(!redo.is_empty());
        self.changes += redo.len();
        let answer = match answer {
            Ok(answer) => answer,
            Err(reason) => {
                self.refused += 1;
                println!("call {} refused: {reason}", self.calls);
                return Ok(());
            }
        };
        let names = pairs(&answer.redo, &redo);
        if let Some(found) = difference(&answer.redo, &redo, &names)? {
            self.different += 1;
            println!("call {} is different: {found}", self.calls);
        } else if let Some(found) = difference(&answer.undo.into_iter().collect::<Vec<_>>(), &undo, &names)? {
            self.undo_different += 1;
            println!("call {} takes back something different: {found}", self.calls);
        }
        Ok(())
    }
}

fn list_of_changes(commit: Option<&Value>, key: &str) -> Result<Vec<Change>, Failure> {
    let changes = commit.map(|commit| list(commit, key)).unwrap_or_default();
    Ok(changes.iter().map(Change::from_value).collect::<Result<_, _>>()?)
}

/// The changes of tokens are not the work of this engine, and the sync does not read them.
fn apply(file: &mut File, commit: &Value) -> Result<(), Failure> {
    let mut layers = Vec::new();
    for change in list(commit, "redo") {
        match change.get(kw::TYPE).as_keyword().map(Keyword::name) {
            Some("set-token") => {}
            Some("add-component" | "mod-component") => file.change_component(&change)?,
            _ => layers.push(Change::from_value(&change)?),
        }
    }
    Ok(file.apply(&layers)?)
}

fn origin(commit: &Value, name: &str) -> bool {
    let origin = commit.get(Keyword::new("origin"));
    let text = origin.as_keyword().map(Keyword::name).or(origin.as_text()).unwrap_or_default();
    text.rsplit('/').next() == Some(name)
}

fn main() -> Result<(), Failure> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [file, commits, out] = arguments.as_slice() else {
        return Err("say the file, the commits and where to write the file with them".into());
    };
    let mut pool = Pool::default();
    let file = File::new(read(file, &mut pool)?)?;
    let (id, mut files) = (file.id, Files::default());
    files.insert(id, Arc::new(file));
    let commits = read(commits, &mut pool)?;
    let commits = commits.items().ok_or("the commits are not a list")?;
    let (mut counts, mut applying) = (Counts::default(), Duration::ZERO);
    for (at, commit) in commits.iter().enumerate() {
        let start = Instant::now();
        apply(Arc::make_mut(files.get_mut(&id).ok_or("the file is not there")?), commit)?;
        applying += start.elapsed();
        if origin(commit, "touch-component") {
            let touched: Option<Uuid> = list(commit, "redo").first().and_then(|change| change.get(kw::ID).as_uuid());
            let task = Task {
                file: id,
                library: id,
                assets: Some(Assets::Components),
                asset: Some(touched.ok_or("a component is touched without saying which")?),
            };
            let next = commits.get(at + 1).filter(|next| origin(next, "sync-file"));
            counts.compare(&files, &task, next)?;
        }
    }
    let Counts {
        calls,
        with_changes,
        changes,
        different,
        undo_different,
        refused,
        working,
        longest,
    } = counts;
    println!("{calls} calls, {with_changes} of them with changes, {changes} changes: {different} different, {refused} refused");
    println!("{undo_different} that take back something different");
    println!(
        "worked out in {working:.2?}, the longest in {longest:.2?}; the {} commits applied in {applying:.2?}",
        commits.len()
    );
    let file = &files[&id];
    let containers: Vec<Container> = file.containers().cloned().collect();
    let Value::Map(mut value) = file.value.clone() else {
        return Err("the file is not a map".into());
    };
    Arc::make_mut(&mut value).set(kw::DATA, file.with_objects(&containers, &[], 0));
    write_to(&Value::Map(value), &mut std::io::BufWriter::new(fs::File::create(out)?))?;
    Ok(())
}
