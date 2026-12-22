//! Laying out a track again after an edit: the bars and systems that the edit left alone are
//! kept as they were.

use std::ops::Range;

use tabslinger_core::{Bar, MasterBar, Song, Track, Tuning};

use crate::bar_header::header_room;
use crate::beat_spacing::{BarSpacing, space_bar};
use crate::course::course_room;
use crate::marks::{SectionMark, section_marks};
use crate::notation::{PreparedBar, prepare_bar};
use crate::prefix;
use crate::repeats;
use crate::score_layout::{LayoutOptions, ScoreLayout, SystemLayout, empty_layout, validate};
use crate::system::{SystemInput, emit_system};
use crate::system_breaks::{SystemFit, justify, split_systems};
use crate::techniques::{Link, note_links};

/// What every bar of a layout is made from. A change of it lays out all of them again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PageKey {
    track: usize,
    options: LayoutOptions,
    tuning: Tuning,
    voices_enabled: bool,
}

/// What one bar is made from, beside the page: the bar before gives the key, meter and tempo
/// that it changes from.
#[derive(Debug, PartialEq)]
struct BarKey {
    bar: Bar,
    master: MasterBar,
    before: Option<MasterBar>,
    section: Option<SectionMark>,
}

#[derive(Debug, PartialEq)]
struct SystemKey {
    bars: Range<usize>,
    fit: SystemFit,
    last: bool,
    /// The links that start or end on the system.
    links: Vec<Link>,
}

/// Lays out one track, keeping what it prepared for the next time.
#[derive(Default)]
pub struct Engraver {
    page: Option<PageKey>,
    bars: Vec<BarKey>,
    prepared: Vec<PreparedBar>,
    spacings: Vec<BarSpacing>,
    systems: Vec<SystemKey>,
}

impl Engraver {
    /// Lay out track `track` of `song`. `previous` holds the systems of the layout this
    /// engraver made last, or nothing; those an edit left alone are moved into the result.
    ///
    /// # Panics
    ///
    /// As `layout_score`.
    pub fn engrave(
        &mut self,
        song: &Song,
        track: usize,
        options: LayoutOptions,
        previous: Vec<SystemLayout>,
    ) -> ScoreLayout {
        validate(options);
        let Some(data) = song.tracks.get(track).filter(|data| !data.bars.is_empty()) else {
            *self = Self::default();
            return empty_layout(track, options);
        };
        let page = PageKey {
            track,
            options,
            tuning: data.sounding_tuning(),
            voices_enabled: song.voices_enabled,
        };
        if self.page != Some(page) {
            *self = Self {
                page: Some(page),
                ..Self::default()
            };
        }
        let sections = section_marks(&song.bars);
        let changed = self.prepare(song, data, page.tuning, &sections);
        self.paint((song, data, &sections), page, &changed, previous)
    }

    /// Prepare and space the bars that changed; true in the result for each of those.
    fn prepare(
        &mut self,
        song: &Song,
        track: &Track,
        tuning: Tuning,
        sections: &[Option<SectionMark>],
    ) -> Vec<bool> {
        let prefixes = prefix::bar_prefixes(&song.bars);
        let count = track.bars.len();
        self.bars.truncate(count);
        self.prepared.truncate(count);
        self.spacings.truncate(count);
        let mut changed = vec![false; count];
        for (index, (bar, master)) in track.bars.iter().zip(&song.bars).enumerate() {
            let before = index.checked_sub(1).map(|before| &song.bars[before]);
            let section = &sections[index];
            let same = self.bars.get(index).is_some_and(|key| {
                key.bar == *bar
                    && key.master == *master
                    && key.before.as_ref() == before
                    && key.section == *section
            });
            if same {
                continue;
            }
            changed[index] = true;
            let prepared = prepare_bar(bar, master.meter, tuning, master.key);
            let mut spacing = space_bar(bar, master.meter, prefixes[index], &prepared);
            if master.repeat_start {
                spacing.repeat_start = repeats::START_ROOM;
            }
            if master.repeat_end.is_some() {
                spacing.repeat_end = repeats::END_ROOM;
            }
            spacing.widen_to(header_room(index, bar, &song.bars, section.as_ref()));
            spacing.widen_to(course_room(&song.bars, index));
            let key = BarKey {
                bar: bar.clone(),
                master: master.clone(),
                before: before.cloned(),
                section: section.clone(),
            };
            if index < self.bars.len() {
                self.bars[index] = key;
                self.prepared[index] = prepared;
                self.spacings[index] = spacing;
            } else {
                self.bars.push(key);
                self.prepared.push(prepared);
                self.spacings.push(spacing);
            }
        }
        changed
    }

    /// Wrap the bars into systems and paint those that differ from the last time.
    fn paint(
        &mut self,
        (song, track, sections): (&Song, &Track, &[Option<SectionMark>]),
        page: PageKey,
        changed: &[bool],
        previous: Vec<SystemLayout>,
    ) -> ScoreLayout {
        let options = page.options;
        let content_width = options.page_width - 2.0 * options.margin;
        let keys: Vec<prefix::KeyRoom> = song
            .bars
            .iter()
            .enumerate()
            .map(|(index, master)| {
                prefix::key_room(prefix::key_before(&song.bars, index), master.key)
            })
            .collect();
        let naturals: Vec<f64> = self.spacings.iter().map(BarSpacing::natural).collect();
        let ranges = split_systems(&naturals, &keys, content_width);
        let links = note_links(&track.bars);
        let system_count = ranges.len();
        let mut previous: Vec<Option<SystemLayout>> = previous.into_iter().map(Some).collect();
        let mut systems = Vec::with_capacity(system_count);
        let mut system_keys = Vec::with_capacity(system_count);
        let mut y = options.header_height;
        for (index, range) in ranges.into_iter().enumerate() {
            let key = SystemKey {
                fit: justify(range.clone(), &self.spacings, &keys, content_width),
                last: index + 1 == system_count,
                links: links
                    .iter()
                    .filter(|link| range.contains(&link.from.bar) || range.contains(&link.to.bar))
                    .copied()
                    .collect(),
                bars: range,
            };
            // The bar before and after reach into a system with ties and lines.
            let around = key.bars.start.saturating_sub(1)..changed.len().min(key.bars.end + 1);
            let kept = previous
                .get_mut(index)
                .filter(|_| self.systems.get(index) == Some(&key))
                .filter(|_| !changed[around].contains(&true))
                .and_then(Option::take);
            let mut system = kept.unwrap_or_else(|| {
                let input = SystemInput {
                    track: page.track,
                    voices_enabled: page.voices_enabled,
                    masters: &song.bars,
                    bars: &track.bars,
                    spacings: &self.spacings,
                    prepared: &self.prepared,
                    sections,
                    links: &key.links,
                };
                let ink = emit_system(
                    &input,
                    key.bars.clone(),
                    options.margin,
                    key.fit.width,
                    key.fit.factor,
                );
                let gap = if key.last { 0.0 } else { options.system_gap };
                SystemLayout {
                    bars: key.bars.clone(),
                    y,
                    height: ink.frame.body + gap,
                    width: key.fit.width,
                    overfull: key.fit.overfull,
                    frame: ink.frame,
                    items: ink.items,
                    columns: ink.columns,
                    marks: ink.marks,
                }
            });
            system.y = y;
            y += system.height;
            systems.push(system);
            system_keys.push(key);
        }
        self.systems = system_keys;
        ScoreLayout {
            options,
            track: page.track,
            height: y + options.bottom_margin,
            systems,
        }
    }
}

#[cfg(test)]
mod tests {
    use tabslinger_core::{BeatContent, Fret, Song, Voice, long_sample_song};

    use super::*;
    use crate::layout_score;

    /// Lay out `track` of `after` from the engraver that laid out track 0 of `before`, and
    /// with a new one.
    fn again(before: &Song, after: &Song, track: usize) -> (ScoreLayout, ScoreLayout) {
        let mut engraver = Engraver::default();
        let options = LayoutOptions::default();
        let first = engraver.engrave(before, 0, options, Vec::new());
        let second = engraver.engrave(after, track, options, first.systems);
        let new = Engraver::default().engrave(after, track, options, Vec::new());
        (second, new)
    }

    /// Slur the last beat of the first system into the first beat of the second one.
    fn slur_over_the_first_break(song: &mut Song) {
        let next = layout_score(song, LayoutOptions::default()).systems[0]
            .bars
            .end;
        let bars = &mut song.tracks[0].bars;
        let mut slurred = bars[next].voices[0].beats[0].clone();
        if let BeatContent::Notes { first, .. } = &mut slurred.content {
            first.fret = Fret::Number(2);
            first.marks.legato = true;
        }
        *bars[next - 1].voices[0]
            .beats
            .last_mut()
            .expect("a beat before the break") = slurred;
    }

    #[test]
    fn laying_out_again_after_an_edit_gives_what_a_new_layout_gives() {
        type Edit = fn(&mut Song);
        let edits: [Edit; 8] = [
            |song| {
                let beat = &mut song.tracks[0].bars[9].voices[0].beats[0];
                if let BeatContent::Notes { first, .. } = &mut beat.content {
                    first.fret = Fret::Number(22);
                }
            },
            |song| {
                song.tracks[0].bars[4].voices[0].beats.pop();
            },
            |song| {
                song.tracks[0].bars.remove(2);
                song.bars.remove(2);
            },
            |song| {
                let bar = song.tracks[0].bars[0].clone();
                song.tracks[0].bars.push(bar);
                song.bars.push(song.bars[39].clone());
            },
            |song| song.bars[7].section = Some("Bridge".into()),
            |song| song.tracks[0].capo = 2,
            |song| {
                song.voices_enabled = true;
                let beats = vec![song.tracks[0].bars[9].voices[0].beats[0].clone()];
                song.tracks[0].bars[9].voices.push(Voice { beats });
            },
            slur_over_the_first_break,
        ];
        let mut before = long_sample_song(40);
        // A second track with the same music: only its index tells the two apart.
        before.tracks.push(before.tracks[0].clone());
        for (index, edit) in edits.into_iter().enumerate() {
            let mut after = before.clone();
            edit(&mut after);
            let (kept, new) = again(&before, &after, 0);
            assert!(kept == new, "edit {index}");
        }
        let (kept, new) = again(&before, &before, 1);
        assert!(kept == new, "track switch");
    }

    #[test]
    fn a_system_far_from_an_edit_is_kept() {
        let song = long_sample_song(40);
        let mut engraver = Engraver::default();
        let options = LayoutOptions::default();
        let first = engraver.engrave(&song, 0, options, Vec::new());
        let items = first.systems[0].items.as_ptr();
        let mut edited = song.clone();
        edited.tracks[0].bars[39].voices[0].beats.pop();
        let second = engraver.engrave(&edited, 0, options, first.systems);
        assert_eq!(second.systems[0].items.as_ptr(), items);
    }
}
