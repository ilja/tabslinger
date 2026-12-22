//! set_sign and clear_sign.

use super::{Applied, bar_index};
use crate::{ClearSign, CommandError, PlacedSign, SetSign, Sign, SignPlace, Song};

pub(super) fn execute_set_sign(
    song: &mut Song,
    command: &SetSign,
) -> Result<Applied, CommandError> {
    let bar = bar_index(song, command.bar)?;
    let master = &mut song.bars[bar];
    let (held, at): (Option<Sign>, _) = match command.sign.placed() {
        PlacedSign::Start(_) => (master.start_sign.map(Sign::from), SignPlace::Start),
        PlacedSign::End(_) => (master.end_sign.map(Sign::from), SignPlace::End),
    };
    if let Some(held) = held.filter(|&held| held != command.sign) {
        return Err(CommandError::SignTaken {
            bar: command.bar,
            held,
            at,
        });
    }
    match command.sign.placed() {
        PlacedSign::Start(sign) => master.start_sign = Some(sign),
        PlacedSign::End(sign) => master.end_sign = Some(sign),
    }
    Ok(Applied::default())
}

pub(super) fn execute_clear_sign(
    song: &mut Song,
    command: &ClearSign,
) -> Result<Applied, CommandError> {
    let bar = bar_index(song, command.bar)?;
    let master = &mut song.bars[bar];
    if command.at != Some(SignPlace::End) {
        master.start_sign = None;
    }
    if command.at != Some(SignPlace::Start) {
        master.end_sign = None;
    }
    Ok(Applied::default())
}

#[cfg(test)]
mod tests {
    use crate::{
        ClearSign, Command, CommandError, InsertBars, SetSign, SetSwing, Sign, SignPlace, Song,
        Swing, execute, new_document_song, validate,
    };

    fn run(song: &mut Song, command: Command) {
        execute(song, &command).unwrap();
    }

    fn sign(bar: u32, sign: Sign) -> Command {
        Command::SetSign(SetSign { bar, sign })
    }

    fn warnings(song: &Song) -> Vec<String> {
        validate(song, None, None)
            .unwrap()
            .signs
            .into_iter()
            .map(|warning| format!("{} {} {}", warning.bar, warning.code, warning.message))
            .collect()
    }

    #[test]
    fn swing_holds_until_the_next_change_and_new_bars_keep_it() {
        let mut song = new_document_song();
        let swing = |bar, swing| Command::SetSwing(SetSwing { bar, swing });
        run(&mut song, swing(2, Swing::Eighths));
        run(&mut song, swing(4, Swing::Straight));
        run(
            &mut song,
            Command::InsertBars(InsertBars { bar: 3, count: 1 }),
        );
        let bars: Vec<Swing> = song.bars.iter().map(|bar| bar.swing).collect();
        use Swing::{Eighths as E, Straight as S};
        assert_eq!(bars, [S, E, E, E, S]);
    }

    #[test]
    fn a_bar_takes_one_sign_at_each_end_and_new_bars_take_none() {
        let mut song = new_document_song();
        run(&mut song, sign(1, Sign::Segno));
        run(&mut song, sign(1, Sign::ToCoda));
        run(&mut song, sign(1, Sign::ToCoda));
        let refused = execute(&mut song, &sign(1, Sign::Fine)).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "Bar 1 already has To Coda at its end; a bar takes one sign there. Clear it first."
        );
        assert!(matches!(
            execute(&mut song, &sign(1, Sign::Coda)),
            Err(CommandError::SignTaken {
                at: SignPlace::Start,
                ..
            })
        ));
        run(
            &mut song,
            Command::InsertBars(InsertBars { bar: 2, count: 1 }),
        );
        assert_eq!(
            (song.bars[1].start_sign, song.bars[1].end_sign),
            (None, None)
        );
        run(
            &mut song,
            Command::ClearSign(ClearSign {
                bar: 1,
                at: Some(SignPlace::End),
            }),
        );
        assert!(song.bars[0].start_sign.is_some());
        assert!(song.bars[0].end_sign.is_none());
    }

    #[test]
    fn jumps_without_targets_and_unused_signs_are_reported() {
        let mut song = new_document_song();
        assert_eq!(warnings(&song), Vec::<String>::new());
        run(&mut song, sign(1, Sign::ToCoda));
        run(&mut song, sign(2, Sign::Ds));
        run(&mut song, sign(3, Sign::Segno));
        assert_eq!(
            warnings(&song),
            [
                "1 no_target To Coda has no Coda after it.",
                "1 unused_sign No D.C. or D.S. al Coda uses this To Coda.",
                "2 no_target D.S. has no Segno at or before it.",
                "3 unused_sign No D.S. leads to this Segno.",
            ]
        );
    }

    #[test]
    fn a_complete_course_has_no_warning() {
        let mut song = new_document_song();
        for (bar, mark) in [
            (1, Sign::Segno),
            (2, Sign::ToCoda),
            (3, Sign::DsAlCoda),
            (4, Sign::Coda),
        ] {
            run(&mut song, sign(bar, mark));
        }
        assert_eq!(warnings(&song), Vec::<String>::new());
    }
}
