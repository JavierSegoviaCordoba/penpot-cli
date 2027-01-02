// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The commits that the page of Penpot made.

use std::collections::VecDeque;
use std::path::Path;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Change, ContainerId, File, Operation};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use serde::Deserialize;

#[derive(Deserialize)]
struct Line {
    number: usize,
    origin: String,
    step: usize,
}

pub struct Commit {
    pub number: usize,
    pub origin: String,
    pub step: usize,
    /// Whether it was added to the last thing that was done.
    pub stacked: bool,
    /// Whether the components do not follow it.
    pub alone: bool,
    /// Whether the page says that its layers only move, also when they do not.
    pub moves: bool,
    pub group: Option<Uuid>,
    redo: Vec<Value>,
}

impl Commit {
    /// The component that was marked as changed.
    pub fn touched(&self) -> Option<Uuid> {
        (self.origin == "touch-component")
            .then(|| self.redo.first()?.get(kw::ID).as_uuid())
            .flatten()
    }

    /// Whether it changes no layer and no component, and so nobody compares it.
    pub fn is_of_the_library(&self) -> bool {
        let object = |change: &Value| change.get(Keyword::new("object-type")).as_keyword().map(Keyword::name);
        self.redo.iter().all(|change| match change.get(kw::TYPE).as_keyword().map(Keyword::name) {
            Some("set-token" | "set-flow" | "set-guide" | "mod-page") => true,
            Some("set-plugin-data") => object(change) != Some("shape"),
            _ => false,
        })
    }

    pub fn layers(&self) -> usize {
        self.redo.len()
    }

    /// The changes of layers. The ones of the library itself are done here.
    pub fn apply(&self, file: &mut File) -> Result<Vec<Change>> {
        let mut changes = Vec::new();
        for change in &self.redo {
            match change.get(kw::TYPE).as_keyword().map(Keyword::name) {
                Some("del-component") => file.delete_component(change.get(kw::ID).as_uuid().context("no component")?)?,
                Some("set-token") => set_token(file, change)?,
                Some("add-component" | "mod-component") => file.change_component(change)?,
                Some("set-flow" | "set-guide" | "mod-page") => {}
                Some("set-plugin-data") => changes.extend(plugin_data(file, change)),
                _ => changes.push(Change::from_value(change)?),
            }
        }
        file.apply(&changes)?;
        Ok(changes)
    }
}

/// The data of a plugin in a layer, as a change of the layer.
fn plugin_data(file: &File, change: &Value) -> Option<Change> {
    let get = |name: &str| change.get(Keyword::new(name));
    let (page, id) = (get("page-id").as_uuid()?, get("object-id").as_uuid()?);
    let (attribute, space) = (Keyword::new("plugin-data"), get("namespace").as_keyword()?);
    let map = |value: Value| value.as_map().cloned().unwrap_or_default();
    let mut all = map(file.page(page)?.objects.get(id)?.get(attribute));
    let mut inside = map(all.get(space).clone());
    match get("value") {
        Value::Nil => inside.remove(&get("key")),
        value => inside.insert(get("key"), value),
    }
    all.set(space, Value::Map(inside.into()));
    let operations = vec![Operation::untouched(attribute, Value::Map(all.into()))];
    let action = Action::Modify { id, operations };
    Some(Change {
        container: ContainerId::Page(page),
        action,
    })
}

fn set_token(file: &mut File, change: &Value) -> Result<()> {
    let key = Keyword::new("tokens-lib");
    let (Value::Map(mut all), Value::Map(mut data)) = (file.value.clone(), file.value.get(kw::DATA)) else {
        anyhow::bail!("the file has no data");
    };
    let mut library = data.get(key).clone();
    penpot_tokens::library::set_token(&mut library, change)?;
    std::sync::Arc::make_mut(&mut data).set(key, library);
    std::sync::Arc::make_mut(&mut all).set(kw::DATA, Value::Map(data));
    file.value = Value::Map(all);
    Ok(())
}

pub struct Record(VecDeque<Commit>);

impl Record {
    /// Without the ones that say nothing.
    pub fn read(run: &Path, pool: &mut Pool) -> Result<Self> {
        let lines: Vec<Line> = serde_json::from_str(&std::fs::read_to_string(run.join("commits.json"))?)?;
        let source = std::fs::File::open(run.join("commits.transit"))?;
        let all = read_from(source, pool).map_err(|error| anyhow::anyhow!("{error}"))?;
        let all = all.items().context("the commits are not a list")?;
        let commits = lines.into_iter().zip(all).map(|(line, commit)| Commit {
            number: line.number,
            origin: line.origin.rsplit('/').next().unwrap_or_default().to_owned(),
            step: line.step,
            stacked: commit.get(Keyword::new("stack-undo?")).truthy(),
            alone: commit.get(Keyword::new("skip-component-sync?")).truthy(),
            moves: commit.get(Keyword::new("translation?")).truthy(),
            group: commit.get(Keyword::new("undo-group")).as_uuid(),
            redo: commit.get(Keyword::new("redo")).items().unwrap_or_default().to_vec(),
        });
        Ok(Self(commits.filter(|commit| !commit.redo.is_empty()).collect()))
    }

    /// Leaves the file as it was before a step.
    pub fn skip(&mut self, step: usize, file: &mut File) -> Result<()> {
        while let Some(commit) = self.0.pop_front_if(|commit| commit.step < step) {
            commit.apply(file)?;
        }
        Ok(())
    }

    pub fn next(&self) -> Option<&Commit> {
        self.0.front()
    }

    pub fn take(&mut self) -> Option<Commit> {
        self.0.pop_front()
    }

    /// The ids of what is new, in the order in which they are made: the one of a component goes before the ones of its layers.
    pub fn new_ids(&self) -> Vec<Uuid> {
        let of = |commit: &Commit, kind: &str| {
            let is = |change: &&Value| change.get(kw::TYPE).as_keyword().map(Keyword::name) == Some(kind);
            let goes = |change: &&Value| kind == "set-flow" && change.get(Keyword::new("params")).is_nil();
            let new = commit.redo.iter().filter(is).filter(|change| !goes(change));
            new.filter_map(|change| change.get(kw::ID).as_uuid()).collect::<Vec<_>>()
        };
        let commits = self.0.iter();
        commits
            .flat_map(|commit| {
                let token = commit.redo.first().filter(|_| commit.origin == "create-token");
                let token = token.and_then(|change| change.get(Keyword::new("token-id")).as_uuid());
                let others = ["add-component", "add-obj", "set-flow"].map(|kind| of(commit, kind)).concat();
                token.into_iter().chain(others).collect::<Vec<_>>()
            })
            .collect()
    }

    /// The commits of a step that nobody took.
    pub fn left(&self, step: usize) -> usize {
        self.0.iter().filter(|commit| commit.step <= step).count()
    }
}
