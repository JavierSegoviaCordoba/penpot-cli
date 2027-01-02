// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file with its pages and components found once, so many files can use the same library.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::copies::Copies;
use super::tree::with_children_ids;
use super::{Change, ContainerId, Objects};
use crate::apply::apply;
use crate::cljs::{Keyword, Uuid, kw};
use crate::refused::{Refused, Result};
use crate::value::{Map, Value};

/// A page, or a deleted component.
#[derive(Clone, Debug)]
pub struct Container {
    pub id: ContainerId,
    pub objects: Objects,
}

#[derive(Clone, Debug)]
pub struct Component {
    pub id: Uuid,
    pub deleted: bool,
    pub main_id: Option<Uuid>,
    pub main_page: Option<Uuid>,
    /// Whether it has layers of its own, as the deleted ones do.
    pub has_objects: bool,
}

#[derive(Clone, Debug)]
pub struct File {
    pub id: Uuid,
    /// As it was read.
    pub value: Value,
    /// In the order of the `:pages-index` map.
    pages: Vec<Container>,
    pages_by_id: FxHashMap<Uuid, usize>,
    components: FxHashMap<Uuid, Component>,
    /// The components that have layers inside, in the order of the `:components` map.
    with_objects: Vec<(Container, bool)>,
    copies: Copies,
}

/// The file that takes the update and the libraries, by id.
pub type Files = FxHashMap<Uuid, Arc<File>>;

fn walk(map: &Value, what: &str) -> Result<Vec<(Uuid, Value)>> {
    let Some(map) = map.as_map() else { return Ok(Vec::new()) };
    let entries = map
        .walk()
        .and_then(|entries| entries.into_iter().map(|(id, value)| Some((id.as_uuid()?, value.clone()))).collect());
    entries.ok_or_else(|| Refused::new(format!("{what} have keys that are not ids")))
}

/// The layers of a container: a plain map, or the one of a server.
fn objects(container: &Value) -> Result<Option<Objects>> {
    let layers = match container.get(kw::OBJECTS) {
        Value::Nil => return Ok(None),
        Value::Tagged(tagged) if tagged.0.starts_with("penpot/objects-map") => tagged.1.clone(),
        other => other,
    };
    match layers {
        Value::Map(map) => Objects::new(map).map(Some),
        _ => Err(Refused::new("the layers of a page are not a map")),
    }
}

impl File {
    pub fn new(value: Value) -> Result<Self> {
        let id = value.get(kw::ID).as_uuid().ok_or_else(|| Refused::new("the file has no id"))?;
        let data = value.get(kw::DATA);
        let mut pages = Vec::new();
        for (id, page) in walk(&data.get(kw::PAGES_INDEX), "the pages")? {
            pages.push(Container {
                id: ContainerId::Page(id),
                objects: objects(&page)?.unwrap_or_default(),
            });
        }
        let mut components = FxHashMap::default();
        let mut with_objects = Vec::new();
        for (id, component) in walk(&data.get(kw::COMPONENTS), "the components")? {
            let objects = objects(&component)?;
            let deleted = component.get(kw::DELETED).truthy();
            let found = Component {
                id,
                deleted,
                main_id: component.get(kw::MAIN_INSTANCE_ID).as_uuid(),
                main_page: component.get(kw::MAIN_INSTANCE_PAGE).as_uuid(),
                has_objects: objects.is_some(),
            };
            components.insert(id, found);
            if let Some(objects) = objects {
                with_objects.push((
                    Container {
                        id: ContainerId::Component(id),
                        objects,
                    },
                    deleted,
                ));
            }
        }
        let pages_by_id = pages.iter().enumerate().map(|(at, page)| (page_id(page), at)).collect();
        let mut file = Self {
            id,
            value,
            pages,
            pages_by_id,
            components,
            with_objects,
            copies: Copies::default(),
        };
        file.copies = Copies::of(file.every_container());
        Ok(file)
    }

    pub fn data(&self, key: Keyword) -> Value {
        self.value.get(kw::DATA).get(key)
    }

    pub fn page(&self, id: Uuid) -> Option<&Container> {
        self.pages_by_id.get(&id).map(|at| &self.pages[*at])
    }

    /// `app.common.types.components-list/get-component`.
    pub fn component(&self, id: Uuid, include_deleted: bool) -> Option<&Component> {
        self.components.get(&id).filter(|component| include_deleted || !component.deleted)
    }

    /// `app.common.types.file/get-component-container`: where the layers of a component are.
    pub fn container_of(&self, component: &Component) -> Option<&Container> {
        if component.deleted {
            let id = ContainerId::Component(component.id);
            self.with_objects
                .iter()
                .map(|(container, _)| container)
                .find(|container| container.id == id)
        } else {
            self.page(component.main_page?)
        }
    }

    /// `app.common.types.file/object-containers-seq`: the pages and the deleted components.
    pub fn containers(&self) -> impl Iterator<Item = &Container> {
        self.pages
            .iter()
            .chain(self.with_objects.iter().filter(|(_, deleted)| *deleted).map(|(container, _)| container))
    }

    /// The components that are not deleted and have layers inside, as the ones of very old files.
    pub fn old_components(&self) -> impl Iterator<Item = &Container> {
        self.with_objects.iter().filter(|(_, deleted)| !*deleted).map(|(container, _)| container)
    }

    fn every_container(&self) -> impl Iterator<Item = &Container> {
        self.pages.iter().chain(self.with_objects.iter().map(|(container, _)| container))
    }

    /// The layers of a container that can be copies of a component. Some may not be any more.
    pub fn copies_of(&self, component: Uuid, container: ContainerId) -> &[Uuid] {
        self.copies.get(component, container)
    }

    /// Puts the layers of a page as they are after something that adds no copy and takes none away.
    pub fn put_layers(&mut self, page: Uuid, objects: Objects) {
        if let Some(at) = self.pages_by_id.get(&page) {
            self.pages[*at].objects = objects;
        }
    }

    /// Changes the layers of the file. When something cannot be done, nothing is.
    pub fn apply(&mut self, changes: &[Change]) -> Result<()> {
        let mut changed: Vec<Container> = Vec::new();
        for change in changes {
            let at = changed.iter().position(|container| container.id == change.container);
            let at = match at {
                Some(at) => at,
                None => {
                    let container = self.every_container().find(|container| container.id == change.container);
                    let container = container.ok_or_else(|| Refused::new("a change is for a page that is not in the file"))?;
                    changed.push(container.clone());
                    changed.len() - 1
                }
            };
            let objects = &mut changed[at].objects;
            apply(objects, &change.action)?;
            if !objects.is_hashed() {
                objects.settle();
            }
        }
        for change in changes {
            let container = changed.iter().find(|container| container.id == change.container);
            let shape = container.zip(change.action.layer()).and_then(|(container, id)| container.objects.get(id));
            if let Some(shape) = shape {
                self.copies.add(shape, change.container);
            }
        }
        let places = self.pages.iter_mut().chain(self.with_objects.iter_mut().map(|(container, _)| container));
        for place in places {
            if let Some(at) = changed.iter().position(|container| container.id == place.id) {
                // Without the old one, what is settled has one owner and nothing of it is copied.
                *place = changed.swap_remove(at);
                place.objects.settle();
            }
        }
        Ok(())
    }

    /// `add-component` and `mod-component` of `app.common.types.components-list`, from the change as Penpot sends it.
    pub fn change_component(&mut self, change: &Value) -> Result<()> {
        let id = change.get(kw::ID).as_uuid().ok_or_else(|| Refused::new("a component has no id"))?;
        let old = self.components.get(&id).cloned().unwrap_or(Component {
            id,
            deleted: false,
            main_id: None,
            main_page: None,
            has_objects: false,
        });
        let layers = objects(change)?;
        if layers.is_some() != old.has_objects {
            return Err(Refused::new("a component gets layers of its own, or loses them"));
        }
        if let Some(layers) = layers {
            let container = ContainerId::Component(id);
            layers
                .ids()
                .filter_map(|id| layers.get(id))
                .for_each(|shape| self.copies.add(shape, container));
            if let Some((place, _)) = self.with_objects.iter_mut().find(|(place, _)| place.id == container) {
                place.objects = layers;
            }
        }
        let new = Component {
            main_id: change.get(kw::MAIN_INSTANCE_ID).as_uuid().or(old.main_id),
            main_page: change.get(kw::MAIN_INSTANCE_PAGE).as_uuid().or(old.main_page),
            ..old
        };
        self.components.insert(id, new);
        put_component(&mut self.value, id, change);
        Ok(())
    }

    /// `app.common.types.file/delete-component`: it is marked, and it keeps the layers of its main as they are now.
    pub fn delete_component(&mut self, id: Uuid) -> Result<()> {
        let Some(component) = self.components.get(&id).cloned() else {
            return Ok(());
        };
        let mut change = Map::default();
        change.set(kw::DELETED, true);
        if !component.has_objects {
            let page = component.main_page.and_then(|page| self.page(page));
            let mut kept = Map::default();
            if let Some((page, main)) = page.zip(component.main_id) {
                for id in with_children_ids(&page.objects, main) {
                    if let Some(shape) = page.objects.get(id) {
                        kept.insert(id.into(), Value::Shape(shape.clone()));
                    }
                }
            }
            let container = Container {
                id: ContainerId::Component(id),
                objects: Objects::new(Arc::new(kept.clone()))?,
            };
            let layers = container.objects.ids().filter_map(|id| container.objects.get(id));
            layers.for_each(|shape| self.copies.add(shape, container.id));
            self.with_objects.push((container, true));
            change.set(kw::OBJECTS, Value::Map(kept.into()));
        } else if let Some((_, deleted)) = self
            .with_objects
            .iter_mut()
            .find(|(place, _)| place.id == ContainerId::Component(id))
        {
            *deleted = true;
        }
        let marked = Component {
            deleted: true,
            has_objects: true,
            ..component
        };
        self.components.insert(id, marked);
        if let Value::Map(file) = &mut self.value {
            let mut data = file.get(kw::DATA).clone();
            change_in(&mut data, kw::COMPONENTS, id, |entry| {
                change.iter().for_each(|(key, value)| entry.insert(key.clone(), value.clone()));
            });
            Arc::make_mut(file).set(kw::DATA, data);
        }
        Ok(())
    }

    /// The `:data` of the file with the layers of some containers changed, and some components marked as modified now.
    pub fn with_objects(&self, changed: &[Container], modified: &[Uuid], now: i64) -> Value {
        let mut data = self.value.get(kw::DATA);
        for container in changed {
            let (key, id) = match container.id {
                ContainerId::Page(id) => (kw::PAGES_INDEX, id),
                ContainerId::Component(id) => (kw::COMPONENTS, id),
            };
            change_in(&mut data, key, id, |entry| {
                let layers = Value::Map(container.objects.to_map());
                let layers = match entry.get(kw::OBJECTS) {
                    Value::Tagged(tagged) => Value::Tagged(Arc::new((tagged.0.clone(), layers))),
                    _ => layers,
                };
                entry.set(kw::OBJECTS, layers);
            });
        }
        for id in modified {
            change_in(&mut data, kw::COMPONENTS, *id, |component| {
                component.set(kw::MODIFIED_AT, Value::Date(now))
            });
        }
        data
    }
}

fn page_id(page: &Container) -> Uuid {
    match page.id {
        ContainerId::Page(id) | ContainerId::Component(id) => id,
    }
}

/// Writes a component in the file as it is read. What a change does not say goes away, except what a component always has.
fn put_component(file: &mut Value, id: Uuid, change: &Value) {
    const ALWAYS: [&str; 5] = ["name", "path", "main-instance-id", "main-instance-page", "modified-at"];
    const SOMETIMES: [&str; 4] = ["objects", "annotation", "variant-id", "variant-properties"];
    let Value::Map(file) = file else { return };
    let Value::Map(mut data) = file.get(kw::DATA).clone() else { return };
    // A file without components does not always have the map.
    let mut components = match data.get(kw::COMPONENTS) {
        Value::Map(components) => components.clone(),
        _ => Arc::new(Map::default()),
    };
    let mut component = match components.get(id) {
        Value::Map(component) => component.as_ref().clone(),
        _ => Map::default(),
    };
    component.set(kw::ID, id);
    for (names, always) in [(&ALWAYS[..], true), (&SOMETIMES[..], false)] {
        for key in names.iter().map(|name| Keyword::new(name)) {
            match change.get(key) {
                Value::Nil if always => {}
                Value::Nil => component.remove(&key.into()),
                value => component.set(key, value),
            }
        }
    }
    Arc::make_mut(&mut components).insert(id.into(), Value::Map(Arc::new(component)));
    Arc::make_mut(&mut data).set(kw::COMPONENTS, Value::Map(components));
    Arc::make_mut(file).set(kw::DATA, Value::Map(data));
}

/// Changes one entry of one of the maps of the data. Nothing happens when it is not there.
fn change_in(data: &mut Value, key: Keyword, id: Uuid, change: impl FnOnce(&mut Map)) {
    let Value::Map(data) = data else { return };
    let Value::Map(mut entries) = data.get(key).clone() else { return };
    let Value::Map(mut entry) = entries.get(id).clone() else { return };
    change(Arc::make_mut(&mut entry));
    Arc::make_mut(&mut entries).insert(id.into(), Value::Map(entry));
    Arc::make_mut(data).set(key, Value::Map(entries));
}
