// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A file with the same id in layers of two pages, that Penpot does not make. Penpot finds a layer by its id in the page that is open, so what changes in
//! one of them changes the other now and then, and this program does not do it: the file is refused.

use anyhow::Result;
use penpot_sync_engine::cljs::Uuid;
use penpot_sync_engine::model::{ContainerId, File};
use rustc_hash::FxHashMap;

use crate::stopped::Stopped;

pub fn check(file: &File) -> Result<()> {
    let mut pages: FxHashMap<Uuid, Uuid> = FxHashMap::default();
    let pages_of_the_file = file.containers().filter_map(|container| match container.id {
        ContainerId::Page(page) => Some((page, &container.objects)),
        ContainerId::Component(_) => None,
    });
    for (page, id) in pages_of_the_file.flat_map(|(page, objects)| objects.ids().map(move |id| (page, id))) {
        if id == Uuid::ZERO {
            continue;
        }
        if let Some(other) = pages.insert(id, page) {
            return Err(Stopped::unsupported(format!(
                "the layer {id} is in two pages, {other} and {page}, with the same id, and what Penpot does then is not done yet"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::transit;
    use penpot_sync_engine::value::Pool;

    use super::*;

    const PAGE: &str =
        r#"["^ ","~:objects",["^ ","~u00000000-0000-0000-0000-000000000009",["~#shape",["^ ","~:id","~u00000000-0000-0000-0000-000000000009"]]]]"#;

    #[test]
    fn a_layer_in_two_pages_is_said_with_them() {
        let [one, two] = [1, 2].map(|number| format!("00000000-0000-0000-0000-00000000000{number}"));
        let file = |pages: &[&String]| {
            let pages: Vec<String> = pages.iter().map(|id| format!(r#""~u{id}",{PAGE}"#)).collect();
            let data = format!(r#"["^ ","~:pages-index",["^ ",{}]]"#, pages.join(","));
            let file = format!(r#"["^ ","~:id","~u00000000-0000-0000-0000-000000000007","~:data",{data}]"#);
            File::new(transit::read(&file, &mut Pool::default()).unwrap()).unwrap()
        };
        assert!(check(&file(&[&one])).is_ok());
        let why = check(&file(&[&one, &two])).unwrap_err().to_string();
        assert!([&one, &two].iter().all(|page| why.contains(page.as_str())), "{why}");
    }
}
