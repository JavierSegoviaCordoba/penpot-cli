// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The columns, the rows and the cells of a grid: the operations `track` and `cell`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::grid::{
    Area, Cells, Track as Kind, add_track, change_cell, change_mode, change_track, move_track, place_cell, remove_track, tracks,
};
use penpot_sync_engine::model::Objects;
use penpot_sync_engine::value::{Map, Shape, Value};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::Value as Json;

use crate::asked::tidy;
use crate::gridding::is_grid;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

const TYPES: [&str; 4] = ["percent", "flex", "auto", "fixed"];
const PLACES: [&str; 5] = ["auto", "start", "center", "end", "stretch"];

/// A column or a row that is added, goes away, changes or goes to another place.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub kind: String,
    pub r#do: String,
    pub index: Option<usize>,
    pub r#type: Option<String>,
    pub value: Option<f64>,
    pub to: Option<usize>,
    /// Whether the layers go with it, which is so unless somebody says no.
    pub content: Option<bool>,
}

/// The cell of a layer.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cell {
    pub id: String,
    pub position: Option<String>,
    pub row: Option<i64>,
    pub column: Option<i64>,
    pub row_span: Option<i64>,
    pub column_span: Option<i64>,
    pub area_name: Option<String>,
    pub align_self: Option<String>,
    pub justify_self: Option<String>,
}

/// The names can have dashes: `row-span` is `rowSpan`.
pub(crate) fn tidy_cell<'de, D: Deserializer<'de>>(from: D) -> Result<Cell, D::Error> {
    serde_json::from_value(Json::Object(tidy(serde_json::Map::deserialize(from)?))).map_err(D::Error::custom)
}

fn one_of(name: &str, value: &str, all: &[&str]) -> Result<Keyword> {
    ensure!(all.contains(&value), "{name} is {}", all.join(", "));
    Ok(Keyword::new(value))
}

/// The type and the value of a column or a row. Only the automatic ones need no number.
fn size(r#type: &str, value: Option<f64>) -> Result<(Keyword, Value)> {
    let known = one_of("type", r#type, &TYPES)?;
    ensure!(
        known == kw::AUTO || value.is_some_and(|value| value >= 0.0),
        "a column or a row that is {type} needs a value of 0 or more"
    );
    Ok((known, value.map_or(Value::Nil, Value::from)))
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn track(&mut self, asked: &Track) -> Result<()> {
        let id = self.layer(&asked.id)?;
        ensure!(is_grid(self.open.now(), id), "the layer has no grid");
        let kind = match asked.kind.as_str() {
            "row" => Kind::Row,
            "column" => Kind::Column,
            _ => bail!("kind is row or column"),
        };
        let all = tracks(self.open.now().get(id).context("the layer is not there")?, kind)?;
        let one = || {
            let index = asked.index.filter(|index| *index < all.len());
            index.with_context(|| format!("there are {} {}s, from 0", all.len(), asked.kind))
        };
        match asked.r#do.as_str() {
            "add" => {
                ensure!(asked.index.is_none_or(|index| index <= all.len()), "index is after the last one");
                let (r#type, value) = size(asked.r#type.as_deref().unwrap_or_default(), asked.value)?;
                let mut track = Map::default();
                track.set(kw::TYPE, r#type);
                track.insert(key("value").into(), value);
                self.change_grid(id, |grid, _| Ok(add_track(grid, kind, asked.index, Value::Map(track.clone().into()))?))
            }
            "remove" => {
                let index = one()?;
                self.change_grid(id, |grid, objects| Ok(remove_track(grid, kind, index, objects)?))
            }
            "change" => {
                let index = one()?;
                let now_is = all[index].get(kw::TYPE).as_keyword().map_or("", Keyword::name);
                let now = all[index].get(key("value")).as_number();
                let (r#type, value) = size(asked.r#type.as_deref().unwrap_or(now_is), asked.value.or(now))?;
                let mut given = Map::default();
                given.set(kw::TYPE, r#type);
                if !value.is_nil() {
                    given.set(key("value"), value);
                }
                self.change_grid(id, |grid, _| Ok(change_track(grid, kind, index, &given)?))
            }
            "move" => {
                let index = one()?;
                let to = asked.to.filter(|to| *to < all.len()).context("to is the place of another one, from 0")?;
                let content = asked.content.unwrap_or(true);
                self.change_grid(id, |grid, _| Ok(move_track(grid, kind, index, to, content)?))
            }
            _ => bail!("do is add, remove, change or move"),
        }
    }

    fn change_grid(&mut self, id: Uuid, change: impl FnMut(&mut Shape, &Objects) -> Result<()>) -> Result<()> {
        self.update(&[id], &[], change)?;
        self.lay_out_later(None, vec![id]);
        Ok(())
    }

    /// One thing after another, and the page rests after each one.
    pub(crate) fn cell(&mut self, asked: &Cell) -> Result<()> {
        let id = self.layer(&asked.id)?;
        let place = |area: Area| {
            let number = |given: Option<i64>, now: f64| given.map_or(now, |given| given as f64);
            [
                asked.row.map(|_| Area {
                    row: number(asked.row, area.row),
                    ..area
                }),
                asked.column.map(|_| Area {
                    column: number(asked.column, area.column),
                    ..area
                }),
                asked.row_span.map(|_| Area {
                    row_span: number(asked.row_span, area.row_span),
                    ..area
                }),
                asked.column_span.map(|_| Area {
                    column_span: number(asked.column_span, area.column_span),
                    ..area
                }),
            ]
        };
        self.cell_of(id)?;
        if let Some(position) = &asked.position {
            let mode = one_of("position", position, &["auto", "manual", "area"])?;
            let (grid, cell, _) = self.cell_of(id)?;
            self.change_grid(grid, |grid, objects| Ok(change_mode(grid, &cell, mode, objects)?))?;
            self.settle()?;
        }
        for side in 0..4 {
            let (grid, _, area) = self.cell_of(id)?;
            if let Some(now) = place(area)[side] {
                self.change_grid(grid, |grid, objects| Ok(place_cell(grid, area, now, objects)?))?;
                self.settle()?;
            }
        }
        let sides = [("align-self", &asked.align_self), ("justify-self", &asked.justify_self)];
        let mut given: Vec<(&str, Value)> = Vec::new();
        given.extend(asked.area_name.iter().map(|name| ("area-name", Value::text(name))));
        for (name, side) in sides {
            if let Some(side) = side {
                given.push((name, one_of(name, side, &PLACES)?.into()));
            }
        }
        for (name, value) in given {
            let (grid, cell, _) = self.cell_of(id)?;
            self.change_grid(grid, |grid, _| Ok(change_cell(grid, &cell, key(name), &value)?))?;
            self.settle()?;
        }
        Ok(())
    }

    /// The grid of a layer, its cell and where that is.
    fn cell_of(&self, id: Uuid) -> Result<(Uuid, Value, Area)> {
        let objects = self.open.now();
        let parent = objects.get(id).and_then(|layer| layer.parent_id());
        let parent = parent.filter(|parent| is_grid(objects, *parent)).context("the layer has no cell")?;
        let cells = Cells::of(objects.get(parent).context("the grid is not there")?)?;
        let (cell, found) = cells.of_layer(id)?.context("the layer has no cell")?;
        Ok((parent, cell.clone(), Area::of(found)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_automatic_one_needs_no_number() {
        assert!(size("auto", None).is_ok());
        assert!(size("flex", None).is_err());
        assert!(size("fixed", Some(-1.0)).is_err());
        assert!(size("wide", Some(1.0)).is_err());
    }
}
