// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Writes the values of the tokens in the layers that have them: `propagate-tokens` of
//! frontend/src/app/main/data/workspace/tokens/propagation.cljs (Penpot 2.20.0), with everything that it does wrong.

mod action;
mod active;
mod collect;
mod colour;
mod edit;
mod give;
mod guides;
mod layout;
mod limits;
mod page;
mod place;
mod radius;
mod shadow;
mod size;
mod stroke;
mod text;
mod turn;

use std::collections::HashSet;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::model::tree::with_children_ids;
use penpot_sync_engine::refused::Result;

pub use active::Active;
pub use give::Given;

use action::Action;
use collect::{Group, collect, walked};
use page::Page;

/// What was done in a page, for what Penpot does after it.
#[derive(Clone, Debug, Default)]
pub struct Written {
    /// The layers that are not as they were.
    pub changed: Vec<Uuid>,
    /// The layers that are asked to be laid out, also when they did not change.
    pub boards: Vec<Uuid>,
    /// The texts that are asked to be measured, also when they did not change.
    pub texts: Vec<Uuid>,
    /// The colour that the page itself gets. It is not in the layers, so who keeps the page writes it.
    pub background: Option<String>,
    /// The guides that go with their board, and their new place. They are in the page too, and only the page that is open has them.
    pub guides: Vec<(Uuid, f64)>,
}

/// Leaves the layers of a page with the values of their tokens, and their groups measured. It lays out only what Penpot does here: what
/// follows a width or a height.
///
/// `current` are the layers of the page that is open in Penpot, which is where it looks for the parent of a layer with a margin, also when it
/// is in another page. When something is refused, `objects` can have a part of the work.
pub fn write(active: &Active, page: Uuid, current: &Objects, objects: &mut Objects) -> Result<Written> {
    let (background, guides) = (active.background_of(page), active.guides_of(page));
    let groups = collect(active, objects, walked(objects))?;
    let mut page = Page::new(current, objects);
    page.follow_guides(guides);
    let written = run_all(page, active, groups)?;
    Ok(Written { background, ..written })
}

/// The same with a scope: only in some layers and in what they have inside, and nothing of the page itself. It does not look at the guides, so
/// it is only for layers that are new: the ones of a board that was there before would stay behind.
pub fn write_in(active: &Active, roots: &[Uuid], current: &Objects, objects: &mut Objects) -> Result<Written> {
    let mut layers: Vec<Uuid> = Vec::new();
    let mut seen = HashSet::new();
    for root in roots {
        layers.extend(with_children_ids(objects, *root).into_iter().filter(|id| seen.insert(*id)));
    }
    let groups = collect(active, objects, layers)?;
    run_all(Page::new(current, objects), active, groups)
}

fn run_all(mut page: Page, active: &Active, groups: Vec<Group>) -> Result<Written> {
    // A whole text style is written before everything else, whatever its place.
    let (styles, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|group| group.action == Action::Typography);
    for group in styles.iter().chain(&rest) {
        for (value, ids) in &group.values {
            run(&mut page, active, group, *value, ids)?;
        }
    }
    Ok(page.finish())
}

fn run(page: &mut Page, active: &Active, group: &Group, value: usize, ids: &[Uuid]) -> Result<()> {
    let attributes = &group.attributes;
    let value = active.value(value);
    let number = value.as_number();
    match group.action {
        Action::Radius => radius::write(page, number, ids, attributes),
        Action::Colour => {
            let color = value.as_text().and_then(crate::color::Color::read_valid);
            let Some(color) = color else { return Ok(()) };
            if attributes.has(Keyword::new("fill")) {
                colour::fill(page, color, ids)?;
            }
            if attributes.has(Keyword::new("stroke-color")) {
                stroke::color(page, color, ids)?;
            }
            Ok(())
        }
        Action::StrokeWidth => stroke::width(page, number, ids, attributes),
        Action::Dimensions => dimensions(page, number, ids, attributes),
        Action::Opacity => {
            // Nil, from a token with an error, is between 0 and 1 in JavaScript.
            if number.unwrap_or(0.0) >= 0.0 && number.unwrap_or(0.0) <= 1.0 {
                page.edit(ids, |shape| Ok(edit::put(shape, kw::OPACITY, value.clone())))?;
            }
            Ok(())
        }
        Action::Shadow => shadow::write(page, value, ids),
        Action::Typography => text::typography(page, active, value, ids),
        Action::Text(attribute) => text::one(page, active, attribute, value, ids),
        Action::Padding => layout::padding(page, number, ids, attributes),
        Action::Margin => layout::margin(page, number, ids, attributes),
        Action::Gap => layout::gap(page, number, ids, attributes),
        Action::Limits => limits::write(page, number, ids, attributes),
        Action::Place => place::write(page, number, ids, attributes),
        Action::Turn => turn::write(page, number, ids),
    }
}

/// `apply-dimensions-token`: each kind of attribute on its own.
fn dimensions(page: &mut Page, number: Option<f64>, ids: &[Uuid], attributes: &crate::order::Attributes) -> Result<()> {
    size::write(page, number, ids, attributes)?;
    let some = |kind: Action| attributes.split(&kind.attributes()).0;
    for (kind, write) in [
        (Action::Place, place::write as Writer),
        (Action::Padding, layout::padding),
        (Action::Margin, layout::margin),
        (Action::Gap, layout::gap),
        (Action::Radius, radius::write),
        (Action::StrokeWidth, stroke::width),
        (Action::Limits, limits::write),
    ] {
        let some = some(kind);
        if !some.is_empty() {
            write(page, number, ids, &some)?;
        }
    }
    Ok(())
}

type Writer = fn(&mut Page, Option<f64>, &[Uuid], &crate::order::Attributes) -> Result<()>;
