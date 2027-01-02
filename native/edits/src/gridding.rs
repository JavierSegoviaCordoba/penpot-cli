// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Boards that are a grid: a new one, the cells of the layers that come to it, and what the page does in a grid after any change.

use anyhow::{Context, Result, bail};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::component::{has_layout, in_copy};
use penpot_sync_engine::grid::{assign, assign_positions, cell_by_index, in_cell_order, push_into};
use penpot_sync_engine::model::{Action, Change, Objects};
use penpot_sync_engine::sync::Changes;
use penpot_sync_engine::value::{Map, Shape, Value};

use crate::commit::By;
use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

/// `initial-grid-layout`, without its numbers, its cells and its columns and rows.
const FIRST: [(&str, &str); 8] = [
    ("layout", "grid"),
    ("layout-grid-dir", "row"),
    ("layout-gap-type", "multiple"),
    ("layout-align-items", "start"),
    ("layout-justify-items", "start"),
    ("layout-align-content", "stretch"),
    ("layout-justify-content", "stretch"),
    ("layout-padding-type", "simple"),
];

pub(crate) fn is_grid(objects: &Objects, id: Uuid) -> bool {
    objects.get(id).is_some_and(|layer| has_layout(layer, kw::GRID))
}

/// `get-layout-initializer` of a grid: each layer that is inside gets a cell.
pub(crate) fn start_grid(board: &mut Shape, objects: &Objects) -> Result<()> {
    let zeros = |names: &[&str]| {
        let mut map = Map::default();
        names.iter().for_each(|name| map.set(key(name), 0.0));
        Value::Map(map.into())
    };
    FIRST.iter().for_each(|(name, value)| board.set(key(name), Keyword::new(value)));
    board.set(key("layout-gap"), zeros(&["row-gap", "column-gap"]));
    board.set(kw::LAYOUT_PADDING, zeros(&["p1", "p2", "p3", "p4"]));
    board.set(kw::LAYOUT_GRID_CELLS, Value::Map(Map::default().into()));
    board.set(kw::LAYOUT_GRID_ROWS, Value::vector(Vec::new()));
    board.set(kw::LAYOUT_GRID_COLUMNS, Value::vector(Vec::new()));
    assign(board, objects)?;
    let children = in_cell_order(board)?.into_iter().map(Value::from).collect();
    board.set(kw::SHAPES, Value::vector(children));
    Ok(())
}

/// Where a layer goes in its board.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Where {
    /// The place among the layers of the board, or after all of them.
    Index(Option<usize>),
    /// A cell of a grid, from 1.
    Cell { row: usize, column: usize },
}

impl Where {
    pub(crate) fn new(index: Option<usize>, row: Option<usize>, column: Option<usize>) -> Result<Self> {
        match (row, column) {
            (None, None) => Ok(Self::Index(index)),
            (Some(row), Some(column)) => Ok(Self::Cell { row, column }),
            _ => bail!("a cell of a grid needs its row and its column"),
        }
    }

    pub(crate) fn index(self) -> Option<usize> {
        match self {
            Self::Index(index) => index,
            Self::Cell { .. } => None,
        }
    }
}

/// The last part of `generate-relocate`, when the board is a grid. `before`: the page before anything went.
pub(crate) fn arrive_in_grid(changes: &mut Changes, before: &Objects, id: Uuid, board: Uuid, place: Where) -> Result<()> {
    let cell = match place {
        Where::Cell { row, column } => Some((row as f64, column as f64)),
        Where::Index(None) => None,
        Where::Index(Some(index)) => {
            let board = before.get(board).context("the board is not there")?;
            cell_by_index(board, index)?.map(|area| (area.row, area.column))
        }
    };
    let objects = changes.container().objects;
    changes.update(&[board], false, |board| {
        if let Some((row, column)) = cell {
            push_into(board, &[id], row, column)?;
            assign(board, &objects)?;
        }
        assign_positions(board, &objects)
    })?;
    order(changes, board)?;
    Ok(())
}

/// `reorder-grid-children`
fn order(changes: &mut Changes, board: Uuid) -> Result<()> {
    let objects = changes.container().objects;
    if let Some(grid) = objects.get(board).filter(|grid| !in_copy(grid)) {
        let mut shapes = in_cell_order(grid)?;
        shapes.retain(|id| objects.contains(*id));
        changes.redo(Action::Reorder {
            parent_id: board,
            shapes,
            allow_altering_copies: false,
        });
        changes.apply()?;
    }
    Ok(())
}

impl<W: Watch> Session<'_, W> {
    /// `assign-cells!` of the program: the layers of a grid that have no cell get the first ones that are free.
    pub(crate) fn assign_cells(&mut self, board: Uuid) -> Result<()> {
        if !is_grid(self.open.now(), board) {
            return Ok(());
        }
        let objects = self.open.now().clone();
        let container = penpot_sync_engine::model::Container {
            id: self.here(),
            objects: objects.clone(),
        };
        let mut changes = Changes::new(&container);
        changes.update(&[board], false, |board| assign(board, &objects))?;
        if changes.container().objects.get(board) == objects.get(board) {
            return Ok(());
        }
        order(&mut changes, board)?;
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes.into_lists().0)?;
        self.lay_out_later(None, vec![board]);
        self.settle()
    }

    /// Penpot writes the order of the layers of a grid also when it is the same one, and that is something that can be taken back.
    pub(crate) fn note_same_order(&mut self, grids: &[Uuid]) -> Result<()> {
        let objects = self.open.now();
        let free = grids.iter().filter_map(|id| objects.get(*id)).filter(|grid| !in_copy(grid));
        let same = free.map(|grid| Action::Reorder {
            parent_id: grid.id(),
            shapes: grid.children().to_vec(),
            allow_altering_copies: false,
        });
        let container = self.here();
        let changes: Vec<Change> = same.map(|action| Change { container, action }).collect();
        if changes.is_empty() {
            return Ok(());
        }
        let group = self.history.new_group();
        self.commit_changes(By::Edit, group, &changes)
    }
}
