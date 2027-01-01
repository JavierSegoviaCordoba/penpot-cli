// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Lays out again every page that changed, each one open in its turn: `lay-out-again!` of `penpot-cli.laying-out`.

use anyhow::Result;
use penpot_renderer::page::lay_out_page;

use crate::open::Open;

impl Open<'_> {
    pub fn lay_out_again(&mut self) -> Result<()> {
        let first = self.first.clone();
        let (stage, mut layers) = self.split(self.page);
        lay_out_page(stage, &mut layers, &first)?;
        self.write_positions()
    }
}
