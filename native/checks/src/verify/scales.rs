// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! What goes with the size of its frame, also inside the drawings: a photo of 20 with a drawing of 600 is not right.

use penpot_sync_engine::value::Rect;

use super::seen::Seen;
use super::{Report, around};
use crate::guard::in_order;
use crate::keep::scale::out_of_scale;
use crate::plain::{selrect, text, tidy};

pub fn look(seen: &Seen, report: &mut Report) {
    for (_, shape) in in_order(seen.objects) {
        let Some(to) = out_of_scale(seen.objects, shape, |shape| seen.near_main(shape)) else {
            continue;
        };
        let frame = shape.parent_id().and_then(|parent| selrect(seen.objects.get(parent)?));
        let (Some(is), Some(frame)) = (selrect(shape), frame) else { continue };
        let said = |rect: &Rect| {
            let [width, height, x, y] = [rect.width, rect.height, rect.x - frame.x, rect.y - frame.y].map(|number| text(&tidy(&number.into())));
            format!("{width}x{height} at {x}, {y}")
        };
        let what = format!("it is {} in its frame; with the size of the frame it goes {}", said(&is), said(&to));
        report.faults.push(around::painted(seen, shape, "scale", None, what));
    }
}
