// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a file says of itself. Penpot writes it before the data, so that some KB are enough to know it.

use std::fs::File;
use std::io::{Read as _, Take};
use std::path::Path;

use anyhow::Result;
use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::transit;
use penpot_sync_engine::value::{Pool, Value};

/// Where the data begins. A word of transit is whole the first time that it is there.
const DATA: &[u8] = b",\"~:data\",";
const MOST: u64 = 256 * 1024;

fn start(path: &Path) -> Result<Vec<u8>> {
    let mut source: Take<File> = File::open(path)?.take(MOST);
    let mut bytes = Vec::new();
    source.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Everything before the data, if all that is asked of a file is there.
fn short(bytes: &[u8], id: Uuid) -> Option<Value> {
    let end = bytes.windows(DATA.len()).position(|window| window == DATA)?;
    let text = format!("{}]", std::str::from_utf8(&bytes[..end]).ok()?);
    let head = transit::read(&text, &mut Pool::default()).ok()?;
    let needed = ["name", "revn", "vern", "project-id", "team-id", "modified-at"];
    let is_whole = needed.iter().all(|key| !head.get(Keyword::new(key)).is_nil());
    (is_whole && head.get(kw::ID).as_uuid() == Some(id)).then_some(head)
}

/// What the text of a file says of it. One that is written in another way is read whole.
pub fn head(path: &Path, id: Uuid) -> Result<Value> {
    match short(&start(path)?, id) {
        Some(head) => Ok(head),
        None => super::read(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"["^ ","~:name","John","~:revn",3,"~:vern",0,"~:project-id","~u00000000-0000-0000-0000-000000000002","~:team-id","~u00000000-0000-0000-0000-000000000003","~:modified-at","~m1700000000000","~:id","~u00000000-0000-0000-0000-000000000001","~:data",["^ ","~:pages",["#;

    fn file(n: u32) -> Uuid {
        Uuid::parse(&format!("00000000-0000-0000-0000-{n:012}")).unwrap()
    }

    #[test]
    fn the_data_is_not_read() {
        let head = short(FILE.as_bytes(), file(1)).unwrap();
        assert_eq!(head.get(Keyword::new("name")).as_text(), Some("John"));
    }

    #[test]
    fn one_that_lacks_something_or_is_another_is_not_taken() {
        assert!(short(FILE.as_bytes(), file(2)).is_none());
        assert!(short(FILE.replace("team-id", "other").as_bytes(), file(1)).is_none());
        assert!(short(b"[]", file(1)).is_none());
    }
}
