// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The reasons name things by their id: here each one also gets its name, for the person who reads it.

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::model::{Container, ContainerId, File};
use penpot_sync_engine::value::Value;

const LENGTH: usize = 36;

fn name_of(value: &Value) -> Option<String> {
    value.get(kw::NAME).as_text().map(str::to_owned)
}

fn place(container: &Container, file: &File) -> Option<String> {
    let (ContainerId::Page(id) | ContainerId::Component(id)) = container.id;
    of_list(id, file)
}

/// A page, a component, a colour or a typography.
fn of_list(id: Uuid, file: &File) -> Option<String> {
    let lists = ["pages-index", "components", "colors", "typographies"];
    lists
        .into_iter()
        .find_map(|list| name_of(file.data(Keyword::new(list)).as_map()?.get(id)))
}

/// What has that id in a file: itself, one of its lists, or a layer.
fn name_in(id: Uuid, file: &File) -> Option<String> {
    if file.id == id {
        return name_of(&file.value);
    }
    let of_layer = || {
        file.containers().find_map(|container| {
            let layer = container.objects.get(id)?;
            Some(format!("{} > {}", place(container, file)?, layer.get(kw::NAME).as_text()?))
        })
    };
    of_list(id, file).or_else(of_layer)
}

/// `why` with the name of each id that `files` know: "Board > Label" (id).
pub fn named<'a>(why: &str, files: impl Iterator<Item = &'a File> + Clone) -> String {
    let (mut said, mut rest) = (String::new(), why);
    while let Some(letter) = rest.chars().next() {
        let id = rest.get(..LENGTH).and_then(|text| Some((text, Uuid::parse(text)?)));
        let found = id.and_then(|(text, id)| Some((text, files.clone().find_map(|file| name_in(id, file))?)));
        let taken = match found {
            Some((text, name)) => {
                said.push_str(&format!("\"{name}\" ({text})"));
                LENGTH
            }
            None => {
                said.push(letter);
                letter.len_utf8()
            }
        };
        rest = &rest[taken..];
    }
    said
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::transit;
    use penpot_sync_engine::value::Pool;

    use super::*;

    const PAGE: &str = "00000000-0000-0000-0000-000000000001";
    const LAYER: &str = "00000000-0000-0000-0000-000000000009";
    const OTHER: &str = "00000000-0000-0000-0000-000000000005";

    #[test]
    fn what_a_file_knows_gets_its_name() {
        let layer = format!(r#"["~#shape",["^ ","~:id","~u{LAYER}","~:name","Label"]]"#);
        let page = format!(r#"["^ ","~:name","Home","~:objects",["^ ","~u{LAYER}",{layer}]]"#);
        let data = format!(r#"["^ ","~:pages-index",["^ ","~u{PAGE}",{page}]]"#);
        let file = format!(r#"["^ ","~:id","~u00000000-0000-0000-0000-000000000007","~:name","Shop","~:data",{data}]"#);
        let file = File::new(transit::read(&file, &mut Pool::default()).unwrap()).unwrap();
        let said = named(&format!("el menú {LAYER} of {PAGE}, not {OTHER}"), [&file].into_iter());
        assert_eq!(said, format!("el menú \"Home > Label\" ({LAYER}) of \"Home\" ({PAGE}), not {OTHER}"));
    }
}
