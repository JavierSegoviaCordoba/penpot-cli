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
use rustc_hash::FxHashSet;

use crate::carrying::Keep;
use crate::clock::Clock;
use crate::faults::Verify;
use crate::open::Open;
use crate::stopped::Stopped;
use crate::sync::Synced;

/// What has just ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Opened,
    Synced,
    LaidOut,
    Swapped,
    Followed,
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

/// What is asked of an update.
pub struct Ask<'a> {
    /// The ones that are taken, in order; without any, the file only gets the values of its tokens.
    pub libraries: &'a [Uuid],
    pub fonts: &'a Fonts,
    /// The layers of the copies that are not as their components follow them again, by these rules.
    pub follow: Option<&'a Verify>,
    /// What a person had put in a layer that its component makes again.
    pub keep: &'a [Keep],
}

/// The layers that do not follow can be others when these have followed.
const MOST_ROUNDS: usize = 3;

/// What was changed on purpose, apart from the libraries and the tokens: the `:asked` of the program.
#[derive(Default)]
pub struct Asked {
    /// Layers of before whose content is now in another one.
    pub carried: FxHashSet<Uuid>,
    /// Layers that follow their components again.
    pub followed: FxHashSet<Uuid>,
}

pub fn update(open: &mut Open, ask: &Ask, clock: &mut Clock, watch: &mut impl Watch) -> Result<Asked> {
    let mut on_purpose = Asked::default();
    clock.time("opening pages", || open.show())?;
    open.take_opened();
    let opened = open.files.clone();
    let before = Design::new(&opened, open.id)?;
    watch.after(Step::Opened, open)?;

    for (place, library) in ask.libraries.iter().enumerate() {
        if place > 0 {
            // It finds the file as the one before leaves it.
            open.take_opened();
        }
        take(open, *library, clock, watch)?;
    }
    if !ask.libraries.is_empty() {
        clock.time("swapped pieces in their place", || {
            open.put_swapped_in_place(&before)?;
            open.follow_own(Synced::default())
        })?;
        watch.after(Step::Swapped, open)?;
    }
    if let Some(rules) = ask.follow {
        on_purpose.followed = clock.time("layers that follow", || open.follow(rules))?;
        open.follow_own(Synced::default())?;
        watch.after(Step::Followed, open)?;
    }
    let asked = clock.time("tokens", || open.write_tokens(ask.fonts))?;
    watch.after(Step::Tokens, open)?;
    clock.time("layout after the tokens", || {
        open.follow_own(Synced::default())?;
        open.lay_out_tokens(&asked)?;
        open.follow_own(Synced::default())?;
        open.write_positions()
    })?;
    watch.after(Step::TokensLaidOut, open)?;

    on_purpose.carried = clock.time("what is kept", || open.carry(&before, ask.keep))?.into_iter().collect();
    open.follow_own(Synced::default())?;
    clock.time("alignments", || keep_alignments(open, &before))?;
    lay_out_changed(open, clock, watch)?;
    if let Some(rules) = ask.follow {
        on_purpose.followed.extend(follow_again(open, rules, clock, watch)?);
    }
    clock.time("own places", || open.keep_own_places(&before))?;
    open.follow_own(Synced::default())?;
    clock.time("lines of new drawings", || thin_lines(open, &before))?;
    open.follow_own(Synced::default())?;
    open.write_positions()?;
    clock.time("opening the pages once more", || open.visit())?;
    watch.after(Step::End, open)?;
    Ok(on_purpose)
}

fn lay_out_changed(open: &mut Open, clock: &mut Clock, watch: &mut impl Watch) -> Result<()> {
    for page in 0..open.pages.len() {
        if !open.pages[page].changed {
            continue;
        }
        clock.time("opening pages", || open.go_to(page))?;
        watch.after(Step::PageOpened(page), open)?;
        clock.time("laying out the pages again", || open.lay_out_again())?;
        watch.after(Step::PageLaidOut(page), open)?;
        clock.time("drawings in their frame", || open.frame_drawings())?;
        open.follow_own(Synced::default())?;
        watch.after(Step::Drawings(page), open)?;
    }
    Ok(())
}

/// A piece that was just put in its place has the size of its component on its own, and only now it is seen.
fn follow_again(open: &mut Open, rules: &Verify, clock: &mut Clock, watch: &mut impl Watch) -> Result<FxHashSet<Uuid>> {
    let (mut left, mut known) = (MOST_ROUNDS, FxHashSet::default());
    while left > 0 {
        let now = clock.time("layers that follow", || open.follow(rules))?;
        if now.is_empty() {
            break;
        }
        lay_out_changed(open, clock, watch)?;
        left = if now == known { 0 } else { left - 1 };
        known.extend(now);
    }
    Ok(known)
}

/// The sync of a library, with what it moves.
fn take(open: &mut Open, library: Uuid, clock: &mut Clock, watch: &mut impl Watch) -> Result<()> {
    let changes = clock.time("sync: what has to change", || open.changes_of(library))?;
    let changes = watch.changes(changes)?;
    let synced = clock.time("sync: changing the file", || open.take(&changes))?;
    watch.after(Step::Synced, open)?;
    clock.time("sync: layout", || {
        open.follow_own(synced)?;
        open.write_positions()
    })?;
    watch.after(Step::LaidOut, open)
}

/// A text of a copy whose alignment a person chose, and that the sync took away.
fn keep_alignments(open: &Open, before: &Design) -> Result<()> {
    let all = Alignments::of(before);
    for page in &open.pages {
        let lost = before.page(open.id, page.id).map(|old| all.lost(old, &page.objects)).unwrap_or_default();
        if let Some((text, _)) = lost.first() {
            return Err(Stopped::unsupported(format!(
                "{} texts, as {text}, lose the alignment that a person gave them, and to give it back is not done yet",
                lost.len()
            )));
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
