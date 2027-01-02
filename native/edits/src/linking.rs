// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What happens when somebody clicks a layer: the operation `link`, with `add-interaction` of the page and `app.common.types.shape.interactions`.

use anyhow::{Context, Result, bail, ensure};
use penpot_sync_engine::cljs::{Uuid, kw, next_id};
use penpot_sync_engine::model::{Objects, tree};
use penpot_sync_engine::value::{Map, Point, Shape, Value};
use serde::Deserialize;

use crate::properties::key;
use crate::session::Session;
use crate::watch::Watch;

const EVENTS: [&str; 6] = ["click", "mouse-press", "mouse-over", "mouse-enter", "mouse-leave", "after-delay"];
/// The actions that go to a board.
const GO: [&str; 4] = ["navigate", "open-overlay", "toggle-overlay", "close-overlay"];
const PLACES: [&str; 8] = [
    "manual",
    "center",
    "top-left",
    "top-right",
    "top-center",
    "bottom-left",
    "bottom-right",
    "bottom-center",
];
/// `default-delay`, in milliseconds.
const DELAY: f64 = 600.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub id: String,
    pub event: Option<String>,
    pub delay: Option<u32>,
    pub action: Goes,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Goes {
    NavigateTo {
        destination: String,
        preserve_scroll_position: Option<bool>,
    },
    OpenOverlay(Overlay),
    ToggleOverlay(Overlay),
    CloseOverlay {
        destination: Option<String>,
    },
    PreviousScreen,
    OpenUrl {
        url: String,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Overlay {
    destination: String,
    relative_to: Option<String>,
    position: Option<String>,
    manual_position_location: Option<Place>,
    close_when_click_outside: Option<bool>,
    add_background_overlay: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct Place {
    x: f64,
    y: f64,
}

/// `normalize-url`
fn address(url: &str) -> Result<String> {
    let url = url.trim();
    let lower = url.to_lowercase();
    let scheme = url.split_once(':').filter(|(scheme, rest)| {
        let letters = |letter: char| letter.is_ascii_alphanumeric() || ".+-".contains(letter);
        // What goes after a port is a number.
        let port = rest.starts_with(|first: char| first.is_ascii_digit());
        scheme.starts_with(|first: char| first.is_ascii_alphabetic()) && scheme.chars().all(letters) && !port
    });
    let web = lower.starts_with("http://") || lower.starts_with("https://");
    ensure!(scheme.is_none() || web, "a link only opens an address with http or https");
    let whole = if scheme.is_some() { url.to_owned() } else { format!("http://{url}") };
    let host = whole
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or_default());
    let is_host = host.is_some_and(|host| !host.is_empty() && !host.starts_with(':') && !host.ends_with('@'));
    ensure!(is_host && !whole.contains(char::is_whitespace), "that is not an address: {url}");
    Ok(whole)
}

/// `valid-destination?`
fn check_goal(objects: &Objects, from: &Shape, to: Uuid) -> Result<()> {
    let goal = objects.get(to).context("the destination of a link is in its page")?;
    ensure!(goal.kind() == Some(kw::FRAME), "the destination of a link is a board");
    ensure!(to != from.id() && Some(to) != from.frame_id(), "a link does not go to its own board");
    Ok(())
}

fn interactions(layer: &Shape) -> Vec<Value> {
    layer.get(key("interactions")).items().unwrap_or_default().to_vec()
}

fn is(interaction: &Value, name: &str, one_of: &[&str]) -> bool {
    interaction
        .get(key(name))
        .as_keyword()
        .is_some_and(|value| one_of.contains(&value.name()))
}

fn goal(interaction: &Value) -> Option<Uuid> {
    is(interaction, "action-type", &GO)
        .then(|| interaction.get(key("destination")).as_uuid())
        .flatten()
}

/// `get-root-frame`
fn root_board(objects: &Objects, id: Uuid) -> Option<Uuid> {
    let with_self = std::iter::once(id).chain(tree::parent_ids(objects, id));
    let mut boards = with_self.filter(|id| *id != Uuid::ZERO && objects.get(*id).is_some_and(|layer| layer.kind() == Some(kw::FRAME)));
    boards.next_back()
}

/// `connected-frame?`
fn is_connected(objects: &Objects, board: Uuid) -> bool {
    let goes = |id: Uuid| {
        objects
            .get(id)
            .is_some_and(|layer| interactions(layer).iter().any(|one| goal(one).is_some()))
    };
    let comes = |id: Uuid| {
        objects
            .get(id)
            .is_some_and(|layer| interactions(layer).iter().any(|one| goal(one) == Some(board)))
    };
    tree::with_children_ids(objects, board).into_iter().any(goes) || objects.ids().any(comes)
}

impl<W: Watch> Session<'_, W> {
    pub(crate) fn link(&mut self, asked: &Link) -> Result<()> {
        let id = self.layer(&asked.id)?;
        let layer = self.open.now().get(id).context("the layer is not there")?.clone();
        let event = asked.event.as_deref().unwrap_or("click");
        ensure!(EVENTS.contains(&event), "the event of a link is {}", EVENTS.join(", "));
        ensure!(
            event != "after-delay" || layer.kind() == Some(kw::FRAME),
            "only a board does something after a while"
        );
        let mut new = self.interaction(event, &asked.action)?;
        if interactions(&layer).iter().any(|known| is_linked(known, &new, &asked.action)) {
            return Ok(());
        }
        let delay = (event == "after-delay").then_some(DELAY);
        if let Some(delay) = asked.delay.map(f64::from).or(delay) {
            new.set(key("delay"), delay);
        }
        let new = Value::Map(new.into());
        let goal = goal(&new);
        if let Some(goal) = new.get(key("destination")).as_uuid() {
            check_goal(self.open.now(), &layer, goal)?;
        }
        let flow = goal.and_then(|_| self.new_flow(id));
        self.update(&[id], &[], |layer, _| {
            let mut all = interactions(layer);
            all.push(new.clone());
            layer.set(key("interactions"), Value::vector(all));
            Ok(())
        })?;
        if let Some(goal) = new.get(key("destination")).as_uuid() {
            // `show-in-viewer`
            self.update(&[goal], &[], |board, _| {
                if !board.get(key("hide-in-viewer")).truthy() {
                    board.remove(key("hide-in-viewer"));
                }
                Ok(())
            })?;
        }
        if let Some((board, name)) = flow {
            self.add_flow(next_id(), &name, board)?;
        }
        Ok(())
    }

    /// `default-interaction` with what `parse-action` of the plugins reads.
    fn interaction(&mut self, event: &str, action: &Goes) -> Result<Map> {
        let mut new = Map::default();
        new.set(key("event-type"), key(event));
        new.set(key("action-type"), key("navigate"));
        new.set(key("destination"), Value::Nil);
        new.set(key("position-relative-to"), Value::Nil);
        new.set(key("preserve-scroll"), false);
        let go = |session: &mut Self, new: &mut Map, kind: &str, to: Option<&String>| -> Result<()> {
            new.set(key("action-type"), key(kind));
            if let Some(to) = to {
                new.set(key("destination"), session.in_this_page(to)?);
            }
            Ok(())
        };
        match action {
            Goes::NavigateTo {
                destination,
                preserve_scroll_position,
            } => {
                go(self, &mut new, "navigate", Some(destination))?;
                new.set(key("preserve-scroll"), preserve_scroll_position.unwrap_or_default());
            }
            Goes::OpenOverlay(overlay) | Goes::ToggleOverlay(overlay) => {
                let kind = if matches!(action, Goes::OpenOverlay(_)) {
                    "open-overlay"
                } else {
                    "toggle-overlay"
                };
                go(self, &mut new, kind, Some(&overlay.destination))?;
                self.overlay(&mut new, overlay)?;
            }
            Goes::CloseOverlay { destination } => go(self, &mut new, "close-overlay", destination.as_ref())?,
            Goes::PreviousScreen => go(self, &mut new, "prev-screen", None)?,
            Goes::OpenUrl { url } => {
                go(self, &mut new, "open-url", None)?;
                new.set(key("url"), address(url)?.as_str());
            }
        }
        Ok(new)
    }

    fn overlay(&mut self, new: &mut Map, overlay: &Overlay) -> Result<()> {
        if let Some(layer) = &overlay.relative_to {
            new.set(key("relative-to"), self.in_this_page(layer)?);
        }
        let place = overlay.position.as_deref().unwrap_or("center");
        ensure!(PLACES.contains(&place), "the position of an overlay is {}", PLACES.join(", "));
        new.set(key("overlay-pos-type"), key(place));
        if let Some(Place { x, y }) = overlay.manual_position_location {
            new.set(key("overlay-position"), Point { x, y });
        }
        for (name, value) in [
            ("close-click-outside", overlay.close_when_click_outside),
            ("background-overlay", overlay.add_background_overlay),
        ] {
            if let Some(value) = value {
                new.set(key(name), value);
            }
        }
        Ok(())
    }

    /// A layer of the page that is open.
    fn in_this_page(&self, id: &str) -> Result<Uuid> {
        let id = self.names.get(id).copied().or_else(|| Uuid::parse(id));
        let id = id.context("that is not the id of a layer")?;
        if !self.open.now().contains(id) {
            bail!("a link does not go to another page");
        }
        Ok(id)
    }

    /// `new-flow-event`: the board where a flow starts, and its name.
    fn new_flow(&self, id: Uuid) -> Option<(Uuid, String)> {
        let objects = self.open.now();
        let board = root_board(objects, id)?;
        if is_connected(objects, board) || self.starts_flow(board) {
            return None;
        }
        Some((board, self.next_flow()))
    }

    fn flows(&self) -> Vec<Value> {
        let flows = self.in_page(self.open.pages[self.open.page].id).get(key("flows"));
        flows
            .as_map()
            .into_iter()
            .flat_map(|all| all.iter())
            .map(|(_, flow)| flow.clone())
            .collect()
    }

    /// Whether a flow starts in a board.
    pub(crate) fn starts_flow(&self, board: Uuid) -> bool {
        self.flows().iter().any(|flow| flow.get(key("starting-frame")).as_uuid() == Some(board))
    }

    /// A name that no flow of the page has.
    pub(crate) fn next_flow(&self) -> String {
        let flows = self.flows();
        let taken = |name: &String| flows.iter().any(|flow| flow.get(kw::NAME).as_text() == Some(name));
        let mut names = (1..).map(|number| format!("Flow {number}"));
        names.find(|name| !taken(name)).unwrap_or_default()
    }
}

/// `linked?` of the program: whether a layer does it already.
fn is_linked(known: &Value, new: &Map, action: &Goes) -> bool {
    let same = |name: &str| known.get(key(name)) == *new.get(key(name));
    let extra = match action {
        Goes::OpenUrl { .. } => same("url"),
        Goes::OpenOverlay(overlay) | Goes::ToggleOverlay(overlay) => overlay.position.is_none() || same("overlay-pos-type"),
        _ => true,
    };
    same("event-type") && same("action-type") && same("destination") && extra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gets_its_scheme() {
        assert_eq!(address(" example.com/a ").unwrap(), "http://example.com/a");
        assert_eq!(address("localhost:3000").unwrap(), "http://localhost:3000");
        assert_eq!(address("HTTPS://example.com").unwrap(), "HTTPS://example.com");
        assert!(address("mailto:john@example.com").is_err());
        assert!(address("https://").is_err());
        assert!(address("example.com/a b").is_err());
    }
}
