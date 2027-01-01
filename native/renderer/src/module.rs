// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The code of the renderer, compiled once. It is kept in a file, so that only the first start pays for it.

use std::path::Path;

use anyhow::{Context, Error, Result};
use wasmtime::{Config, Engine, Module};

use crate::glue::Names;

/// What a renderer needs to start. Cheap to share: each `Renderer` is an instance of its own, with its own shapes.
pub struct Code {
    pub(crate) engine: Engine,
    pub(crate) module: Module,
    pub(crate) names: Names,
}

pub fn engine() -> Result<Engine> {
    let mut config = Config::new();
    config.wasm_exceptions(true);
    Ok(Engine::new(&config)?)
}

impl Code {
    /// `wasm`: the renderer with the exceptions of today (see README.md).
    pub fn compile(wasm: &Path, javascript: &Path) -> Result<Self> {
        let engine = engine()?;
        let module = Module::from_file(&engine, wasm)
            .map_err(Error::from)
            .with_context(|| format!("compiling {}", wasm.display()))?;
        Ok(Self {
            engine,
            module,
            names: read_names(javascript)?,
        })
    }

    /// What `compile` gives, in the bytes that `load` reads.
    pub fn save(&self, file: &Path) -> Result<()> {
        std::fs::write(file, self.module.serialize()?)?;
        Ok(())
    }

    /// Opens what `save` wrote.
    ///
    /// # Safety
    /// The file is machine code that is run as it is: only one that `save` wrote here. Wasmtime refuses one of another version or computer.
    pub unsafe fn load(compiled: &Path, javascript: &Path) -> Result<Self> {
        let engine = engine()?;
        let module = unsafe { Module::deserialize_file(&engine, compiled) }
            .map_err(Error::from)
            .with_context(|| format!("opening {}", compiled.display()))?;
        Ok(Self {
            engine,
            module,
            names: read_names(javascript)?,
        })
    }
}

fn read_names(javascript: &Path) -> Result<Names> {
    Names::read(&std::fs::read_to_string(javascript).with_context(|| format!("reading {}", javascript.display()))?)
}
