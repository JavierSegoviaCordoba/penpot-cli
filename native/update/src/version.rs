// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What this program is, for whoever calls it: `--version`.

/// Goes up when the job or the answer change so that who knows the one of before would not understand them.
pub const PROTOCOL: u32 = 1;
/// The Penpot whose work this program does.
pub const PENPOT: &str = "2.20.0";

/// A line of JSON.
pub fn line() -> String {
    let program = env!("CARGO_PKG_VERSION");
    serde_json::json!({ "program": program, "protocol": PROTOCOL, "penpot": PENPOT }).to_string()
}
