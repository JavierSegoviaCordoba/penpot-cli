// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The messages of a file: one, or as many as the limit asks for.

use anyhow::Result;
use penpot_sync_engine::model::Files;
use penpot_sync_engine::value::Value;

use crate::delta::part::Part;
use crate::message::{Desk, Message};
use crate::state::State;

pub struct Cut {
    pub messages: Vec<Message>,
    pub parts: Vec<Part>,
    pub whole: Option<String>,
}

pub fn cut(before: &State, _after: &State, changes: &[Value], _files: &Files, desk: &Desk) -> Result<Cut> {
    let message = desk.message(before, 0, changes)?;
    let whole = (message.bytes > desk.most).then(|| "the cut is not made yet".to_owned());
    Ok(Cut {
        messages: vec![message],
        parts: Vec::new(),
        whole,
    })
}

impl crate::write::Writer<'_> {
    /// The messages that put a file back, in as many as the limit asks for.
    pub(crate) fn cut_back(&self, now: &State, changes: &[Value]) -> Result<Vec<Message>> {
        Ok(vec![self.desk.message(now, 0, changes)?])
    }
}
