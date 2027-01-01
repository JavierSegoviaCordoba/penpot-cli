// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The rules of a design, that are in a file of their own: {:drawn [component] :families [expression] :own [{:component :path :attrs}]}.

use penpot_sync_engine::cljs::Keyword;
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Value;
use regex::Regex;

use super::expression;

#[derive(Debug, Default)]
pub struct Rules {
    /// The components that are drawings, and take what their place gives them.
    pub drawn: Vec<String>,
    /// Two tokens that are the same without this part are as good one as the other.
    pub families: Vec<Regex>,
    pub own: Vec<OwnRule>,
}

/// The attributes that each screen chooses in some layers.
#[derive(Debug)]
pub struct OwnRule {
    pub component: Option<Regex>,
    pub path: Option<Regex>,
    pub attributes: Vec<Keyword>,
}

fn texts(list: &Value) -> Vec<String> {
    let items = list.items().unwrap_or_default();
    items.iter().filter_map(|item| Some(item.as_text()?.to_owned())).collect()
}

fn expression(rule: &Value, key: &str, around: impl Fn(&str) -> String) -> Result<Option<Regex>> {
    rule.get(Keyword::new(key))
        .as_text()
        .map(|written| expression::read(&around(written)))
        .transpose()
}

impl Rules {
    pub fn read(rules: &Value) -> Result<Self> {
        let of = |key| rules.get(Keyword::new(key));
        let own = of("own").items().unwrap_or_default().iter().map(OwnRule::read).collect::<Result<_>>()?;
        Ok(Self {
            drawn: texts(&of("drawn")),
            families: texts(&of("families"))
                .iter()
                .map(|family| expression::read(family))
                .collect::<Result<_>>()?,
            own,
        })
    }

    /// Whether the design chooses an attribute screen by screen in that layer. An empty path is the copy itself.
    pub fn leaves(&self, component: Option<&str>, path: &str, attribute: Keyword) -> bool {
        self.own
            .iter()
            .any(|rule| rule.attributes.contains(&attribute) && rule.is_about(component, path))
    }

    /// Whether two tokens only differ in what the design chooses, as the colour of a month.
    pub fn same_family(&self, one: &str, other: &str) -> bool {
        one != other
            && self.families.iter().any(|family| {
                let rest = family.replace(one, "");
                rest != one && rest == family.replace(other, "")
            })
    }
}

impl OwnRule {
    fn read(rule: &Value) -> Result<Self> {
        Ok(Self {
            component: expression(rule, "component", |written| format!("^({written})$"))?,
            path: expression(rule, "path", |written| format!("(^| > )({written})$"))?,
            attributes: texts(&rule.get(Keyword::new("attrs"))).iter().map(|name| Keyword::new(name)).collect(),
        })
    }

    fn is_about(&self, component: Option<&str>, path: &str) -> bool {
        self.component.as_ref().is_none_or(|is| component.is_some_and(|name| is.is_match(name)))
            && self.path.as_ref().is_none_or(|is| is.is_match(path))
    }
}
