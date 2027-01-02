// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Sets an attribute of a layer and says in a copy that its group was touched: `set-shape-attr` of `app.common.types.container`.

use super::token_groups::token_groups;
use crate::cljs::{Keyword, kw};
use crate::component::{in_copy, sync_group, touch};
use crate::refused::Result;
use crate::text::get_diff_type;
use crate::value::{Rect, Shape, Value};

/// How near two numbers are the same one.
const PRECISION: f64 = 0.001;
/// The same for a place, where less than a pixel is nothing.
const PRECISION_OF_A_PLACE: f64 = 1.0;

/// Says if the layer was touched, also when it is not written down.
pub fn set(shape: &mut Shape, attribute: Keyword, value: &Value, ignore_touched: bool, ignore_geometry: bool) -> Result<bool> {
    let kind = shape.kind();
    let group = sync_group(kind, attribute);
    let of_place = group == Some(kw::GEOMETRY_GROUP) || (group == Some(kw::CONTENT_GROUP) && kind == Some(kw::PATH));
    let is_geometry = of_place && ![kw::WIDTH, kw::HEIGHT].contains(&attribute);
    let before = shape.get(attribute);
    let precision = if is_geometry { PRECISION_OF_A_PLACE } else { PRECISION };
    let changed = group.filter(|_| !close(attribute, value, &before, precision));
    let counts = !(ignore_geometry && is_geometry);

    if in_copy(shape) && !ignore_touched && attribute != kw::POSITION_DATA && counts {
        let of_tokens = match attribute {
            kw::APPLIED_TOKENS => token_groups(shape, value),
            _ => Vec::new(),
        };
        if !of_tokens.is_empty() {
            of_tokens.into_iter().for_each(|group| touch(shape, group));
            shape.remove(kw::REMOTE_SYNCED);
        }
        if let Some(group) = changed {
            touch(shape, group);
            if kind == Some(kw::TEXT) && attribute == kw::CONTENT {
                for group in get_diff_type(&before, value)? {
                    touch(shape, group);
                }
            }
            shape.remove(kw::REMOTE_SYNCED);
        }
    }
    match value {
        Value::Nil => shape.remove(attribute),
        value => shape.set(attribute, value.clone()),
    }
    Ok(changed.is_some() && counts)
}

/// `:set-touched`.
pub fn set_touched(shape: &mut Shape, groups: &Value) {
    if in_copy(shape) && groups.items().is_some_and(|groups| !groups.is_empty()) {
        shape.set(kw::TOUCHED, groups.clone());
    } else {
        shape.remove(kw::TOUCHED);
    }
}

/// `app.common.geom.shapes/close-attrs?`.
pub fn close(attribute: Keyword, one: &Value, other: &Value, precision: f64) -> bool {
    let near = |a: &Value, b: &Value| match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a - b).abs() < precision,
        _ => false,
    };
    match attribute {
        _ if one.as_number().is_some() && other.as_number().is_some() => near(one, other),
        kw::SELRECT => Rect::KEYS.iter().all(|key| near(&one.get(*key), &other.get(*key))),
        kw::POINTS | kw::POSITION_DATA => {
            let pairs = one.items().unwrap_or_default().iter().zip(other.items().unwrap_or_default());
            pairs
                .into_iter()
                .all(|(a, b)| [kw::X, kw::Y].iter().all(|key| near(&a.get(*key), &b.get(*key))))
        }
        _ => one == other,
    }
}
