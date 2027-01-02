// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Who asks. It comes from the environment, or from the file that `penpot-cli login` wrote, and it never goes to an error, a line or a file of another one.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Map, Value as Json};

#[derive(Clone, Default)]
struct Known {
    url: String,
    token: Option<String>,
    session: Option<String>,
    /// Everything that the file says, to write it again.
    all: Map<String, Json>,
    /// When the file was written.
    at: Option<SystemTime>,
}

pub struct Account {
    file: Option<PathBuf>,
    known: Mutex<Known>,
}

/// Nothing of it is ever said.
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Account")
    }
}

fn from_environment(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn written(file: &Path) -> Result<SystemTime> {
    fs::metadata(file)
        .and_then(|about| about.modified())
        .map_err(|_| anyhow!("refused: there is no account; `penpot-cli login <server>` first"))
}

fn read(file: &Path) -> Result<Known> {
    let at = Some(written(file)?);
    // What is wrong in it is not said: the error could have a piece of it.
    let all: Map<String, Json> = fs::read(file)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .ok_or_else(|| anyhow!("refused: the file of the account cannot be read"))?;
    let text = |name| {
        all.get(name)
            .and_then(Json::as_str)
            .filter(|text: &&str| !text.is_empty())
            .map(str::to_owned)
    };
    Ok(Known {
        url: text("url").unwrap_or_default(),
        token: text("token"),
        session: text("session"),
        at,
        all,
    })
}

impl Account {
    pub fn from_environment() -> Result<Self> {
        let file = from_environment("PENPOT_CLI_ACCOUNT").map(PathBuf::from);
        let known = match &file {
            Some(file) => read(file)?,
            None => Known {
                url: from_environment("PENPOT_CLI_SERVER").unwrap_or_default(),
                token: from_environment("PENPOT_CLI_TOKEN"),
                session: from_environment("PENPOT_CLI_SESSION"),
                ..Known::default()
            },
        };
        if known.url.is_empty() {
            bail!("refused: no server is said");
        }
        if known.token.is_none() && known.session.is_none() {
            bail!("refused: there is no account; `penpot-cli login <server>` first");
        }
        Ok(Self {
            file,
            known: Mutex::new(known),
        })
    }

    /// Read again when somebody wrote it.
    fn now(&self) -> Result<MutexGuard<'_, Known>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(file) = &self.file
            && known.at != Some(written(file)?)
        {
            *known = read(file)?;
        }
        Ok(known)
    }

    pub fn url(&self) -> Result<String> {
        Ok(self.now()?.url.trim_end_matches('/').to_owned())
    }

    /// The header that says who asks: the access token or, without one, the session.
    pub(super) fn who(&self) -> Result<(&'static str, String)> {
        let known = self.now()?;
        Ok(match &known.token {
            Some(token) => ("authorization", format!("Token {token}")),
            None => ("cookie", known.session.clone().unwrap_or_default()),
        })
    }

    /// The notifications take the session of a person, not an access token.
    pub fn session(&self) -> Option<String> {
        self.now().ok()?.session.clone()
    }

    /// The server gives a new session from time to time. It is kept at once, as other programs read it.
    pub(super) fn keep_session<'a>(&self, mut cookies: impl Iterator<Item = &'a str>) -> Result<()> {
        let is_session = |cookie: &&str| cookie.starts_with("auth-token=");
        let first = |cookie: &'a str| cookie.split(';').next().unwrap_or_default();
        let Some(new) = cookies.by_ref().map(first).find(is_session) else {
            return Ok(());
        };
        let mut known = self.now()?;
        if new == "auth-token=" || known.session.is_none() || known.session.as_deref() == Some(new) {
            return Ok(());
        }
        known.session = Some(new.to_owned());
        if let Some(file) = &self.file {
            known.all.insert("session".into(), new.into());
            write(file, &known.all).context("the new session cannot be kept")?;
            known.at = Some(written(file)?);
        }
        Ok(())
    }
}

/// Only for the user of the computer.
fn write(file: &Path, all: &Map<String, Json>) -> Result<()> {
    let mut new = file.as_os_str().to_owned();
    new.push(format!(".{}", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut text = Vec::new();
    let format = serde_json::ser::PrettyFormatter::with_indent(b" ");
    serde::Serialize::serialize(all, &mut serde_json::Serializer::with_formatter(&mut text, format))?;
    std::io::Write::write_all(&mut options.open(&new)?, &text)?;
    fs::rename(&new, file)?;
    Ok(())
}
