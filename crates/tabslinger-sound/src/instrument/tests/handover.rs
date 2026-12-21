//! A mix of an edited song taking over from the one that sounds: what rings on, also through
//! mute and solo, and when the takes change at the voice limit.

use super::measure::{RATE, at, pick, track};
use super::mixing::{part, peak, render};
use crate::events::{Event, EventKind, TrackEvents};
use crate::instrument::amp::AmpSound;
use crate::instrument::mixer::{Carried, MAX_TRACKS, MixTrack, Mixer};

const TENTH: usize = RATE as usize / 10;

fn carried(count: usize) -> Carried {
    let mut carried = [None; MAX_TRACKS];
    for (index, slot) in carried.iter_mut().take(count).enumerate() {
        *slot = Some(index);
    }
    carried
}

/// `next` going on from where `old` stands.
fn hand_over(mut old: Mixer, mut next: Mixer, tracks: usize) -> Mixer {
    let position = old.position();
    next.take_over(&mut old, &carried(tracks), position);
    next
}

/// A note that rings on the first string and one after a second on the second.
fn ringing(later: f64) -> Vec<Event> {
    vec![
        at(0.05, 0, EventKind::Pick(pick(64.0))),
        at(1.0, 1, EventKind::Pick(pick(later))),
    ]
}

fn mix(events: &TrackEvents, mute: bool) -> Mixer {
    let track = MixTrack {
        mute,
        ..part(events, AmpSound::Clean)
    };
    Mixer::new(&[track], 1, RATE)
}

/// Plays `old`, mutes it, edits it to `new` while muted and unmutes, unless `unmute` is false.
/// Returns the two tenths of a second after that, which end before the later note.
fn edited_while_muted(old: Vec<Event>, new: Vec<Event>, unmute: bool) -> Vec<[f32; 2]> {
    let (old, new) = (track(old), track(new));
    let mut mixer = mix(&old, false);
    render(&mut mixer, 3 * TENTH, &[512]);
    let mut mixer = hand_over(mixer, mix(&old, true), 1);
    render(&mut mixer, 2 * TENTH, &[512]);
    let mut mixer = hand_over(mixer, mix(&new, true), 1);
    render(&mut mixer, 2 * TENTH, &[512]);
    let mut mixer = hand_over(mixer, mix(&new, !unmute), 1);
    render(&mut mixer, 2 * TENTH, &[512])
}

#[test]
fn a_note_rings_on_through_mute_and_an_edit_elsewhere() {
    let heard = edited_while_muted(ringing(59.0), ringing(62.0), true);

    // The same as muting and unmuting the edited song.
    let events = track(ringing(62.0));
    let mut plain = mix(&events, false);
    render(&mut plain, 3 * TENTH, &[512]);
    plain.set_mute(0, true);
    render(&mut plain, 4 * TENTH, &[512]);
    plain.set_mute(0, false);
    let expected = render(&mut plain, 2 * TENTH, &[512]);

    assert!(peak(&heard) > 0.01);
    assert!(heard == expected);
}

#[test]
fn a_note_rings_on_when_notes_are_written_before_it_while_muted() {
    let mut new: Vec<Event> = (0..20)
        .map(|i| {
            let time = 0.001 * f64::from(i);
            at(time, 2, EventKind::Pick(pick(50.0)))
        })
        .collect();
    new.push(at(0.03, 2, EventKind::Release));
    new.extend(ringing(59.0));

    let heard = edited_while_muted(ringing(59.0), new.clone(), true);
    assert!(peak(&heard) > 2.0 * peak(&edited_while_muted(ringing(59.0), new, false)));
}

/// True when unmuting brings back nothing but the room's tail.
fn string_stays_silent(new: Vec<Event>) -> bool {
    let room = edited_while_muted(ringing(59.0), new.clone(), false);
    edited_while_muted(ringing(59.0), new, true) == room
}

#[test]
fn a_note_deleted_while_muted_does_not_come_back() {
    assert!(string_stays_silent(ringing(59.0).split_off(1)));
}

#[test]
fn a_note_written_into_the_muted_time_silences_what_rang_on_its_string() {
    let mut new = ringing(59.0);
    // After the mute, before now: not played, and the string no longer rings the old note.
    new.insert(1, at(0.4, 0, EventKind::Pick(pick(67.0))));

    assert!(string_stays_silent(new));
}

/// Every track doubled, so that only the loudest 16 get their second take; only the first and
/// the seventeenth play.
fn doubled_band(events: &[TrackEvents], first_volume: u8) -> Mixer {
    let tracks: Vec<MixTrack> = events
        .iter()
        .enumerate()
        .map(|(index, events)| MixTrack {
            double_take: true,
            volume: match index {
                0 => first_volume,
                1..16 => 80,
                _ => 40,
            },
            ..part(events, AmpSound::Clean)
        })
        .collect();
    Mixer::new(&tracks, 1, RATE)
}

#[test]
fn strings_ring_on_when_an_edit_moves_a_second_take_across_the_voice_limit() {
    for sounding in [0, 16] {
        let events: Vec<TrackEvents> = (0..MAX_TRACKS)
            .map(|index| {
                if index == sounding {
                    track(ringing(59.0))
                } else {
                    TrackEvents::default()
                }
            })
            .collect();
        let mut unchanged = doubled_band(&events, 80);
        render(&mut unchanged, 3 * TENTH, &[512]);
        let ringing = peak(&render(&mut unchanged, TENTH, &[512]));
        let mut old = doubled_band(&events, 80);
        render(&mut old, 3 * TENTH, &[512]);
        // The first track turns quietest and gives its second take to the seventeenth.
        let next = doubled_band(&events, 30);
        assert!(!next.is_seamless_after(&old, &carried(MAX_TRACKS)));

        let mut mixer = hand_over(old, next, MAX_TRACKS);

        let heard = render(&mut mixer, TENTH, &[512]);
        // The room's tail alone is far below the string.
        let share = peak(&heard) / ringing;
        assert!(share > 0.4, "track {sounding}: {share}");
    }
}

#[test]
fn a_change_that_is_not_heard_needs_no_fade() {
    let events = track(ringing(59.0));
    let mut old = mix(&events, true);
    render(&mut old, TENTH, &[512]);
    let distorted = MixTrack {
        sound: AmpSound::Distorted,
        mute: true,
        ..part(&events, AmpSound::Clean)
    };
    let next = Mixer::new(&[distorted], 1, RATE);

    assert!(next.is_seamless_after(&old, &carried(1)));
}
