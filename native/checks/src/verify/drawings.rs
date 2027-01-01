// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Every drawing, also inside the icons that wear what their place gives them: is it painted where its box is?

use penpot_sync_engine::cljs::{Keyword, kw};
use penpot_sync_engine::refused::Result;
use penpot_sync_engine::value::Value;

use super::seen::Seen;
use super::{Report, around};
use crate::guard::in_order;
use crate::keep::drawing::drawing_off;
use crate::plain::{text, tidy};

/// Nobody sees less than this.
const LEAST: f64 = 0.5;

pub fn look(seen: &Seen, report: &mut Report) -> Result<()> {
    for (id, shape) in in_order(seen.objects) {
        if shape.kind() != Some(kw::PATH) || shape.shape_ref().is_none() {
            continue;
        }
        let Some(main) = seen.ref_of(id) else { continue };
        let Some((x, y)) = drawing_off(shape, &main.shape)?.filter(|(x, y)| x.abs() > LEAST || y.abs() > LEAST) else {
            continue;
        };
        let what = format!(
            "its drawing is painted {}, {} away from its box",
            text(&tidy(&x.into())),
            text(&tidy(&y.into()))
        );
        let take = Value::map([(Keyword::new("drawing"), Value::vector(vec![x.into(), y.into()]))]);
        report.faults.push(around::painted(seen, shape, "drawing", Some(take), what));
    }
    Ok(())
}
