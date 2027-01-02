// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Only reads: `as_before <file.transit>...` says whether the server of the environment has each file as it is there, to the last decimal.

use penpot_save::delta::{Delta, not_said};
use penpot_save::files::{Downloads, read};
use penpot_save::server::{Account, Clock, Server};
use penpot_save::state::State;
use penpot_save::workspace::Workspace;

fn main() -> anyhow::Result<()> {
    let server = Server::new(Account::from_environment()?, Clock::real(), Box::new(|_| ()))?;
    let workspace = Workspace::open()?;
    let downloads = Downloads {
        server: &server,
        cache: None,
        workspace: &workspace,
    };
    for path in std::env::args().skip(1) {
        let before = State::read(&read(path.as_ref())?)?;
        let now = State::read(&downloads.file(before.id()?)?)?;
        let delta = Delta::between(&before, &now);
        let others = not_said(&before, &now);
        let is_same = delta.is_exact() && others.is_empty();
        let said = if is_same { "the same" } else { "ANOTHER" };
        println!("{}: {said}, {} layers, others {others:?}", before.name(), delta.layers());
    }
    Ok(())
}
