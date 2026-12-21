//! Where the rests of a column stand: in the middle for a voice alone, else on the voice's
//! side, clear of the other voices.

use crate::bravura;
use crate::draw_item::Bounds;
use crate::metrics::{M, T};
use crate::note_layout::rest_dots;

use super::column::Placed;
use super::{LedgerLayout, RestLayout, collide};

/// Baseline of a whole rest.
const WHOLE_REST_Y: f64 = T + 1.0;

/// The rest of each member that is one, and its ledger line outside the staff.
pub(super) fn rests(placed: &[Placed<'_>]) -> Vec<Option<(RestLayout, Option<LedgerLayout>)>> {
    let mut taken: Vec<Bounds> = placed
        .iter()
        .filter(|placed| !placed.heads.is_empty())
        .flat_map(|placed| placed.chord().head_boxes().collect::<Vec<_>>())
        .collect();
    placed
        .iter()
        .map(|placed| {
            let raw = &placed.member.raw;
            if raw.heads.is_some() {
                return None;
            }
            let glyph = bravura::RESTS[raw.graphics];
            let pen_x = -glyph.ink_centre;
            let usual = if raw.graphics == 0 { WHOLE_REST_Y } else { M };
            let y = placed.member.side.map_or(usual, |side| {
                let at = (pen_x, usual, glyph.codepoint);
                let (y, bounds) = collide::rest_y(at, side, &taken);
                taken.push(bounds);
                y
            });
            let mut dots = rest_dots(pen_x + 2.0 * glyph.ink_centre, raw.dots);
            for dot in &mut dots {
                dot.y += y - usual;
            }
            let ledger = collide::rest_ledger(y, raw.graphics).map(|y| LedgerLayout {
                left: pen_x - bravura::LEGER_LINE_EXTENSION,
                right: pen_x + 2.0 * glyph.ink_centre + bravura::LEGER_LINE_EXTENSION,
                y,
            });
            let rest = RestLayout {
                glyph,
                pen_x,
                y,
                dots,
            };
            Some((rest, ledger))
        })
        .collect()
}
