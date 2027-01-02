// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the server has against what was sent, with no tolerance. What cannot be read is never taken for saved, whoever else saved.

use anyhow::{Result, bail};
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::Value;

use super::Writer;
use super::together::missing;
use crate::ahead::read_ahead;
use crate::expected::Odd;
use crate::ready::Ready;
use crate::state::{State, plain_layers};

/// How many of them are said.
const SAID: usize = 5;
/// The server opens the whole file for each page that it gives, so that they are asked together, a few at a time.
const PAGES_AHEAD: usize = 3;

fn few(odd: &[Odd]) -> String {
    let say = |odd: &Odd| format!("{} {}", odd.name, odd.what);
    odd.iter().take(SAID).map(say).collect::<Vec<_>>().join(", ")
}

impl Writer<'_> {
    /// The file as the server has it now.
    pub(super) fn file_now(&self, id: Uuid) -> Result<State> {
        let path = self.desk.workspace.fresh("there");
        let file = self.server.patient(|| self.server.file(id, &path))?;
        State::read(&file)
    }

    fn odd_pages(&self, file: &Ready, pages: &[Uuid]) -> Result<Vec<Odd>> {
        let layers = |page: &Uuid| {
            let params = || [("file-id", file.id.into()), ("page-id", (*page).into())];
            let there = self.server.patient(|| self.server.rpc("get-page", params()))?;
            let layers = match plain_layers(&there.get(penpot_sync_engine::cljs::kw::OBJECTS)) {
                Value::Map(layers) => Objects::new(layers)?,
                _ => bail!("the server gives a page without layers"),
            };
            Ok(layers)
        };
        let mut odd = Vec::new();
        read_ahead(pages, PAGES_AHEAD, layers, |page, layers| {
            odd.extend(file.expected.odd_in_page(*page, &layers));
            Ok(())
        })?;
        Ok(odd)
    }

    /// `has_others`: the file of the server is not ours alone, and cannot be compared whole. What is looked at then is whether it has all that was changed.
    pub(super) fn read_back(&self, file: &Ready, job: &str, n: usize, has_others: bool) -> Result<()> {
        let odd = if has_others {
            missing(&self.history.delta(job, n)?, &self.file_now(file.id)?)
        } else if let Some(pages) = &file.only_pages {
            self.odd_pages(file, pages)?
        } else {
            file.expected.odd_in(&self.file_now(file.id)?)
        };
        if !odd.is_empty() {
            bail!("{} layers are not on the server as they were sent ({})", odd.len(), few(&odd));
        }
        Ok(())
    }
}
