// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What Node got from the renderer, got here too. `tapes/small.tape` is written by `node/proof.mjs`. It needs `npm run build`.

use std::path::Path;
use std::sync::LazyLock;

use penpot_renderer::module::Code;
use penpot_renderer::renderer::Renderer;
use penpot_renderer::tape::{self, Answer, Step};

static CODE: LazyLock<Code> = LazyLock::new(|| {
    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/native/renderer");
    Code::open(&build, Path::new(env!("CARGO_TARGET_TMPDIR"))).unwrap()
});

fn small() -> Vec<Step> {
    tape::read(&include_bytes!("tapes/small.tape")[..]).unwrap()
}

#[test]
fn boards_and_texts_are_the_ones_of_node() {
    let played = tape::play(&mut Renderer::start(&CODE).unwrap(), &small()).unwrap();
    assert!(played.different.is_empty(), "{:?}", played.different);
    assert_eq!((played.answers, played.other_order), (11, 0));
}

#[test]
fn another_number_is_seen() {
    let mut steps = small();
    let Some(Answer::Bytes(size)) = steps
        .iter_mut()
        .find(|step| step.call == "get_text_dimensions")
        .and_then(|step| step.answer.as_mut())
    else {
        panic!("the tape measures no text")
    };
    size[0] ^= 1;
    assert_eq!(tape::play(&mut Renderer::start(&CODE).unwrap(), &steps).unwrap().different.len(), 1);
}

#[test]
fn a_call_that_fails_says_why_and_the_renderer_goes_on() {
    let mut renderer = Renderer::start(&CODE).unwrap();
    renderer.call("init_headless", &[0.0, 0.0]).unwrap();
    let why = renderer.call("propagate_modifiers", &[0.0]).unwrap_err().to_string();
    assert!(why.contains("Buffer is not initialized"), "{why}");
    renderer.call("use_shape", &[0.0; 4]).unwrap();
}

#[test]
fn what_needs_a_screen_is_an_error() {
    let mut renderer = Renderer::start(&CODE).unwrap();
    let why = renderer.call("init", &[10.0, 10.0]).unwrap_err().to_string();
    assert!(why.contains("it does not have here"), "{why}");
}
