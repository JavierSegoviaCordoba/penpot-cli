// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file with one of its pages open in the renderer, as in the program of Penpot.

use std::path::Path;

use anyhow::{Context, Result};
use penpot_checks::design::Design;
use penpot_renderer::page::{First, Stage};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Container, ContainerId, File, Files, Objects};
use penpot_sync_engine::value::Value;
use rustc_hash::FxHashSet;

use crate::fonts::read_font;
use crate::layers::Layers;

pub struct Leaf {
    pub id: Uuid,
    pub objects: Objects,
    /// Whether the update changed it.
    pub changed: bool,
}

pub struct Open<'a> {
    /// The file as it was after the sync, and its libraries.
    pub files: Files,
    pub id: Uuid,
    /// As they are now, in the order that a person sees.
    pub pages: Vec<Leaf>,
    pub stage: Stage<'a>,
    /// The place of the open one.
    pub page: usize,
    /// The texts of the open page whose lines are not written yet.
    pub texts: FxHashSet<Uuid>,
    /// What goes first in each round when the page is laid out again.
    pub first: Vec<First>,
    fonts: &'a Path,
}

fn leaves(file: &File) -> Result<Vec<Leaf>> {
    let order = file.data(Keyword::new("pages"));
    let ids = order.items().unwrap_or_default().iter().filter_map(Value::as_uuid);
    let pages = ids.map(|id| {
        let page = file.page(id).context("a page of the list is not in the file")?;
        Ok(Leaf {
            id,
            objects: page.objects.clone(),
            changed: false,
        })
    });
    pages.collect()
}

impl<'a> Open<'a> {
    /// `fonts`: the folder with their files.
    pub fn new(files: Files, id: Uuid, stage: Stage<'a>, fonts: &'a Path) -> Result<Self> {
        let pages = leaves(files.get(&id).context("the file is not there")?)?;
        anyhow::ensure!(!pages.is_empty(), "the file has no pages");
        let mut open = Self {
            files,
            id,
            pages,
            stage,
            page: 0,
            texts: FxHashSet::default(),
            first: Vec::new(),
            fonts,
        };
        open.bring_fonts()?;
        Ok(open)
    }

    /// The ones that the texts have now and the renderer does not. Without one of them it would measure with another.
    pub fn bring_fonts(&mut self) -> Result<()> {
        let pages: Vec<&Objects> = self.pages.iter().map(|page| &page.objects).collect();
        self.stage.add_fonts(&pages, |_, source| read_font(self.fonts, source))
    }

    pub fn file(&self) -> &File {
        &self.files[&self.id]
    }

    /// The same file after a commit that adds or takes away layers.
    pub fn replace(&mut self, file: File, changed: impl Fn(Uuid) -> bool) -> Result<()> {
        let pages = leaves(&file)?;
        for (page, new) in self.pages.iter_mut().zip(pages) {
            page.changed |= changed(new.id);
            page.objects = new.objects;
        }
        self.files.insert(self.id, file.into());
        Ok(())
    }

    /// The file with its pages as they are now, to look at it.
    pub fn design(&self) -> Result<Design<'_>> {
        let design = Design::new(&self.files, self.id)?;
        Ok(self.pages.iter().fold(design, |design, page| design.with_page(page.id, &page.objects)))
    }

    /// The layers of a page, and the renderer.
    pub fn split(&mut self, page: usize) -> (&mut Stage<'a>, Layers<'_>) {
        let Leaf { objects, changed, .. } = &mut self.pages[page];
        let layers = Layers {
            objects,
            texts: &mut self.texts,
            changed,
        };
        (&mut self.stage, layers)
    }

    pub fn now(&self) -> &Objects {
        &self.pages[self.page].objects
    }

    /// The `:data` of the file as it is now.
    pub fn data(&self) -> Value {
        let changed = self.pages.iter().filter(|page| page.changed).map(|page| Container {
            id: ContainerId::Page(page.id),
            objects: page.objects.clone(),
        });
        self.file().with_objects(&changed.collect::<Vec<_>>(), &[], 0)
    }

    /// The whole file as it is now.
    pub fn value(&self) -> Result<Value> {
        let Value::Map(mut value) = self.file().value.clone() else {
            anyhow::bail!("the file is not a map");
        };
        std::sync::Arc::make_mut(&mut value).set(kw::DATA, self.data());
        Ok(Value::Map(value))
    }
}
