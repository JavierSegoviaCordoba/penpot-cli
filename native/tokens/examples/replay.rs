// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `replay <fonts.transit> <commits.transit> <file.transit> [library.transit...]`: does again the commits of a page process of Penpot, and each time that it
//! wrote the tokens, writes them here and compares every layer. The commits of one time are the ones that come together from
//! `update-shapes-buffer`, one for each page.

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::sync::Arc;
use std::time::Instant;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Change, File, Files, Objects};
use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::{Pool, Value};
use penpot_tokens::check::Report;
use penpot_tokens::check::layers::{compare, read_fonts};
use penpot_tokens::library::set_token;
use penpot_tokens::write::{Active, write};

type Failure = Box<dyn Error>;

fn apply(file: &mut File, commit: &Value) -> Result<(), Failure> {
    let mut layers = Vec::new();
    for change in commit.get(Keyword::new("redo")).items().unwrap_or_default() {
        match change.get(kw::TYPE).as_keyword().map(Keyword::name) {
            Some("set-token") => {
                let Value::Map(whole) = &mut file.value else {
                    return Err("the file is not a map".into());
                };
                let mut data = whole.get(kw::DATA).as_map().cloned().ok_or("the file has no data")?;
                let mut library = data.get(Keyword::new("tokens-lib")).clone();
                set_token(&mut library, change)?;
                data.set(Keyword::new("tokens-lib"), library);
                Arc::make_mut(whole).set(kw::DATA, Value::Map(Arc::new(data)));
            }
            Some("add-component" | "mod-component") => file.change_component(change)?,
            _ => layers.push(Change::from_value(change)?),
        }
    }
    Ok(file.apply(&layers)?)
}

fn is_of_tokens(commit: &Value) -> bool {
    let origin = commit.get(Keyword::new("origin"));
    origin.as_keyword().is_some_and(|origin| origin.name().ends_with("/update-shapes-buffer"))
}

fn main() -> Result<(), Failure> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [fonts, commits, files @ ..] = given.as_slice() else {
        return Err("say the fonts, the commits and the files".into());
    };
    let mut pool = Pool::default();
    let mut read = |path: &String| -> Result<Value, Failure> { Ok(read_from(fs::File::open(path)?, &mut pool)?) };
    let fonts = read_fonts(&read(fonts)?)?;
    let commits = read(commits)?;
    let mut all = Files::default();
    let mut first = None;
    for path in files {
        let file = File::new(read(path)?)?;
        first.get_or_insert(file.id);
        all.insert(file.id, Arc::new(file));
    }
    let id = first.ok_or("say the files")?;
    let commits = commits.items().ok_or("the commits are not a list")?;
    let mut at = 0;
    while at < commits.len() {
        if !is_of_tokens(&commits[at]) {
            apply(Arc::make_mut(all.get_mut(&id).ok_or("no file")?), &commits[at])?;
            at += 1;
            continue;
        }
        let start = at;
        let before = all[&id].clone();
        let mut after = before.as_ref().clone();
        while at < commits.len() && is_of_tokens(&commits[at]) {
            apply(&mut after, &commits[at])?;
            at += 1;
        }
        let pages: HashMap<Uuid, Objects> = (before.data(Keyword::new("pages")).items().unwrap_or_default().iter())
            .filter_map(|id| Some((id.as_uuid()?, after.page(id.as_uuid()?)?.objects.clone())))
            .collect();
        let mut report = Report::default();
        compare(&all, &before, &fonts, |id| pages.get(&id).cloned(), &mut report)?;
        let clock = Instant::now();
        let active = Active::of(&all, id, &fonts)?.ok_or("there are no tokens")?;
        let values = clock.elapsed();
        let mut changed = 0;
        for id in pages.keys() {
            let mut objects = before.page(*id).ok_or("no page")?.objects.clone();
            changed += write(&active, *id, &objects.clone(), &mut objects)?.changed.len();
        }
        println!(
            "commits {start} to {}: {} layers equal, {} different, {} pages refused; {changed} layers changed",
            at - 1,
            report.equal,
            report.different.len(),
            report.refused.len()
        );
        println!("  values in {values:.2?}, all in {:.2?}", clock.elapsed());
        report.refused.iter().for_each(|line| println!("REFUSED {line}"));
        report.different.iter().take(12).for_each(|line| println!("DIFFERENT {line:.900}"));
        all.insert(id, Arc::new(after));
    }
    Ok(())
}
