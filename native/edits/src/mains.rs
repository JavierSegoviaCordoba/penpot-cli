// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A board that is a component from now on: the operation `component`, with `add-component` of the page.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw, next_id};
use penpot_sync_engine::component::{in_copy, is_head, is_main};
use penpot_sync_engine::model::tree::{parent_ids, with_children_ids};
use penpot_sync_engine::model::{Action, Objects, Operation};
use penpot_sync_engine::value::{Shape, Value};

use crate::naming::{join, split};
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// What `add-component` of the builder writes in the main and in all that it has inside.
const WRITTEN: [Keyword; 6] = [
    kw::COMPONENT_ID,
    kw::COMPONENT_FILE,
    kw::COMPONENT_ROOT,
    kw::MAIN_INSTANCE,
    kw::SHAPE_REF,
    kw::TOUCHED,
];

/// `valid-shape-for-component?`
fn check(objects: &Objects, id: Uuid) -> Result<()> {
    let layer = objects.get(id).context("the layer is not there")?;
    let above = parent_ids(objects, id);
    let around = with_children_ids(objects, id).into_iter().chain(above.iter().copied());
    let mut around = around.filter_map(|id| objects.get(id));
    ensure!(
        !around.any(|layer| is_main(layer)),
        "a component cannot have another one inside, nor be inside of one"
    );
    let mut above = above.iter().filter_map(|id| objects.get(*id));
    ensure!(!above.any(|layer| in_copy(layer)), "the layers of a copy cannot be a component");
    if layer.kind() != Some(kw::FRAME) || is_head(layer) {
        bail!("a component of something that is not a board is not done yet: put it in a board first");
    }
    Ok(())
}

fn written(layer: &Shape) -> Action {
    let set = |attribute: Keyword| Operation::Set {
        attribute,
        value: layer.get(attribute),
        ignore_touched: None,
        ignore_geometry: None,
    };
    Action::Modify {
        id: layer.id(),
        operations: WRITTEN.map(set).to_vec(),
    }
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn add_component(&mut self, layer: &str, as_name: Option<&str>, name: Option<&str>) -> Result<()> {
        let main = self.layer(layer)?;
        let component = self.make_component(main)?;
        self.settle()?;
        if let Some(as_name) = as_name {
            self.names.insert(as_name.to_owned(), component);
            self.names.insert(format!("{as_name}.main"), main);
        }
        match name {
            Some(name) => self.rename_all(component, name),
            None => Ok(()),
        }
    }

    /// `generate-add-component`
    fn make_component(&mut self, id: Uuid) -> Result<Uuid> {
        let objects = self.open.now().clone();
        check(&objects, id)?;
        let root = objects.get(id).context("the layer is not there")?;
        let component = next_id();
        let own = root.get(kw::NAME).as_text().unwrap_or_default().to_owned();
        let (path, name) = split(&own);
        let normal = join(&path, &name);
        let mut batch = self.batch();
        if normal != own {
            batch.changes().update(&[id], true, |layer| {
                layer.set(kw::NAME, normal.as_str());
                Ok(())
            })?;
        }
        batch.component(Value::map([
            (kw::ID, component.into()),
            (kw::NAME, name.as_str().into()),
            (key("path"), path.as_str().into()),
            (kw::MAIN_INSTANCE_ID, id.into()),
            (kw::MAIN_INSTANCE_PAGE, self.open.pages[self.open.page].id.into()),
        ]));
        for id in with_children_ids(&objects, id) {
            let mut layer = objects.get(id).context("a layer is not there")?.as_ref().clone();
            if id == root.id() {
                layer.set(kw::COMPONENT_ID, component);
                layer.set(kw::COMPONENT_FILE, self.open.id);
                layer.set(kw::MAIN_INSTANCE, true);
                // Nothing that is around is a component, so it is the root of its own.
                layer.set(kw::COMPONENT_ROOT, true);
            } else {
                layer.remove(kw::COMPONENT_ROOT);
            }
            batch.add(written(&layer))?;
        }
        self.commit_batch(batch)?;
        self.lay_out_later(None, root.parent_id().into_iter().collect());
        Ok(component)
    }
}
