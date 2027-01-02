// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `lay_out_page` whole, and one renderer for a page after another.

use std::sync::Arc;

use penpot_renderer::page::{Page, Stage, lay_out_page};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::geom::apply_transform;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::path::{extent, read};
use penpot_sync_engine::value::{Matrix, Point, Rect, Shape, Value};

use crate::moving::resize_groups;
use crate::{CATALOG, CODE, page, stage};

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

/// The page with a boolean of two rectangles of 40 by 20, the second one 10 lower and 10 to the right: with a border in common
/// the renderer leaves loose lines over it.
fn with_boolean(kind: &str) -> (Objects, Shape) {
    let mut page = page();
    let shape = |id: u128, kind: Keyword, x: f64, y: f64| {
        let (selrect, corners) = (Rect::make(x, y, 40.0, 20.0), [(x, y), (x + 40.0, y), (x + 40.0, y + 20.0), (x, y + 20.0)]);
        let mut shape = layers(&page)
            .into_iter()
            .find(|layer| layer.kind() == Some(kw::FRAME))
            .unwrap()
            .as_ref()
            .clone();
        shape.set(kw::ID, Uuid::from_u128(id));
        shape.set(kw::TYPE, kind);
        shape.set(kw::PARENT_ID, Uuid::from_u128(1));
        shape.set(kw::SHAPES, Value::vector(Vec::new()));
        shape.set(kw::SELRECT, selrect);
        shape.set(kw::POINTS, Value::vector(corners.map(|(x, y)| Point::new(x, y).into()).to_vec()));
        for (key, number) in [(kw::X, x), (kw::Y, y), (kw::WIDTH, 40.0), (kw::HEIGHT, 20.0)] {
            shape.set(key, number);
        }
        shape
    };
    let inside = [2, 3];
    let mut boolean = shape(1, kw::BOOL, 10.0, 0.0);
    boolean.set(kw::BOOL_TYPE, Keyword::new(kind));
    boolean.set(kw::SHAPES, Value::vector(inside.map(|id| Uuid::from_u128(id).into()).to_vec()));
    let rect = Keyword::new("rect");
    let layers = [shape(2, rect, 10.0, 0.0), shape(3, rect, 20.0, 10.0), boolean.clone()];
    layers.into_iter().for_each(|layer| page.set(layer.id(), layer));
    (page, boolean)
}

#[test]
fn the_lines_of_a_boolean() {
    let wanted = [
        ("union", [10.0, 60.0, 0.0, 30.0]),
        ("intersection", [20.0, 50.0, 10.0, 20.0]),
        ("difference", [10.0, 50.0, 0.0, 20.0]),
    ];
    for (kind, sides) in wanted {
        let (page, boolean) = with_boolean(kind);
        let mut stage = Stage::new(&CODE, &CATALOG).unwrap();
        let lines = stage.boolean(&page, &boolean).unwrap();
        let around = extent(&read(&lines).unwrap()).unwrap();
        assert_eq!([around.x1, around.x2, around.y1, around.y2], sides, "{kind}");
        // The same after another one and with a page in the renderer, which stays there.
        stage.load(&page).unwrap();
        let size = stage.measure(Uuid::from_u128(2)).unwrap();
        assert_eq!(stage.boolean(&page, &boolean).unwrap(), lines);
        assert_eq!(stage.measure(Uuid::from_u128(2)).unwrap(), size);
    }
}
