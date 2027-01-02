// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the notifications go through: alone, or hidden when the address says so.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::server::provider;

const CONNECT: Duration = Duration::from_secs(10);

pub enum Stream {
    Plain(TcpStream),
    Hidden(Box<StreamOwned<ClientConnection, TcpStream>>),
}

/// Ends a connection from another thread.
pub struct Cut(TcpStream);

impl Cut {
    pub fn cut(&self) {
        // One that ended already is what was wanted.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

fn hidden(host: &str, of: TcpStream) -> Result<Stream> {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned())?;
    let connection = ClientConnection::new(Arc::new(config), name)?;
    Ok(Stream::Hidden(Box::new(StreamOwned::new(connection, of))))
}

impl Stream {
    /// `quiet`: how long a read waits at most.
    pub fn open(host: &str, port: u16, is_hidden: bool, quiet: Duration) -> Result<(Self, Cut)> {
        let host = host.trim_matches(['[', ']']);
        let mut last = None;
        for address in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, CONNECT) {
                Ok(stream) => {
                    stream.set_read_timeout(Some(quiet))?;
                    stream.set_write_timeout(Some(quiet))?;
                    stream.set_nodelay(true)?;
                    let cut = Cut(stream.try_clone()?);
                    let stream = if is_hidden { hidden(host, stream)? } else { Self::Plain(stream) };
                    return Ok((stream, cut));
                }
                Err(error) => last = Some(error),
            }
        }
        Err(last.context("the server has no address")?.into())
    }
}

impl Read for Stream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.read(into),
            Self::Hidden(stream) => stream.read(into),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.write(bytes),
            Self::Hidden(stream) => stream.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Hidden(stream) => stream.flush(),
        }
    }
}
