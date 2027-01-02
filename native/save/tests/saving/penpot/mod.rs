// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A small Penpot of our own, over HTTP: it keeps files, makes the changes that it is given, counts the saves, and fails on purpose.

mod commands;
mod faults;
mod http;
mod notifications;
mod world;

use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::value::Value;

pub use faults::Fault;
pub use world::World;

pub struct Penpot {
    address: SocketAddr,
    world: Arc<Mutex<World>>,
}

fn lock(world: &Mutex<World>) -> MutexGuard<'_, World> {
    world.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Penpot {
    pub fn start(files: impl IntoIterator<Item = Value>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let world = Arc::new(Mutex::new(World::new(files)));
        let own = world.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let world = own.clone();
                std::thread::spawn(move || http::serve(stream, &world));
            }
        });
        Self { address, world }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        lock(&self.world)
    }

    /// What happens in the n-th time, from 1, that a command comes.
    pub fn fail(&self, command: &str, n: usize, fault: Fault) {
        self.world().faults.add(command, n, fault);
    }

    /// The file as it is now, whole.
    pub fn file(&self, id: Uuid) -> Value {
        self.world().files[&id].value()
    }
}
