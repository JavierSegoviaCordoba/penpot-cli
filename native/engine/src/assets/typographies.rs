// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The typographies of a library in a layer of text: `uses-library-typographies?` and `uses-library-typography?` of
//! `app.common.types.typography`, and the `update-node` of `generate-sync-shape :typographies` of `app.common.logic.libraries`.

use std::sync::Arc;

use crate::cljs::{Uuid, kw};
use crate::refused::{Refused, Result};
use crate::text::{equal, look, node_seq, transform_nodes};
use crate::value::{Map, Shape, Value};

/// `uses-library-typographies?`: whether the layer uses any typography of the library.
pub fn uses_library_typographies(shape: &Shape, library: Uuid) -> bool {
    any_typography(shape, library, |id| !id.is_nil())
}

/// `uses-library-typography?`: whether the layer uses that typography of the library.
pub fn uses_library_typography(shape: &Shape, library: Uuid, typography: Uuid) -> bool {
    any_typography(shape, library, |id| *id == Value::Uuid(typography))
}

fn any_typography(shape: &Shape, library: Uuid, right: impl Fn(&Value) -> bool) -> bool {
    let library = Value::Uuid(library);
    let linked = |part: &&Value| right(look(part, kw::TYPOGRAPHY_REF_ID)) && *look(part, kw::TYPOGRAPHY_REF_FILE) == library;
    shape.kind() == Some(kw::TEXT) && node_seq(&shape.get(kw::CONTENT)).iter().any(linked)
}

/// The layer with its `:content` as `sync_content` gives it. The `:position-data`, that Penpot takes away when the content changes,
/// is not touched here: that is another operation of `generate-sync-text-shape`.
///
/// The library is not looked at, as in Penpot: a part of the text with a typography of another library loses its link too.
pub fn sync_typographies(shape: &Shape, _library: Uuid, typographies: &Value) -> Result<Shape> {
    let mut shape = shape.clone();
    if let Some(content) = sync_content(&shape.get(kw::CONTENT), typographies)? {
        shape.set(kw::CONTENT, content);
    }
    Ok(shape)
}

/// The content of a text with the values that its typographies have now, and without the link to the ones that are not in
/// `typographies`, which is `:typographies` of the library. None when it is equal to the one before, and Penpot changes nothing.
pub fn sync_content(content: &Value, typographies: &Value) -> Result<Option<Value>> {
    let new = transform_nodes(content, &|node| update_node(node, typographies))?;
    Ok(if equal(&new, content)? { None } else { Some(new) })
}

/// `update-node`. Everything of the typography goes to the text, also its date, its path and the data of plugins.
fn update_node(node: &Value, typographies: &Value) -> Result<Option<Value>> {
    let Some(node) = node.as_map() else { return Ok(None) };
    let links = [kw::TYPOGRAPHY_REF_ID, kw::TYPOGRAPHY_REF_FILE].map(Value::Keyword);
    let mut new: Map = node.clone();
    if let Some(typography) = super::find(typographies, node.get(kw::TYPOGRAPHY_REF_ID))? {
        let entries = typography.as_map().and_then(Map::walk);
        let entries = entries.ok_or_else(|| Refused::new("a typography of the library is not a map that can be walked"))?;
        for (key, value) in entries {
            if !matches!(key.as_keyword(), Some(kw::NAME | kw::ID)) {
                new.insert(key.clone(), value.clone());
            }
        }
    } else if links.iter().any(|key| node.find(key).is_some()) {
        links.iter().for_each(|key| new.remove(key));
    } else {
        return Ok(None);
    }
    Ok(Some(Value::Map(Arc::new(new))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cljs::Keyword;

    fn library() -> Uuid {
        Uuid::numbered(1)
    }

    fn title() -> Uuid {
        Uuid::numbered(2)
    }

    fn typographies() -> Value {
        let found = Value::map([
            (kw::ID, title().into()),
            (kw::NAME, "Title".into()),
            (kw::FONT_SIZE, "30".into()),
            (kw::PATH, "Big".into()),
        ]);
        Value::Map(Arc::new([(Value::Uuid(title()), found)].into_iter().collect()))
    }

    fn part(id: Uuid, more: Vec<(Keyword, Value)>) -> Value {
        let link = [(kw::TYPOGRAPHY_REF_ID, id.into()), (kw::TYPOGRAPHY_REF_FILE, library().into())];
        Value::map([(kw::TEXT, "John Doe".into())].into_iter().chain(link).chain(more))
    }

    fn text(content: Value) -> Shape {
        [(kw::TYPE, kw::TEXT.into()), (kw::CONTENT, content)].into_iter().collect()
    }

    #[test]
    fn a_text_takes_all_of_the_typography_but_its_name_and_id() {
        let layer = text(part(title(), vec![(kw::FONT_SIZE, "14".into())]));
        let synced = sync_typographies(&layer, library(), &typographies()).unwrap();
        let expected = part(title(), vec![(kw::FONT_SIZE, "30".into()), (kw::PATH, "Big".into())]);
        assert_eq!(synced.get(kw::CONTENT), expected);
        assert!(sync_content(&expected, &typographies()).unwrap().is_none());
    }

    #[test]
    fn a_typography_that_is_gone_leaves_only_its_values() {
        let content = part(Uuid::numbered(9), vec![(kw::FONT_SIZE, "14".into())]);
        let expected = Value::map([(kw::TEXT, "John Doe".into()), (kw::FONT_SIZE, "14".into())]);
        assert_eq!(sync_content(&content, &typographies()).unwrap(), Some(expected));
    }

    #[test]
    fn who_uses_it() {
        let layer = text(part(title(), vec![]));
        assert!(uses_library_typographies(&layer, library()) && uses_library_typography(&layer, library(), title()));
        assert!(!uses_library_typographies(&layer, title()) && !uses_library_typography(&layer, library(), library()));
        let mut other = layer;
        other.set(kw::TYPE, kw::FRAME);
        assert!(!uses_library_typographies(&other, library()));
    }
}
