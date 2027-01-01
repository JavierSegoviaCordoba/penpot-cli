// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A change as the map that Penpot sends and reads.

use super::{Action, Change, ContainerId, Operation};
use crate::cljs::{Keyword, Uuid, kw};
use crate::value::Value;

fn ids(ids: &[Uuid]) -> Value {
    Value::vector(ids.iter().copied().map(Value::Uuid).collect())
}

fn index(index: Option<usize>) -> Value {
    index.map(|index| index as f64).into()
}

impl Change {
    pub fn to_value(&self) -> Value {
        let mut entries = self.action.entries();
        entries.push(match self.container {
            ContainerId::Page(id) => (kw::PAGE_ID, id.into()),
            ContainerId::Component(id) => (kw::COMPONENT_ID, id.into()),
        });
        Value::map(entries)
    }
}

impl Action {
    fn entries(&self) -> Vec<(Keyword, Value)> {
        match self {
            Self::Modify { id, operations } => vec![
                (kw::TYPE, kw::MOD_OBJ.into()),
                (kw::ID, (*id).into()),
                (kw::OPERATIONS, Value::vector(operations.iter().map(Operation::to_value).collect())),
            ],
            Self::Add {
                id,
                parent_id,
                frame_id,
                index: at,
                ignore_touched,
                shape,
            } => {
                let mut entries = vec![
                    (kw::TYPE, kw::ADD_OBJ.into()),
                    (kw::ID, (*id).into()),
                    (kw::PARENT_ID, (*parent_id).into()),
                    (kw::INDEX, index(*at)),
                    (kw::IGNORE_TOUCHED, (*ignore_touched).into()),
                    (kw::OBJ, Value::Shape(shape.clone())),
                ];
                entries.extend(frame_id.map(|id| (kw::FRAME_ID, id.into())));
                entries
            }
            Self::Delete { id, ignore_touched } => {
                vec![
                    (kw::TYPE, kw::DEL_OBJ.into()),
                    (kw::ID, (*id).into()),
                    (kw::IGNORE_TOUCHED, (*ignore_touched).into()),
                ]
            }
            Self::Move {
                parent_id,
                shapes,
                index: at,
                ignore_touched,
                allow_altering_copies,
            } => vec![
                (kw::TYPE, kw::MOV_OBJECTS.into()),
                (kw::PARENT_ID, (*parent_id).into()),
                (kw::SHAPES, ids(shapes)),
                (kw::INDEX, index(*at)),
                (kw::IGNORE_TOUCHED, (*ignore_touched).into()),
                (kw::ALLOW_ALTERING_COPIES, (*allow_altering_copies).into()),
            ],
            Self::Reorder {
                parent_id,
                shapes,
                allow_altering_copies,
            } => vec![
                (kw::TYPE, kw::REORDER_CHILDREN.into()),
                (kw::PARENT_ID, (*parent_id).into()),
                (kw::SHAPES, ids(shapes)),
                (kw::ALLOW_ALTERING_COPIES, (*allow_altering_copies).into()),
            ],
            Self::Register { shapes } => vec![(kw::TYPE, kw::REG_OBJECTS.into()), (kw::SHAPES, ids(shapes))],
        }
    }
}

impl Operation {
    pub fn to_value(&self) -> Value {
        match self {
            Self::Set {
                attribute,
                value,
                ignore_touched,
                ignore_geometry,
            } => {
                let mut entries = vec![(kw::TYPE, kw::SET.into()), (kw::ATTR, (*attribute).into()), (kw::VAL, value.clone())];
                entries.extend(ignore_touched.map(|ignore| (kw::IGNORE_TOUCHED, ignore.into())));
                entries.extend(ignore_geometry.map(|ignore| (kw::IGNORE_GEOMETRY, ignore.into())));
                Value::map(entries)
            }
            Self::SetTouched(touched) => Value::map([(kw::TYPE, kw::SET_TOUCHED.into()), (kw::TOUCHED, touched.clone())]),
        }
    }
}
