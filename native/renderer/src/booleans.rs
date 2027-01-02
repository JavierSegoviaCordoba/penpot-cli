// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The lines of the booleans that have to be drawn again, from a renderer that is only for them: the page of Penpot asks its own one, and the ones of
//! the open pages are busy with their layouts.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use anyhow::Result;
use penpot_sync_engine::boolean::outline_with;
use penpot_sync_engine::cljs::kw;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::refused::Refused;
use penpot_sync_engine::value::{Shape, Value};

use crate::fonts::{Catalog, Source};
use crate::module::Code;
use crate::page::Stage;

/// For the booleans without texts, which are almost all of them.
static NO_FONTS: LazyLock<Catalog> = LazyLock::new(Catalog::default);

/// Brings the file of a font.
type Read = Box<dyn Fn(&Source) -> Result<Vec<u8>> + Send>;

/// Starts when the first boolean needs it, which is almost never, and works for a file after another.
struct Drawer {
    renderer: PathBuf,
    stage: Option<Stage<'static>>,
    catalog: Arc<Catalog>,
    read: Read,
}

impl Drawer {
    fn draw(&mut self, boolean: &Shape, page: &Objects) -> Result<Value> {
        if has_texts(boolean, page) {
            return self.draw_with_letters(boolean, page);
        }
        // One that fails halfway is not used again.
        let mut stage = match self.stage.take() {
            Some(stage) => stage,
            None => Stage::new(&self.code()?, &NO_FONTS)?,
        };
        let lines = stage.boolean(page, boolean)?;
        self.stage = Some(stage);
        Ok(lines)
    }

    /// The lines of the letters come from the files of their fonts, and from the ones of the page for what those do not have.
    fn draw_with_letters(&self, boolean: &Shape, page: &Objects) -> Result<Value> {
        let mut stage = Stage::new(&self.code()?, &self.catalog)?;
        stage.add_fonts(&[page], |_, source| (self.read)(source))?;
        stage.boolean(page, boolean)
    }

    fn code(&self) -> Result<Code> {
        Code::open(&self.renderer, &self.renderer.join("compiled"))
    }
}

fn has_texts(boolean: &Shape, page: &Objects) -> bool {
    let mut inside = boolean.children().iter().flat_map(|child| tree::with_children_ids(page, *child));
    inside.any(|id| page.get(id).is_some_and(|layer| layer.kind() == Some(kw::TEXT)))
}

/// From now on the engine draws booleans with the renderer of that folder, and with these fonts. `read` brings the file of one.
pub fn draw_with(renderer: &Path, catalog: Arc<Catalog>, read: impl Fn(&Source) -> Result<Vec<u8>> + Send + 'static) {
    let drawer = Mutex::new(Drawer {
        renderer: renderer.to_owned(),
        stage: None,
        catalog,
        read: Box::new(read),
    });
    outline_with(move |boolean, page| {
        let mut drawer = drawer.lock().unwrap_or_else(PoisonError::into_inner);
        drawer.draw(boolean, page).map_err(|error| Refused::new(format!("{error:#}")))
    });
}
