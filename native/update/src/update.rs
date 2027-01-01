// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Everything that an update does, in its order: `run-update!` of `penpot-cli.updating`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::aligned::Alignments;
use penpot_checks::keep::lines::lines;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::Change;
use penpot_tokens::fonts::Fonts;

use crate::clock::Clock;
use crate::open::Open;
use crate::stopped::Stopped;

/// What has just ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Opened,
    Synced,
    LaidOut,
    Swapped,
    Tokens,
    TokensLaidOut,
    /// A page of the file, by its place.
    PageOpened(usize),
    PageLaidOut(usize),
    Drawings(usize),
    /// The own places, the lines, and every page opened once more.
    End,
}

/// Who looks at an update while it is done, to compare it with another one.
pub trait Watch {
    /// The changes of the sync, before they are taken.
    fn changes(&mut self, changes: Vec<Change>) -> Result<Vec<Change>> {
        Ok(changes)
    }

    fn after(&mut self, _step: Step, _open: &mut Open) -> Result<()> {
        Ok(())
    }
}

/// Nobody looks.
pub struct Alone;

impl Watch for Alone {}

/// `libraries`: the ones that are taken, in order; without any, the file only gets the values of its tokens.
pub fn update(open: &mut Open, libraries: &[Uuid], fonts: &Fonts, clock: &mut Clock, watch: &mut impl Watch) -> Result<()> {
    clock.time("opening pages", || open.show())?;
    open.take_opened();
    let opened = open.files.clone();
    let before = Design::new(&opened, open.id)?;
    watch.after(Step::Opened, open)?;

    for (place, library) in libraries.iter().enumerate() {
        if place > 0 {
            // It finds the file as the one before leaves it.
            open.take_opened();
        }
        take(open, *library, clock, watch)?;
    }
    if !libraries.is_empty() {
        clock.time("swapped pieces in their place", || open.put_swapped_in_place(&before))?;
        watch.after(Step::Swapped, open)?;
    }
    let asked = clock.time("tokens", || open.write_tokens(fonts))?;
    watch.after(Step::Tokens, open)?;
    clock.time("layout after the tokens", || {
        open.lay_out_tokens(&asked)?;
        open.write_positions()
    })?;
    watch.after(Step::TokensLaidOut, open)?;

    clock.time("alignments", || keep_alignments(open, &before))?;
    for page in 0..open.pages.len() {
        if !open.pages[page].changed {
            continue;
        }
        clock.time("opening pages", || open.go_to(page))?;
        watch.after(Step::PageOpened(page), open)?;
        clock.time("laying out the pages again", || open.lay_out_again())?;
        watch.after(Step::PageLaidOut(page), open)?;
        clock.time("drawings in their frame", || open.frame_drawings())?;
        watch.after(Step::Drawings(page), open)?;
    }
    clock.time("own places", || open.keep_own_places(&before))?;
    clock.time("lines of new drawings", || thin_lines(open, &before))?;
    open.write_positions()?;
    clock.time("opening the pages once more", || open.visit())?;
    watch.after(Step::End, open)
}

/// The sync of a library, with what it moves.
fn take(open: &mut Open, library: Uuid, clock: &mut Clock, watch: &mut impl Watch) -> Result<()> {
    let changes = clock.time("sync: what has to change", || open.changes_of(library))?;
    let changes = watch.changes(changes)?;
    let synced = clock.time("sync: changing the file", || open.take(&changes))?;
    watch.after(Step::Synced, open)?;
    clock.time("sync: layout", || {
        open.lay_out_synced(synced)?;
        open.write_positions()
    })?;
    watch.after(Step::LaidOut, open)
}

/// A text of a copy whose alignment a person chose, and that the sync took away.
fn keep_alignments(open: &Open, before: &Design) -> Result<()> {
    let all = Alignments::of(before);
    for page in &open.pages {
        let lost = before.page(open.id, page.id).map(|old| all.lost(old, &page.objects)).unwrap_or_default();
        if !lost.is_empty() {
            return Err(Stopped::unsupported(format!("{} texts lose the alignment that they had", lost.len())));
        }
    }
    Ok(())
}

/// The lines of the drawings that were not there before have the thickness of their component.
fn thin_lines(open: &mut Open, before: &Design) -> Result<()> {
    for page in 0..open.pages.len() {
        let leaf = &open.pages[page];
        let old = before.page(open.id, leaf.id);
        let thin = lines(&open.design()?, &leaf.objects, |id| old.is_none_or(|old| !old.contains(id)));
        if thin.is_empty() {
            continue;
        }
        open.go_to(page)?;
        let (stage, mut layers) = open.split(page);
        for line in thin {
            let layer = layers.objects.get(line.layer).map(|layer| line.mended(layer));
            layer.into_iter().for_each(|layer| layers.put(layer));
        }
        stage.update(layers.objects)?;
    }
    Ok(())
}
