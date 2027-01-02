// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One more variant of a component: the operation `add-variant`, with `add-new-variant` and `update-property-value` of the page.

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw, next_id};
use penpot_sync_engine::component::{component_of, has_layout, is_main};
use penpot_sync_engine::model::{Action, Change, Operation};
use penpot_sync_engine::sync::{New, duplicate_main};
use penpot_sync_engine::value::{Shape, Value};

use crate::commit::By;
use crate::operation::AddVariant;
use crate::properties::{key, name_of, next_value, prepared, properties, with, with_value};
use crate::session::Session;
use crate::watch::Watch;
use crate::writing::plain;

impl<W: Watch> Session<'_, W> {
    pub(crate) fn add_variant(&mut self, asked: &AddVariant) -> Result<()> {
        let id = match (&asked.component, &asked.id) {
            (Some(component), _) => {
                let named = self.names.get(component).copied();
                named.or_else(|| Uuid::parse(component)).context("a component goes by its id")?
            }
            (None, Some(layer)) => {
                let layer = self.layer(layer)?;
                let layer = self.open.now().get(layer);
                layer.and_then(|layer| component_of(layer)).context("the layer is not a component")?
            }
            (None, None) => bail!("say the component"),
        };
        let first = self.component(id)?;
        ensure!(first.get(key("variant-id")).truthy(), "that is not a variant");
        let main = first.get(kw::MAIN_INSTANCE_ID).as_uuid().context("the component has no main")?;
        let main = self.layer(&main.to_string())?;
        let new = self.duplicate(&first, main)?;
        self.settle()?;
        if let Some(name) = &asked.as_name {
            self.names.insert(name.clone(), new.component);
            self.names.insert(format!("{name}.main"), new.main);
        }
        match &asked.props {
            Some(props) => self.write_values(new, &first, props),
            None => Ok(()),
        }
    }

    pub(crate) fn component(&self, id: Uuid) -> Result<Value> {
        let components = self.open.file().data(kw::COMPONENTS);
        let component = components.as_map().map_or(Value::Nil, |components| components.get(id).clone());
        ensure!(
            !component.is_nil() && !component.get(kw::DELETED).truthy(),
            "no component with that id in the file"
        );
        Ok(component)
    }

    /// `find-variant-components`
    fn variants(&self, board: Uuid) -> Result<Vec<Value>> {
        let objects = self.open.now();
        let board = objects.get(board).context("the variants have no board")?;
        let mains = board.children().iter().rev().filter_map(|id| objects.get(*id));
        mains.filter_map(|main| component_of(main)).map(|id| self.component(id)).collect()
    }

    /// `add-new-variant`
    fn duplicate(&mut self, first: &Value, main: Uuid) -> Result<New> {
        let new = New {
            component: next_id(),
            main: next_id(),
        };
        let objects = self.open.now();
        let shape = objects.get(main).context("the main is not there")?;
        ensure!(is_main(shape), "the main of the component is not one");
        let board = shape.parent_id().context("the main has no board")?;
        let parent = objects.get(board).context("the main has no board")?;
        if !has_layout(parent, kw::FLEX) {
            bail!("a variant in a board that is not a flex is not done yet");
        }
        let layers = duplicate_main(objects, main, new)?;
        let ids = [
            (kw::ID, new.component.into()),
            (kw::MAIN_INSTANCE_ID, new.main.into()),
            (kw::MODIFIED_AT, Value::Nil),
        ];
        let mut component = with(first, &ids);
        let last = properties(first).len().checked_sub(1);
        if let Some(last) = last {
            component = with_value(&component, last, &next_value(&self.variants(board)?));
        }
        let add = |layer: &Arc<Shape>| Action::Add {
            id: layer.id(),
            parent_id: layer.parent_id(),
            frame_id: layer.frame_id(),
            index: None,
            ignore_touched: true,
            shape: layer.clone(),
        };
        let mut actions: Vec<Action> = layers.iter().map(add).collect();
        if last.is_some() {
            actions.push(variant_name(new.main, &component));
        }
        actions.push(Action::Move {
            parent_id: board,
            shapes: vec![new.main],
            index: Some(0),
            ignore_touched: false,
            allow_altering_copies: false,
        });
        self.commit_component(new.component, &component, actions)?;
        self.lay_out_later(None, vec![board]);
        Ok(new)
    }

    /// The layers and the component go in one commit. The time of the component is written at the end.
    pub(crate) fn commit_component(&mut self, id: Uuid, component: &Value, actions: Vec<Action>) -> Result<()> {
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        Arc::make_mut(file).change_component(component)?;
        self.touched.insert(id);
        let container = self.here();
        let changes: Vec<Change> = actions.into_iter().map(|action| Change { container, action }).collect();
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)
    }

    /// `values` of the program: the new one is the first with what is asked.
    fn write_values(&mut self, new: New, first: &Value, asked: &serde_json::Map<String, serde_json::Value>) -> Result<()> {
        let first = properties(first);
        let mut values: Vec<String> = first.iter().map(|(_, value)| value.clone()).collect();
        for (name, value) in asked {
            let at = first.iter().position(|(known, _)| known.to_lowercase() == name.to_lowercase());
            values[at.with_context(|| format!("no property {name}"))?] = plain(value);
        }
        for (at, value) in values.iter().enumerate() {
            let component = with_value(&self.component(new.component)?, at, &prepared(value)?);
            let main = self.open.now().get(new.main).context("the new main is not there")?;
            let same = main.get(key("variant-name")).as_text() == Some(name_of(&component).as_str());
            let actions = if same { Vec::new() } else { vec![variant_name(new.main, &component)] };
            self.commit_component(new.component, &component, actions)?;
            self.settle()?;
        }
        let main = self.open.now().get(new.main).context("the new main is not there")?;
        let board = main.parent_id().context("the main has no board")?;
        let own = properties(&self.component(new.component)?);
        let equal = self.variants(board)?.iter().filter(|other| properties(other) == own).count();
        ensure!(equal == 1, "there is a variant with those values already: say in props what is new");
        Ok(())
    }
}

fn variant_name(main: Uuid, component: &Value) -> Action {
    let name = Operation::Set {
        attribute: key("variant-name"),
        value: name_of(component).as_str().into(),
        ignore_touched: Some(false),
        ignore_geometry: Some(false),
    };
    Action::Modify {
        id: main,
        operations: vec![name],
    }
}
