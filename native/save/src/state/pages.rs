// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes of a page that are not of its layers: `app.common.types.pages-list` and the changes of flows, guides and grids.

use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::{Map, Value};

use super::apply::id_of;
use super::library::change_in;
use super::{Page, State};

/// What `mod-page` writes, and takes away when it says a nil. A text, but for the last one, that is a number.
const OWN: [&str; 4] = ["background", "background-token", "pixel-grid-color", "pixel-grid-opacity"];

impl State {
    fn page_order(&self) -> Vec<Value> {
        self.data.get(kw::PAGES).items().unwrap_or_default().to_vec()
    }

    /// A whole page. One that is only a name is for the page of Penpot, that makes what it has inside.
    pub(super) fn add_page(&mut self, change: &Value) -> Result<()> {
        let page = change.get(kw::PAGE);
        let id = id_of(&page).context("a page is added without what it has, and the save does not know how to make it")?;
        let index = page.get(kw::INDEX).as_number();
        let mut page = Page::read(id, &page)?;
        page.own.remove(&kw::INDEX.into());
        let mut order = self.page_order();
        if !order.contains(&id.into()) {
            let at = index.map_or(order.len(), |index| (index as usize).min(order.len()));
            order.insert(at, id.into());
        }
        self.data.set(kw::PAGES, Value::vector(order));
        match self.pages.iter_mut().find(|known| known.id == id) {
            Some(known) => *known = page,
            None => self.pages.push(page),
        }
        Ok(())
    }

    pub(super) fn delete_page(&mut self, id: Uuid) {
        let mut order = self.page_order();
        order.retain(|page| page.as_uuid() != Some(id));
        self.data.set(kw::PAGES, Value::vector(order));
        self.pages.retain(|page| page.id != id);
    }

    /// `insert-at-index`: what was before the place and is not this one, this one, and the rest.
    pub(super) fn move_page(&mut self, change: &Value) -> Result<()> {
        let id = Value::from(id_of(change)?);
        let order = self.page_order();
        let at = change.get(kw::INDEX).as_number().context("a page moves to no place")? as usize;
        let (before, after) = order.split_at(at.min(order.len()));
        let others = |pages: &[Value]| pages.iter().filter(|page| **page != id).cloned().collect::<Vec<_>>();
        let order = [others(before), vec![id.clone()], others(after)].concat();
        self.data.set(kw::PAGES, Value::vector(order));
        Ok(())
    }

    pub(super) fn change_page(&mut self, change: &Value) -> Result<()> {
        let said = change.as_map().context("a change is not a map")?;
        let Some(page) = self.page_mut(id_of(change)?) else { return Ok(()) };
        if let name @ Value::Text(_) = change.get(kw::NAME) {
            page.own.set(kw::NAME, name);
        }
        for key in OWN.map(Keyword::new) {
            match said.find(&key.into()) {
                None => {}
                Some(Value::Nil) => page.own.remove(&key.into()),
                Some(value) => page.own.set(key, value.clone()),
            }
        }
        Ok(())
    }

    /// One of the flows, guides or grids of a page. Without `params` it goes away, and the last one with the whole list.
    pub(super) fn set_in_page(&mut self, change: &Value, list: &str, named_by: Keyword) -> Result<()> {
        let list = Keyword::new(list);
        let name = change.get(named_by);
        anyhow::ensure!(!name.is_nil(), "a change of a page does not say what it changes");
        let params = change.get(kw::PARAMS);
        let id = change.get(kw::PAGE_ID).as_uuid().context("a change does not say its page")?;
        let Some(page) = self.page_mut(id) else { return Ok(()) };
        let left = change_in(&mut page.own, list, |entries| {
            match params.as_map() {
                None => entries.remove(&name),
                Some(params) => entries.insert(name.clone(), Value::Map(Arc::new(with_id(params, named_by, &name)))),
            }
            entries.len()
        });
        if left == 0 {
            page.own.remove(&list.into());
        }
        Ok(())
    }
}

/// A flow and a guide have their id inside, and a grid does not.
fn with_id(params: &Map, named_by: Keyword, name: &Value) -> Map {
    let mut params = params.clone();
    if named_by == kw::ID {
        params.set(kw::ID, name.clone());
    }
    params
}
