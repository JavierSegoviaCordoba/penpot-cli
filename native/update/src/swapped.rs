// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pieces that somebody swapped, and that the sync took out of their place, have again what the layer of that place says.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::out_of_place::{OutOfPlace, out_of_place};
use penpot_renderer::page::{Stage, lay_out_boards};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::geom::Modifiers;
use penpot_sync_engine::value::{Shape, ordered};

use crate::frames::modify;
use crate::layers::Layers;
use crate::open::Open;
use crate::stopped::Stopped;

/// A map with no more than these is walked as it was written.
const SMALL_MAP: usize = 8;
/// No layer gets a side shorter than this.
const LEAST: f64 = 0.01;

/// In the order of a map of ClojureScript by the id of the layer, and then page by page. The last page is the one that stays open.
fn by_page(wanted: Vec<OutOfPlace>) -> Vec<(Uuid, Vec<OutOfPlace>)> {
    let hashed = wanted.len() > SMALL_MAP;
    let sorted = ordered(wanted.iter().cloned(), hashed, |piece| Some(piece.layer.hash_code())).unwrap_or(wanted);
    let mut pages: Vec<(Uuid, Vec<OutOfPlace>)> = Vec::new();
    for piece in sorted {
        match pages.iter_mut().find(|(page, _)| *page == piece.page) {
            Some((_, pieces)) => pieces.push(piece),
            None => pages.push((piece.page, vec![piece])),
        }
    }
    pages
}

impl Open<'_> {
    /// `before`: the file before the sync.
    pub fn put_swapped_in_place(&mut self, before: &Design) -> Result<()> {
        for (id, pieces) in by_page(out_of_place(before, &self.design()?)) {
            let page = self.pages.iter().position(|page| page.id == id);
            self.go_to(page.expect("a page of the file"))?;
            let (stage, mut layers) = self.split(self.page);
            let mut shown = Vec::new();
            for piece in &pieces {
                let Some(layer) = layers.objects.get(piece.layer) else {
                    continue;
                };
                let mended = piece.mended(layer);
                if mended.get(kw::HIDDEN) != layer.get(kw::HIDDEN) {
                    shown.push(piece.layer);
                }
                layers.put(mended);
            }
            stage.update(layers.objects)?;
            // `get-layout-reflow-ids`: a layer that is hidden or shown leaves another room to the others.
            lay_out_boards(stage, &mut layers, &shown)?;
            pieces.iter().try_for_each(|piece| resize(stage, &mut layers, piece))?;
            self.write_positions()?;
        }
        Ok(())
    }
}

/// `update-dimensions`, a side after the other.
pub fn resize(stage: &mut Stage, layers: &mut Layers, piece: &OutOfPlace) -> Result<()> {
    for (side, length) in piece.size.iter() {
        let (Some(layer), Some(length)) = (layers.objects.get(piece.layer), length.as_number()) else {
            continue;
        };
        if layer.kind() == Some(kw::TEXT) {
            return Err(Stopped::unsupported(format!(
                "the swapped piece {} is a text and gets another size",
                piece.layer
            )));
        }
        let (width, height) = sides(layer, side.as_keyword() == Some(kw::WIDTH), length.max(LEAST));
        let modifiers = Modifiers::change_size(layer, width, height)?;
        modify(stage, layers, &[(piece.layer, modifiers)])?;
    }
    Ok(())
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
