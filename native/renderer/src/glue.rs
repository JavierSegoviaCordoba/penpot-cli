// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The real names of what the renderer takes and gives. Its build makes them short (`a.Fa`, `Uf`), other ones each time; the JavaScript
//! that comes with it says which is which.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};

#[derive(Debug, Default)]
pub struct Names {
    /// Short name of an import -> the function that the JavaScript gives for it.
    pub imports: HashMap<String, String>,
    /// Name of a function without its first `_` -> short name of the export.
    pub exports: HashMap<String, String>,
}

const IMPORTS: &str = "var wasmImports={";
const EXPORT: &str = "=wasmExports[\"";

impl Names {
    pub fn read(javascript: &str) -> Result<Self> {
        let start = javascript
            .find(IMPORTS)
            .context("the JavaScript of the renderer does not say its imports")?
            + IMPORTS.len();
        let end = javascript[start..].find('}').context("the imports of the renderer do not end")? + start;
        let imports = javascript[start..end]
            .split(',')
            .filter_map(|pair| pair.split_once(':'))
            .map(|(short, name)| (short.into(), name.into()))
            .collect();

        let mut exports = HashMap::new();
        for (at, _) in javascript.match_indices(EXPORT) {
            let Some(short) = javascript[at + EXPORT.len()..].split('"').next() else {
                continue;
            };
            if let Some(name) = name_before(&javascript[..at]) {
                exports.entry(name.into()).or_insert_with(|| short.into());
            }
        }
        ensure!(!exports.is_empty(), "the JavaScript of the renderer does not say its exports");
        Ok(Self { imports, exports })
    }
}

/// `…Module["_use_shape"]` or `…var ___wasm_call_ctors` -> the name, without one `_`.
fn name_before(text: &str) -> Option<&str> {
    let text = text.strip_suffix("\"]").unwrap_or(text);
    let start = text
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .map_or(0, |at| at + 1);
    text[start..].strip_prefix('_').filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_sides() {
        let names =
            Names::read(r#"var wasmImports={a:_fd_write,$b:_gl};var ___ctors=wasmExports["Pe"];var _use=Module["_use_shape"]=wasmExports["$e"];"#)
                .unwrap();
        assert_eq!(names.imports["$b"], "_gl");
        assert_eq!(names.exports["__ctors"], "Pe");
        assert_eq!(names.exports["use_shape"], "$e");
    }

    #[test]
    fn says_when_it_is_something_else() {
        assert!(Names::read("export default 1").is_err());
    }
}
