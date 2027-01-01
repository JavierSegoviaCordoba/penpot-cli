// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A change from the map that Penpot sends. What the engine does not know is refused, and never skipped.

use super::{Action, Change, ContainerId, Operation};
use crate::cljs::{Keyword, Uuid, kw};
use crate::refused::{Refused, Result};
use crate::value::Value;

fn id(map: &Value, key: Keyword) -> Result<Uuid> {
    let missing = || Refused::new(format!("a change does not have its {}", key.name()));
    map.get(key).as_uuid().ok_or_else(missing)
}

fn ids(map: &Value) -> Result<Vec<Uuid>> {
    let ids = map.get(kw::SHAPES);
    let ids: Option<Vec<Uuid>> = ids.items().and_then(|ids| ids.iter().map(Value::as_uuid).collect());
    ids.ok_or_else(|| Refused::new("a change does not say its layers"))
}

fn yes(map: &Value, key: Keyword) -> bool {
    map.get(key).truthy()
}

fn index(map: &Value) -> Option<usize> {
    map.get(kw::INDEX).as_number().map(|index| index as usize)
}

impl Change {
    /// Only the changes of layers. See `File::change_component` for the ones of components.
    pub fn from_value(map: &Value) -> Result<Self> {
        let container = match map.get(kw::PAGE_ID).as_uuid() {
            Some(page) => ContainerId::Page(page),
            None => ContainerId::Component(id(map, kw::COMPONENT_ID)?),
        };
        let action = Action::from_value(map)?;
        Ok(Self { container, action })
    }
}

impl Action {
    fn from_value(map: &Value) -> Result<Self> {
        let kind = map.get(kw::TYPE).as_keyword();
        Ok(match kind {
            Some(kw::MOD_OBJ) => Self::Modify {
                id: id(map, kw::ID)?,
                operations: map
                    .get(kw::OPERATIONS)
                    .items()
                    .unwrap_or_default()
                    .iter()
                    .map(Operation::from_value)
                    .collect::<Result<_>>()?,
            },
            Some(kw::ADD_OBJ) => Self::Add {
                id: id(map, kw::ID)?,
                parent_id: map.get(kw::PARENT_ID).as_uuid(),
                frame_id: map.get(kw::FRAME_ID).as_uuid(),
                index: index(map),
                ignore_touched: yes(map, kw::IGNORE_TOUCHED),
                shape: match map.get(kw::OBJ) {
                    Value::Shape(shape) => shape,
                    _ => return Err(Refused::new("a change adds something that is not a layer")),
                },
            },
            Some(kw::DEL_OBJ) => Self::Delete {
                id: id(map, kw::ID)?,
                ignore_touched: yes(map, kw::IGNORE_TOUCHED),
            },
            Some(kw::MOV_OBJECTS) if map.get(kw::AFTER_SHAPE).is_nil() => Self::Move {
                parent_id: id(map, kw::PARENT_ID)?,
                shapes: ids(map)?,
                index: index(map),
                ignore_touched: yes(map, kw::IGNORE_TOUCHED),
                allow_altering_copies: yes(map, kw::ALLOW_ALTERING_COPIES),
            },
            Some(kw::REORDER_CHILDREN) => Self::Reorder {
                parent_id: id(map, kw::PARENT_ID)?,
                shapes: ids(map)?,
                allow_altering_copies: yes(map, kw::ALLOW_ALTERING_COPIES),
            },
            Some(kw::REG_OBJECTS) => Self::Register { shapes: ids(map)? },
            other => {
                let name = other.map_or("nothing", Keyword::name);
                return Err(Refused::new(format!("there is a change of the type {name}")));
            }
        })
    }
}

impl Operation {
    fn from_value(map: &Value) -> Result<Self> {
        let option = |key: Keyword| map.as_map()?.find(&key.into()).map(Value::truthy);
        match map.get(kw::TYPE).as_keyword() {
            Some(kw::SET) => Ok(Self::Set {
                attribute: map
                    .get(kw::ATTR)
                    .as_keyword()
                    .ok_or_else(|| Refused::new("a change does not say its attribute"))?,
                value: map.get(kw::VAL),
                ignore_touched: option(kw::IGNORE_TOUCHED),
                ignore_geometry: option(kw::IGNORE_GEOMETRY),
            }),
            Some(kw::SET_TOUCHED) => Ok(Self::SetTouched(map.get(kw::TOUCHED))),
            _ => Err(Refused::new("a change does something to a layer that is not known")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Shape;

    #[test]
    fn what_is_written_is_read() {
        let (id, page) = (Uuid::numbered(1), ContainerId::Page(Uuid::numbered(9)));
        let set = Operation::untouched(kw::NAME, "John");
        let actions = [
            Action::Modify {
                id,
                operations: vec![set, Operation::SetTouched(Value::Nil)],
            },
            Action::Add {
                id,
                parent_id: Some(id),
                frame_id: None,
                index: Some(2),
                ignore_touched: true,
                shape: Shape::default().into(),
            },
            Action::Delete { id, ignore_touched: false },
            Action::Move {
                parent_id: id,
                shapes: vec![id],
                index: None,
                ignore_touched: true,
                allow_altering_copies: true,
            },
            Action::Reorder {
                parent_id: id,
                shapes: vec![id],
                allow_altering_copies: false,
            },
            Action::Register { shapes: vec![id] },
        ];
        for action in actions {
            let change = Change { container: page, action };
            assert_eq!(Change::from_value(&change.to_value()).unwrap(), change);
        }
        assert!(Change::from_value(&Value::map([(kw::PAGE_ID, id.into()), (kw::TYPE, kw::NAME.into())])).is_err());
    }
}
