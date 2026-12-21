//! The repeat signs and ending numbers of the Bar Settings dialog.

use super::InvalidEntry;
use crate::{Command, Endings, PlayCount, SetEnding, SetRepeat, Song};

/// The times a new end sign plays the passage.
const TWICE: &str = "2";

/// What Bar Settings holds about repeats and endings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepeatDraft {
    pub start: bool,
    pub end: bool,
    /// How often the passage is played; counts only with `end`.
    pub times: String,
    /// The ending numbers, such as "1, 2"; empty outside an ending.
    pub ending: String,
    /// The number of the last bar under the ending, from 1.
    pub ending_last_bar: String,
}

impl RepeatDraft {
    /// The signs of bar `index`, from 0. Its ending runs on over the following bars with the
    /// same numbers.
    pub(super) fn of(song: &Song, index: usize) -> Self {
        let bar = &song.bars[index];
        let numbers: Vec<String> = bar.ending.numbers().map(|n| n.to_string()).collect();
        let run = if bar.ending.is_empty() {
            1
        } else {
            let same = |other: &&crate::MasterBar| other.ending == bar.ending;
            song.bars[index..].iter().take_while(same).count()
        };
        Self {
            start: bar.repeat_start,
            end: bar.repeat_end.is_some(),
            times: bar
                .repeat_end
                .map_or_else(|| TWICE.into(), |count| count.get().to_string()),
            ending: numbers.join(", "),
            ending_last_bar: (index + run).to_string(),
        }
    }

    /// Follow the bar to its new number after bars were added or removed before it.
    pub fn move_bars(&mut self, by: i64) {
        if let Ok(last) = self.ending_last_bar.trim().parse::<i64>() {
            self.ending_last_bar = (last + by).to_string();
        }
    }

    /// Commands for the changed signs of bar `bar`, numbered from 1.
    pub(super) fn commands(&self, before: &Self, bar: u32) -> Result<Vec<Command>, InvalidEntry> {
        let mut commands = Vec::new();
        commands.extend(self.repeat_command(before, bar)?);
        commands.extend(self.ending_commands(before, bar)?);
        Ok(commands)
    }

    fn repeat_command(&self, before: &Self, bar: u32) -> Result<Option<Command>, InvalidEntry> {
        let start = (self.start != before.start).then_some(self.start);
        let count = self.count()?;
        let end_changed = self.end != before.end || count != before.count()?;
        let unchanged = start.is_none() && !end_changed;
        Ok((!unchanged).then(|| {
            Command::SetRepeat(SetRepeat {
                bar,
                start,
                end: end_changed.then_some(Some(self.end)),
                count: count.filter(|_| end_changed),
            })
        }))
    }

    /// None without an end sign, whose times do not count.
    fn count(&self) -> Result<Option<PlayCount>, InvalidEntry> {
        if !self.end {
            return Ok(None);
        }
        let times = self.times.trim().parse().ok().and_then(PlayCount::new);
        times.map(Some).ok_or(InvalidEntry::Times)
    }

    /// Put the numbers over the bars up to the last one, and clear the bars the ending
    /// no longer covers.
    fn ending_commands(&self, before: &Self, bar: u32) -> Result<Vec<Command>, InvalidEntry> {
        let numbers = self.numbers()?;
        let old_numbers = before.numbers()?;
        let last = self.last_bar(bar)?;
        let old_last = before.last_bar(bar)?;
        if numbers == old_numbers && (numbers.is_empty() || last == old_last) {
            return Ok(Vec::new());
        }
        let set = |bar, last_bar, numbers| {
            Command::SetEnding(SetEnding {
                bar,
                last_bar: Some(last_bar),
                numbers,
            })
        };
        if numbers.is_empty() {
            return Ok(vec![set(bar, old_last, numbers)]);
        }
        let mut commands = Vec::new();
        // A shorter ending with the same numbers only clears.
        if numbers != old_numbers || last > old_last {
            commands.push(set(bar, last, numbers));
        }
        if !old_numbers.is_empty() && old_last > last {
            commands.push(set(last + 1, old_last, Endings::default()));
        }
        Ok(commands)
    }

    fn numbers(&self) -> Result<Endings, InvalidEntry> {
        self.ending
            .split([',', ' '])
            .filter(|part| !part.is_empty())
            .map(|part| part.parse::<u8>().map_err(|_| InvalidEntry::Ending))
            .collect::<Result<Vec<_>, _>>()
            .and_then(|numbers| Endings::new(numbers).ok_or(InvalidEntry::Ending))
    }

    fn last_bar(&self, bar: u32) -> Result<u32, InvalidEntry> {
        let last = self.ending_last_bar.trim().parse().ok();
        last.filter(|&last| last >= bar)
            .ok_or(InvalidEntry::EndingLastBar)
    }
}
