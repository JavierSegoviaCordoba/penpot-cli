// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The messages of a file: one, or as many as the limit asks for.

use anyhow::Result;
use chrono::Utc;
use penpot_sync_engine::value::Value;

use crate::delta::part::{Part, part_of};
use crate::message::{Desk, Message};
use crate::parts::{split, why_not};
use crate::state::State;
use crate::write::Writer;

pub struct Cut {
    pub messages: Vec<Message>,
    /// The layers of each one, when there are several.
    pub parts: Vec<Part>,
    /// Why it goes whole.
    pub whole: Option<String>,
}

/// What a message has besides its changes is a little.
fn room(desk: &Desk) -> u64 {
    desk.most / 100 * 95
}

fn messages(desk: &Desk, file: &State, parts: &[Vec<Value>]) -> Result<Vec<Message>> {
    parts.iter().enumerate().map(|(at, part)| desk.message(file, at as u64, part)).collect()
}

/// `is_whole`: a proof asks that it is not cut.
pub fn cut(before: &State, after: &State, changes: &[Value], desk: &Desk, is_whole: bool) -> Result<Cut> {
    let message = desk.message(before, 0, changes)?;
    let whole = |message, whole| Cut {
        messages: vec![message],
        parts: Vec::new(),
        whole,
    };
    if message.bytes <= desk.most {
        return Ok(whole(message, None));
    }
    let parts = split(before, after, changes, room(desk))?;
    let why = if is_whole {
        Some("asked by a proof".into())
    } else if parts.len() == 1 {
        Some("it is one change".into())
    } else {
        why_not(before, after, &parts, Utc::now().timestamp_millis())?
    };
    if why.is_some() {
        return Ok(whole(message, why));
    }
    message.drop();
    Ok(Cut {
        messages: messages(desk, before, &parts)?,
        parts: parts.iter().map(|part| part_of(part)).collect(),
        whole: None,
    })
}

impl Writer<'_> {
    /// The messages that put a file back, in as many as the limit asks for. Nobody looks at the middle: it is only on the way.
    pub(crate) fn cut_back(&self, now: &State, changes: &[Value]) -> Result<Vec<Message>> {
        let message = self.desk.message(now, 0, changes)?;
        if message.bytes <= self.desk.most {
            return Ok(vec![message]);
        }
        message.drop();
        let mut after = now.clone();
        after.apply(changes, Utc::now().timestamp_millis())?;
        messages(&self.desk, now, &split(now, &after, changes, room(&self.desk))?)
    }
}
