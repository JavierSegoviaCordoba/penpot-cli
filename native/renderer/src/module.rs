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

fn engine() -> Result<Engine> {
    let mut config = Config::new();
    config.wasm_exceptions(true);
    Ok(Engine::new(&config)?)
}

impl Code {
    /// The renderer of the folder that `scripts/native-renderer.mjs` makes. Compiling it takes a second, so it is done once and what comes out is kept
    /// in `kept`, a folder that only this user writes in: it is machine code.
    pub fn open(folder: &Path, kept: &Path) -> Result<Self> {
        let engine = engine()?;
        let names = Names::read(&read(&folder.join("render-wasm.js"))?)?;
        let made_from = read(&folder.join("made-from.txt"))?;
        let file = kept.join(format!("render-wasm-{}.compiled", made_from.trim()));
        if file.exists() {
            // SAFETY: it is a file that the lines below wrote. Wasmtime refuses the one of another version of it or of another kind of processor.
            if let Ok(module) = unsafe { Module::deserialize_file(&engine, &file) } {
                return Ok(Self { engine, module, names });
            }
        }
        let wasm = folder.join("render-wasm.wasm");
        let module = Module::from_file(&engine, &wasm)
            .map_err(Error::from)
            .with_context(|| format!("compiling {}", wasm.display()))?;
        keep(&module.serialize()?, kept, &file);
        Ok(Self { engine, module, names })
    }
}

/// Several processes may come here at once: each one writes its own file and puts it in its place whole. When it cannot be kept, as a file in use in
/// Windows, nothing is lost but the second of the next time.
fn keep(compiled: &[u8], kept: &Path, file: &Path) {
    let own = kept.join(format!("render-wasm-{}.part", std::process::id()));
    let _ = std::fs::create_dir_all(kept)
        .and_then(|()| std::fs::write(&own, compiled))
        .and_then(|()| std::fs::rename(&own, file));
    let _ = std::fs::remove_file(&own);
}

fn read(file: &Path) -> Result<String> {
    std::fs::read_to_string(file).with_context(|| format!("reading {}: `npm run build` makes it", file.display()))
}
