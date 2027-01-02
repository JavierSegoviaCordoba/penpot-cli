// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! As much of HTTP as it needs.

use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

use super::{Fault, World, commands, lock, notifications};

struct Request {
    method: String,
    path: String,
    head: String,
    body: Vec<u8>,
}

fn read(from: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut head = String::new();
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        head.push_str(&line);
    }
    let mut words = head.split(' ');
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let length = head
        .lines()
        .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
    // Who sends a body says how long it is, as the page does.
    assert!(
        !head.to_ascii_lowercase().contains("transfer-encoding"),
        "a message has to say its length"
    );
    let mut body = vec![0; length.unwrap_or(0)];
    from.read_exact(&mut body).ok()?;
    Some(Request { method, path, head, body })
}

fn write(to: &mut TcpStream, status: u16, text: &str, is_head: bool) -> Option<()> {
    let body = if is_head { "" } else { text };
    let head = format!("HTTP/1.1 {status} said\r\ncontent-length: {}\r\netag: \"2.20.0\"\r\n\r\n", body.len());
    to.write_all(head.as_bytes()).ok()?;
    to.write_all(body.as_bytes()).ok()
}

/// More than any proof lasts.
fn for_ever() {
    std::thread::sleep(Duration::from_mins(10));
}

fn say(answer: &commands::Answer) -> (u16, String) {
    match answer {
        Ok(Value::Nil) => (204, String::new()),
        Ok(value) => (200, transit::write(value).unwrap()),
        Err((status, why)) => (*status, why.clone()),
    }
}

/// `None` when the connection ends without an answer.
fn command(world: &Mutex<World>, name: &str, body: &[u8]) -> Option<(u16, String)> {
    let params = transit::read(std::str::from_utf8(body).unwrap(), &mut Pool::default()).unwrap();
    let fault = {
        let mut world = lock(world);
        if world.is_down {
            return Some((502, "bad gateway".into()));
        }
        world.faults.next(name)
    };
    let work = || say(&commands::answer(&mut lock(world), name, &params));
    match fault {
        None => Some(work()),
        Some(Fault::Says(status)) => Some((status, "it does not".into())),
        Some(Fault::DoesAndSays(status)) => {
            work();
            Some((status, "it broke after".into()))
        }
        Some(Fault::DoesAndHangsUp) => {
            work();
            None
        }
        Some(Fault::DoesAndIsSlow) => {
            work();
            for_ever();
            None
        }
        Some(Fault::IsOnItsWay) => {
            lock(world).on_its_way = Some(params);
            for_ever();
            None
        }
        Some(Fault::ArrivesAndSays(status)) => {
            assert!(lock(world).arrives());
            Some((status, "it was saved meanwhile".into()))
        }
        Some(fault @ (Fault::DoesAndGoesSilent | Fault::GoesSilent)) => {
            if matches!(fault, Fault::DoesAndGoesSilent) {
                work();
            }
            lock(world).is_silent = true;
            for_ever();
            None
        }
        Some(Fault::GoesDown) => {
            lock(world).is_down = true;
            for_ever();
            None
        }
        Some(Fault::Before(meanwhile)) => {
            meanwhile(&mut lock(world));
            Some(work())
        }
        Some(Fault::After(meanwhile)) => {
            let answer = work();
            meanwhile(&mut lock(world));
            Some(answer)
        }
    }
}

fn is_notifications(stream: &TcpStream) -> bool {
    let mut start = [0; 20];
    stream.peek(&mut start).is_ok_and(|count| start[..count].starts_with(b"GET /ws/"))
}

pub fn serve(stream: TcpStream, world: &Mutex<World>) -> Option<()> {
    if is_notifications(&stream) {
        return notifications::serve(stream, world);
    }
    let mut to = stream.try_clone().ok()?;
    let mut from = BufReader::new(stream);
    while let Some(Request { method, path, head, body }) = read(&mut from) {
        lock(world).asked.push(head);
        if lock(world).is_silent {
            for_ever();
        }
        let (status, text) = match path.strip_prefix("/api/rpc/command/") {
            Some(name) => command(world, name, &body)?,
            None if lock(world).is_down => (502, String::new()),
            None => (200, String::new()),
        };
        write(&mut to, status, &text, method == "HEAD")?;
    }
    Some(())
}
