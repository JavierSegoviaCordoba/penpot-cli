// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The texts of the copies whose alignment a person chose have it again: `carry-align!` of `penpot-cli.carrying`.

use anyhow::Result;
use penpot_checks::design::Design;
use penpot_checks::keep::aligned::Alignments;
use penpot_renderer::page::resize_texts;
use penpot_sync_engine::cljs::{Uuid, kw};
use penpot_sync_engine::value::Value;

use crate::by_hand::edit;
use crate::open::Open;

/// `update-paragraph-attrs`, for the alignment.
fn aligned(content: &Value, align: &str) -> Value {
    let Value::Map(node) = content else {
        return content.clone();
    };
    let mut node = node.as_ref().clone();
    if let Some(children) = content.get(kw::CHILDREN).items().filter(|children| !children.is_empty()) {
        node.set(kw::CHILDREN, Value::vector(children.iter().map(|child| aligned(child, align)).collect()));
    }
    if content.get(kw::TYPE).as_text() == Some("paragraph") {
        node.set(kw::TEXT_ALIGN, align);
    }
    Value::Map(node.into())
}

impl Open<'_> {
    /// The texts that have theirs again. `before`: the file before the sync.
    pub fn align_again(&mut self, before: &Design) -> Result<Vec<Uuid>> {
        let all = Alignments::of(before);
        let mut done = Vec::new();
        for page in 0..self.pages.len() {
            let Some(old) = before.page(self.id, self.pages[page].id) else {
                continue;
            };
            let lost = all.lost(old, &self.pages[page].objects);
            if lost.is_empty() {
                continue;
            }
            self.go_to(page)?;
            let (stage, mut layers) = self.split(page);
            let mut texts = Vec::new();
            for (id, align) in lost {
                let Some(text) = layers.objects.get(id) else {
                    continue;
                };
                let content = aligned(&text.get(kw::CONTENT), &align);
                edit(&mut layers, id, kw::CONTENT, content)?;
                texts.push(id);
            }
            stage.update(layers.objects)?;
            resize_texts(stage, &mut layers, &texts)?;
            self.write_positions()?;
            done.extend(texts);
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use penpot_sync_engine::value::Map;

    use super::*;

    #[test]
    fn only_the_paragraphs_have_an_alignment() {
        let node = |kind: &str, children: Vec<Value>| {
            let mut node = Map::default();
            node.set(kw::TYPE, kind);
            node.set(kw::CHILDREN, Value::vector(children));
            Value::Map(node.into())
        };
        let span = Value::map([(kw::TEXT, Value::from("John Doe"))]);
        let content = aligned(&node("root", vec![node("paragraph", vec![span.clone()])]), "right");
        assert!(content.get(kw::TEXT_ALIGN).is_nil());
        let paragraph = content.get(kw::CHILDREN).items().unwrap()[0].clone();
        assert_eq!(paragraph.get(kw::TEXT_ALIGN).as_text(), Some("right"));
        assert_eq!(paragraph.get(kw::CHILDREN).items().unwrap()[0], span);
    }
}
