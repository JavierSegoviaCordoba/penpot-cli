// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What an update changes in a page that is not a layer: its background and its guides.

use std::sync::Arc;

use penpot_sync_engine::cljs::{Keyword, Uuid, kw};
use penpot_sync_engine::value::Value;

use crate::open::Leaf;

/// A page of the `:data` of a file.
pub fn page_of(data: &Value, page: Uuid) -> Value {
    let pages = data.get(kw::PAGES_INDEX);
    pages.as_map().map(|pages| pages.get(page).clone()).unwrap_or_default()
}

/// Puts it in the `:data` of the file.
pub fn put(data: &mut Value, page: &Leaf) {
    let Value::Map(data) = data else { return };
    let Value::Map(mut pages) = data.get(kw::PAGES_INDEX).clone() else {
        return;
    };
    let old = pages.get(page.id).clone();
    let Value::Map(mut new) = old.clone() else { return };
    let new_page = Arc::make_mut(&mut new);
    if let Some(color) = &page.background {
        new_page.set(Keyword::new("background"), color.as_str());
    }
    let key = Keyword::new("guides");
    if let Value::Map(mut guides) = new_page.get(key).clone() {
        for (id, guide) in page.guides.now(&old) {
            Arc::make_mut(&mut guides).insert(id.into(), guide);
        }
        new_page.set(key, Value::Map(guides));
    }
    Arc::make_mut(&mut pages).insert(page.id.into(), Value::Map(new));
    Arc::make_mut(data).set(kw::PAGES_INDEX, Value::Map(pages));
}

/// `:mod-page` and `:set-guide`. `old`: the page as it was.
pub fn changes(old: &Value, page: &Leaf) -> Vec<Value> {
    let painted = page.background.as_deref().map(|color| {
        Value::map([
            (kw::TYPE, Keyword::new("mod-page").into()),
            (kw::ID, page.id.into()),
            (Keyword::new("background"), color.into()),
        ])
    });
    let guides = page.guides.now(old).into_iter().map(|(id, guide)| {
        Value::map([
            (kw::TYPE, Keyword::new("set-guide").into()),
            (kw::PAGE_ID, page.id.into()),
            (kw::ID, id.into()),
            (Keyword::new("params"), guide),
        ])
    });
    painted.into_iter().chain(guides).collect()
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::transit;
    use penpot_sync_engine::value::Pool;

    use super::*;
    use crate::guides::Guides;

    const PAGES: &str = r#"["^ ","~:pages-index",["^ ","~u00000000-0000-0000-0000-000000000001",["^ ","~:name","Home","~:guides",["^ ",
        "~u00000000-0000-0000-0000-000000000003",["^ ","~:id","~u00000000-0000-0000-0000-000000000003","~:axis","~:x","~:position",10,
        "~:frame-id","~u00000000-0000-0000-0000-000000000004"]]],"~u00000000-0000-0000-0000-000000000002",["^ ","~:name","Other"]]]"#;

    #[test]
    fn a_page_gets_its_background_and_its_guides_and_the_others_stay() {
        let [page, other, guide] = [1, 2, 3].map(Uuid::from_u128);
        let mut data = transit::read(PAGES, &mut Pool::default()).unwrap();
        let old = page_of(&data, page);
        let mut guides = Guides::of(&old).unwrap();
        guides.put(&[(guide, 25.0)]);
        let leaf = Leaf {
            id: page,
            objects: Default::default(),
            changed: true,
            background: Some("#102030".to_owned()),
            guides,
        };
        let before = page_of(&data, other);
        put(&mut data, &leaf);
        let now = page_of(&data, page);
        assert_eq!(page_of(&data, other), before);
        assert_eq!(now.get(Keyword::new("background")).as_text(), Some("#102030"));
        let placed = now.get(Keyword::new("guides")).as_map().unwrap().get(guide).clone();
        assert_eq!(placed.get(Keyword::new("position")).as_number(), Some(25.0));
        let changes = changes(&old, &leaf);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[1].get(Keyword::new("params")), placed);
    }
}
