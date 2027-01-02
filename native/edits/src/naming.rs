// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Names with a path, as `Cards / Small`: `app.common.path-names`, and the new name of a layer, of a component or of all the variants of one.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::component::component_of;
use penpot_sync_engine::value::Value;

use crate::commit::By;
use crate::marked::{Way, mark};
use crate::properties::{key, with};
use crate::session::Session;
use crate::watch::Watch;

/// `split-path`
pub fn parts(name: &str) -> Vec<&str> {
    name.split('/').map(str::trim).filter(|part| !part.is_empty()).collect()
}

/// `split-group-name`: the path, and the last name.
pub fn split(name: &str) -> (String, String) {
    let mut parts = parts(name);
    let last = parts.pop().unwrap_or_default().to_owned();
    (parts.join(" / "), last)
}

/// `merge-path-item`
pub fn join(path: &str, name: &str) -> String {
    match (path, name) {
        ("", name) => name.to_owned(),
        (path, "") => path.to_owned(),
        (path, name) => format!("{path} / {name}"),
    }
}

/// `normalize-path-name`
pub fn clean(name: &str) -> Result<String> {
    let clean = parts(name).join(" / ");
    if clean.is_empty() || name.trim().ends_with('/') {
        bail!("that is not a name: \"{name}\"");
    }
    Ok(clean)
}

/// The component with the path and the name that a whole name says.
pub fn named(component: &Value, name: &str) -> Value {
    let (path, name) = split(name);
    with(component, &[(key("path"), path.as_str().into()), (kw::NAME, name.as_str().into())])
}

impl<W: Watch> Session<'_, W> {
    /// `rename-shape-or-variant`
    pub(crate) fn rename(&mut self, id: Uuid, name: &str) -> Result<()> {
        let name = clean(name)?;
        let layer = self.open.now().get(id).context("the layer is not there")?.clone();
        if layer.get(key("variant-id")).truthy() {
            bail!("the name of a variant says its properties: use the operation `property`");
        }
        if layer.get(key("is-variant-container")).truthy() {
            return self.rename_variants(id, &name);
        }
        self.update(&[id], &[], |layer, _| {
            layer.set(kw::NAME, name.as_str());
            Ok(())
        })?;
        match component_of(&layer) {
            Some(component) if layer.get(kw::MAIN_INSTANCE).truthy() => self.rename_component(component, &name),
            _ => Ok(()),
        }
    }

    /// `rename-component`
    fn rename_component(&mut self, component: Uuid, name: &str) -> Result<()> {
        let new = named(&self.component(component)?, name);
        self.commit_component(component, &new, Vec::new())
    }

    /// `rename-comp-or-variant-and-main`
    pub(crate) fn rename_all(&mut self, id: Uuid, name: &str) -> Result<()> {
        let component = self.component(id)?;
        if let Some(variants) = component.get(key("variant-id")).as_uuid() {
            return self.rename_variants(variants, name);
        }
        let name = clean(name)?;
        self.rename_component(id, &name)?;
        let main = component.get(kw::MAIN_INSTANCE_ID).as_uuid().context("the component has no main")?;
        let (page, group) = (self.open.page, self.history.stacked());
        self.commit(By::Edit, group, |session| {
            let objects = &mut session.open.pages[page].objects;
            let before = objects.clone();
            let mut layer = before.get(main).context("the main is in another page")?.as_ref().clone();
            layer.set(kw::NAME, name.as_str());
            objects.set(main, layer);
            Ok(mark(&before, objects, &[main], Way::default())?)
        })
    }

    /// `generate-rename-variant`
    fn rename_variants(&mut self, board: Uuid, name: &str) -> Result<()> {
        let clean = parts(name).join(" / ");
        let name = if clean.is_empty() { "(empty)".to_owned() } else { clean };
        let mut layers = vec![board];
        layers.extend(self.open.now().get(board).context("the variants have no board")?.children());
        let mut batch = self.batch();
        batch.layers(&layers, |layer| layer.set(kw::NAME, name.as_str()))?;
        for component in self.variants(board)? {
            batch.component(named(&component, &name));
        }
        self.commit_batch(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_a_path_and_a_last_part() {
        assert_eq!(split("Cards/ Small /one"), ("Cards / Small".to_owned(), "one".to_owned()));
        assert_eq!(split("one"), (String::new(), "one".to_owned()));
        assert_eq!(clean(" Cards/one ").unwrap(), "Cards / one");
        assert!(clean("Cards /").is_err());
        assert_eq!(join("Cards", ""), "Cards");
        assert_eq!(join("Cards", "one"), "Cards / one");
    }
}
