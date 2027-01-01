// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A hidden layer of a row or a column has no place of its own there: each update leaves it somewhere else, and nobody sees it.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Objects, tree};
use rustc_hash::FxHashSet;

use super::{PLACE_FAR, Pair, Pairs};

/// The ones that were hidden before and now are only somewhere else in the same row or column, with all that they have inside.
pub fn unseen(before: &Objects, after: &Objects, pairs: &Pairs) -> FxHashSet<Uuid> {
    let mut found = FxHashSet::default();
    for (id, pair) in pairs {
        let (old, new) = pair;
        let hidden = Keyword::new("hidden");
        let was_and_is = old.get(hidden).truthy() && new.get(hidden).truthy();
        if !was_and_is || old.parent_id() != new.parent_id() || !stays(before, after, new.parent_id()) {
            continue;
        }
        let Some(shift) = shift(pair) else { continue };
        let inside = tree::children_ids(after, *id);
        let now: FxHashSet<Uuid> = inside.iter().copied().collect();
        let was: FxHashSet<Uuid> = tree::children_ids(before, *id).into_iter().collect();
        let together = |id: &Uuid| match pairs.get(id) {
            Some(pair) => self::shift(pair).is_some_and(|other| near(other, shift)),
            None => near(shift, [0.0, 0.0]),
        };
        if now == was && inside.iter().all(together) {
            found.insert(*id);
            found.extend(inside.into_iter().filter(|id| pairs.contains_key(id)));
        }
    }
    found
}

fn near(one: [f64; 2], other: [f64; 2]) -> bool {
    one.iter().zip(other).all(|(one, other)| (one - other).abs() < PLACE_FAR)
}

/// How far a layer went, when it has the size that it had.
fn shift((old, new): &Pair) -> Option<[f64; 2]> {
    let (old, new) = (old.selrect()?, new.selrect()?);
    near([old.width, old.height], [new.width, new.height]).then_some([new.x - old.x, new.y - old.y])
}

/// The row or the column is where it was.
fn stays(before: &Objects, after: &Objects, parent: Option<Uuid>) -> bool {
    let sides = || {
        let parent = parent?;
        let (old, new) = (before.get(parent)?, after.get(parent)?);
        new.has(kw::LAYOUT).then_some(())?;
        Some((old.selrect()?, new.selrect()?))
    };
    sides().is_some_and(|(old, new)| {
        let mut pairs = old.numbers().into_iter().zip(new.numbers());
        pairs.all(|(old, new)| (old - new).abs() < PLACE_FAR)
    })
}
