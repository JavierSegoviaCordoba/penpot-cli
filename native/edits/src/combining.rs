// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Components that are variants from now on: the operations `to-variants` and `combine`, with `transform-in-variant` and `combine-as-variants`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw, next_id};
use penpot_sync_engine::component::{component_of, has_any_layout, has_layout};
use penpot_sync_engine::model::{Action, tree};
use penpot_sync_engine::value::{Point, Rect, Shape, Value};

use crate::drawing::board_of_size;
use crate::gridding::Where;
use crate::moving::place;
use crate::naming::{join, named, parts};
use crate::properties::{key, with};
use crate::property::{Fill, add_property};
use crate::session::Session;
use crate::watch::Watch;

/// How far the variants are from the sides of their board.
const AROUND: f64 = 30.0;
const BETWEEN: f64 = 20.0;
const CORNER: f64 = 20.0;

/// `layout-child-attrs`
const OF_A_CHILD: [&str; 11] = [
    "layout-item-margin-type",
    "layout-item-margin",
    "layout-item-max-h",
    "layout-item-min-h",
    "layout-item-max-w",
    "layout-item-min-w",
    "layout-item-h-sizing",
    "layout-item-v-sizing",
    "layout-item-align-self",
    "layout-item-absolute",
    "layout-item-z-index",
];

/// The board of the variants before it exists.
struct Around {
    id: Uuid,
    /// Where its corner is from the corner of the main.
    by: Point,
    /// What the names of all of them start with.
    prefix: Vec<String>,
    /// A component with nothing in common with the others goes in a name of its own.
    wrapped: bool,
    is_flex: bool,
}

/// The name of the board, and the values that the rest of the path says.
fn names(own: &str, around: &Around) -> Vec<String> {
    let own = if around.wrapped { format!("Component/{own}") } else { own.to_owned() };
    let mut all: Vec<String> = parts(&own).into_iter().map(str::to_owned).collect();
    if !around.prefix.is_empty() {
        all.splice(..around.prefix.len(), [around.prefix.join(" / ")]);
    }
    all
}

/// What all the lists start with.
fn common<T: Clone + PartialEq>(lists: &[Vec<T>]) -> Vec<T> {
    let Some((first, rest)) = lists.split_first() else { return Vec::new() };
    let same = |(at, value): &(usize, &T)| rest.iter().all(|list| list.get(*at) == Some(value));
    first.iter().enumerate().take_while(same).map(|(_, value)| value.clone()).collect()
}

/// `bounding-rect`
fn bounds(layers: &[Shape]) -> Result<Rect> {
    let number = |layer: &Shape, name| layer.get(name).as_number().context("a component has no size");
    let (mut left, mut top, mut right, mut bottom) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for layer in layers {
        let (x, y) = (number(layer, kw::X)?, number(layer, kw::Y)?);
        left = left.min(x);
        top = top.min(y);
        right = right.max(x + number(layer, kw::WIDTH)?);
        bottom = bottom.max(y + number(layer, kw::HEIGHT)?);
    }
    Ok(Rect::make(left, top, right - left, bottom - top))
}

fn sides(value: f64) -> Value {
    Value::map(["p1", "p2", "p3", "p4"].map(|side| (key(side), value.into())))
}

/// The line that Penpot paints around the variants.
fn stroke() -> Value {
    Value::map([
        (key("stroke-alignment"), key("inner").into()),
        (key("stroke-style"), key("solid").into()),
        (key("stroke-color"), "#bb97d8".into()),
        (key("stroke-opacity"), 1.0.into()),
        (key("stroke-width"), 2.0.into()),
    ])
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn make_variants(&mut self, component: &str, as_name: Option<&str>) -> Result<()> {
        let id = self.own_component(component)?;
        let before = self.component(id)?;
        ensure!(Self::board_of_variants(&before).is_none(), "that is a variant already");
        let full = |component: &Value| {
            let text = |name| component.get(name).as_text().unwrap_or_default().to_owned();
            join(&text(key("path")), &text(kw::NAME))
        };
        let name = full(&before);
        let main = self.main_in_its_page(&before)?;
        let board = next_id();
        let laid_out = tree::with_parents(self.open.now(), main)
            .nth(1)
            .is_some_and(|parent| has_any_layout(parent));
        let by = if laid_out { 0.0 } else { -AROUND };
        self.together(|session| {
            let around = Around {
                id: board,
                by: Point::new(by, by),
                prefix: Vec::new(),
                wrapped: false,
                is_flex: true,
            };
            session.enclose(main, &around)
        })?;
        self.settle()?;
        // Penpot can leave a component with a path only with its path.
        if full(&self.component(id)?) != name {
            self.rename_all(id, &name)?;
            self.settle()?;
        }
        let Some(as_name) = as_name else { return Ok(()) };
        self.names.insert(as_name.to_owned(), board);
        let second = self.variants(board)?.into_iter().find(|other| other.get(kw::ID).as_uuid() != Some(id));
        if let Some(second) = second {
            for (which, id) in [("second", kw::ID), ("second.main", kw::MAIN_INSTANCE_ID)] {
                let id = second.get(id).as_uuid().context("the other variant has no main")?;
                self.names.insert(format!("{as_name}.{which}"), id);
            }
        }
        Ok(())
    }

    /// `combine-as-variants`: the first component makes the board, and the rest go there.
    pub(crate) fn combine(&mut self, components: &[String], as_name: Option<&str>) -> Result<()> {
        ensure!(components.len() > 1, "it takes two or more components");
        let mut mains: Vec<Uuid> = Vec::new();
        let mut page = None;
        for component in components {
            let id = self.own_component(component)?;
            let component = self.component(id)?;
            ensure!(
                Self::board_of_variants(&component).is_none(),
                "one of the components is a variant already"
            );
            let main = self.main_in_its_page(&component)?;
            ensure!(
                *page.get_or_insert(self.open.page) == self.open.page,
                "the components are in different pages"
            );
            if !mains.contains(&main) {
                mains.push(main);
            }
        }
        ensure!(mains.len() > 1, "it takes two or more components");
        let objects = self.open.now().clone();
        let layer = |id: &Uuid| objects.get(*id).map(|layer| layer.as_ref().clone()).context("a main is not there");
        let layers = mains.iter().map(layer).collect::<Result<Vec<Shape>>>()?;
        let all = bounds(&layers)?;
        let corner = bounds(&layers[..1])?;
        let own = |layer: &Shape| -> Vec<String> {
            let name = layer.get(kw::NAME);
            parts(name.as_text().unwrap_or_default()).into_iter().map(str::to_owned).collect()
        };
        let prefix = common(&layers.iter().map(own).collect::<Vec<_>>());
        let above = |id: &Uuid| -> Vec<Uuid> {
            let mut above = tree::parent_ids(&objects, *id);
            above.reverse();
            above
        };
        let above = common(&mains.iter().map(above).collect::<Vec<_>>());
        let parent = *above.last().context("the components have no board in common")?;
        let index = objects.get(parent).context("the board is not there")?.children().len() + 1;
        let board = next_id();
        self.together(|session| {
            let around = Around {
                id: board,
                by: Point::new(all.x - corner.x - AROUND, all.y - corner.y - AROUND),
                wrapped: prefix.is_empty(),
                prefix,
                is_flex: false,
            };
            session.enclose(mains[0], &around)?;
            for main in &mains[1..] {
                session.relocate(*main, board, Where::Index(Some(0)))?;
            }
            session.order_variants(board, &mains)?;
            session.update(&mains, &[], |main, _| {
                main.set(key("constraints-h"), key("left"));
                main.set(key("constraints-v"), key("top"));
                main.set(key("fixed-scroll"), false);
                Ok(())
            })?;
            session.relocate(board, parent, Where::Index(Some(index)))?;
            session.resize_side(board, kw::WIDTH, all.width + 2.0 * AROUND)?;
            session.resize_side(board, kw::HEIGHT, all.height + 2.0 * AROUND)
        })?;
        self.settle()?;
        if let Some(as_name) = as_name {
            self.names.insert(as_name.to_owned(), board);
        }
        Ok(())
    }

    /// The main of a component, in its page, that is the open one from then on.
    fn main_in_its_page(&mut self, component: &Value) -> Result<Uuid> {
        let main = component.get(kw::MAIN_INSTANCE_ID).as_uuid().context("the component has no main")?;
        self.layer(&main.to_string())
    }

    /// `transform-in-variant-stream`
    fn enclose(&mut self, main: Uuid, around: &Around) -> Result<()> {
        let layer = self.open.now().get(main).context("the main is not there")?.as_ref().clone();
        let component = component_of(&layer).context("the main has no component")?;
        let names = names(layer.get(kw::NAME).as_text().unwrap_or_default(), around);
        let name = names.first().context("the component has no name")?;
        let id = around.id;
        self.put_board_around(&layer, around)?;
        self.update(&[id], &[], |board, _| {
            board.set(kw::FILLS, Value::vector(Vec::new()));
            Ok(())
        })?;
        if around.is_flex {
            let corner = |id| self.open.now().get(id).and_then(|layer| layer.selrect()).context("the main has no size");
            let (own, board) = (corner(main)?, corner(id)?);
            let (across, down) = ((own.x1 - board.x1).max(0.0), (own.y1 - board.y1).max(0.0));
            let padding = [("p1", down), ("p2", across), ("p3", down), ("p4", across)];
            self.start_layout(id, "flex", &[main], |board| {
                // `calculate-params`, of one layer.
                board.set(kw::LAYOUT_PADDING, Value::map(padding.map(|(side, value)| (key(side), value.into()))));
                board.set(key("show-content"), true);
                board.set(key("hide-in-viewer"), true);
            })?;
        }
        self.update(&[id], &[], |board, _| {
            if around.is_flex {
                for side in [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING] {
                    board.set(side, key("auto"));
                }
                board.set(kw::LAYOUT_PADDING, sides(AROUND));
                let gap = [(key("row-gap"), 0.0.into()), (key("column-gap"), BETWEEN.into())];
                board.set(key("layout-gap"), Value::map(gap));
            }
            ["r1", "r2", "r3", "r4"].iter().for_each(|corner| board.set(key(corner), CORNER));
            board.set(key("layout-item-absolute"), true);
            Ok(())
        })?;
        if around.is_flex {
            self.update(&[main], &[], |main, _| {
                for side in [kw::LAYOUT_ITEM_H_SIZING, kw::LAYOUT_ITEM_V_SIZING] {
                    if main.get(side).as_keyword().is_some_and(|sizing| sizing.name() == "fill") {
                        main.set(side, key("fix"));
                    }
                }
                Ok(())
            })?;
        }
        self.update(&[id], &[], |board, _| {
            board.set(kw::STROKES, Value::vector(vec![stroke()]));
            Ok(())
        })?;
        self.start_variants(id, main, component, name)?;
        for _ in 1..(names.len() - 1).max(1) {
            let mut batch = self.batch();
            add_property(&mut batch, &self.variants(id)?, Fill::Numbered)?;
            self.commit_batch(batch)?;
        }
        for (at, value) in names.iter().skip(1).enumerate() {
            self.write_property(component, at, value)?;
        }
        if around.is_flex {
            self.duplicate(&self.component(component)?, main)?;
        }
        self.update(&[id], &[], |board, _| {
            board.remove(key("layout-item-absolute"));
            Ok(())
        })?;
        if around.is_flex {
            self.lay_out_later(None, vec![id]);
        }
        Ok(())
    }

    /// `create-artboard-from-shapes`, of one layer.
    fn put_board_around(&mut self, main: &Shape, around: &Around) -> Result<()> {
        let objects = self.open.now().clone();
        let parent = main.parent_id().context("the main has no board")?;
        let above = objects.get(parent).context("the main has no board")?;
        if has_layout(above, kw::GRID) {
            bail!("the variants of a component that is in a grid are not done yet");
        }
        let at = above
            .children()
            .iter()
            .position(|id| *id == main.id())
            .context("the main is not in its board")?;
        let own = place(main).context("the main has no place")?;
        let size = Rect::make(own.x + around.by.x, own.y + around.by.y, own.width, own.height);
        let mut board = board_of_size(around.id, size);
        board.set(kw::PARENT_ID, parent);
        board.set(kw::FRAME_ID, main.get(kw::FRAME_ID));
        board.set(kw::SHAPES, Value::vector(vec![main.id().into()]));
        if has_any_layout(above) {
            for name in OF_A_CHILD.map(key) {
                if !main.get(name).is_nil() {
                    board.set(name, main.get(name));
                }
            }
        }
        if main.frame_id() != Some(Uuid::ZERO) {
            board.set(kw::FILLS, Value::vector(Vec::new()));
            board.set(key("hide-in-viewer"), true);
            board.set(key("show-content"), true);
        }
        let index = Some(at + 1);
        let to = |parent_id, id, index| Action::Move {
            parent_id,
            shapes: vec![id],
            index,
            ignore_touched: false,
            allow_altering_copies: false,
        };
        let mut batch = self.batch();
        batch.add(Action::Add {
            id: around.id,
            parent_id: board.parent_id(),
            frame_id: board.frame_id(),
            index,
            ignore_touched: false,
            shape: board.into(),
        })?;
        batch.add(to(parent, around.id, index))?;
        batch.layers(&[main.id()], |main| main.set(key("hide-in-viewer"), true))?;
        batch.add(to(around.id, main.id(), Some(0)))?;
        self.commit_batch(batch)?;
        if around.is_flex {
            self.lay_out_later(None, vec![around.id]);
        }
        Ok(())
    }

    /// `generate-define-variant-container`
    fn start_variants(&mut self, board: Uuid, main: Uuid, component: Uuid, name: &str) -> Result<()> {
        let mut batch = self.batch();
        batch.layers(&[board], |board| {
            board.set(key("is-variant-container"), true);
            board.set(kw::NAME, name);
        })?;
        batch.layers(&[main], |main| {
            main.set(kw::NAME, name);
            main.set(key("variant-id"), board);
        })?;
        let component = with(&named(&self.component(component)?, name), &[(key("variant-id"), board.into())]);
        add_property(&mut batch, &[component], Fill::Numbered)?;
        self.commit_batch(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(prefix: &[&str], wrapped: bool) -> Around {
        Around {
            id: Uuid::ZERO,
            by: Point::new(0.0, 0.0),
            prefix: prefix.iter().map(|part| (*part).to_owned()).collect(),
            wrapped,
            is_flex: false,
        }
    }

    #[test]
    fn the_path_says_the_name_of_the_board_and_the_values() {
        assert_eq!(names("Cards / person", &around(&[], false)), ["Cards", "person"]);
        assert_eq!(
            names("Cards / small / idle", &around(&["Cards", "small"], false)),
            ["Cards / small", "idle"]
        );
        assert_eq!(names("card", &around(&[], true)), ["Component", "card"]);
    }

    #[test]
    fn what_all_of_them_start_with_is_common() {
        assert_eq!(common(&[vec![1, 2, 3], vec![1, 2, 4], vec![1, 2]]), [1, 2]);
        assert!(common::<u8>(&[]).is_empty());
    }
}
