// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `app.common.types.shape/Shape`: a layer. Its style is shared with every other layer that has the same one, which are most of the ones
//! inside of copies. What is only of this layer, ids and place, has little room of its own, and any other attribute is kept as it came.

use std::sync::Arc;

use super::geometry::{self, Geometry, Plain};
use super::{Point, Rect, Value};
use crate::cljs::{Keyword, Uuid, kw};

/// Attributes in the order of the numbers of their keywords.
pub type Attributes = Vec<(Keyword, Value)>;

#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// The ids of `LINKS`, when they are ids.
    links: [Option<Uuid>; 4],
    children: Option<Box<[Uuid]>>,
    geometry: Option<Geometry>,
    own: Attributes,
    style: Arc<Attributes>,
}

const LINKS: [Keyword; 4] = [kw::ID, kw::PARENT_ID, kw::FRAME_ID, kw::SHAPE_REF];

/// The attributes that change from a layer to another with the same style.
const OWN: [Keyword; 10] = [
    kw::NAME,
    kw::CONTENT,
    kw::POSITION_DATA,
    kw::TOUCHED,
    kw::COMPONENT_ID,
    kw::COMPONENT_FILE,
    kw::COMPONENT_ROOT,
    kw::MAIN_INSTANCE,
    kw::SVG_VIEWBOX,
    kw::PLUGIN_DATA,
];

fn find(attributes: &Attributes, key: Keyword) -> Result<usize, usize> {
    attributes.binary_search_by_key(&key, |(k, _)| *k)
}

fn look(attributes: &Attributes, key: Keyword) -> Option<&Value> {
    find(attributes, key).ok().map(|at| &attributes[at].1)
}

fn put(attributes: &mut Attributes, key: Keyword, value: Option<Value>) {
    match (find(attributes, key), value) {
        (Ok(at), Some(value)) => attributes[at].1 = value,
        (Ok(at), None) => drop(attributes.remove(at)),
        (Err(at), Some(value)) => attributes.insert(at, (key, value)),
        (Err(_), None) => {}
    }
}

impl Shape {
    pub fn get(&self, key: Keyword) -> Value {
        self.find(key).unwrap_or_default()
    }

    /// `None` when the attribute is not there, which is not the same as being there with a nil.
    pub fn find(&self, key: Keyword) -> Option<Value> {
        if let Some(at) = LINKS.iter().position(|link| *link == key)
            && let Some(id) = self.links[at]
        {
            return Some(id.into());
        }
        if key == kw::SHAPES
            && let Some(children) = &self.children
        {
            return Some(Value::vector(children.iter().copied().map(Value::Uuid).collect()));
        }
        let placed = self
            .geometry
            .as_ref()
            .filter(|_| geometry::KEYS.contains(&key))
            .and_then(|geometry| geometry.get(key));
        placed.or_else(|| look(&self.own, key).or_else(|| look(&self.style, key)).cloned())
    }

    pub fn set(&mut self, key: Keyword, value: impl Into<Value>) {
        self.put(key, Some(value.into()));
    }

    pub fn remove(&mut self, key: Keyword) {
        self.put(key, None);
    }

    fn put(&mut self, key: Keyword, value: Option<Value>) {
        if let Some(at) = LINKS.iter().position(|link| *link == key) {
            self.links[at] = value.as_ref().and_then(Value::as_uuid);
            put(&mut self.own, key, value.filter(|value| value.as_uuid().is_none()));
        } else if key == kw::SHAPES {
            self.children = value.as_ref().and_then(ids);
            put(&mut self.own, key, value.filter(|_| self.children.is_none()));
        } else if let Some(at) = geometry::KEYS.iter().position(|known| *known == key) {
            let mut plain = geometry::KEYS.map(|key| self.find(key));
            plain[at] = value;
            self.place(plain);
        } else if OWN.contains(&key) {
            put(&mut self.own, key, value);
        } else if look(&self.style, key).is_some() || value.is_some() {
            put(Arc::make_mut(&mut self.style), key, value);
        }
    }

    fn place(&mut self, mut plain: Plain) {
        self.geometry = Geometry::pack(&mut plain);
        for (key, value) in geometry::KEYS.into_iter().zip(plain) {
            put(&mut self.own, key, value);
        }
    }

    /// Every attribute, in the order of the numbers of their keywords.
    pub fn attributes(&self) -> Attributes {
        let special = LINKS.into_iter().chain([kw::SHAPES]).chain(geometry::KEYS);
        let special = special
            .filter(|key| look(&self.own, *key).is_none())
            .filter_map(|key| Some((key, self.find(key)?)));
        let mut all: Attributes = special.chain(self.own.iter().cloned()).chain(self.style.iter().cloned()).collect();
        all.sort_unstable_by_key(|(key, _)| *key);
        all
    }

    pub fn id(&self) -> Uuid {
        self.links[0].unwrap_or(Uuid::ZERO)
    }

    pub fn parent_id(&self) -> Option<Uuid> {
        self.links[1]
    }

    pub fn frame_id(&self) -> Option<Uuid> {
        self.links[2]
    }

    pub fn shape_ref(&self) -> Option<Uuid> {
        self.links[3]
    }

    pub fn kind(&self) -> Option<Keyword> {
        self.get(kw::TYPE).as_keyword()
    }

    pub fn has(&self, key: Keyword) -> bool {
        self.get(key).truthy()
    }

    pub fn children(&self) -> &[Uuid] {
        self.children.as_deref().unwrap_or_default()
    }

    pub fn selrect(&self) -> Option<Rect> {
        self.geometry
            .as_ref()
            .map(Geometry::rect)
            .or_else(|| look(&self.own, kw::SELRECT)?.as_rect())
    }

    pub fn points(&self) -> Option<Vec<Point>> {
        if let Some(points) = self.geometry.as_ref().and_then(Geometry::points) {
            return Some(points.into());
        }
        look(&self.own, kw::POINTS)?.items()?.iter().map(Value::as_point).collect()
    }

    /// The part that can be shared with other layers.
    pub(super) fn style_mut(&mut self) -> &mut Arc<Attributes> {
        &mut self.style
    }

    /// Whether two layers look the same without having to compare it.
    pub fn shares_style(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.style, &other.style)
    }
}

fn ids(value: &Value) -> Option<Box<[Uuid]>> {
    let Value::Vector(items) = value else { return None };
    items.iter().map(Value::as_uuid).collect()
}

impl FromIterator<(Keyword, Value)> for Shape {
    fn from_iter<I: IntoIterator<Item = (Keyword, Value)>>(attributes: I) -> Self {
        let mut shape = Self::default();
        let mut style = Vec::new();
        let mut plain = Plain::default();
        for (key, value) in attributes {
            if let Some(at) = geometry::KEYS.iter().position(|known| *known == key) {
                plain[at] = Some(value);
            } else if LINKS.contains(&key) || key == kw::SHAPES || OWN.contains(&key) {
                shape.put(key, Some(value));
            } else {
                put(&mut style, key, Some(value));
            }
        }
        shape.place(plain);
        shape.own.shrink_to_fit();
        style.shrink_to_fit();
        shape.style = Arc::new(style);
        shape
    }
}

/// A nil and nothing are the same, as the record has a nil in each of its own fields.
impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        let filled = |shape: &Self| shape.attributes().into_iter().filter(|(_, value)| !value.is_nil());
        std::ptr::eq(self, other) || filled(self).eq(filled(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Shape {
        let rect = Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
            x1: 1.0,
            y1: 2.0,
            x2: 4.0,
            y2: 6.0,
        };
        let points = [(1.0, 2.0), (4.0, 2.0), (4.0, 6.0), (1.0, 6.0)].map(|(x, y)| Value::from(Point::new(x, y)));
        let attributes = [
            (kw::ID, Value::from(Uuid::numbered(1))),
            (kw::NAME, "Card".into()),
            (kw::OPACITY, 0.5.into()),
            (kw::SELRECT, rect.into()),
            (kw::POINTS, Value::vector(points.into())),
            (kw::X, 1.0.into()),
            (kw::Y, 2.0.into()),
            (kw::WIDTH, 3.0.into()),
            (kw::HEIGHT, 4.0.into()),
            (kw::SHAPES, Value::vector(vec![Uuid::numbered(2).into()])),
        ];
        attributes.into_iter().collect()
    }

    #[test]
    fn the_place_of_a_box_takes_no_room_of_its_own() {
        let card = card();
        assert!(card.geometry.is_some());
        assert_eq!(card.own.len(), 1);
        assert_eq!(card.attributes().len(), 10);
    }

    #[test]
    fn what_is_set_is_what_is_read() {
        let values = [Value::from(7.0), Value::from(-0.0), Value::Nil, "odd".into(), Value::vector(vec![])];
        for key in LINKS
            .into_iter()
            .chain(geometry::KEYS)
            .chain([kw::SHAPES, kw::NAME, kw::OPACITY, kw::BLUR])
        {
            for value in &values {
                let mut card = card();
                let before = card.attributes();
                card.set(key, value.clone());
                let found = card.find(key).unwrap();
                assert_eq!(&found, value);
                assert_eq!(found.as_number().map(f64::to_bits), value.as_number().map(f64::to_bits));
                let others = |all: Attributes| all.into_iter().filter(|(k, _)| *k != key).collect::<Vec<_>>();
                assert_eq!(others(card.attributes()), others(before));
                card.remove(key);
                assert!(card.find(key).is_none());
            }
        }
    }

    #[test]
    fn a_nil_is_as_nothing() {
        let mut with_nil = card();
        with_nil.set(kw::BLUR, Value::Nil);
        assert_eq!(card(), with_nil);
        with_nil.set(kw::NAME, "Other");
        assert_ne!(card(), with_nil);
    }
}
