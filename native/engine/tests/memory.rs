// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file takes in memory cannot grow unseen. Alone in its program, as it counts everything that the program asks for.

#[path = "support/counting.rs"]
mod counting;
#[path = "support/design.rs"]
mod design;

use penpot_sync_engine::transit::read_from;
use penpot_sync_engine::value::Pool;

#[global_allocator]
static COUNTING: counting::Counting = counting::Counting;

/// For each layer, the map of its page included. It was 209 when this was written, for 1,226 bytes of transit.
const MOST_FOR_A_LAYER: usize = 250;

#[test]
fn a_copy_costs_little_and_reading_it_nothing_more() {
    let layers = 20_000_usize;
    let page = design::page(layers as u64, 50);
    let before = counting::restart();
    let mut pool = Pool::default();
    let read = read_from(page.as_bytes(), &mut pool).unwrap();
    let peak = counting::peak() - before;
    drop(pool);
    let kept = counting::now() - before;
    let each = |bytes: usize| bytes / layers;
    println!(
        "{} bytes of transit, {} in memory, {} at the peak, for each layer",
        each(page.len()),
        each(kept),
        each(peak)
    );
    assert!(each(kept) < MOST_FOR_A_LAYER, "{kept} bytes");
    assert!(peak < kept * 2, "{peak} at the peak and {kept} after it");
    drop(read);
}
