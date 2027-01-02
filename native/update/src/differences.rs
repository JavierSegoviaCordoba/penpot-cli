// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Where this program does on purpose something else than Penpot. Everything else has to end exactly as in Penpot: nothing is "corrected" without being
//! here, and nothing comes here before the owner of the project says yes.
//!
//! ## Agreed
//!
//! | Name | What Penpot does | What this program does | Why |
//! | --- | --- | --- | --- |
//! | `guides_in_every_page` | The guide of a board goes with it only in the page that is open; in the others it stays where the board was | The guide goes with its board in every page | Which page is open is an accident of who takes the library, and a guide that is left behind looks like a fault |
//!
//! ## Candidates
//!
//! Faults of Penpot that this program copies, or refuses. Nobody has agreed yet to do something else.
//!
//! - The result can depend on which of two timers ends first, the one of the boards or the one of the texts. Example: the board "Card" takes the size of
//!   the text "John Doe", and both change at once: now and then "Card" ends with the width that the text had before.
//! - A text of a copy does not say that somebody aligned it. Example: the title of one card is aligned to the right by hand, and the next update aligns
//!   it again as its component. The program in ClojureScript gives it back, and this one refuses the file.
//! - A layer that is not as its component and gets the colour of a token loses that token in the same step. Example: the fill of "Button" has the token
//!   `color.old`, and its component `color.new`: the first time it only gets the colour, and a second time the token.
//! - A shadow whose colour of the library becomes a gradient stops the whole page. Example: the colour "Shadow" goes from `#101010` to a gradient, and
//!   the page that has a "Card" with it does not open again.
//! - A page that opens mends the texts whose size is stale while the library is already being taken, so that now and then the size comes after the library
//!   and not before. Example: the same file ends with the text "John Doe" 114 wide, or 114.000003. This program always does the texts before.
//! - Two pages can have layers with the same id, and then the page writes what belongs to one of them in the other. Example: a page "Home" copied by hand
//!   in the file with the ids it had. This program refuses the file, with the layer and the two pages.

/// The ones that are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Differences {
    pub guides_in_every_page: bool,
}

impl Differences {
    /// The strict mode: exactly as Penpot, to compare with it.
    pub const NONE: Self = Self { guides_in_every_page: false };
    pub const AGREED: Self = Self { guides_in_every_page: true };
}
