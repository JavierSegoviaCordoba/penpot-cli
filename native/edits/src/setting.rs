// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//! The operation `set`: what a layer gets, in the order of the program.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::component_of;
use penpot_sync_engine::value::Shape;

use crate::arranging::not_taken;
use crate::asked::Set;
use crate::giving::attributes;
use crate::moving::place;
use crate::painting::fills;
use crate::properties::{key, with};
use crate::session::Session;
use crate::watch::Watch;

/// Less than this is the same place.
const SAME: f64 = 0.02;

impl<W: Watch> Session<'_, W> {
    pub(crate) fn set(&mut self, set: &Set) -> Result<()> {
        let id = self.layer(&set.id)?;
        self.set_layer(id, set)
    }

    pub(crate) fn set_layer(&mut self, id: Uuid, set: &Set) -> Result<()> {
        if set.says_nothing() {
            bail!("no change given");
        }
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let is_text = layer.kind() == Some(kw::TEXT);
        if let Some(name) = set.of_a_text().filter(|_| !is_text) {
            bail!("it is not a text: {name}");
        }
        if let Some(name) = &set.name {
            self.rename(id, name)?;
        }
        if is_text {
            self.write_letters(id, set)?;
        } else if let Some(asked) = &set.fills {
            self.write(id, kw::FILLS, fills(asked)?)?;
        }
        self.paint_layer(id, set)?;
        if let Some(hidden) = set.hidden {
            self.hide(id, hidden)?;
        }
        for (token, asked) in &set.tokens {
            self.give(id, token, &attributes(asked)?)?;
            self.settle()?;
        }
        if let Some(layout) = &set.layout {
            self.arrange(id, layout)?;
            self.settle()?;
        }
        if set.width.is_some() || set.height.is_some() {
            self.settle()?;
            self.resize_layer(id, set.width, set.height)?;
        }
        if set.has_place() {
            self.settle()?;
            for (x, y) in [(set.x, None), (None, set.y)] {
                if x.is_some() || y.is_some() {
                    self.move_layer(id, x, y)?;
                }
            }
            for (x, y) in [(set.parent_x, None), (None, set.parent_y)] {
                if x.is_some() || y.is_some() {
                    let corner = self.corner_of_parent(id)?;
                    self.move_layer(id, x.map(|x| corner.0 + x), y.map(|y| corner.1 + y))?;
                }
            }
        }
        self.settle()?;
        self.check_taken(id, set)
    }

    fn corner_of_parent(&self, id: Uuid) -> Result<(f64, f64)> {
        let objects = self.open.now();
        let parent = objects.get(id).and_then(|layer| objects.get(layer.parent_id()?));
        let parent = parent.context("the layer has no parent")?;
        let number = |key| parent.get(key).as_number();
        number(kw::X).zip(number(kw::Y)).context("the parent has no place")
    }

    /// `rename-shape-or-variant`
    fn rename(&mut self, id: Uuid, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            bail!("a name that is empty or that has a path is not done yet");
        }
        let layer = self.open.now().get(id).context("the layer is not there")?.clone();
        if layer.get(key("is-variant-container")).truthy() || layer.get(key("variant-id")).truthy() {
            bail!("another name for a component with variants is not done yet");
        }
        self.update(&[id], &[], |layer, _| {
            layer.set(kw::NAME, name);
            Ok(())
        })?;
        match component_of(&layer) {
            Some(component) if layer.get(kw::MAIN_INSTANCE).truthy() => {
                let named = with(&self.component(component)?, &[(kw::NAME, name.into()), (key("path"), "".into())]);
                self.commit_component(component, &named, Vec::new())
            }
            _ => Ok(()),
        }
    }

    /// `update-shape-flags`
    pub(crate) fn hide(&mut self, id: Uuid, hidden: bool) -> Result<()> {
        let parent = self.open.now().get(id).and_then(|layer| layer.parent_id());
        self.update(&[id], &[], |layer, _| {
            layer.set(kw::HIDDEN, hidden);
            Ok(())
        })?;
        self.fix_sizes(parent.as_slice())
    }

    /// `ignored`: what was asked is read again, and it is an error when Penpot does not take it.
    fn check_taken(&self, id: Uuid, set: &Set) -> Result<()> {
        let layer = self.open.now().get(id).context("the layer is not there")?;
        let given: Vec<Keyword> = set.tokens.values().map(attributes).collect::<Result<Vec<_>>>()?.concat();
        let by_token = |name: &str| given.iter().any(|attribute| attribute.name() == name);
        let corner = self.corner_of_parent(id)?;
        let numbers = [
            ("width", set.width, number(layer, kw::WIDTH)),
            ("height", set.height, number(layer, kw::HEIGHT)),
            ("x", set.x, place(layer).map(|place| place.x)),
            ("y", set.y, place(layer).map(|place| place.y)),
            ("parentX", set.parent_x, place(layer).map(|place| place.x - corner.0)),
            ("parentY", set.parent_y, place(layer).map(|place| place.y - corner.1)),
        ];
        for (name, asked, is) in numbers {
            let same = |asked: f64| is.is_some_and(|is| (is - asked).abs() < SAME);
            if let Some(asked) = asked.filter(|asked| !by_token(name) && !same(*asked)) {
                bail!("Penpot has not taken it: {name} is {} and not {asked}", is.unwrap_or_default());
            }
        }
        let names = layer.get(key("applied-tokens"));
        // The last token of an attribute is the one that stays.
        let mut wanted: Vec<(Keyword, &str)> = Vec::new();
        for (token, asked) in &set.tokens {
            for attribute in attributes(asked)? {
                wanted.retain(|(known, _)| *known != attribute);
                wanted.push((attribute, token));
            }
        }
        if let Some((attribute, token)) = wanted.iter().find(|(attribute, token)| names.get(*attribute).as_text() != Some(token)) {
            bail!("Penpot has not taken it: {} does not take the token {token}", attribute.name());
        }
        if let Some(name) = set.layout.as_ref().and_then(|layout| not_taken(layer, layout)) {
            bail!("Penpot has not taken it: {name} is another one");
        }
        Ok(())
    }
}

fn number(layer: &Shape, key: Keyword) -> Option<f64> {
    layer.get(key).as_number()
}
