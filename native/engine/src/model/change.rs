// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The changes of `app.common.files.changes` that the engine makes.

use std::sync::Arc;

use crate::cljs::{Keyword, Uuid};
use crate::value::{Shape, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerId {
    Page(Uuid),
    /// Only a deleted component has its layers inside.
    Component(Uuid),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub container: ContainerId,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `:mod-obj`
    Modify { id: Uuid, operations: Vec<Operation> },
    /// `:add-obj`
    Add {
        id: Uuid,
        parent_id: Option<Uuid>,
        frame_id: Option<Uuid>,
        index: Option<usize>,
        ignore_touched: bool,
        shape: Arc<Shape>,
    },
    /// `:del-obj`
    Delete { id: Uuid, ignore_touched: bool },
    /// `:mov-objects`
    Move {
        parent_id: Uuid,
        shapes: Vec<Uuid>,
        index: Option<usize>,
        ignore_touched: bool,
        allow_altering_copies: bool,
    },
    /// `:reorder-children`
    Reorder {
        parent_id: Uuid,
        shapes: Vec<Uuid>,
        allow_altering_copies: bool,
    },
    /// `:reg-objects`: the groups among these layers and their parents are measured again.
    Register { shapes: Vec<Uuid> },
}

impl Action {
    /// The layer that is added or changed.
    pub fn layer(&self) -> Option<Uuid> {
        match self {
            Self::Modify { id, .. } | Self::Add { id, .. } => Some(*id),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    /// `:set`. A nil takes the attribute away. The two options are `None` when Penpot does not write them, which is the same as no.
    Set {
        attribute: Keyword,
        value: Value,
        ignore_touched: Option<bool>,
        ignore_geometry: Option<bool>,
    },
    /// `:set-touched`
    SetTouched(Value),
}

impl Operation {
    /// An attribute that is set without saying that somebody touched the copy.
    pub fn untouched(attribute: Keyword, value: impl Into<Value>) -> Self {
        Self::Set {
            attribute,
            value: value.into(),
            ignore_touched: Some(true),
            ignore_geometry: None,
        }
    }
}
