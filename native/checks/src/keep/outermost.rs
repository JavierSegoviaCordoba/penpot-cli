// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Several layers that have to be somewhere else: what is inside of another one of them waits for it, as it goes with it.

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Point, Rect};
use rustc_hash::FxHashMap;

use crate::plain::selrect;

/// What a layer is given, in this order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub layer: Uuid,
    /// How much bigger, from its corner. Nil when it has the size already.
    pub resize: Option<(Point, Point)>,
    pub by: Point,
}

fn times(to: f64, is: f64) -> f64 {
    if is > 0.01 { to / is } else { 1.0 }
}

/// The first ones to move, of the ones that are in `to`. After the page is laid out again there may be others: it is asked again, four times at most.
pub fn outermost(objects: &Objects, to: &[(Uuid, Rect)]) -> Vec<Change> {
    let odd: FxHashMap<Uuid, &Rect> = to.iter().map(|(id, to)| (*id, to)).collect();
    let first = to
        .iter()
        .filter(|(id, _)| !tree::parent_ids(objects, *id).iter().any(|parent| odd.contains_key(parent)));
    let change = |(layer, to): &(Uuid, Rect)| {
        let is = selrect(objects.get(*layer)?)?;
        let scale = Point::new(times(to.width, is.width), times(to.height, is.height));
        let bigger = (1.0 - scale.x).abs() > 0.0001 || (1.0 - scale.y).abs() > 0.0001;
        Some(Change {
            layer: *layer,
            resize: bigger.then(|| (scale, Point::new(is.x, is.y))),
            by: Point::new(to.x - is.x, to.y - is.y),
        })
    };
    first.filter_map(change).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use penpot_sync_engine::transit;
    use penpot_sync_engine::value::{Pool, Value};

    use super::*;

    fn page() -> Objects {
        let layer = |id: u8, parent: u8, size: u8| {
            let uuid = |id: u8| format!("~u00000000-0000-0000-0000-00000000000{id}");
            let rect =
                format!(r#"["~#rect",["^ ","~:x",0,"~:y",0,"~:width",{size},"~:height",{size},"~:x1",0,"~:y1",0,"~:x2",{size},"~:y2",{size}]]"#);
            let (id, parent) = (uuid(id), uuid(parent));
            format!(r#""{id}",["~#shape",["^ ","~:id","{id}","~:type","~:rect","~:parent-id","{parent}","~:selrect",{rect}]]"#)
        };
        let all = [layer(0, 0, 9), layer(1, 0, 20), layer(2, 1, 20)].join(",");
        let read = transit::read(&format!(r#"["^ ",{all}]"#), &mut Pool::default()).unwrap();
        let Value::Map(map) = read else { panic!("a map") };
        Objects::new(Arc::clone(&map)).unwrap()
    }

    #[test]
    fn what_is_inside_waits() {
        let id = |id: u8| Uuid::parse(&format!("00000000-0000-0000-0000-00000000000{id}")).unwrap();
        let to = Rect::make(5.0, 0.0, 40.0, 20.0);
        let all = outermost(&page(), &[(id(2), to), (id(1), to)]);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].layer, all[0].by), (id(1), Point::new(5.0, 0.0)));
        assert_eq!(all[0].resize, Some((Point::new(2.0, 1.0), Point::new(0.0, 0.0))));
    }
}
