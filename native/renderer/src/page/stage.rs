// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One renderer with the layers of one page in it. It is used for a page after another: starting another renderer would read every font again.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Matrix, Shape, ordered};

use super::bytes::{Bytes, read_f32, read_id, word_numbers};
use super::order::in_tree_order;
use super::{batch, grid, path, text};
use crate::fonts::{Catalog, Face, Source, UnknownFont};
use crate::module::Code;
use crate::renderer::Renderer;

/// As many as the program in ClojureScript gives at once.
const AT_ONCE: usize = 500;
const MOVED_SIZE: usize = 40;
/// A map with no more than these is walked as it was written.
const SMALL_MAP: usize = 8;

pub struct Stage<'a> {
    renderer: Renderer,
    catalog: &'a Catalog,
    fonts: HashSet<Face>,
    /// The page as the renderer has it, and the place of each layer in it.
    page: Objects,
    places: HashMap<Uuid, usize>,
}

/// Whether the places and sizes of a layout are whole points, as when somebody moves a layer with the grid of points on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    No,
    WholePoints,
}

/// What a layer has to do in a layout.
#[derive(Clone, Copy, Debug)]
pub enum Ask {
    /// Its board lays out what is inside of it.
    LayOut,
    /// It takes this transform, and everything that depends on it follows.
    Transform(Matrix),
}

impl<'a> Stage<'a> {
    pub fn new(code: &Code, catalog: &'a Catalog) -> Result<Self> {
        let mut renderer = Renderer::start(code)?;
        renderer.call("init_headless", &[0.0, 0.0])?;
        Ok(Self {
            renderer,
            catalog,
            fonts: HashSet::new(),
            page: Objects::default(),
            places: HashMap::new(),
        })
    }

    /// Gives the renderer the fonts of some pages that it does not have yet; `read` brings the file of each one. A letter that its font does not have
    /// comes from the first one given that has it, so the answer for a page is always the same only when the fonts of all of them are given before.
    pub fn add_fonts(&mut self, pages: &[&Objects], mut read: impl FnMut(&Face, &Source) -> Result<Vec<u8>>) -> Result<()> {
        for face in self.catalog.faces(pages, in_tree_order) {
            if self.fonts.contains(&face) {
                continue;
            }
            let source = self.catalog.source(&face).ok_or_else(|| UnknownFont(face.font.clone()))?;
            self.renderer.give(&read(&face, source)?)?;
            let [a, b, c, d] = word_numbers(self.catalog.number(&face.font));
            let flags = [
                f64::from(face.weight),
                f64::from(face.italic),
                f64::from(face.emoji),
                f64::from(face.fallback),
            ];
            let [weight, italic, emoji, fallback] = flags;
            self.renderer.call("store_font", &[a, b, c, d, weight, italic, emoji, fallback])?;
            self.fonts.insert(face);
        }
        Ok(())
    }

    /// Whether a page has a text with a font that was not given yet.
    pub fn lacks_fonts(&self, page: &Objects) -> bool {
        self.catalog.faces(&[page], in_tree_order).iter().any(|face| !self.fonts.contains(face))
    }

    /// Puts a page in the place of the one that there is.
    pub fn load(&mut self, page: &Objects) -> Result<()> {
        let ids = in_tree_order(page);
        self.renderer.call("init_shapes_pool", &[ids.len() as f64])?;
        self.page = page.clone();
        self.places = ids.iter().enumerate().map(|(place, id)| (*id, place)).collect();
        self.put(page, &ids)
    }

    /// The same page with some layers changed: only those are given again. The layers and who is inside of whom have to be the same.
    pub fn update(&mut self, page: &Objects) -> Result<()> {
        let is_other = |id: &&Uuid| !matches!((self.page.get(**id), page.get(**id)), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        let mut ids: Vec<Uuid> = self.places.keys().filter(is_other).copied().collect();
        self.in_order(&mut ids, |id| *id);
        self.page = page.clone();
        self.put(page, &ids)
    }

    /// Gives some layers of a page, whole.
    pub(super) fn put(&mut self, page: &Objects, ids: &[Uuid]) -> Result<()> {
        let Self { renderer, catalog, .. } = self;
        for ids in ids.chunks(AT_ONCE) {
            let layers: Vec<&Shape> = ids.iter().filter_map(|id| page.get(*id).map(|layer| &**layer)).collect();
            renderer.give(&batch::write(&layers))?;
            renderer.call("set_shapes_batch", &[])?;
            for layer in layers {
                put_rest(renderer, catalog, page, layer).with_context(|| format!("the layer {}", layer.id()))?;
            }
        }
        Ok(())
    }

    /// The width and the height that a text takes up in its box. `None` when it is not a text.
    pub fn measure(&mut self, id: Uuid) -> Result<Option<[f64; 2]>> {
        self.renderer.call("use_shape", &word_numbers(id))?;
        let at = self.renderer.call("get_text_dimensions", &[])?;
        if at == 0.0 {
            return Ok(None);
        }
        let bytes = self.renderer.read(at, 8)?;
        let size = [read_f32(bytes, 0), read_f32(bytes, 4)];
        self.renderer.call("free_bytes", &[])?;
        Ok(Some(size))
    }

    /// Lays out the page again after some layers change, and says how every layer that moves does it, in the order of the page. The page that the renderer
    /// has stays as it was: that is for `update`.
    pub fn lay_out(&mut self, asked: &[(Uuid, Ask)], rounding: Rounding) -> Result<Vec<(Uuid, Matrix)>> {
        let mut asked: Vec<_> = asked.iter().filter(|(id, _)| self.places.contains_key(id)).copied().collect();
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        in_order_of_map(&mut asked);
        let mut entries = Bytes::default();
        for (id, ask) in asked {
            let (matrix, is_child) = match ask {
                Ask::LayOut => (Matrix::UNIT, 0),
                Ask::Transform(matrix) => (matrix, 1),
            };
            entries.id(id).matrix(&matrix).u32(is_child);
        }
        self.renderer.give(&entries.0)?;
        let at = self
            .renderer
            .call("propagate_modifiers", &[f64::from(rounding == Rounding::WholePoints)])?;
        let count = self.renderer.read_count(at)?;
        let bytes = &self.renderer.read(at, 4 + count * MOVED_SIZE)?[4..];
        let mut moved: Vec<_> = bytes.as_chunks::<MOVED_SIZE>().0.iter().map(|one| read_moved(one)).collect();
        self.renderer.call("free_bytes", &[])?;
        moved.retain(|(id, _)| self.places.contains_key(id));
        self.in_order(&mut moved, |(id, _)| *id);
        Ok(moved)
    }

    fn in_order<T>(&self, things: &mut [T], id: impl Fn(&T) -> Uuid) {
        things.sort_by_key(|thing| self.places.get(&id(thing)).copied());
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }
}

/// The last decimals of a layout depend on what it is asked first. Penpot asks in the order of a map of ClojureScript, and so it is done here.
fn in_order_of_map(asked: &mut Vec<(Uuid, Ask)>) {
    let sorted = ordered(asked.iter().copied(), asked.len() > SMALL_MAP, |(id, _)| Some(id.hash_code()));
    if let Some(sorted) = sorted {
        *asked = sorted;
    }
}

/// What goes layer by layer after the batch.
fn put_rest(renderer: &mut Renderer, catalog: &Catalog, page: &Objects, layer: &Shape) -> Result<()> {
    let is_text = layer.kind() == Some(kw::TEXT);
    let is_grid = layer.kind() == Some(kw::FRAME) && layer.get(kw::LAYOUT).as_keyword() == Some(kw::GRID);
    let lines = path::needed(page, layer);
    if !is_text && !is_grid && lines.is_none() {
        return Ok(());
    }
    renderer.call("use_shape", &word_numbers(layer.id()))?;
    if let Some(lines) = lines {
        path::give(renderer, &lines)?;
    }
    if is_grid {
        grid::give(renderer, layer)?;
    }
    if is_text {
        text::give(renderer, &layer.get(kw::CONTENT), catalog)?;
    }
    Ok(())
}

fn read_moved(bytes: &[u8]) -> (Uuid, Matrix) {
    let [a, b, c, d, e, f] = [16, 20, 24, 28, 32, 36].map(|at| read_f32(bytes, at));
    (read_id(bytes), Matrix { a, b, c, d, e, f })
}
