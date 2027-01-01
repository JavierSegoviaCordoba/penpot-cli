// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A renderer that runs: its functions by their names, and its memory.

use std::collections::HashMap;

use anyhow::{Context, Result, anyhow, bail};
use wasmtime::{Func, Instance, Memory, Store, Val, ValType};

use crate::host::{self, Host};
use crate::module::Code;

pub struct Renderer {
    store: Store<Host>,
    memory: Memory,
    functions: HashMap<String, Function>,
    heard: Option<Vec<Heard>>,
}

/// A call to the renderer, and what was written in its memory for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub call: String,
    pub numbers: Vec<f64>,
    pub given: Option<Vec<u8>>,
}

#[derive(Clone)]
struct Function {
    func: Func,
    takes: Vec<ValType>,
    gives: usize,
}

impl Renderer {
    /// Starts without a screen, as the exporter of Penpot does.
    pub fn start(code: &Code) -> Result<Self> {
        let mut store = Store::new(&code.engine, Host::new());
        let instance = host::link(code)?.instantiate(&mut store, &code.module)?;
        let memory = instance
            .exports(&mut store)
            .find_map(|export| export.into_memory())
            .context("the renderer gives no memory")?;
        store.data_mut().memory = Some(memory);
        let functions = functions(code, &mut store, instance)?;
        let mut renderer = Self {
            store,
            memory,
            functions,
            heard: None,
        };
        renderer.call("__wasm_call_ctors", &[])?;
        Ok(renderer)
    }

    /// Calls a function with numbers, each one in the type that it takes, as JavaScript does.
    pub fn call(&mut self, name: &str, numbers: &[f64]) -> Result<f64> {
        let Function { func, takes, gives } = self
            .functions
            .get(name)
            .with_context(|| format!("the renderer has no function {name}"))?
            .clone();
        if takes.len() != numbers.len() {
            bail!("{name} takes {} numbers and not {}", takes.len(), numbers.len());
        }
        if let Some(heard) = &mut self.heard {
            match heard.last_mut().filter(|last| last.call == "alloc_bytes") {
                Some(given) => (given.call, given.numbers) = (name.to_owned(), numbers.to_owned()),
                None => heard.push(Heard {
                    call: name.to_owned(),
                    numbers: numbers.to_owned(),
                    given: None,
                }),
            }
        }
        let given = takes
            .iter()
            .zip(numbers)
            .map(|(ty, number)| value(ty, *number))
            .collect::<Result<Vec<_>>>()?;
        let mut answer = [Val::I32(0)];
        let stack = self.stack()?;
        if let Err(cause) = func.call(&mut self.store, &given, &mut answer[..gives]) {
            return Err(self.failed(name, cause, &stack));
        }
        Ok(match answer[0] {
            Val::I32(number) => f64::from(number),
            Val::F32(bits) => f64::from(f32::from_bits(bits)),
            Val::F64(bits) => f64::from_bits(bits),
            _ => bail!("{name} answers something that is not a number"),
        })
    }

    /// Puts bytes where the next function that takes some looks for them.
    pub fn give(&mut self, bytes: &[u8]) -> Result<()> {
        let at = self.call("alloc_bytes", &[bytes.len() as f64])?;
        self.memory.write(&mut self.store, at as i32 as u32 as usize, bytes)?;
        if let Some(given) = self.heard.as_mut().and_then(|heard| heard.last_mut()) {
            given.given = Some(bytes.to_owned());
        }
        Ok(())
    }

    /// `size` bytes at a place that a function answered.
    pub fn read(&self, at: f64, size: usize) -> Result<&[u8]> {
        let at = at as i32 as u32 as usize;
        self.memory
            .data(&self.store)
            .get(at..at + size)
            .with_context(|| format!("{size} bytes at {at} are out of the memory of the renderer"))
    }

    /// How many things there are in a list that a function answered: its first four bytes.
    pub fn read_count(&self, at: f64) -> Result<usize> {
        let bytes = self.read(at, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    /// From now on every call is written down, until they are taken. It is for the tests, that compare them with the ones of Penpot.
    pub fn hear(&mut self) -> Vec<Heard> {
        self.heard.replace(Vec::new()).unwrap_or_default()
    }

    /// The memory that the renderer has asked for, in bytes. It never gives any back.
    pub fn memory_size(&self) -> usize {
        self.memory.data_size(&self.store)
    }

    /// Where its stack is now.
    fn stack(&mut self) -> Result<[Val; 1]> {
        let mut at = [Val::I32(0)];
        self.functions["emscripten_stack_get_current"].func.call(&mut self.store, &[], &mut at)?;
        Ok(at)
    }

    /// A call that fails leaves its part of the stack taken, so it is given back, as Penpot does; then the renderer can go on.
    fn failed(&mut self, name: &str, cause: wasmtime::Error, stack: &[Val]) -> anyhow::Error {
        self.store.take_pending_exception();
        if let Some(restore) = self.functions.get("_emscripten_stack_restore").cloned() {
            let _ = restore.func.call(&mut self.store, stack, &mut []);
        }
        let said = std::mem::take(&mut self.store.data_mut().said);
        anyhow!(
            "{name}: {cause:#}{}{}",
            if said.is_empty() { "" } else { "; the renderer said: " },
            said.trim_end()
        )
    }
}

fn functions(code: &Code, store: &mut Store<Host>, instance: Instance) -> Result<HashMap<String, Function>> {
    let mut functions = HashMap::with_capacity(code.names.exports.len());
    for (name, short) in &code.names.exports {
        let func = instance
            .get_func(&mut *store, short)
            .with_context(|| format!("the renderer has no {short}, that should be {name}: its files are of two versions"))?;
        let ty = func.ty(&*store);
        functions.insert(
            name.clone(),
            Function {
                func,
                takes: ty.params().collect(),
                gives: ty.results().len(),
            },
        );
    }
    Ok(functions)
}

/// A number of JavaScript as what WebAssembly takes: an integer goes around at 2³² and a float is rounded to the nearest one.
fn value(ty: &ValType, number: f64) -> Result<Val> {
    Ok(match ty {
        ValType::I32 => Val::I32(number as i64 as i32),
        ValType::F32 => Val::from(number as f32),
        ValType::F64 => Val::from(number),
        _ => bail!("the renderer takes a {ty}, that is not a number"),
    })
}
