// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a program gives to the renderer, layer by layer, without what does not change any place: colours, strokes, shadows, and the lines of a vector that
//! no boolean has. So what this crate gives can be compared with what the program with the code of Penpot gives.

use std::collections::{BTreeMap, BTreeSet};

use penpot_renderer::renderer::Heard;

type Id = Vec<u8>;
pub type Given = BTreeMap<Id, Vec<Heard>>;

const BOOL_KIND: u8 = 2;
const SELECT: &str = "use_shape";

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> &'a [u8] {
        let (taken, left) = self.0.split_at(size);
        self.0 = left;
        taken
    }

    fn u32(&mut self) -> usize {
        u32::from_le_bytes(self.take(4).try_into().unwrap()) as usize
    }
}

/// The calls of each layer. Its part of a batch is one of them.
pub fn by_layer(heard: &[Heard]) -> Given {
    let (mut given, mut now) = (Given::new(), Id::new());
    let mut in_bool = BTreeSet::new();
    for step in heard {
        match step.call.as_str() {
            "set_shapes_batch" => {
                for (id, record) in batch(step.given.as_ref().unwrap(), &mut in_bool) {
                    given.entry(id).or_default().push(record);
                }
            }
            SELECT => now = step.numbers.iter().flat_map(|word| (*word as i64 as u32).to_le_bytes()).collect(),
            "set_shape_svg_attrs" => {}
            call if call.contains("shape_path") && !in_bool.contains(&now) => {}
            "set_shape_text_content" => {
                let text = without_colours(step.given.as_ref().unwrap());
                given.entry(now.clone()).or_default().push(Heard {
                    given: Some(text),
                    ..step.clone()
                });
            }
            _ => given.entry(now.clone()).or_default().push(step.clone()),
        }
    }
    given
}

fn batch(bytes: &[u8], in_bool: &mut BTreeSet<Id>) -> Vec<(Id, Heard)> {
    let mut reader = Reader(bytes);
    let count = reader.u32();
    (0..count)
        .map(|_| {
            let size = reader.u32();
            let (id, record) = layer(&mut Reader(reader.take(size)), in_bool);
            let heard = Heard {
                call: "layer".to_owned(),
                numbers: Vec::new(),
                given: Some(record),
            };
            (id, heard)
        })
        .collect()
}

/// A record of `_set_shapes_batch`. The sections come in this order.
fn layer(record: &mut Reader, in_bool: &mut BTreeSet<Id>) -> (Id, Vec<u8>) {
    let mut kept = record.take(104).to_vec();
    let (id, parent) = (kept[..16].to_vec(), kept[16..32].to_vec());
    if kept[32] == BOOL_KIND || in_bool.contains(&parent) {
        in_bool.insert(id.clone());
    }
    kept[34] = 0; // the blend mode
    kept[40..44].fill(0); // the opacity
    let sections = record.u32();
    let mut section = |bit: usize, read: &dyn Fn(&mut Reader) -> Option<Vec<u8>>| {
        if sections & bit != 0
            && let Some(bytes) = read(record)
        {
            kept.push(bit.trailing_zeros() as u8);
            kept.extend(bytes);
        }
    };
    let fixed = |size: usize| move |reader: &mut Reader| Some(reader.take(size).to_vec());
    let skipped = |size: usize| {
        move |reader: &mut Reader| {
            reader.take(size);
            None
        }
    };
    section(0x01, &|reader| {
        let count = reader.u32();
        Some(reader.take(count * 16).to_vec())
    });
    section(0x02, &skipped(8));
    section(0x04, &skipped(8));
    section(0x08, &|reader| {
        let count = reader.u32();
        skipped(count * 24)(reader)
    });
    section(0x10, &fixed(4));
    section(0x20, &fixed(4));
    section(0x40, &fixed(4));
    section(0x100, &fixed(32));
    section(0x80, &fixed(40));
    (id, kept)
}

/// A paragraph: its pieces have 64 bytes each and then room for eight colours. The number of a font is another one each time that Penpot is compiled.
fn without_colours(text: &[u8]) -> Vec<u8> {
    let mut reader = Reader(text);
    let count = reader.u32();
    let mut kept = reader.take(12).to_vec();
    for _ in 0..count {
        let mut piece = reader.take(64).to_vec();
        piece[20..36].fill(0);
        piece[60..].fill(0);
        kept.extend(piece);
        reader.take(8 * 160);
    }
    kept.extend(reader.0);
    kept
}
