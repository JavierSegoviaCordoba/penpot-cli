// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `lay-out-page!` of `penpot-cli.laying-out`: a page is measured and laid out until its texts stay as they are. What changes the layers is of who calls.

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::geom::Modifiers;
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Matrix, Shape};

use super::clean::{clean_layer, is_hair_under};
use super::order::in_tree_order;
use super::stage::{Ask, Rounding, Stage};

const MOST_TIMES: usize = 4;
/// A text whose width changes more than this is measured again.
const OTHER_WIDTH: f64 = 0.1;

/// A page whose layers change as Penpot changes them. Nothing of it marks a layer as touched.
pub trait Page {
    fn objects(&self) -> &Objects;

    /// `apply-wasm-modifiers` from the answer of the renderer on. `asked` are the layers that had something to do, also the ones that do not move.
    fn transform(&mut self, asked: &[Uuid], moved: &[(Uuid, Matrix)]) -> Result<()>;

    /// What comes after it when some layer does more than move: the grids among these layers put theirs in their cells.
    fn settle_grids(&mut self, ids: &[Uuid]) -> Result<()>;

    /// Layers with their numbers cleaned.
    fn replace(&mut self, layers: Vec<Shape>) -> Result<()>;
}

/// What a page does first in a round. Penpot is asked for both at once and each one waits for a timer of its own: the boards for the next tenth of a
/// second, whenever that is, and the texts for 40 ms of silence. So either can come first there, and the last decimals of a place depend on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum First {
    #[default]
    Boards,
    Texts,
}

/// The page has to be in `stage`, as it is. `first`: of each round; after the last one, the default.
pub fn lay_out_page(stage: &mut Stage, page: &mut impl Page, first: &[First]) -> Result<()> {
    for time in 1..=MOST_TIMES {
        let ids = in_tree_order(page.objects());
        let texts = texts(page.objects(), &ids);
        let widths: Vec<(Uuid, f64)> = growing_down(page.objects(), &texts).collect();
        clean_hairs(stage, page, &widths)?;
        let boards: Vec<Uuid> = ids.into_iter().filter(|id| has_layout(page.objects(), *id)).collect();
        match first.get(time - 1).copied().unwrap_or_default() {
            First::Boards => {
                lay_out_boards(stage, page, &boards)?;
                resize_texts(stage, page, &texts)?;
            }
            First::Texts => {
                resize_texts(stage, page, &texts)?;
                lay_out_boards(stage, page, &boards)?;
            }
        }

        let objects = page.objects();
        let other = |(id, before): &(Uuid, f64)| (before - width(objects, *id)).abs() > OTHER_WIDTH;
        let new_hairs = time == 1 && growing_down(objects, &texts).any(|(_, width)| is_hair_under(width));
        if !new_hairs && !widths.iter().any(other) {
            break;
        }
    }
    Ok(())
}

/// `resize-wasm-text-all`: these texts get the size that they need, and what depends on them follows.
pub fn resize_texts(stage: &mut Stage, page: &mut impl Page, texts: &[Uuid]) -> Result<()> {
    let sizes = measure(stage, page, texts)?;
    let other_size = sizes.iter().any(|(_, ask)| matches!(ask, Ask::Transform(_)));
    apply(stage, page, &sizes, other_size)
}

/// `:layout/update` in the page that is open. The root lays out nothing, so Penpot drops it (`without-root-board`): the renderer would lay out the whole page.
pub fn lay_out_boards(stage: &mut Stage, page: &mut impl Page, boards: &[Uuid]) -> Result<()> {
    let known = boards.iter().filter(|id| **id != Uuid::ZERO && page.objects().contains(**id));
    let boards: Vec<_> = known.map(|id| (*id, Ask::LayOut)).collect();
    apply(stage, page, &boards, true)
}

/// `settles`: not `translation?`
fn apply(stage: &mut Stage, page: &mut impl Page, asked: &[(Uuid, Ask)], settles: bool) -> Result<()> {
    if asked.is_empty() {
        return Ok(());
    }
    let moved = stage.lay_out(asked, Rounding::WholePoints)?;
    let asked: Vec<Uuid> = asked.iter().map(|(id, _)| *id).collect();
    page.transform(&asked, &moved)?;
    if settles {
        let ids: Vec<Uuid> = asked.into_iter().chain(moved.iter().map(|(id, _)| *id)).collect();
        page.settle_grids(&ids)?;
    }
    stage.update(page.objects())
}

/// The texts whose box follows what they say.
fn texts(objects: &Objects, ids: &[Uuid]) -> Vec<Uuid> {
    ids.iter()
        .copied()
        .filter(|id| objects.get(*id).is_some_and(|layer| grows(layer)))
        .collect()
}

fn grows(layer: &Shape) -> bool {
    layer.kind() == Some(kw::TEXT) && layer.get(kw::GROW_TYPE).as_keyword() != Some(Keyword::new("fixed"))
}

/// The ones with the width that somebody gave them, and that width.
fn growing_down<'a>(objects: &'a Objects, texts: &'a [Uuid]) -> impl Iterator<Item = (Uuid, f64)> + 'a {
    let down = |id: &Uuid| {
        objects
            .get(*id)
            .is_some_and(|layer| layer.get(kw::GROW_TYPE).as_keyword() == Some(kw::AUTO_HEIGHT))
    };
    texts.iter().copied().filter(down).map(|id| (id, width(objects, id)))
}

fn width(objects: &Objects, id: Uuid) -> f64 {
    objects.get(id).and_then(|layer| layer.selrect()).map_or(0.0, |rect| rect.width)
}

fn has_layout(objects: &Objects, id: Uuid) -> bool {
    let layout = |layer: &Shape| layer.kind() == Some(kw::FRAME) && matches!(layer.get(kw::LAYOUT).as_keyword(), Some(kw::FLEX | kw::GRID));
    objects.get(id).is_some_and(|layer| layout(layer))
}

/// The texts a hair under a whole width, and everything that they are in.
fn clean_hairs(stage: &mut Stage, page: &mut impl Page, widths: &[(Uuid, f64)]) -> Result<()> {
    let objects = page.objects();
    let mut ids = Vec::new();
    for (id, _) in widths.iter().filter(|(_, width)| is_hair_under(*width)) {
        ids.push(*id);
        ids.extend(tree::parent_ids(objects, *id));
    }
    let mut seen = std::collections::HashSet::from([Uuid::ZERO]);
    ids.retain(|id| seen.insert(*id));
    let layers: Vec<Shape> = ids.into_iter().filter_map(|id| clean_layer(objects.get(id)?)).collect();
    if layers.is_empty() {
        return Ok(());
    }
    page.replace(layers)?;
    stage.update(page.objects())
}

/// `resize-wasm-text-modifiers`: the size that each text needs. A side that a layout fills stays.
fn measure(stage: &mut Stage, page: &impl Page, texts: &[Uuid]) -> Result<Vec<(Uuid, Ask)>> {
    let objects = page.objects();
    let mut asked = Vec::with_capacity(texts.len());
    for layer in texts.iter().filter_map(|id| objects.get(*id)).filter(|layer| grows(layer)) {
        let Some([mut width, mut height]) = stage.measure(layer.id())? else {
            continue;
        };
        let Some(now) = layer.selrect() else { continue };
        let in_layout = layer.parent_id().is_some_and(|parent| has_layout(objects, parent));
        let fills = |key| in_layout && layer.get(key).as_keyword() == Some(kw::FILL);
        if layer.get(kw::GROW_TYPE).as_keyword() == Some(kw::AUTO_HEIGHT) || fills(kw::LAYOUT_ITEM_H_SIZING) {
            width = now.width;
        }
        if fills(kw::LAYOUT_ITEM_V_SIZING) {
            height = now.height;
        }
        asked.push((layer.id(), resize(layer, width, height)?));
    }
    Ok(asked)
}

/// From its first corner, and as it is turned. One that has that size already is only laid out.
fn resize(layer: &Shape, width: f64, height: f64) -> Result<Ask> {
    let modifiers = Modifiers::change_size(layer, Some(width), Some(height))?;
    Ok(if modifiers.is_empty() {
        Ask::LayOut
    } else {
        Ask::Transform(modifiers.matrix())
    })
}
