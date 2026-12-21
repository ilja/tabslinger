//! The ghost rest of a short voice: the first rest that padding it would write.

use tabslinger_core::{Bar, BarFill, TimeSignature, fill_durations};

use crate::bravura;
use crate::draw_item::{Bounds, DrawItem, Point};
use crate::metrics::{M, T, TOP};

use super::{PreparedBar, collide, graphics_index, voice_side};

/// Room the dashed box keeps around its rest.
const BOX_PAD: f64 = 0.4;

/// The whole-bar rest of voice `voice`, which has no beats, centred on `middle`.
pub(crate) fn bar_rest(bar_index: usize, voice: usize, middle: f64) -> DrawItem {
    let rest = bravura::RESTS[0];
    DrawItem::BarRest {
        origin: Point {
            x: middle - rest.ink_centre,
            y: T + 1.0,
        },
        codepoint: rest.codepoint,
        em: bravura::EM,
        bar: bar_index,
        voice,
    }
}

/// The ghost rest of voice `voice` in the column at `column`, x `fill_x`, or None when the
/// voice is not short. A voice that shares its bar rests on its own side, on the staff only.
pub(crate) fn ghost_rest(
    bar_index: usize,
    (voice, column): (usize, usize),
    bar: &Bar,
    meter: TimeSignature,
    prepared: &PreparedBar,
    fill_x: f64,
) -> Option<DrawItem> {
    let data = bar.voices.get(voice)?;
    let BarFill::Short(missing) = bar.fill(voice, meter) else {
        return None;
    };
    let first = *fill_durations(data.length(), missing).first()?;
    let index = graphics_index(first.base);
    let rest = bravura::RESTS[index];
    let usual = if index == 0 { T + 1.0 } else { M };
    let shared = prepared.voices.len() > 1;
    let (y, staff_top, staff_height) = if shared {
        // The dashed box stays clear of them too, not only the rest in it.
        let taken: Vec<Bounds> = taken(prepared, column)
            .into_iter()
            .map(|bounds| Bounds {
                at: Point {
                    y: bounds.at.y - BOX_PAD,
                    ..bounds.at
                },
                height: bounds.height + 2.0 * BOX_PAD,
                ..bounds
            })
            .collect();
        let at = (-rest.ink_centre, usual, rest.codepoint);
        let (y, ink) = collide::rest_y(at, voice_side(voice), &taken);
        let height = (ink.height + 2.0 * BOX_PAD).max(3.0);
        (y, ink.at.y + ink.height / 2.0 - height / 2.0, height)
    } else {
        (usual, T - 0.5, 5.0)
    };
    let staff = Bounds {
        at: Point {
            x: fill_x - 1.25,
            y: staff_top,
        },
        width: 2.5,
        height: staff_height,
    };
    let tab = (!shared).then_some(Bounds {
        at: Point {
            x: fill_x - 1.0,
            y: TOP - 0.625,
        },
        width: 2.0,
        height: 8.125,
    });
    Some(DrawItem::GhostRest {
        origin: Point {
            x: fill_x - rest.ink_centre,
            y,
        },
        codepoint: rest.codepoint,
        em: bravura::EM,
        staff,
        tab,
        bar: bar_index,
        voice,
    })
}

/// The noteheads and rests of the column, from its x.
fn taken(prepared: &PreparedBar, column: usize) -> Vec<Bounds> {
    let mut boxes = Vec::new();
    for voice in &prepared.voices {
        let beats = voice.beats.iter().zip(&voice.columns);
        for (beat, _) in beats.filter(|&(_, &at)| at == column) {
            boxes.extend(beat.heads.iter().map(|head| Bounds {
                at: Point {
                    x: head.pen_x,
                    y: head.y - 0.5,
                },
                width: head.glyph.glyph.ink_width,
                height: 1.0,
            }));
            if let Some(rest) = &beat.rest {
                boxes.push(Bounds {
                    at: Point {
                        x: rest.pen_x,
                        y: rest.y - 1.5,
                    },
                    width: 2.0 * rest.glyph.ink_centre,
                    height: 3.0,
                });
            }
        }
    }
    boxes
}
