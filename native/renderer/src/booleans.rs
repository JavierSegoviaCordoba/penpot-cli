// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of the booleans that have to be drawn again, from a renderer that is only for them: the page of Penpot asks its own one, and the ones of
//! the open pages are busy with their layouts.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use anyhow::Result;
use penpot_sync_engine::boolean::outline_with;
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::Refused;
use penpot_sync_engine::value::{Shape, Value};

use crate::fonts::Catalog;
use crate::module::Code;
use crate::page::Stage;

/// A boolean with texts is refused, so there is no need of any font.
static NO_FONTS: LazyLock<Catalog> = LazyLock::new(Catalog::default);

/// Starts when the first boolean needs it, which is almost never, and works for a file after another.
struct Drawer {
    renderer: PathBuf,
    stage: Option<Stage<'static>>,
}

impl Drawer {
    fn draw(&mut self, boolean: &Shape, page: &Objects) -> Result<Value> {
        // One that fails halfway is not used again.
        let mut stage = match self.stage.take() {
            Some(stage) => stage,
            None => Stage::new(&Code::open(&self.renderer, &self.renderer.join("compiled"))?, &NO_FONTS)?,
        };
        let lines = stage.boolean(page, boolean)?;
        self.stage = Some(stage);
        Ok(lines)
    }
}

/// From now on the engine draws booleans with the renderer of that folder.
pub fn draw_with(renderer: &Path) {
    let drawer = Mutex::new(Drawer {
        renderer: renderer.to_owned(),
        stage: None,
    });
    outline_with(move |boolean, page| {
        let mut drawer = drawer.lock().unwrap_or_else(PoisonError::into_inner);
        drawer.draw(boolean, page).map_err(|error| Refused::new(format!("{error:#}")))
    });
}
