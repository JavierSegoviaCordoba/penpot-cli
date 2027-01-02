// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Who has each file open, as Penpot says it.

use std::net::TcpStream;
use std::sync::Mutex;
use std::sync::mpsc::channel;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

use super::world::Listener;
use super::{World, lock};

fn say(kind: &str, session: Uuid, file: Uuid) -> Value {
    Value::map([
        (kw::TYPE, Keyword::new(kind).into()),
        (Keyword::new("session-id"), session.into()),
        (Keyword::new("file-id"), file.into()),
    ])
}

/// Everyone who has the file open is told of the new one, and the new one of them.
fn join(world: &mut World, listener: Listener) {
    if !world.hears {
        return;
    }
    let (session, file) = (listener.session, listener.file);
    for (_, page) in world.open.iter().filter(|(of, _)| *of == file) {
        let _ = listener.tell.send(say("presence", *page, file));
    }
    for other in world.listeners.iter().filter(|other| other.file == file) {
        let _ = other.tell.send(say("join-file", session, file));
        let _ = listener.tell.send(say("presence", other.session, file));
    }
    world.listeners.push(listener);
}

pub fn serve(stream: TcpStream, world: &Mutex<World>) -> Option<()> {
    // Two small messages one after another would wait for each other, and the proofs count short times.
    stream.set_nodelay(true).ok()?;
    let to = stream.try_clone().ok()?;
    let mut session = None;
    let look = |request: &Request, response: Response| {
        session = request.uri().query().and_then(|query| Uuid::parse(query.strip_prefix("session-id=")?));
        Ok(response)
    };
    let mut from = tungstenite::accept_hdr(stream, look).ok()?;
    let session = session?;
    let (tell, told) = channel::<Value>();
    std::thread::spawn(move || {
        let mut to = WebSocket::from_raw_socket(to, Role::Server, None);
        for message in told {
            if to.send(Message::text(transit::write(&message).unwrap())).is_err() {
                return;
            }
        }
    });
    while let Ok(Message::Text(text)) = from.read() {
        let message = transit::read(&text, &mut Pool::default()).unwrap();
        if message.get(kw::TYPE) == Keyword::new("subscribe-file").into() {
            let file = message.get(Keyword::new("file-id")).as_uuid()?;
            let tell = tell.clone();
            join(&mut lock(world), Listener { session, file, tell });
        }
    }
    lock(world).listeners.retain(|listener| listener.session != session);
    Some(())
}
