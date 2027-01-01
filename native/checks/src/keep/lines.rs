// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of the drawings that a copy has at another size: Penpot changes the drawing and not its lines.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Uuid, js, kw};
use penpot_sync_engine::component::in_copy;
use penpot_sync_engine::geom::number::hypot;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Rect, Shape, Value};
use rustc_hash::FxHashMap;

use crate::design::Design;
use crate::guard::in_order;
use crate::plain::{key_order, maps_of, selrect, tokens};

/// How many mains above the drawing is looked for.
const MOST_MAINS: usize = 20;
/// A side with less than this has nothing.
const LEAST: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub layer: Uuid,
    pub is: f64,
    pub to: f64,
}

fn rounded(value: f64) -> f64 {
    js::round(1000.0 * value) / 1000.0
}

/// A line that is straight.
fn is_flat(rect: &Rect) -> bool {
    rect.width < LEAST || rect.height < LEAST
}

/// How much Penpot's painter thins the line already: a straight one keeps the change of size in its transform, across it.
fn shown_scale(shape: &Shape) -> f64 {
    let (Some(transform), Some(rect)) = (shape.get(kw::TRANSFORM).as_matrix(), selrect(shape)) else {
        return 1.0;
    };
    if !is_flat(&rect) {
        1.0
    } else if rect.height < LEAST {
        hypot(transform.c, transform.d)
    } else {
        hypot(transform.a, transform.b)
    }
}

/// The thickness of its only line.
fn only_line(shape: &Shape) -> Option<f64> {
    let strokes = maps_of(&shape.get(kw::STROKES));
    let [stroke] = strokes.as_slice() else { return None };
    stroke.get(kw::STROKE_WIDTH).as_number()
}

fn has_a_token_for_it(shape: &Shape) -> bool {
    let tokens = tokens(shape).map(|tokens| key_order(&tokens)).unwrap_or_default();
    tokens.iter().any(|(attribute, _)| attribute.name().starts_with("stroke-width"))
}

/// The thickness that the line of a layer needs to look as in its drawing, `main`, which has another size. Nil when it has it or when a token gives it.
fn width(shape: &Shape, main: &Shape, scale: f64) -> Option<Line> {
    let (now, from) = (only_line(shape)?, only_line(main)?);
    if from <= 0.0 || has_a_token_for_it(shape) || has_a_token_for_it(main) {
        return None;
    }
    let to = rounded(from * scale * shown_scale(main) / shown_scale(shape));
    ((now - to).abs() > f64::max(0.02, 0.01 * to)).then_some(Line {
        layer: shape.id(),
        is: rounded(now),
        to,
    })
}

struct Drawings<'a> {
    design: &'a Design<'a>,
    objects: &'a Objects,
    /// By the group where a line is: how much smaller the whole drawing is than the one of the component. Nil when it is stretched, as then no thickness is
    /// the right one.
    scales: FxHashMap<Uuid, Option<f64>>,
}

impl Drawings<'_> {
    /// The first drawing of all: up the mains until one that follows nothing.
    fn first(&self, shape: &Shape) -> Option<Arc<Shape>> {
        let mut main = self.design.ref_of(self.objects, shape)?.shape;
        for _ in 1..MOST_MAINS {
            let Some(id) = main.shape_ref() else { break };
            let next = self.objects.get(id).cloned().or_else(|| Some(self.design.anywhere(id)?.shape));
            let Some(next) = next else { break };
            main = next;
        }
        Some(main)
    }

    fn scale(&mut self, group: Uuid) -> Option<f64> {
        if let Some(known) = self.scales.get(&group) {
            return *known;
        }
        let (mut scale, mut at) = (None, self.objects.get(group));
        while let Some(shape) = at.filter(|shape| shape.kind() == Some(kw::GROUP)) {
            scale = self.scale_of(shape).or(scale);
            at = shape.parent_id().and_then(|parent| self.objects.get(parent));
        }
        self.scales.insert(group, scale);
        scale
    }

    fn scale_of(&self, group: &Shape) -> Option<f64> {
        let (is, was) = (selrect(group)?, selrect(&*self.first(group)?)?);
        let (x, y) = (is.width / was.width, is.height / was.height);
        (!is_flat(&is) && !is_flat(&was) && (x - y).abs() < 0.02 * x).then_some(x)
    }
}

/// The lines of a page that have to be of another thickness. `only`: nobody looks at the other layers.
pub fn lines(design: &Design, objects: &Objects, only: impl Fn(Uuid) -> bool) -> Vec<Line> {
    let mut drawings = Drawings {
        design,
        objects,
        scales: FxHashMap::default(),
    };
    let mut found = Vec::new();
    for (id, shape) in in_order(objects) {
        if !only(id) || shape.kind() != Some(kw::PATH) || !in_copy(shape) || only_line(shape).is_none() {
            continue;
        }
        let Some(main) = drawings.first(shape) else { continue };
        let scale = shape.parent_id().and_then(|parent| drawings.scale(parent));
        found.extend(scale.and_then(|scale| width(shape, &main, scale)));
    }
    found
}

impl Line {
    /// The layer with the line of that thickness.
    pub fn mended(&self, shape: &Shape) -> Shape {
        let mut shape = shape.clone();
        let mut strokes = maps_of(&shape.get(kw::STROKES));
        if let Some(Value::Map(first)) = strokes.first_mut() {
            let mut changed = (**first).clone();
            changed.set(kw::STROKE_WIDTH, self.to);
            *first = changed.into();
        }
        shape.set(kw::STROKES, Value::vector(strokes));
        shape
    }
}
