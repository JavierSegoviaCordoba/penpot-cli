// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file with a page open, and what that page has still to do.

use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Action, Change, ContainerId, Objects, tree};
use penpot_sync_engine::value::{Value, ordered};
use penpot_tokens::fonts::Fonts;
use penpot_tokens::write::Active;
use penpot_update::Open;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::commit::{By, Commit};
use crate::components::{SMALL_SET, of_changes, of_layers};
use crate::history::{Group, History};
use crate::watch::Watch;

/// A commit whose components nobody has looked at yet.
pub(crate) struct Heard {
    pub components: Vec<Uuid>,
    pub group: Group,
}

/// Boards that have to be laid out. Without a page, in the one that is open.
pub(crate) struct Boards {
    pub page: Option<Uuid>,
    pub ids: Vec<Uuid>,
}

/// Texts that have to be measured.
pub(crate) struct Texts {
    pub ids: Vec<Uuid>,
    /// The one of the last who asked with one.
    pub group: Option<Group>,
    /// Whether everybody who asked said that the components do not follow it.
    pub alone: bool,
}

impl Default for Texts {
    fn default() -> Self {
        Self {
            ids: Vec::new(),
            group: None,
            alone: true,
        }
    }
}

pub struct Session<'a, W> {
    pub open: Open<'a>,
    pub(crate) fonts: &'a Fonts,
    pub(crate) watch: W,
    pub(crate) history: History,
    pub(crate) heard: Vec<Heard>,
    pub(crate) boards: Vec<Boards>,
    pub(crate) texts: Option<Texts>,
    /// Texts whose font is not in the renderer yet.
    pub(crate) fonts_later: Vec<Uuid>,
    /// The names that the operations give to what they make.
    pub(crate) names: FxHashMap<String, Uuid>,
    /// The texts of the open page that said something else since the program asked for its texts the last time.
    pub(crate) rewritten: Vec<Uuid>,
    /// The ones of them that nobody has measured. Only for them does the program ask, and then it asks for all.
    pub(crate) unmeasured: FxHashSet<Uuid>,
    /// The components that are marked as changed when the file is written.
    pub(crate) touched: FxHashSet<Uuid>,
    /// The deleted components whose own layers are not as they were read.
    pub(crate) old_components: FxHashSet<Uuid>,
    /// The layers that the commit of now is asked to move, in the order of the page.
    pub(crate) order: Vec<Uuid>,
    /// The values of the tokens, and nothing when nobody read them since they changed.
    pub(crate) active: Option<Option<Rc<Active>>>,
    /// The pages whose layers are not yet in the file.
    dirty: Vec<bool>,
}

impl<'a, W: Watch> Session<'a, W> {
    /// The page of `open` is already shown.
    pub fn new(open: Open<'a>, fonts: &'a Fonts, watch: W) -> Self {
        let dirty = vec![true; open.pages.len()];
        Self {
            open,
            fonts,
            watch,
            history: History::default(),
            heard: Vec::new(),
            boards: Vec::new(),
            texts: None,
            fonts_later: Vec::new(),
            names: FxHashMap::default(),
            rewritten: Vec::new(),
            unmeasured: FxHashSet::default(),
            touched: FxHashSet::default(),
            old_components: FxHashSet::default(),
            order: Vec::new(),
            active: None,
            dirty,
        }
    }

    /// A name that an operation of before gave to something.
    pub fn name(&mut self, name: String, id: Uuid) {
        self.names.insert(name, id);
    }

    pub fn watch(&mut self) -> &mut W {
        &mut self.watch
    }

    /// The file with the layers as they are now.
    pub(crate) fn put_layers(&mut self) {
        if !self.dirty.contains(&true) {
            return;
        }
        let Some(file) = self.open.files.get_mut(&self.open.id) else {
            return;
        };
        let file = Arc::make_mut(file);
        for (page, dirty) in self.open.pages.iter().zip(&mut self.dirty) {
            if std::mem::take(dirty) {
                file.put_layers(page.id, page.objects.clone());
            }
        }
    }

    fn snapshot(&self) -> Vec<Objects> {
        self.open.pages.iter().map(|page| page.objects.clone()).collect()
    }

    /// The open page goes first.
    fn pages(&self) -> impl Iterator<Item = usize> + use<W> {
        let open = self.open.page;
        std::iter::once(open).chain((0..self.open.pages.len()).filter(move |page| *page != open))
    }

    /// Does something that only changes layers, and makes a commit for each page where it changed some.
    pub(crate) fn commit(&mut self, by: By, group: Group, work: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let before = self.snapshot();
        self.order.clear();
        work(self)?;
        for page in self.pages() {
            let (old, now) = (&before[page], &self.open.pages[page].objects);
            let layers = now.unsettled().filter(|id| old.get(*id) != now.get(*id));
            let mut layers = ordered(layers, true, |id| Some(id.hash_code())).unwrap_or_default();
            if self.order.len() <= SMALL_SET {
                let place = |id: &Uuid| self.order.iter().position(|known| known == id);
                layers.sort_by_key(|id| place(id).unwrap_or(SMALL_SET));
            }
            if layers.is_empty() {
                continue;
            }
            let components = of_layers(old, now, &layers);
            if page == self.open.page && matches!(by, By::Edit | By::Tokens) {
                let rewritten = layers.iter().copied().filter(|id| is_rewritten(old, now, *id));
                for id in rewritten {
                    self.rewritten.push(id);
                    self.unmeasured.insert(id);
                }
            }
            self.open.pages[page].objects.settle();
            self.open.pages[page].changed = true;
            self.dirty[page] = true;
            let layers = layers.into_iter().map(|id| (page, id)).collect();
            self.hear(Commit { by, group, layers }, components)?;
        }
        Ok(())
    }

    /// What a page says apart from its layers, which are old here.
    pub(crate) fn in_page(&self, page: Uuid) -> Value {
        let pages = self.open.file().data(kw::PAGES_INDEX);
        pages.as_map().map_or(Value::Nil, |pages| pages.get(page).clone())
    }

    /// Makes a commit with changes that can add layers, and take them away.
    pub(crate) fn commit_changes(&mut self, by: By, group: Group, changes: &[Change]) -> Result<()> {
        let before = self.snapshot();
        let ids: Vec<ContainerId> = self.open.pages.iter().map(|page| ContainerId::Page(page.id)).collect();
        self.put_layers();
        let file = self.open.files.get_mut(&self.open.id).context("the file is not there")?;
        Arc::make_mut(file).apply(changes)?;
        self.old_components.extend(changes.iter().filter_map(|change| match change.container {
            ContainerId::Component(id) => Some(id),
            ContainerId::Page(_) => None,
        }));
        let mut layers = Vec::new();
        for (at, page) in self.open.pages.iter_mut().enumerate() {
            let mut seen = FxHashSet::default();
            let of_page = || changes.iter().filter(|change| change.container == ids[at]);
            if of_page().next().is_none() {
                continue;
            }
            page.changed = true;
            page.objects = self.open.files[&self.open.id]
                .page(page.id)
                .context("a page is not there")?
                .objects
                .clone();
            let named = of_page().flat_map(|change| named(&change.action)).flat_map(|id| {
                let old = tree::parent_ids(&before[at], id);
                let now = tree::parent_ids(&page.objects, id);
                std::iter::once(id).chain(old).chain(now)
            });
            let other = |id: &Uuid| seen.insert(*id) && before[at].get(*id) != page.objects.get(*id);
            layers.extend(named.filter(other).map(|id| (at, id)));
        }
        self.show(changes)?;
        let components = of_changes(|page| Some(&before[ids.iter().position(|id| *id == ContainerId::Page(page))?]), changes);
        drop(before);
        self.hear(Commit { by, group, layers }, components)
    }

    /// Gives the renderer what changed in the open page.
    fn show(&mut self, changes: &[Change]) -> Result<()> {
        let page = &self.open.pages[self.open.page];
        let here = || changes.iter().filter(|change| change.container == ContainerId::Page(page.id));
        let layers = here().filter_map(|change| change.action.layer());
        let texts = layers.filter(|id| page.objects.get(*id).is_some_and(|layer| layer.kind() == Some(kw::TEXT)));
        self.open.texts.extend(texts);
        if here().all(|change| matches!(change.action, Action::Modify { .. } | Action::Register { .. })) {
            self.open.stage.update(&page.objects)
        } else {
            self.open.stage.load(&page.objects)
        }
    }

    fn hear(&mut self, commit: Commit, components: Vec<Uuid>) -> Result<()> {
        if !commit.by.stacks() {
            self.history.add(commit.group);
        }
        let group = commit.group;
        self.heard.push(Heard { components, group });
        self.watch.committed(&commit, &self.open)
    }
}

/// `get-text-reflow-ids`: a text whose box follows what it says, and that says something else.
fn is_rewritten(before: &Objects, after: &Objects, id: Uuid) -> bool {
    let (Some(before), Some(after)) = (before.get(id), after.get(id)) else {
        return false;
    };
    let other = |key: Keyword| before.get(key) != after.get(key);
    let grows = before.get(kw::GROW_TYPE).as_keyword() != Some(Keyword::new("fixed")) || other(kw::GROW_TYPE);
    before.kind() == Some(kw::TEXT) && grows && (other(kw::CONTENT) || other(kw::GROW_TYPE))
}

/// The layers that a change speaks of.
fn named(action: &Action) -> Vec<Uuid> {
    match action {
        Action::Modify { id, .. } | Action::Add { id, .. } | Action::Delete { id, .. } => vec![*id],
        Action::Move { parent_id, shapes, .. } | Action::Reorder { parent_id, shapes, .. } => {
            std::iter::once(*parent_id).chain(shapes.iter().copied()).collect()
        }
        Action::Register { shapes } => shapes.clone(),
    }
}
