// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `lay_out_page` whole, and one renderer for a page after another.

use std::sync::Arc;

use penpot_renderer::page::{Page, Stage, lay_out_boards, lay_out_page};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::apply_transform;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Matrix, Shape, Value};

use crate::moving::resize_groups;
use crate::{page, stage};

/// What the engine does, with the lines of a boolean left as they are.
struct Changing {
    objects: Objects,
    layouts: usize,
}

impl Page for Changing {
    fn objects(&self) -> &Objects {
        &self.objects
    }

    fn transform(&mut self, _: &[Uuid], moved: &[(Uuid, Matrix)]) -> anyhow::Result<()> {
        self.layouts += 1;
        for (id, matrix) in moved {
            let mut layer = self.objects.get(*id).unwrap().clone();
            apply_transform(Arc::make_mut(&mut layer), matrix)?;
            self.objects.set(*id, layer);
        }
        let ids: Vec<_> = moved.iter().map(|(id, _)| *id).collect();
        resize_groups(&mut self.objects, &ids);
        Ok(())
    }

    fn settle_grids(&mut self, _: &[Uuid]) -> anyhow::Result<()> {
        Ok(())
    }

    fn replace(&mut self, layers: Vec<Shape>) -> anyhow::Result<()> {
        for layer in layers {
            self.objects.set(layer.id(), layer);
        }
        Ok(())
    }
}

fn laid_out(stage: &mut Stage, objects: &Objects) -> Changing {
    let mut page = Changing {
        objects: objects.clone(),
        layouts: 0,
    };
    stage.load(objects).unwrap();
    lay_out_page(stage, &mut page, &[]).unwrap();
    page
}

fn layers(page: &Objects) -> Vec<Arc<Shape>> {
    tree::with_children_ids(page, Uuid::ZERO)
        .into_iter()
        .map(|id| page.get(id).unwrap().clone())
        .collect()
}

/// The widths of every layer are another one, so nothing of the page is where it was.
fn another(page: &Objects) -> Objects {
    let mut other = page.clone();
    for layer in layers(page).iter().filter(|layer| layer.kind() == Some(kw::TEXT)) {
        let content = Value::map([(kw::CHILDREN, Value::vector(Vec::new()))]);
        other.update(layer.id(), |layer| layer.set(kw::CONTENT, content));
    }
    other
}

#[test]
fn a_page_ends_laid_out() {
    let page = page();
    let mut stage = stage(&page);
    let once = laid_out(&mut stage, &page);
    assert!((2..=8).contains(&once.layouts), "{}", once.layouts);
    assert_ne!(layers(&once.objects), layers(&page));
    // Nothing is left to do, but for what 32 bits leave.
    let twice = laid_out(&mut stage, &once.objects);
    for (a, b) in layers(&once.objects).iter().zip(layers(&twice.objects)) {
        let (a, b) = (a.selrect().unwrap(), b.selrect().unwrap());
        for (one, other) in a.numbers().into_iter().zip(b.numbers()) {
            assert!((one - other).abs() < 0.01, "{a:?} {b:?}");
        }
    }
}

#[test]
fn what_was_before_in_the_renderer_changes_nothing() {
    let page = page();
    let other = another(&page);
    let mut stage = stage(&page);
    let first = laid_out(&mut stage, &page).objects;
    let between = laid_out(&mut stage, &other).objects;
    assert_ne!(layers(&first), layers(&between));
    assert_eq!(layers(&laid_out(&mut stage, &page).objects), layers(&first));
}

#[test]
fn the_root_lays_out_nothing() {
    let objects = page();
    let mut stage = stage(&objects);
    stage.load(&objects).unwrap();
    let mut page = Changing { objects, layouts: 0 };
    lay_out_boards(&mut stage, &mut page, &[Uuid::ZERO]).unwrap();
    assert_eq!(page.layouts, 0);
}
