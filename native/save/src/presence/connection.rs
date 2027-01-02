// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A connection that has a file open, as a page has it, and hears who comes and who goes.

use std::io::ErrorKind;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};
use tungstenite::client::ClientRequestBuilder;
use tungstenite::http::Uri;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

use super::stream::{Cut, Stream};
use crate::server::Door;

/// How often it says that it is still there.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
/// The ones that say who comes are small, and a save of somebody comes here too.
const MOST: usize = 64 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Came(Uuid),
    Left(Uuid),
    Ended,
}

enum Life {
    Opening,
    Open(Cut),
    Over,
}

/// It is there until it is let go.
pub struct Connection(Arc<Mutex<Life>>);

fn say(kind: &str, more: Option<(Keyword, Value)>) -> Message {
    let message = Value::map(std::iter::once((kw::TYPE, Keyword::new(kind).into())).chain(more));
    Message::text(transit::write(&message).unwrap_or_default())
}

fn open(door: &Door, session: Uuid) -> Result<(WebSocket<Stream>, Cut)> {
    let uri: Uri = door.account.url()?.parse().context("the address of the server")?;
    let host = uri.host().context("the server has no name")?;
    let is_hidden = uri.scheme_str() == Some("https");
    let port = uri.port_u16().unwrap_or(if is_hidden { 443 } else { 80 });
    let (stream, cut) = Stream::open(host, port, is_hidden, KEEP_ALIVE)?;
    let (scheme, place) = (if is_hidden { "wss" } else { "ws" }, uri.authority().context("the server has no name")?);
    let path = uri.path().trim_end_matches('/');
    let to = format!("{scheme}://{place}{path}/ws/notifications?session-id={session}").parse()?;
    let request = ClientRequestBuilder::new(to).with_header("cookie", door.account.session().unwrap_or_default());
    let config = WebSocketConfig::default().max_message_size(None).max_frame_size(None);
    let opened = tungstenite::client::client_with_config(request, stream, Some(config));
    // What is said of the error could have the account.
    let (socket, _) = opened.map_err(|_| anyhow!("the server does not open its notifications"))?;
    Ok((socket, cut))
}

fn event(text: &str, file: Uuid) -> Option<Event> {
    let message = transit::read(text, &mut Pool::default()).ok()?;
    let who = message.get(Keyword::new("session-id")).as_uuid()?;
    let of = message.get(Keyword::new("file-id"));
    if !of.is_nil() && of.as_uuid() != Some(file) {
        return None;
    }
    match message.get(kw::TYPE).as_keyword()?.name() {
        "join-file" | "presence" => Some(Event::Came(who)),
        "leave-file" | "disconnect" => Some(Event::Left(who)),
        _ => None,
    }
}

fn listen(mut socket: WebSocket<Stream>, file: Uuid, session: Uuid, hear: &mut dyn FnMut(Event)) -> Result<(), Error> {
    socket.send(say("subscribe-file", Some((Keyword::new("file-id"), file.into()))))?;
    loop {
        match socket.read() {
            Ok(Message::Text(text)) if text.len() < MOST => {
                let event = event(&text, file);
                let event = event.filter(|event| !matches!(event, Event::Came(who) | Event::Left(who) if *who == session));
                event.into_iter().for_each(&mut *hear);
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => {}
            Err(Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => socket.send(say("keepalive", None))?,
            Err(error) => return Err(error),
        }
    }
}

impl Connection {
    pub fn open(door: Arc<Door>, file: Uuid, session: Uuid, mut hear: impl FnMut(Event) + Send + 'static) -> Self {
        let life = Arc::new(Mutex::new(Life::Opening));
        let own = life.clone();
        std::thread::spawn(move || {
            if let Ok((socket, cut)) = open(&door, session) {
                let mut life = own.lock().unwrap_or_else(PoisonError::into_inner);
                if matches!(*life, Life::Opening) {
                    *life = Life::Open(cut);
                    drop(life);
                    // How it ends is of no use: what counts is that it does not hear any more.
                    let _ = listen(socket, file, session, &mut hear);
                }
            }
            hear(Event::Ended);
        });
        Self(life)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let mut life = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Life::Open(cut) = std::mem::replace(&mut *life, Life::Over) {
            cut.cut();
        }
    }
}
