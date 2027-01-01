// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Every layer of a page, from the top, each one in its copy.

use std::sync::{Arc, LazyLock};

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::refused::{Refused, Result};
use penpot_sync_engine::value::{Shape, Value};

use super::against::{Sides, against};
use super::as_component::take;
use super::gap::with_gap;
use super::seen::Seen;
use super::{Copy, Fault, Own, Report, around, looks, numbers, own_content};
use crate::design::Main;
use crate::marks::{chosen, is_free, left_as_it_is};
use crate::plain::{HEIGHT, WIDTH, print, sizing, swap_slot};

/// A design is never this deep.
const MOST_LEVELS: usize = 1_000;
/// Around the main of a deleted component whose page is not there any more.
static NO_LAYERS: LazyLock<Objects> = LazyLock::new(Objects::default);

pub fn page(seen: &Seen, report: &mut Report) -> Result<()> {
    let mut walk = Walk { seen, report, level: 0 };
    let root = seen.objects.get(Uuid::ZERO).cloned();
    walk.all(root.iter().flat_map(|root| root.children()), None)
}

struct Walk<'w, 'a> {
    seen: &'w Seen<'a>,
    report: &'w mut Report,
    level: usize,
}

/// A layer of a copy, with what it follows.
struct Piece<'a> {
    shape: Arc<Shape>,
    copy: Uuid,
    root: bool,
    /// The one whose place it has, when it was swapped.
    place: Option<Main<'a>>,
    main: Option<Main<'a>>,
}

struct Said {
    attribute: Keyword,
    what: String,
    has: Value,
    want: Value,
    take: Value,
}

impl Said {
    fn plain(attribute: &str, what: String) -> Self {
        Self {
            attribute: Keyword::new(attribute),
            what,
            has: Value::Nil,
            want: Value::Nil,
            take: Value::Nil,
        }
    }
}

impl<'a> Walk<'_, 'a> {
    fn all<'i>(&mut self, ids: impl IntoIterator<Item = &'i Uuid>, copy: Option<Uuid>) -> Result<()> {
        self.level += 1;
        if self.level > MOST_LEVELS {
            return Err(Refused::new("a page has layers one inside of the other without an end"));
        }
        for id in ids {
            self.layer(*id, copy)?;
        }
        self.level -= 1;
        Ok(())
    }

    fn layer(&mut self, id: Uuid, copy: Option<Uuid>) -> Result<()> {
        self.report.layers += 1;
        let Some(shape) = self.seen.objects.get(id) else { return Ok(()) };
        self.values(shape)?;
        if shape.shape_ref().is_none() {
            return self.all(shape.children(), None);
        }
        let piece = self.piece(shape, copy);
        if piece.root {
            self.report.copies += 1;
        }
        let swapped = swap_slot(shape).is_some();
        let beside = if swapped { &piece.place } else { &piece.main };
        for kind in own_content::kinds(shape, beside.as_ref().map(|main| &*main.shape)) {
            self.report.count(kind);
        }
        let Some(main) = &piece.main else {
            self.say(&piece, Said::plain("lost", "its component has no such layer".into()));
            return Ok(());
        };
        if swapped && piece.place.is_none() {
            return self.all(shape.children(), Some(piece.copy));
        }
        // It wears what its place gives it: nothing of it is looked at, nor what is inside.
        if swapped && left_as_it_is(self.seen.look.design, shape, self.seen.look.rules) {
            return Ok(());
        }
        self.compare(&piece, main)?;
        self.children(&piece, main);
        self.all(shape.children(), Some(piece.copy))
    }

    /// The values that are not the ones of their tokens.
    fn values(&mut self, shape: &Shape) -> Result<()> {
        let tokens = self.seen.look.tokens;
        for (attribute, is) in numbers::odd(shape, tokens).into_iter().chain(looks::odd(shape, tokens)?) {
            self.report.faults.push(Fault {
                attribute,
                layer: shape.id(),
                page: self.seen.page.clone(),
                board: around::board(self.seen.objects, shape.id()),
                name: shape.get(kw::NAME),
                what: format!("{} is {is}", attribute.name()),
                own: None,
            });
        }
        Ok(())
    }

    fn piece(&self, shape: &Arc<Shape>, copy: Option<Uuid>) -> Piece<'a> {
        let (seen, design) = (self.seen, self.seen.look.design);
        let swapped = swap_slot(shape).is_some();
        let main = if swapped {
            let used = design.component_of(shape);
            used.and_then(|used| {
                Some(Main {
                    shape: design.root_of(used)?.clone(),
                    objects: design.page_of(used).unwrap_or(&NO_LAYERS),
                })
            })
        } else {
            seen.ref_of(shape.id()).map(|main| with_gap(seen, shape, main))
        };
        Piece {
            shape: shape.clone(),
            copy: copy.unwrap_or(shape.id()),
            root: copy.is_none(),
            place: if swapped { seen.room(shape) } else { None },
            main,
        }
    }

    fn compare(&mut self, piece: &Piece, main: &Main) -> Result<()> {
        let (shape, design) = (&piece.shape, self.seen.look.design);
        let swapped = piece.place.is_some();
        let given = piece.place.as_ref().map(|place| design.given_axes(&place.shape)).unwrap_or_default();
        let parent = shape.parent_id().and_then(|parent| self.seen.objects.get(parent));
        let sides = Sides {
            shape,
            main: &main.shape,
            place: &piece.place.as_ref().unwrap_or(main).shape,
            given: &given,
            root: piece.root,
            swapped,
            parent: parent.map(|parent| &**parent),
            main_parent: main.parent().map(|parent| &**parent),
        };
        let sized = !(piece.root || swapped || parent.is_some_and(|parent| parent.has(kw::LAYOUT)));
        for odd in against(&sides)? {
            let what = format!("{} is {}, its component says {}", odd.attribute.name(), print(&odd.has), print(&odd.want));
            let take = take(&odd, &sides, sized);
            self.say(
                piece,
                Said {
                    attribute: odd.attribute,
                    what,
                    has: odd.has,
                    want: odd.want,
                    take,
                },
            );
        }
        Ok(())
    }

    /// As many as its component has, and in the same order.
    fn children(&mut self, piece: &Piece, main: &Main) {
        let (kids, mains) = (piece.shape.children(), main.shape.children());
        if kids.len() != mains.len() {
            let what = format!("{} layers, its component has {}", kids.len(), mains.len());
            return self.say(piece, Said::plain("layers", what));
        }
        let follows = |id: &Uuid| Some(self.seen.near_main(self.seen.objects.get(*id)?)?.shape.id());
        let all: Option<Vec<_>> = kids.iter().map(follows).collect();
        if all.is_some_and(|all| all != mains) {
            self.say(piece, Said::plain("order", "its pieces are in another order".into()));
        }
    }

    /// A fault, unless it is something that the design or the job leaves free: then it is only counted.
    fn say(&mut self, piece: &Piece, said: Said) {
        let (shape, objects) = (&piece.shape, self.seen.objects);
        let path = around::path(objects, shape.id(), piece.copy);
        if self.is_left(piece, &said, &path) {
            return self.report.count(Keyword::new("declared"));
        }
        self.report.faults.push(Fault {
            attribute: said.attribute,
            layer: shape.id(),
            page: self.seen.page.clone(),
            board: around::board(objects, shape.id()),
            name: path.as_str().into(),
            what: said.what,
            own: Some(Own {
                copy: Copy {
                    id: piece.copy,
                    name: objects.get(piece.copy).map_or(Value::Nil, |copy| copy.get(kw::NAME)),
                },
                want: Some(said.want),
                take: Some(said.take),
            }),
        });
    }

    fn is_left(&self, piece: &Piece, said: &Said, path: &str) -> bool {
        let look = self.seen.look;
        let main = piece.main.as_ref().map(|main| &*main.shape);
        let declared = || look.declared.get(&piece.shape.id()).is_some_and(|given| given.contains(&said.attribute));
        let by_rule = || {
            let component = look.design.component_name(&piece.shape);
            let family = || look.rules.same_family(said.has.as_text()?, said.want.as_text()?).then_some(());
            look.rules.leaves(component.as_deref(), path, said.attribute) || family().is_some()
        };
        self.is_hugged(piece, said) || declared() || is_free(&chosen(look.design, &piece.shape, main), said.attribute) || by_rule()
    }

    /// A piece of a copy that takes the size of what is inside, when its component does not: it cannot fill what has no size.
    fn is_hugged(&self, piece: &Piece, said: &Said) -> bool {
        let axis = match said.attribute.name() {
            "width-mode" => WIDTH,
            "height-mode" => HEIGHT,
            _ => return false,
        };
        let is = |shape: Option<&Shape>, mode: Keyword| shape.is_some_and(|shape| sizing(shape, axis) == mode.into());
        let up = piece.shape.parent_id().and_then(|up| self.seen.objects.get(up));
        let copy = self.seen.ref_of(piece.copy);
        up.is_some_and(|up| up.id() == piece.copy)
            && is(up.map(|up| &**up), kw::AUTO)
            && is(piece.main.as_ref().map(|main| &*main.shape), kw::FILL)
            && !is(copy.as_ref().map(|copy| &*copy.shape), kw::AUTO)
    }
}
