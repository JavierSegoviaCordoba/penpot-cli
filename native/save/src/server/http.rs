// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One request and its whole answer. How long is waited for it is of `watched.rs`.

use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Result;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, SendBody};

use super::Account;

const TRANSIT: &str = "application/transit+json";
/// Of an error, what is said.
const MOST_SAID: usize = 400;

/// Somebody does not wait for it any more.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

pub enum Body {
    Nothing,
    Text(String),
    File(PathBuf),
}

/// Where the answer goes.
pub enum Take {
    Text,
    File(PathBuf),
}

#[derive(Debug, Default)]
pub struct Answer {
    pub text: String,
    /// What the server says of its version.
    pub build: Option<String>,
}

/// A request that ended in an error. It has its number when the server said something.
#[derive(Debug)]
pub struct Failed {
    pub status: Option<u16>,
    pub why: String,
}

pub struct Door {
    agent: Agent,
    pub account: Account,
}

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn check(&self) -> io::Result<()> {
        if self.0.load(Ordering::Relaxed) {
            Err(io::Error::other("nobody waits for it any more"))
        } else {
            Ok(())
        }
    }
}

/// What goes or comes ends when nobody waits for it, also in the middle of it.
struct Stoppable<R> {
    of: R,
    stop: Stop,
}

impl<R: Read> Read for Stoppable<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.stop.check()?;
        self.of.read(into)
    }
}

impl Failed {
    pub fn silent(why: impl Into<String>) -> Self {
        Self {
            status: None,
            why: why.into(),
        }
    }

    /// Whether it is what the server says. 502, 503 and 504 are of the door before it, when there is nobody behind.
    pub fn is_answer(&self) -> bool {
        self.status.is_some_and(|status| !matches!(status, 502..=504))
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Failed {}

fn broken(error: impl fmt::Display) -> Failed {
    Failed::silent(format!("no answer: {error}"))
}

/// The other one needs tools of C to be built.
#[expect(deprecated, reason = "it has no algorithms against quantum computers, and a server takes the others")]
pub fn provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

impl Door {
    pub fn new(account: Account) -> Result<Self> {
        let provider = Arc::new(provider());
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(provider)
            .root_certs(RootCerts::WebPki)
            .build();
        let config = Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .proxy(None)
            .tls_config(tls)
            .user_agent("penpot-cli")
            .build();
        Ok(Self {
            agent: config.into(),
            account,
        })
    }

    /// Whether Penpot itself answers now, not only the door before it: that one says 502 when there is nobody behind.
    pub fn is_there(&self, most: Duration) -> bool {
        let Ok(url) = self.account.url() else { return false };
        let request = self.agent.get(format!("{url}/readyz")).config().timeout_global(Some(most)).build();
        request.call().is_ok_and(|answer| answer.status().as_u16() < 500)
    }

    pub fn ask(&self, method: &str, path: &str, body: Body, take: &Take, stop: &Stop) -> Result<Answer, Failed> {
        let refused = |error: anyhow::Error| Failed::silent(error.to_string());
        let url = self.account.url().map_err(refused)?;
        let (who, value) = self.account.who().map_err(refused)?;
        let request = ureq::http::Request::builder().method(method).uri(format!("{url}{path}"));
        let request = request.header(who, value).header("accept", TRANSIT).header("content-type", TRANSIT);
        // What is wrong in a request could have the account in it.
        let odd = |_| Failed::silent("refused: the address of the server or the account cannot be used");
        let answer = match body {
            Body::Nothing => self.agent.run(request.body(()).map_err(odd)?),
            Body::Text(text) => self.agent.run(request.body(text).map_err(odd)?),
            Body::File(path) => {
                let file = File::open(path).map_err(broken)?;
                let request = request.header("content-length", file.metadata().map_err(broken)?.len());
                let body = SendBody::from_owned_reader(Stoppable {
                    of: file,
                    stop: stop.clone(),
                });
                self.agent.run(request.body(body).map_err(odd)?)
            }
        };
        let answer = answer.map_err(broken)?;
        let text = |name: &str| answer.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        let build = text("etag").or_else(|| text("last-modified"));
        let cookies = answer.headers().get_all("set-cookie").iter().filter_map(|cookie| cookie.to_str().ok());
        // Without it, the next request says it.
        let _ = self.account.keep_session(cookies);
        let status = answer.status().as_u16();
        let mut from = Stoppable {
            of: answer.into_body().into_with_config().limit(u64::MAX).reader(),
            stop: stop.clone(),
        };
        if !(200..300).contains(&status) {
            let mut said = Vec::new();
            let _ = from.take(64 << 10).read_to_end(&mut said);
            let said: String = String::from_utf8_lossy(&said).chars().take(MOST_SAID).collect();
            let name = path.rsplit('/').next().unwrap_or_default();
            return Err(Failed {
                status: Some(status),
                why: format!("{name} {status} {said}"),
            });
        }
        let mut answer = Answer { build, ..Answer::default() };
        match take {
            Take::Text => drop(from.read_to_string(&mut answer.text).map_err(broken)?),
            Take::File(path) => {
                let mut sink = BufWriter::with_capacity(1 << 20, File::create(path).map_err(broken)?);
                io::copy(&mut from, &mut sink).map_err(broken)?;
                sink.flush().map_err(broken)?;
            }
        }
        Ok(answer)
    }
}
