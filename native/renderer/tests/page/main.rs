// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A page given by this crate to the renderer, against what the program with the code of Penpot gave for the same page (`node/transit.mjs` and a tape).
//! `PENPOT_DESIGN=<folder>` is another one: `page.transit`, `app.tape` and, when it was recorded with them, its `fonts`.

mod booleans;
mod given;
mod moving;
mod whole;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use penpot_renderer::fonts::{Catalog, Source};
use penpot_renderer::module::Code;
use penpot_renderer::page::{Ask, Rounding, Stage, clean_layer};
use penpot_renderer::renderer::Heard;
use penpot_renderer::tape::{self, Answer, Step};
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::model::{File, Objects, tree};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Matrix, Pool};

static BUILD: LazyLock<PathBuf> = LazyLock::new(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/native/renderer"));
static CODE: LazyLock<Code> = LazyLock::new(|| Code::open(&BUILD, Path::new(env!("CARGO_TARGET_TMPDIR"))).unwrap());
static CATALOG: LazyLock<Catalog> = LazyLock::new(|| Catalog::read(&std::fs::read_to_string(BUILD.join("google-fonts.json")).unwrap(), &[]).unwrap());
static DESIGN: LazyLock<PathBuf> = LazyLock::new(|| {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/design");
    std::env::var_os("PENPOT_DESIGN").map_or(own, PathBuf::from)
});

fn page() -> Objects {
    let text = std::fs::read_to_string(DESIGN.join("page.transit")).unwrap();
    let file = File::new(transit::read(&text, &mut Pool::default()).unwrap()).unwrap();
    let mut page = file.containers().next().unwrap().objects.clone();
    // That program gives every layer with its numbers cleaned.
    let cleaned: Vec<_> = tree::with_children_ids(&page, Uuid::ZERO)
        .into_iter()
        .filter_map(|id| clean_layer(page.get(id)?))
        .collect();
    for layer in cleaned {
        page.set(layer.id(), layer);
    }
    page
}

fn tape() -> Vec<Step> {
    let file = std::fs::File::open(DESIGN.join("app.tape")).unwrap();
    tape::read(std::io::BufReader::new(file)).unwrap()
}

fn stage(page: &Objects) -> Stage<'static> {
    let mut stage = Stage::new(&CODE, &CATALOG).unwrap();
    let fonts = DESIGN.join("fonts");
    if fonts.exists() {
        let read = |_: &_, source: &Source| {
            let (Source::Builtin(name) | Source::Google(name) | Source::Custom(name)) = source;
            let name = name.trim_start_matches("https://fonts.gstatic.com/s/").replace('/', "-");
            Ok(std::fs::read(fonts.join(name))?)
        };
        stage.add_fonts(&[page], read).unwrap();
    }
    stage
}

fn heard(step: &Step) -> Heard {
    Heard {
        call: step.call.clone(),
        numbers: step.numbers.clone(),
        given: step.given.clone(),
    }
}

/// From the first layer that is given to the first thing that is asked.
fn loading(steps: &[Step]) -> Vec<Heard> {
    let start = steps.iter().position(|step| step.call == "init_shapes_pool").unwrap() + 1;
    let asks = |step: &Step| ["get_text_dimensions", "propagate_modifiers"].contains(&step.call.as_str());
    let end = steps.iter().position(asks).unwrap();
    steps[start..end].iter().map(heard).collect()
}

#[test]
fn every_layer_is_given_as_penpot_does() {
    let page = page();
    let mut stage = stage(&page);
    stage.renderer().hear();
    stage.load(&page).unwrap();
    assert_given(&stage.renderer().hear(), &loading(&tape()));
}

/// The same layers with the same bytes.
fn assert_given(ours: &[Heard], theirs: &[Heard]) {
    let (mut ours, theirs) = (given::by_layer(ours), given::by_layer(theirs));
    ours.remove(&Vec::new()); // what is not of a layer
    let ids = |given: &given::Given| given.keys().map(|one| id(one).to_string()).collect::<Vec<_>>();
    assert_eq!(ids(&ours), ids(&theirs));
    for (one, ours) in &ours {
        assert_eq!(*ours, theirs[one], "{}", id(one));
    }
}

fn id(bytes: &[u8]) -> Uuid {
    let word = |at: usize| u128::from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()));
    Uuid::from_u128(word(0) << 96 | word(4) << 64 | word(8) << 32 | word(12))
}

fn floats<const N: usize>(bytes: &[u8]) -> [f64; N] {
    std::array::from_fn(|i| f64::from(f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap())))
}

fn matrix(bytes: &[u8]) -> Matrix {
    let [a, b, c, d, e, f] = floats(bytes);
    Matrix { a, b, c, d, e, f }
}

/// What a layout was asked and what moved.
#[allow(clippy::type_complexity)]
fn layout(step: &Step) -> (Vec<(Uuid, Ask)>, Vec<(Uuid, Matrix)>) {
    let Some(Answer::Moved(moved)) = &step.answer else { panic!("no layout") };
    let moved = moved[4..].chunks(40).map(|one| (id(one), matrix(&one[16..]))).collect();
    let ask = |one: &[u8]| (id(one), if one[40] == 1 { Ask::Transform(matrix(&one[16..])) } else { Ask::LayOut });
    (step.given.as_ref().unwrap().chunks(44).map(ask).collect(), moved)
}

/// The same layers with the same numbers. In Penpot they come in any order.
fn assert_same(ours: &[(Uuid, Matrix)], mut theirs: Vec<(Uuid, Matrix)>) {
    let place = |id: &Uuid| ours.iter().position(|(one, _)| one == id);
    theirs.sort_by_key(|(id, _)| place(id));
    assert_eq!(ours.len(), theirs.len());
    let different: Vec<_> = ours.iter().zip(&theirs).filter(|(a, b)| a != b).collect();
    assert!(
        different.is_empty(),
        "{} different, as {:#?}",
        different.len(),
        &different[..different.len().min(3)]
    );
}

#[test]
fn texts_and_layouts_are_the_ones_of_penpot() {
    let (mut page, tape) = (page(), tape());
    let mut stage = stage(&page);
    stage.load(&page).unwrap();
    let mut layouts = tape.iter().enumerate().filter(|(_, step)| step.call == "propagate_modifiers");
    let (first, step) = layouts.next().unwrap();
    let mut measured = 0;
    for pair in tape[..first].windows(2).filter(|pair| pair[1].call == "get_text_dimensions") {
        let text: Vec<u8> = pair[0].numbers.iter().flat_map(|word| (*word as i64 as u32).to_le_bytes()).collect();
        let Some(Answer::Bytes(bytes)) = &pair[1].answer else {
            panic!("no size")
        };
        assert_eq!(stage.measure(id(&text)).unwrap(), Some(floats::<2>(bytes)), "{}", id(&text));
        measured += 1;
    }
    let (asked, theirs) = layout(step);
    let ours = stage.lay_out(&asked, Rounding::WholePoints).unwrap();
    println!("{measured} texts, {} asked, {} moved", asked.len(), ours.len());
    assert_same(&ours, theirs);

    // The layers after it, with the geometry of the engine, and the boards laid out again.
    // Out of the page, Penpot works out the lines of a boolean with another code: what comes after them cannot be compared.
    if tree::with_children_ids(&page, Uuid::ZERO)
        .iter()
        .any(|id| page.get(*id).unwrap().kind() == Some(kw::BOOL))
    {
        return;
    }
    let mut before = first;
    for (at, step) in layouts {
        moving::apply(&mut page, &ours);
        stage.renderer().hear();
        stage.update(&page).unwrap();
        let given = tape[before + 1..at]
            .iter()
            .filter(|step| step.call != "free_bytes")
            .map(heard)
            .collect::<Vec<_>>();
        assert_given(&stage.renderer().hear(), &given);
        before = at;
        let (asked, theirs) = layout(step);
        let ours = stage.lay_out(&asked, Rounding::WholePoints).unwrap();
        println!("{} asked, {} moved", asked.len(), ours.len());
        assert_same(&ours, theirs);
    }
}
