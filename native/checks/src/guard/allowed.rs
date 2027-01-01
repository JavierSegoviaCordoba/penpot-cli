// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What a command may change: in some layers, because it was asked for, or anywhere, because it is allowed by its name.

use penpot_sync_engine::cljs::Uuid;
use rustc_hash::FxHashMap;

use super::Problem;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Content,
    Layers,
    Links,
    Order,
    Texts,
    Names,
    Hidden,
    Components,
    Tokens,
    Sizes,
    Outside,
}

const ALL: [(Kind, &str); 11] = [
    (Kind::Content, "content"),
    (Kind::Layers, "layers"),
    (Kind::Links, "links"),
    (Kind::Order, "order"),
    (Kind::Texts, "texts"),
    (Kind::Names, "names"),
    (Kind::Hidden, "hidden"),
    (Kind::Components, "components"),
    (Kind::Tokens, "tokens"),
    (Kind::Sizes, "sizes"),
    (Kind::Outside, "outside"),
];

impl Kind {
    pub fn name(self) -> &'static str {
        ALL[self as usize].1
    }

    pub fn of(name: &str) -> Option<Self> {
        ALL.iter().find(|(_, known)| *known == name).map(|(kind, _)| *kind)
    }
}

/// The kinds that a command changes on purpose in each layer.
#[derive(Clone, Debug, Default)]
pub struct Asked(FxHashMap<Uuid, Vec<Kind>>);

impl Asked {
    pub fn add(&mut self, layer: Uuid, kind: Kind) {
        self.0.entry(layer).or_default().push(kind);
    }

    pub fn has(&self, layer: Uuid, kind: Kind) -> bool {
        self.0.get(&layer).is_some_and(|kinds| kinds.contains(&kind))
    }
}

/// What may happen anywhere: a kind, `layers:NAME`, only the layers with that name and what is inside, or `content:TEXT`, only that text.
#[derive(Clone, Debug, Default)]
pub struct Allow(Vec<String>);

impl Allow {
    /// `None` when it is not something that can be allowed.
    pub fn add(&mut self, written: &str) -> Option<()> {
        let known = Kind::of(written).is_some() || written.starts_with("layers:") || written.starts_with("content:");
        known.then(|| self.0.push(written.to_owned()))
    }

    fn has(&self, kind: Kind, name: &str) -> bool {
        self.0.iter().any(|allowed| {
            let rest = allowed.strip_prefix(kind.name()).and_then(|rest| rest.strip_prefix(':'));
            rest == Some(name)
        })
    }

    pub fn allows(&self, problem: &Problem) -> bool {
        self.0.iter().any(|allowed| allowed == problem.kind.name())
            || match problem.kind {
                Kind::Content => self.has(Kind::Content, problem.gone.as_deref().unwrap_or_default()),
                Kind::Layers => problem.inside.iter().any(|name| self.has(Kind::Layers, name)),
                _ => false,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_in_the_order_of_the_kinds() {
        assert!(ALL.iter().enumerate().all(|(at, (kind, _))| *kind as usize == at));
    }

    #[test]
    fn what_is_not_known_is_not_allowed() {
        let mut allow = Allow::default();
        assert!(allow.add("texts").is_some());
        assert!(allow.add("content:Sample text").is_some());
        assert!(allow.add("everything").is_none());
    }
}
