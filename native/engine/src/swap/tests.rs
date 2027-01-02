// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A page with a copy of "One", whose dot a person painted, swapped by "Two".

use super::*;
use crate::apply::apply;
use crate::cljs::kw;
use crate::component::{touch, touched_group};
use crate::geom::set_points;
use crate::value::{Map, Rect, Value};

const FRAME: &str = "frame";
const RECT: &str = "rect";

fn uuid(number: u64) -> Uuid {
    Uuid::numbered(number)
}

fn layer(own: u64, parent: u64, name: &str, kind: &str, children: &[u64]) -> Shape {
    let rect = Rect::make(10.0, 20.0, 30.0, 40.0);
    let children = children.iter().map(|id| uuid(*id).into()).collect();
    let attributes = [
        (kw::ID, uuid(own).into()),
        (kw::NAME, Value::from(name)),
        (kw::TYPE, Keyword::new(kind).into()),
        (kw::PARENT_ID, uuid(parent).into()),
        (kw::FRAME_ID, uuid(parent).into()),
        (kw::X, rect.x.into()),
        (kw::Y, rect.y.into()),
        (kw::WIDTH, rect.width.into()),
        (kw::HEIGHT, rect.height.into()),
        (kw::SELRECT, rect.into()),
        (kw::FILLS, Value::from("plain")),
    ];
    let mut layer: Shape = attributes.into_iter().collect();
    if kind == FRAME {
        layer.set(kw::SHAPES, Value::vector(children));
    }
    set_points(&mut layer, rect.corners());
    layer
}

fn objects(layers: Vec<Shape>) -> Objects {
    let mut objects = Objects::default();
    layers.into_iter().for_each(|layer| objects.set(layer.id(), layer));
    objects
}

const PAGE: u64 = 101;
const FILE: u64 = 100;
const COPY: u64 = 40;

/// The mains are 10 and 20, and the copy of the first one is inside of the board 30.
fn file() -> File {
    let root = layer(0, 0, "Root", FRAME, &[10, 20, 30]);
    let of = |mut layer: Shape, component: u64| {
        layer.set(kw::COMPONENT_ID, uuid(component));
        layer.set(kw::COMPONENT_FILE, uuid(FILE));
        layer.set(kw::COMPONENT_ROOT, true);
        layer
    };
    let main = |main: u64, name: &str, children: &[u64]| {
        let mut layer = of(layer(main, 0, name, FRAME, children), main + 1);
        layer.set(kw::MAIN_INSTANCE, true);
        layer
    };
    let refers = |mut layer: Shape, main: u64| {
        layer.set(kw::SHAPE_REF, uuid(main));
        layer
    };
    let mut dot = refers(layer(41, COPY, "Dot", RECT, &[]), 12);
    dot.set(kw::FILLS, Value::from("painted"));
    touch(&mut dot, kw::FILL_GROUP);
    let layers = vec![
        root,
        main(10, "One", &[12]),
        layer(12, 10, "Dot", RECT, &[]),
        main(20, "Two", &[22, 23]),
        layer(22, 20, "Dot", RECT, &[]),
        layer(23, 20, "Line", RECT, &[]),
        layer(30, 0, "Board", FRAME, &[31, COPY, 32]),
        layer(31, 30, "Before", RECT, &[]),
        refers(of(layer(COPY, 30, "One", FRAME, &[41]), 11), 10),
        dot,
        layer(32, 30, "After", RECT, &[]),
    ];
    let page = Value::map([(kw::OBJECTS, Value::Map(objects(layers).to_map()))]);
    let component = |main: u64| {
        Value::map([
            (kw::ID, uuid(main + 1).into()),
            (kw::MAIN_INSTANCE_ID, uuid(main).into()),
            (kw::MAIN_INSTANCE_PAGE, uuid(PAGE).into()),
        ])
    };
    let by_id = |all: Vec<(u64, Value)>| Value::Map(Map::from_iter(all.into_iter().map(|(id, one)| (uuid(id).into(), one))).into());
    let data = Value::map([
        (kw::PAGES_INDEX, by_id(vec![(PAGE, page)])),
        (kw::COMPONENTS, by_id(vec![(11, component(10)), (21, component(20))])),
    ]);
    File::new(Value::map([(kw::ID, uuid(FILE).into()), (kw::DATA, data)])).unwrap()
}

/// The page after it, and what has to be laid out.
fn swapped(keeps_touched: bool) -> (Objects, Vec<Uuid>) {
    let file = file();
    let mut objects = file.page(uuid(PAGE)).unwrap().objects.clone();
    let asked = Swap {
        file: file.id,
        page: uuid(PAGE),
        copy: uuid(COPY),
        library: file.id,
        component: uuid(21),
        keeps_touched,
    };
    let files: Files = [(file.id, file.into())].into_iter().collect();
    let swapped = swap(&files, &asked).unwrap();
    for change in &swapped.changes {
        apply(&mut objects, &change.action).unwrap();
    }
    (objects, swapped.boards)
}

fn dot(objects: &Objects) -> &Shape {
    let first = objects.get(uuid(COPY)).unwrap().children()[0];
    objects.get(first).unwrap()
}

#[test]
fn the_other_one_has_the_id_and_the_place() {
    let (objects, boards) = swapped(false);
    let children = objects.get(uuid(30)).unwrap().children().to_vec();
    assert_eq!(children, [31, COPY, 32].map(uuid));
    let copy = objects.get(uuid(COPY)).unwrap();
    assert_eq!(component_of(copy), Some(uuid(21)));
    assert_eq!(copy.children().len(), 2);
    assert!(!objects.contains(uuid(41)));
    assert!(boards.contains(&uuid(30)) && !boards.contains(&Uuid::ZERO));
}

#[test]
fn what_a_person_changed_goes_with_it_only_when_it_is_asked() {
    let (objects, _) = swapped(true);
    assert_eq!(dot(&objects).get(kw::FILLS), Value::from("painted"));
    assert!(touched_group(dot(&objects), kw::FILL_GROUP));
    let (objects, _) = swapped(false);
    assert_eq!(dot(&objects).get(kw::FILLS), Value::from("plain"));
    assert!(!touched_group(dot(&objects), kw::FILL_GROUP));
}

#[test]
fn a_component_does_not_go_inside_of_itself() {
    let file = file();
    let objects = &file.page(uuid(PAGE)).unwrap().objects;
    let inside_of_one = objects.get(uuid(12)).unwrap();
    assert!(is_loop(objects, inside_of_one, &file, uuid(11)));
    assert!(!is_loop(objects, inside_of_one, &file, uuid(21)));
}
