// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Everything that a file has, in a form in which any change can be made: the layers of each page apart, and the rest as it came.

mod apply;
mod components;
mod library;
mod own_data;
mod pages;
mod touched;

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{File, Objects};
use penpot_sync_engine::value::{Map, Value};

/// A tag of the layers of a page, as a server keeps them.
const OBJECTS_MAP: &str = "penpot/objects-map";

#[derive(Clone, Debug)]
pub struct Page {
    pub id: Uuid,
    /// Everything but its layers.
    pub own: Map,
    pub layers: Objects,
}

#[derive(Clone, Debug)]
pub struct State {
    /// What is not its data: its id, its name, its revision.
    pub file: Map,
    /// Its data without the pages.
    data: Map,
    /// In the order of `:pages-index`.
    pages: Vec<Page>,
}

/// The layers of a page or of a component as a plain map.
pub fn plain_layers(layers: &Value) -> Value {
    match layers {
        Value::Tagged(tagged) if tagged.0.starts_with(OBJECTS_MAP) => tagged.1.clone(),
        other => other.clone(),
    }
}

fn map_of(value: &Value) -> Result<&Map> {
    value.as_map().context("a file has something that is not a map where there is always one")
}

impl Page {
    /// A page as a file or a change has it.
    pub fn read(id: Uuid, page: &Value) -> Result<Self> {
        let mut own = map_of(page)?.clone();
        own.remove(&kw::OBJECTS.into());
        let layers = match plain_layers(&page.get(kw::OBJECTS)) {
            Value::Nil => Objects::default(),
            Value::Map(layers) => Objects::new(layers)?,
            _ => bail!("the layers of a page are not a map"),
        };
        Ok(Self { id, own, layers })
    }

    pub fn to_value(&self) -> Value {
        let mut page = self.own.clone();
        page.set(kw::OBJECTS, Value::Map(self.layers.to_map()));
        Value::Map(Arc::new(page))
    }
}

impl State {
    /// A file as the server says it.
    pub fn read(file: &Value) -> Result<Self> {
        let index = file.get(kw::DATA).get(kw::PAGES_INDEX);
        let pages = index.as_map().map_or(&[][..], |index| index.iter().as_slice());
        let pages = pages.iter().map(|(id, page)| Page::read(id.as_uuid().context("a page has no id")?, page));
        let pages = pages.collect::<Result<_>>()?;
        Self::with_pages(file, pages)
    }

    /// A file that is open already. Its layers are the same ones in memory.
    pub fn of(file: &File) -> Result<Self> {
        let index = file.data(kw::PAGES_INDEX);
        let index = index.as_map().map_or(&[][..], |index| index.iter().as_slice());
        let page = |(id, page): &(Value, Value)| {
            let id = id.as_uuid().context("a page has no id")?;
            let mut own = map_of(page)?.clone();
            own.remove(&kw::OBJECTS.into());
            let layers = file.page(id).context("a page is not open")?.objects.clone();
            Ok(Page { id, own, layers })
        };
        let pages = index.iter().map(page).collect::<Result<_>>()?;
        Self::with_pages(&file.value, pages)
    }

    fn with_pages(file: &Value, pages: Vec<Page>) -> Result<Self> {
        let mut data = map_of(&file.get(kw::DATA))?.clone();
        data.remove(&kw::PAGES_INDEX.into());
        components::make_plain(&mut data);
        let mut file = map_of(file)?.clone();
        file.remove(&kw::DATA.into());
        Ok(Self { file, data, pages })
    }

    pub fn id(&self) -> Result<Uuid> {
        self.file.get(kw::ID).as_uuid().context("the file has no id")
    }

    /// Nothing when it does not say it, as a file in memory.
    pub fn number(&self, key: Keyword) -> u64 {
        self.file.get(key).as_number().unwrap_or_default() as u64
    }

    pub fn name(&self) -> &str {
        self.file.get(kw::NAME).as_text().unwrap_or_default()
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn page(&self, id: Uuid) -> Option<&Page> {
        self.pages.iter().find(|page| page.id == id)
    }

    fn page_mut(&mut self, id: Uuid) -> Option<&mut Page> {
        self.pages.iter_mut().find(|page| page.id == id)
    }

    /// What the data has with this name, that is not its pages.
    pub fn data(&self, key: Keyword) -> &Value {
        self.data.get(key)
    }

    /// The names of everything that the data has, but for its pages.
    pub fn data_keys(&self) -> impl Iterator<Item = Keyword> + '_ {
        self.data.iter().filter_map(|(key, _)| key.as_keyword())
    }

    /// One of the components, colours or typographies.
    pub fn entry(&self, key: Keyword, id: Uuid) -> &Value {
        self.data
            .get(key)
            .as_map()
            .map_or(&penpot_sync_engine::value::NIL, |entries| entries.get(id))
    }

    /// The whole file, as the engine and the guard take it.
    pub fn to_value(&self) -> Value {
        let mut data = self.data.clone();
        let pages: Map = self.pages.iter().map(|page| (page.id.into(), page.to_value())).collect();
        data.set(kw::PAGES_INDEX, Value::Map(Arc::new(pages)));
        let mut file = self.file.clone();
        file.set(kw::DATA, Value::Map(Arc::new(data)));
        Value::Map(Arc::new(file))
    }
}
