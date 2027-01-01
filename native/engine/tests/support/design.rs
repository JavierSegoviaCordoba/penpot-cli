// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! An invented page with many copies of the same card, as a server writes it.

use penpot_sync_engine::cljs::Uuid;

/// One layer, as transit inside of the text of a page.
fn layer(n: u64, copies: u64) -> String {
    let (id, parent, main) = (Uuid::numbered(n + 1), Uuid::numbered(n / 4), Uuid::numbered(n % copies + 1));
    let (x, y) = (n as f64 * 10.5, (n % 7) as f64 * 3.25);
    let (x2, y2) = (x + 100.0, y + 40.0);
    let point = |x: f64, y: f64| format!(r##"["~#point",["^ ","~:x",{x},"~:y",{y}]]"##);
    let corners = [point(x, y), point(x2, y), point(x2, y2), point(x, y2)].join(",");
    let identity = r##"["~#matrix",["^ ","~:a",1,"~:b",0,"~:c",0,"~:d",1,"~:e",0,"~:f",0]]"##;
    format!(
        r##"["~#shape",["^ ","~:id","~u{id}","~:parent-id","~u{parent}","~:frame-id","~u{parent}","~:shape-ref","~u{main}","~:name","Card","~:type","~:rect","~:x",{x},"~:y",{y},"~:width",100,"~:height",40,"~:selrect",["~#rect",["^ ","~:x",{x},"~:y",{y},"~:width",100,"~:height",40,"~:x1",{x},"~:y1",{y},"~:x2",{x2},"~:y2",{y2}]],"~:points",[{corners}],"~:transform",{identity},"~:transform-inverse",{identity},"~:fills",["~#penpot/fills",[["^ ","~:fill-color","#0a141e","~:fill-opacity",0.5]]],"~:strokes",[],"~:opacity",1,"~:r1",8,"~:r2",8,"~:r3",8,"~:r4",8,"~:applied-tokens",["^ ","~:fill","color.card"],"~:hidden",false]]"##
    )
}

pub fn page(layers: u64, copies: u64) -> String {
    let mut page = r##"["^ ","~:name","Cards","~:objects",["~#penpot/objects-map/v2",["^ ""##.to_owned();
    for n in 0..layers {
        let text = serde_json::to_string(&layer(n, copies)).expect("a text");
        page.push_str(&format!(r#","~u{}",{text}"#, Uuid::numbered(n + 1)));
    }
    page + "]]]"
}
