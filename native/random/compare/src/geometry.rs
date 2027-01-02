// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `src/geom` of the engine: modifiers, constraints and what follows a parent.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::{Bounds, Modifiers, Resize, Tree, child_modifiers, follow_tree, in_parent};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::{Map, Matrix, Point, Rect, Shape, Value};

pub fn ask(function: &str, args: &[Value]) -> super::Answer {
    Some(match (function, args) {
        ("modifiers", [a, b]) => modifiers(a).and_then(|a| Ok(of_modifiers(&a.with(&modifiers(b)?)))),
        ("parent-coords-bounds", [child, parent]) => Ok(of_points(&in_parent(&points(child), &corners(parent)))),
        ("transform-shape", [Value::Shape(shape), steps]) => transform(shape, steps),
        ("calc-child-modifiers", [Value::Shape(parent), Value::Shape(child), steps, after]) => constraints(parent, child, steps, after),
        ("set-objects-modifiers", [shapes, steps]) => follow(shapes.items().expect("layers"), steps),
        ("turn", [angle, x, y]) => turn(number(angle), Point::new(number(x), number(y))),
        ("angle-with-other", [ax, ay, bx, by]) => {
            let (one, other) = (Point::new(number(ax), number(ay)), Point::new(number(bx), number(by)));
            Ok(one.angle_with(other).into())
        }
        _ => return None,
    })
}

fn number(value: &Value) -> f64 {
    value.as_number().expect("a number")
}

fn points(value: &Value) -> Vec<Point> {
    value.items().expect("points").iter().filter_map(Value::as_point).collect()
}

fn corners(value: &Value) -> Bounds {
    points(value).try_into().expect("four corners")
}

pub fn modifiers(steps: &Value) -> Result<Modifiers> {
    steps.items().expect("steps").iter().try_fold(Modifiers::default(), |done, step| {
        let [what, of_parent, x, y, how] = step.items().expect("a step") else {
            panic!("a step has five things")
        };
        let by = Point::new(number(x), number(y));
        match (what.as_text(), how.items(), of_parent.truthy()) {
            (Some("move"), _, false) => done.with_move(by),
            (Some("move"), _, true) => done.with_move_of_parent(by),
            (_, Some([x, y, transform, inverse]), of_parent) => {
                let transform = transform.as_matrix();
                let inverse = transform.and(inverse.as_matrix());
                let origin = Point::new(number(x), number(y));
                let resize = Resize {
                    by,
                    origin,
                    transform,
                    inverse,
                };
                if of_parent {
                    done.with_resize_of_parent(resize)
                } else {
                    done.with_resize(resize)
                }
            }
            _ => panic!("a step that is not known"),
        }
    })
}

fn of_modifiers(modifiers: &Modifiers) -> Value {
    Value::vector(vec![
        modifiers.is_empty().into(),
        modifiers.reach_children().into(),
        modifiers.only_moves().into(),
        of_matrix(Some(modifiers.matrix())),
        of_matrix(Some(modifiers.of_child().matrix())),
        of_matrix(Some(modifiers.of_parent().matrix())),
    ])
}

pub fn numbers<const N: usize>(numbers: [f64; N]) -> Value {
    Value::vector(numbers.into_iter().map(Value::from).collect())
}

fn of_matrix(matrix: Option<Matrix>) -> Value {
    matrix.map_or(Value::Nil, |m| numbers([m.a, m.b, m.c, m.d, m.e, m.f]))
}

pub fn of_rect(rect: &Rect) -> Value {
    numbers([rect.x, rect.y, rect.width, rect.height, rect.x1, rect.y1, rect.x2, rect.y2])
}

pub fn of_points(points: &[Point]) -> Value {
    Value::vector(points.iter().map(|point| numbers([point.x, point.y])).collect())
}

fn turn(angle: f64, center: Point) -> Result<Value> {
    Ok(of_matrix(Some(Modifiers::default().with_turn(center, angle)?.matrix())))
}

fn transform(shape: &Shape, steps: &Value) -> Result<Value> {
    let mut shape = shape.clone();
    modifiers(steps)?.apply(&mut shape)?;
    let selrect = shape.selrect().expect("a size");
    Ok(Value::vector(vec![
        of_points(&shape.points().unwrap_or_default()),
        of_rect(&selrect),
        of_matrix(shape.get(kw::TRANSFORM).as_matrix()),
        of_matrix(shape.get(kw::TRANSFORM_INVERSE).as_matrix()),
        shape.get(kw::FLIP_X),
        shape.get(kw::FLIP_Y),
        shape.get(kw::ROTATION),
    ]))
}

fn constraints(parent: &Shape, child: &Shape, steps: &Value, after: &Value) -> Result<Value> {
    let of = |shape: &Shape| Bounds::try_from(shape.points().expect("corners")).expect("four corners");
    let follows = child_modifiers(parent, child, &modifiers(steps)?, &of(child), &of(parent), &corners(after))?;
    Ok(of_modifiers(&follows))
}

/// The layers as a page, and their ids in the same order.
pub fn page(shapes: &[Value]) -> Result<(Objects, Vec<Uuid>)> {
    let layers = shapes.iter().map(|shape| match shape {
        Value::Shape(shape) => (shape.id().into(), Value::Shape(shape.clone())),
        _ => panic!("a page has only layers"),
    });
    let ids: Vec<_> = layers.clone().filter_map(|(id, _): (Value, Value)| id.as_uuid()).collect();
    Ok((Objects::new(Arc::new(layers.collect::<Map>()))?, ids))
}

fn follow(shapes: &[Value], steps: &Value) -> Result<Value> {
    let (objects, ids) = page(shapes)?;
    Ok(matrices(&follow_tree(&objects, ids[0], modifiers(steps)?)?, &ids))
}

/// What each layer moves, if it does.
pub fn matrices(tree: &Tree, ids: &[Uuid]) -> Value {
    Value::vector(ids.iter().map(|id| of_matrix(tree.get(id).map(Modifiers::matrix))).collect())
}
