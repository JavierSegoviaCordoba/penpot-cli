// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Layers that get what they should have, page by page: the `update-shapes` and `update-dimensions` that several steps of the program ask for. They say `:ignore-touched`,
//! so a layer keeps the token of what changes, that Penpot takes away when it is a person who changes it.

use std::sync::Arc;

use anyhow::Result;
use penpot_renderer::page::{Stage, lay_out_boards, resize_texts};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::geom::Modifiers;
use penpot_sync_engine::value::{Map, Shape, ordered};

use crate::frames::modify;
use crate::layers::Layers;
use crate::open::Open;

/// A map with no more than these is walked as it was written.
const SMALL_MAP: usize = 8;
/// No layer gets a side shorter than this.
const LEAST: f64 = 0.01;
/// `mth/close?`
const CLOSE: f64 = 0.001;

/// A layer of a page and what it should have.
pub trait Mend {
    fn page(&self) -> Uuid;
    fn layer(&self) -> Uuid;
    /// {side length}. What is inside goes with it.
    fn size(&self) -> &Map;
    /// The layer as it should be, but its size.
    fn mended(&self, layer: &Shape) -> Result<Shape>;
}

fn in_order<T: Clone>(all: Vec<T>, id: impl Fn(&T) -> Uuid) -> Vec<T> {
    let hashed = all.len() > SMALL_MAP;
    ordered(all.iter().cloned(), hashed, |one| Some(id(one).hash_code())).unwrap_or(all)
}

/// In the order of a map of ClojureScript by the id of the layer, and then page by page. The last page is the one that stays open.
fn by_page<T: Mend>(wanted: Vec<T>) -> Vec<(Uuid, Vec<Arc<T>>)> {
    let wanted = wanted.into_iter().map(Arc::new).collect();
    let mut pages: Vec<(Uuid, Vec<Arc<T>>)> = Vec::new();
    for piece in in_order(wanted, |piece| piece.layer()) {
        match pages.iter_mut().find(|(page, _)| *page == piece.page()) {
            Some((_, pieces)) => pieces.push(piece),
            None => pages.push((piece.page(), vec![piece])),
        }
    }
    in_order(pages, |(page, _)| *page)
}

impl Open<'_> {
    pub fn mend<T: Mend>(&mut self, wanted: Vec<T>) -> Result<()> {
        for (id, pieces) in by_page(wanted) {
            let page = self.pages.iter().position(|page| page.id == id);
            self.go_to(page.expect("a page of the file"))?;
            let (stage, mut layers) = self.split(self.page);
            let (mut shown, mut texts) = (Vec::new(), Vec::new());
            for piece in &pieces {
                let Some(layer) = layers.objects.get(piece.layer()) else {
                    continue;
                };
                let mended = piece.mended(layer)?;
                if mended.get(kw::HIDDEN) != layer.get(kw::HIDDEN) {
                    shown.push(piece.layer());
                }
                if mended.get(kw::GROW_TYPE) != layer.get(kw::GROW_TYPE) {
                    texts.push(piece.layer());
                }
                layers.put(mended);
            }
            stage.update(layers.objects)?;
            // `get-layout-reflow-ids`: a layer that is hidden or shown leaves another room to the others.
            lay_out_boards(stage, &mut layers, &shown)?;
            // `get-text-reflow-ids`: the page measures again a text that grows in another way.
            resize_texts(stage, &mut layers, &texts)?;
            pieces.iter().try_for_each(|piece| resize(stage, &mut layers, &**piece))?;
            self.write_positions()?;
        }
        Ok(())
    }
}

/// `update-dimensions`, a side after the other.
fn resize(stage: &mut Stage, layers: &mut Layers, piece: &impl Mend) -> Result<()> {
    for (side, length) in piece.size().iter() {
        let (Some(layer), Some(length)) = (layers.objects.get(piece.layer()), length.as_number()) else {
            continue;
        };
        let is_width = side.as_keyword() == Some(kw::WIDTH);
        if let Some(grows) = grow_type(layer, is_width, length) {
            let mut text = layer.as_ref().clone();
            text.set(kw::GROW_TYPE, grows);
            layers.put(text);
            stage.update(layers.objects)?;
        }
        let Some(layer) = layers.objects.get(piece.layer()) else {
            continue;
        };
        let (width, height) = sides(layer, is_width, length.max(LEAST));
        let modifiers = Modifiers::change_size(layer, width, height)?;
        modify(stage, layers, &[(piece.layer(), modifiers)])?;
    }
    Ok(())
}

/// `next-grow-type`: a text that gets a side by hand does not take it from its words any more.
fn grow_type(layer: &Shape, is_width: bool, length: f64) -> Option<Keyword> {
    let (auto_width, auto_height) = (Keyword::new("auto-width"), kw::AUTO_HEIGHT);
    let now = layer.get(kw::GROW_TYPE).as_keyword()?;
    let side = if is_width { kw::WIDTH } else { kw::HEIGHT };
    let scale = length / layer.get(kw::SELRECT).get(side).as_number()?;
    if layer.kind() != Some(kw::TEXT) || (scale - 1.0).abs() <= CLOSE {
        return None;
    }
    match is_width {
        false if [auto_width, auto_height].contains(&now) => Some(Keyword::new("fixed")),
        true if now == auto_width => Some(auto_height),
        _ => None,
    }
}

/// `change-dimensions-modifiers`: the other side goes with this one when the layer keeps its proportion.
fn sides(layer: &Shape, is_width: bool, length: f64) -> (Option<f64>, Option<f64>) {
    let proportion = layer.get(kw::PROPORTION).as_number();
    let proportion = proportion.filter(|_| layer.get(kw::PROPORTION_LOCK).truthy());
    if is_width {
        (Some(length), proportion.map(|proportion| length / proportion))
    } else {
        (proportion.map(|proportion| length * proportion), Some(length))
    }
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::value::Value;

    use super::*;

    #[test]
    fn a_locked_proportion_takes_the_other_side_with_it() {
        let layer = |locked: bool| -> Shape {
            let attributes = [(kw::PROPORTION, Value::from(2.0)), (kw::PROPORTION_LOCK, locked.into())];
            attributes.into_iter().collect()
        };
        assert_eq!(sides(&layer(true), true, 10.0), (Some(10.0), Some(5.0)));
        assert_eq!(sides(&layer(true), false, 10.0), (Some(20.0), Some(10.0)));
        assert_eq!(sides(&layer(false), false, 10.0), (None, Some(10.0)));
    }
}
