// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! In Penpot two timers say what a page does first when it is laid out again. Here it is found what they said in the run that was recorded.

use anyhow::Result;
use penpot_renderer::page::First;
use penpot_sync_engine::model::Objects;
use penpot_update::Open;

use crate::differences::{Differences, compare};

const ROUNDS: usize = 2;

/// Leaves in `open` the order that gives exactly `theirs`, or the usual one when none does. The page stays as it was.
pub fn find(open: &mut Open, theirs: &Objects) -> Result<()> {
    let page = open.page;
    let (objects, changed, texts) = (open.now().clone(), open.pages[page].changed, open.texts.clone());
    let guides = open.pages[page].guides.clone();
    let all = (0..1 << ROUNDS).map(|bits| {
        let of_round = |round| if bits >> round & 1 == 1 { First::Texts } else { First::Boards };
        (0..ROUNDS).map(of_round).collect::<Vec<_>>()
    });
    let mut found = None;
    for first in all {
        open.first.clone_from(&first);
        open.lay_out_again()?;
        let mut differences = Differences::default();
        compare(open.now(), theirs, &mut differences);
        open.pages[page].objects = objects.clone();
        open.pages[page].changed = changed;
        open.pages[page].guides = guides.clone();
        open.texts.clone_from(&texts);
        open.stage.load(&objects)?;
        if differences.is_none() {
            found = Some(first);
            break;
        }
    }
    open.first = found.unwrap_or_default();
    if open.first.contains(&First::Texts) {
        println!("   page {page}: in each round, first {:?}", open.first);
    }
    Ok(())
}
