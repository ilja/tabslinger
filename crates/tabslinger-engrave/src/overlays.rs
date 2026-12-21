//! Bar length pills: how each voice fills its bar.

use tabslinger_core::{Bar, BarFill, TimeSignature};

use crate::draw_item::{DrawItem, PillTone, Point};

/// Room between two pills.
const PILL_GAP: f64 = 0.75;

/// The voices a bar's pills and ghost rests speak of: those with beats, else the first.
pub(crate) fn shown_voices(bar: &Bar) -> Vec<usize> {
    let voices: Vec<usize> = bar
        .voices
        .iter()
        .enumerate()
        .filter(|(_, voice)| !voice.beats.is_empty())
        .map(|(index, _)| index)
        .collect();
    if voices.is_empty() && !bar.voices.is_empty() {
        vec![0]
    } else {
        voices
    }
}

/// The pills of one bar, one per shown voice, after its number at `number_x`. A voice is
/// named when the bar does not show the first voice alone.
pub(crate) fn pills(
    bar_index: usize,
    number_x: f64,
    bar: &Bar,
    meter: TimeSignature,
) -> Vec<DrawItem> {
    let voices = shown_voices(bar);
    let named = voices != [0];
    let digit_count = (bar_index + 1).to_string().len();
    let mut x = number_x + 2.0 + 0.875 * (digit_count as f64 - 1.0);
    voices
        .into_iter()
        .map(|voice| {
            let whole = || format!("{}/{}", meter.numerator, meter.denominator);
            let (tone, mut label) = match bar.fill(voice, meter) {
                _ if bar.voices[voice].beats.is_empty() => (PillTone::Empty, whole()),
                BarFill::Full => (PillTone::Full, whole()),
                BarFill::Short(missing) => (PillTone::Short, format!("\u{2212}{missing}")),
                BarFill::Long(extra) => (PillTone::Long, format!("+{extra}")),
            };
            if named {
                label = format!("V{} {label}", voice + 1);
            }
            let n = label.chars().count() as f64;
            let width = match tone {
                PillTone::Full => 3.175 + 0.7875 * n,
                PillTone::Short => 10.275 + 0.7875 * n,
                PillTone::Long | PillTone::Empty => 2.0 + 0.7875 * n,
            };
            let at = Point { x, y: -0.125 };
            x += width + PILL_GAP;
            DrawItem::BarPill {
                at,
                width,
                tone,
                label,
                bar: bar_index,
                voice,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{DrawItem, LayoutOptions, PillTone, layout_score};
    use tabslinger_core::{Bar, Beat, BeatContent, Duration, Fret, Note, Song, Voice};

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn song_with_bar(bar: Bar) -> Song {
        crate::test_song::song(vec![bar])
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            voices: vec![Voice { beats }],
        }
    }

    fn quarter(fret: u8) -> Beat {
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note::new(1, Fret::Number(fret)),
                others: Vec::new(),
            },
            marks: Default::default(),
        }
    }

    #[test]
    fn a_bar_without_beats_shows_its_meter_and_a_whole_rest_without_a_ghost() {
        let layout = layout_score(&song_with_bar(bar(Vec::new())), LayoutOptions::default());
        let system = &layout.systems[0];
        assert!(
            !system
                .items
                .iter()
                .any(|item| matches!(item, DrawItem::GhostRest { .. }))
        );
        let pills: Vec<(PillTone, &str)> = system
            .items
            .iter()
            .filter_map(|item| match item {
                DrawItem::BarPill { tone, label, .. } => Some((*tone, label.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(pills, [(PillTone::Empty, "4/4")]);
        let rest = system
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::BarRest {
                    origin,
                    codepoint: '\u{E4E3}',
                    ..
                } => Some(*origin),
                _ => None,
            })
            .expect("a whole-bar rest");
        // It hangs from the second line, past the column the cursor takes.
        assert_close(rest.y, 6.75);
        assert!(rest.x >= system.columns[0].x - 0.564 - 1e-9);
    }

    #[test]
    fn overfull_bar_gets_long_pill_and_no_ghost() {
        let layout = layout_score(
            &song_with_bar(bar((0..5).map(quarter).collect())),
            LayoutOptions::default(),
        );
        let system = &layout.systems[0];
        assert!(
            !system
                .items
                .iter()
                .any(|item| matches!(item, DrawItem::GhostRest { .. }))
        );
        let pill = system
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::BarPill {
                    at,
                    width,
                    tone,
                    label,
                    bar,
                    ..
                } => Some((at, *width, *tone, label, *bar)),
                _ => None,
            })
            .expect("expected a bar pill");
        assert_eq!(pill.2, PillTone::Long);
        assert_eq!(pill.3, "+1/4");
        assert_eq!(pill.4, 0);
        assert_close(pill.1, 2.0 + 0.7875 * 4.0);
        assert_close(pill.0.x, 6.375);
        assert_close(pill.0.y, -0.125);
        assert_eq!(system.columns.len(), 5);
        assert!(system.columns.iter().all(|column| column.beat < 5));
    }
}
