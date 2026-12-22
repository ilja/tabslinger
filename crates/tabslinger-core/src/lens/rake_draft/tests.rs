use super::*;
use crate::lens::test_song::{session_at, song_after};
use crate::{Fraction, Rake};

fn open(string: u8) -> RakeDraft {
    // Bar 6 beat 2 has one note, on string 2.
    let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), string));
    RakeDraft::open(targets).expect("a string beside the note")
}

fn rake_after(commands: &[Command]) -> Option<Rake> {
    song_after(commands).tracks[0].bars[5].voices[0].beats[1]
        .marks
        .rake
}

#[test]
fn it_starts_down_with_three_strings_and_applies_untouched() {
    let draft = open(2);
    assert_eq!((draft.direction(), draft.strings()), (Strum::Down, 3));
    assert_eq!(
        rake_after(&draft.commands()),
        Some(Rake {
            direction: Strum::Down,
            strings: RakeStrings::default()
        })
    );
    assert!(draft.removal().is_empty());
}

#[test]
fn only_counts_that_there_is_room_for_can_be_chosen() {
    let mut draft = open(2);
    draft.press(LensKey::Char('u'));
    assert_eq!((draft.direction(), draft.strings()), (Strum::Up, 1));
    draft.press(LensKey::Char('3'));
    draft.press(LensKey::Right);
    assert_eq!(draft.strings(), 1);
    draft.press(LensKey::Down);
    draft.press(LensKey::Char('5'));
    assert_eq!((draft.direction(), draft.strings()), (Strum::Down, 3));
    draft.press(LensKey::Char('4'));
    assert_eq!(draft.strings(), 4);
    draft.press(LensKey::Right);
    assert_eq!(draft.strings(), 1);
}
