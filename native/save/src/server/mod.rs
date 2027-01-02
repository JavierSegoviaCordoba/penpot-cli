// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The door to a Penpot server: its commands, with the account, and no more wait than it deserves.

mod account;
mod clock;
mod http;
mod patience;
mod versions;
mod watched;

use std::fs::File;
use std::io::{BufReader, BufWriter, Write as _};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

pub use account::Account;
pub use clock::Clock;
pub use clock::seconds;
pub use http::{Answer, Failed, provider};
pub use versions::{Numbers, Put};

pub(crate) use http::Door;
use http::{Body, Take};

/// Who is told what goes on while it waits.
pub type Say = dyn Fn(&str) + Send + Sync;

/// The file as the list of its project says it, that is of some KB instead of the whole file.
#[derive(Clone, Debug)]
pub struct Row(pub Value);

pub struct Server {
    door: Arc<Door>,
    pub clock: Clock,
    say: Box<Say>,
}

impl Row {
    fn number(&self, key: Keyword) -> u64 {
        self.0.get(key).as_number().unwrap_or_default() as u64
    }

    pub fn revn(&self) -> u64 {
        self.number(Keyword::new("revn"))
    }

    pub fn vern(&self) -> u64 {
        self.number(Keyword::new("vern"))
    }
}

fn read(path: &Path) -> Result<Value> {
    let source = BufReader::with_capacity(1 << 20, File::open(path)?);
    transit::read_from(source, &mut Pool::default()).map_err(|why| anyhow::anyhow!("what the server says cannot be read: {why}"))
}

impl Server {
    pub fn new(account: Account, clock: Clock, say: Box<Say>) -> Result<Self> {
        let door = Arc::new(Door::new(account)?);
        Ok(Self { door, clock, say })
    }

    /// The same door for another thread.
    pub(crate) fn door(&self) -> Arc<Door> {
        self.door.clone()
    }

    /// Whether it can be known who has a file open.
    pub fn has_session(&self) -> bool {
        self.door.account.session().is_some()
    }

    pub fn say(&self, text: &str) {
        (self.say)(text);
    }

    fn command(&self, name: &str, body: Body, take: Take) -> Result<Answer, Failed> {
        self.ask("POST", &format!("/api/rpc/command/{name}"), body, take)
    }

    /// A command, with its answer in memory.
    pub fn rpc(&self, name: &str, params: impl IntoIterator<Item = (&'static str, Value)>) -> Result<Value> {
        let params = Value::map(params.into_iter().map(|(key, value)| (Keyword::new(key), value)));
        let body = transit::write(&params).map_err(anyhow::Error::msg)?;
        let answer = self.command(name, Body::Text(body), Take::Text)?;
        if answer.text.is_empty() {
            return Ok(Value::Nil);
        }
        transit::read(&answer.text, &mut Pool::default()).map_err(|why| anyhow::anyhow!("what the server says of {name} cannot be read: {why}"))
    }

    /// A message that waits on the disk. It is the only one that changes a file.
    pub fn update(&self, message: &Path) -> Result<Value, Failed> {
        let answer = self.command("update-file", Body::File(message.to_owned()), Take::Text)?;
        // It took it, whatever it says.
        Ok(transit::read(&answer.text, &mut Pool::default()).unwrap_or_default())
    }

    /// A file as the server has it now, word by word, straight to the disk.
    pub fn file_to(&self, id: Uuid, path: &Path) -> Result<()> {
        let body = transit::write(&Value::map([(kw::ID, id.into())])).map_err(anyhow::Error::msg)?;
        self.command("get-file", Body::Text(body), Take::File(path.to_owned()))?;
        Ok(())
    }

    /// The same, open. What is on the disk goes away.
    pub fn file(&self, id: Uuid, by: &Path) -> Result<Value> {
        self.file_to(id, by)?;
        let file = read(by);
        let _ = std::fs::remove_file(by);
        file
    }

    /// The rows of a project.
    pub fn rows(&self, project: Uuid) -> Result<Vec<Row>> {
        let rows = self.rpc("get-project-files", [("project-id", project.into())])?;
        Ok(rows
            .items()
            .context("the server does not give the files of a project")?
            .iter()
            .cloned()
            .map(Row)
            .collect())
    }

    pub fn row(&self, project: Uuid, id: Uuid) -> Result<Option<Row>> {
        Ok(self.rows(project)?.into_iter().find(|row| row.0.get(kw::ID).as_uuid() == Some(id)))
    }

    /// Which Penpot is there now, or `None` if it does not say: a newer one may give the same file in another way.
    pub fn build(&self) -> Result<Option<String>> {
        Ok(self.ask("HEAD", "/", Body::Nothing, Take::Text)?.build)
    }
}

/// Writes a value as the server takes it, and gives its bytes.
pub fn write(value: &Value, path: &Path) -> Result<u64> {
    let mut sink = BufWriter::with_capacity(1 << 20, File::create(path).with_context(|| path.display().to_string())?);
    transit::write_to(value, &mut sink).map_err(anyhow::Error::msg)?;
    sink.flush()?;
    Ok(sink.get_ref().metadata()?.len())
}
