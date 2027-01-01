// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What the renderer asks of who runs it: 310 functions, 281 of them of WebGL. To lay out and to measure it needs its memory to grow, the
//! clock and a seed for its tables. The rest is refused with its name: if it is ever called, it is an error and not a wrong number.
//! Each one does what the JavaScript that comes with the renderer does in Node.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use wasmtime::{Caller, FuncType, Linker, Memory, format_err};

use crate::module::Code;

const PAGE: u64 = 65536;
const MAX_HEAP: u64 = 2_147_483_648;
/// The same one always. The renderer goes through its tables in an order that depends on it, and gives the layers that moved in that order:
/// in Node it is another one each time.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

pub struct Host {
    pub started: Instant,
    pub memory: Option<Memory>,
    /// What the renderer wrote in its console and was not read yet: the reason of a failure.
    pub said: String,
    pub seed: u64,
}

impl Host {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            memory: None,
            said: String::new(),
            seed: SEED,
        }
    }
}

fn memory(caller: &Caller<'_, Host>) -> wasmtime::Result<Memory> {
    caller
        .data()
        .memory
        .ok_or_else(|| format_err!("the memory of the renderer is not open yet"))
}

fn put(caller: &mut Caller<'_, Host>, at: u32, bytes: &[u8]) -> wasmtime::Result<()> {
    Ok(memory(caller)?.write(caller, at as usize, bytes)?)
}

fn get<const N: usize>(caller: &Caller<'_, Host>, at: u32) -> wasmtime::Result<[u8; N]> {
    let mut bytes = [0; N];
    memory(caller)?.read(caller, at as usize, &mut bytes)?;
    Ok(bytes)
}

pub fn link(code: &Code) -> Result<Linker<Host>> {
    let mut linker = Linker::new(&code.engine);
    for import in code.module.imports() {
        let (module, short) = (import.module(), import.name());
        let name = code.names.imports.get(short).map_or(short, String::as_str);
        match name {
            "_emscripten_resize_heap" => linker.func_wrap(module, short, resize_heap)?,
            "_emscripten_get_now" => linker.func_wrap(module, short, |caller: Caller<'_, Host>| milliseconds(caller.data()))?,
            "_emscripten_date_now" => linker.func_wrap(module, short, || since_1970().as_millis() as f64)?,
            "_clock_time_get" => linker.func_wrap(module, short, clock_time_get)?,
            "_random_get" => linker.func_wrap(module, short, random_get)?,
            "_environ_sizes_get" => linker.func_wrap(module, short, environ_sizes_get)?,
            "_environ_get" => linker.func_wrap(module, short, |_: u32, _: u32| 0i32)?,
            "_fd_write" => linker.func_wrap(module, short, fd_write)?,
            _ => refuse(&mut linker, module, short, name, import.ty().func())?,
        };
    }
    Ok(linker)
}

/// A function that layout and measures do not need.
fn refuse<'a>(linker: &'a mut Linker<Host>, module: &str, short: &str, name: &str, ty: Option<&FuncType>) -> wasmtime::Result<&'a mut Linker<Host>> {
    let ty = ty.ok_or_else(|| format_err!("the renderer asks for {name}, that is not a function"))?;
    let name = name.to_owned();
    linker.func_new(module, short, ty.clone(), move |_, _, _| {
        Err(format_err!("the renderer called {name}, that it does not have here"))
    })
}

fn since_1970() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn milliseconds(host: &Host) -> f64 {
    host.started.elapsed().as_secs_f64() * 1000.0
}

/// As `_emscripten_resize_heap`: 80 % more each time, 96 MiB over what is asked at most, so that the memory is as big as in Node.
fn resize_heap(mut caller: Caller<'_, Host>, asked: u32) -> wasmtime::Result<i32> {
    let (memory, asked) = (memory(&caller)?, u64::from(asked));
    if asked > MAX_HEAP {
        return Ok(0);
    }
    let old = memory.data_size(&caller) as u64;
    for cut in [1.0, 2.0, 4.0] {
        let more = ((old as f64 * (1.0 + 0.8 / cut)) as u64).min(asked + 100_663_296);
        let size = asked.max(more).next_multiple_of(PAGE).min(MAX_HEAP);
        if memory.grow(&mut caller, size.saturating_sub(old).div_ceil(PAGE)).is_ok() {
            return Ok(1);
        }
    }
    Ok(0)
}

fn clock_time_get(mut caller: Caller<'_, Host>, clock: i32, _precision: i64, to: u32) -> wasmtime::Result<i32> {
    let now = if clock == 0 { since_1970() } else { caller.data().started.elapsed() };
    put(&mut caller, to, &(now.as_nanos() as u64).to_le_bytes())?;
    Ok(0)
}

/// Xorshift64*, as in `node/seed.mjs`. Nothing secret comes from it: see `SEED`.
fn random_get(mut caller: Caller<'_, Host>, to: u32, size: u32) -> wasmtime::Result<i32> {
    let mut bytes = Vec::with_capacity(size as usize + 8);
    while bytes.len() < size as usize {
        let seed = &mut caller.data_mut().seed;
        *seed ^= *seed >> 12;
        *seed ^= *seed << 25;
        *seed ^= *seed >> 27;
        bytes.extend(seed.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes());
    }
    put(&mut caller, to, &bytes[..size as usize])?;
    Ok(0)
}

/// No variables at all. In Node there are some invented ones, as `HOME`.
fn environ_sizes_get(mut caller: Caller<'_, Host>, count: u32, size: u32) -> wasmtime::Result<i32> {
    put(&mut caller, count, &[0; 4])?;
    put(&mut caller, size, &[0; 4])?;
    Ok(0)
}

/// Its console is kept, for the message of an error.
fn fd_write(mut caller: Caller<'_, Host>, _file: i32, list: u32, count: u32, written: u32) -> wasmtime::Result<i32> {
    let mut total = 0;
    for i in 0..count {
        let (at, size) = (
            u32::from_le_bytes(get(&caller, list + i * 8)?),
            u32::from_le_bytes(get(&caller, list + i * 8 + 4)?),
        );
        let mut text = vec![0; size as usize];
        memory(&caller)?.read(&caller, at as usize, &mut text)?;
        caller.data_mut().said.push_str(&String::from_utf8_lossy(&text));
        total += size;
    }
    put(&mut caller, written, &total.to_le_bytes())?;
    Ok(0)
}
