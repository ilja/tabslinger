//! The actions that are always listed, one line each. The keymap is one for every platform:
//! ⌘ and ⌃ are both Ctrl off the Mac. What a platform has of its own is in `own_actions`.

use std::borrow::Cow;

use rune::{KeyPlatform, Tx};
use tabslinger_core::{Attack, EditorKey, LensKind, Pending, Sign, Swing, Toggle};

use super::{Action, Group, Rule, Run};
use crate::app_settings::Listening;
use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::course::CourseMark;

const fn action(
    id: &'static str,
    label: &'static str,
    group: Group,
    keys: &'static str,
    run: Run,
) -> Action {
    Action {
        id: Cow::Borrowed(id),
        label: Cow::Borrowed(label),
        group,
        keys,
        accelerator: None,
        rule: Rule::Always,
        run,
    }
}

const fn course(id: &'static str, label: &'static str, group: Group, mark: CourseMark) -> Action {
    action(id, label, group, "", Run::Course(mark))
}

const fn call(
    id: &'static str,
    label: &'static str,
    group: Group,
    keys: &'static str,
    run: fn(&mut AppState, &mut Tx),
) -> Action {
    action(id, label, group, keys, Run::Call(run))
}

const fn key(
    id: &'static str,
    label: &'static str,
    group: Group,
    keys: &'static str,
    key: EditorKey,
) -> Action {
    action(id, label, group, keys, Run::Key(key))
}

const fn shortcut(mut action: Action, accelerator: &'static str) -> Action {
    action.accelerator = Some(accelerator);
    action
}

const fn when(mut action: Action, rule: Rule) -> Action {
    action.rule = rule;
    action
}

const fn toggle(label: &'static str, group: Group, keys: &'static str, toggle: Toggle) -> Action {
    when(
        key(label, label, group, keys, EditorKey::Toggle(toggle)),
        Rule::Technique,
    )
}

const fn lens(label: &'static str, group: Group, keys: &'static str, lens: LensKind) -> Action {
    when(
        key(label, label, group, keys, EditorKey::Lens(lens)),
        Rule::Technique,
    )
}

const fn length(
    id: &'static str,
    label: &'static str,
    keys: &'static str,
    accelerator: &'static str,
    number: u8,
) -> Action {
    shortcut(
        key(
            id,
            label,
            Group::Length,
            keys,
            EditorKey::NoteLength(number),
        ),
        accelerator,
    )
}

const fn voice(
    id: &'static str,
    label: &'static str,
    keys: &'static str,
    accelerator: &'static str,
    number: u8,
) -> Action {
    when(
        shortcut(
            key(id, label, Group::Voice, keys, EditorKey::Voice(number)),
            accelerator,
        ),
        Rule::VoicesOn,
    )
}

pub const ACTIONS: &[Action] = &[
    shortcut(
        call("file-new", "New", Group::File, "⌘N", |s, tx| {
            s.request(Pending::NewSong, tx);
        }),
        "mod+n",
    ),
    shortcut(
        call("file-open", "Open…", Group::File, "⌘O", |s, tx| {
            s.request(Pending::Browse, tx);
        }),
        "mod+o",
    ),
    shortcut(
        call("file-save", "Save", Group::File, "⌘S", AppState::save),
        "mod+s",
    ),
    shortcut(
        call(
            "file-save-as",
            "Save As…",
            Group::File,
            "⇧⌘S",
            AppState::save_as,
        ),
        "mod+shift+s",
    ),
    call(
        "export-audio",
        "Export Audio…",
        Group::File,
        "",
        |s, _| s.show_export(),
    ),
    call("export-pdf", "Export PDF…", Group::File, "", |s, _| {
        s.show_pdf_export()
    }),
    shortcut(
        call("print", "Print…", Group::File, "⌘P", |s, tx| {
            s.print_score(tx)
        }),
        "mod+p",
    ),
    when(
        shortcut(
            key("undo", "Undo", Group::History, "⌘Z", EditorKey::Undo),
            "mod+z",
        ),
        Rule::CanUndo,
    ),
    when(
        shortcut(
            key("redo", "Redo", Group::History, "⇧⌘Z", EditorKey::Redo),
            "mod+shift+z",
        ),
        Rule::CanRedo,
    ),
    when(
        shortcut(
            key(
                "select-all",
                "Select all",
                Group::History,
                "⌘A",
                EditorKey::SelectAll,
            ),
            "mod+a",
        ),
        Rule::CanSelectAll,
    ),
    key("delete", "Delete note", Group::Edit, "⌫", EditorKey::Delete),
    key(
        "pad",
        "Pad bar with rests",
        Group::Edit,
        "⇧Space",
        EditorKey::Pad,
    ),
    call(
        "allow-agent-edits",
        "Allow Agent Edits",
        Group::Edit,
        "",
        |s, _| s.toggle_agent_edits(),
    ),
    shortcut(
        call("settings", "Settings…", Group::Edit, "⌘,", |s, _| {
            s.connect_dialog = None;
            s.settings_dialog.show();
        }),
        "mod+,",
    ),
    shortcut(
        call(
            "song-settings",
            "Song Settings…",
            Group::Song,
            "⇧⌘,",
            |s, _| {
                s.show_song_settings();
            },
        ),
        "mod+shift+,",
    ),
    when(
        call(
            "add-track",
            "Add Track",
            Group::Track,
            "",
            AppState::add_track,
        ),
        Rule::RoomForTrack,
    ),
    when(
        call(
            "duplicate-track",
            "Duplicate Track",
            Group::Track,
            "",
            |s, tx| {
                s.duplicate_track(s.open.session().cursor().track, tx);
            },
        ),
        Rule::RoomForTrack,
    ),
    call(
        "rename-track",
        "Rename Track…",
        Group::Track,
        "",
        |s, tx| {
            s.rename_track(s.open.session().cursor().track, tx);
        },
    ),
    when(
        call("track-up", "Move Track Up", Group::Track, "", |s, tx| {
            s.move_track(s.open.session().cursor().track, false, tx);
        }),
        Rule::TrackAbove,
    ),
    when(
        call(
            "track-down",
            "Move Track Down",
            Group::Track,
            "",
            |s, tx| {
                s.move_track(s.open.session().cursor().track, true, tx);
            },
        ),
        Rule::TrackBelow,
    ),
    when(
        call("delete-track", "Delete Track", Group::Track, "", |s, tx| {
            s.delete_track(s.open.session().cursor().track, tx);
        }),
        Rule::SeveralTracks,
    ),
    when(
        shortcut(
            key(
                "previous-track",
                "Previous Track",
                Group::Track,
                "⇧⌘↑",
                EditorKey::PreviousTrack,
            ),
            "mod+shift+up",
        ),
        Rule::TrackAbove,
    ),
    when(
        shortcut(
            key(
                "next-track",
                "Next Track",
                Group::Track,
                "⇧⌘↓",
                EditorKey::NextTrack,
            ),
            "mod+shift+down",
        ),
        Rule::TrackBelow,
    ),
    call(
        "choose-track",
        "Choose Track…",
        Group::Track,
        "",
        |s, _| {
            s.show_tracks();
        },
    ),
    call(
        "track-settings",
        "Track Settings…",
        Group::Track,
        "",
        |s, _| {
            s.show_track_settings();
        },
    ),
    call(
        "enable-voices",
        "Enable Multiple Voices",
        Group::Track,
        "",
        AppState::toggle_voices,
    ),
    shortcut(
        key(
            "insert-bar-before",
            "Insert Bar Before",
            Group::Bar,
            "⇧⌘↩",
            EditorKey::InsertBarBefore,
        ),
        "mod+shift+enter",
    ),
    shortcut(
        key(
            "insert-bar-after",
            "Insert Bar After",
            Group::Bar,
            "⌘↩",
            EditorKey::InsertBarAfter,
        ),
        "mod+enter",
    ),
    shortcut(
        when(
            key(
                "delete-bar",
                "Delete Bar",
                Group::Bar,
                "⇧⌘⌫",
                EditorKey::DeleteBar,
            ),
            Rule::SeveralBars,
        ),
        "mod+shift+backspace",
    ),
    shortcut(
        key(
            "clear-bar",
            "Clear Bar",
            Group::Bar,
            "⌘⌫",
            EditorKey::ClearBar,
        ),
        "mod+backspace",
    ),
    key(
        "insert-time",
        "Insert Time",
        Group::Bar,
        "",
        EditorKey::InsertTime,
    ),
    key(
        "delete-time",
        "Delete Time",
        Group::Bar,
        "",
        EditorKey::DeleteTime,
    ),
    call("bar-settings", "Bar Settings…", Group::Bar, "", |s, _| {
        s.show_bar_settings();
    }),
    course(
        "swing-straight",
        "Swing: straight",
        Group::Swing,
        CourseMark::Swing(Swing::Straight),
    ),
    course(
        "swing-eighths",
        "Swing: eighths",
        Group::Swing,
        CourseMark::Swing(Swing::Eighths),
    ),
    course(
        "swing-sixteenths",
        "Swing: sixteenths",
        Group::Swing,
        CourseMark::Swing(Swing::Sixteenths),
    ),
    course(
        "sign-segno",
        "Sign: Segno",
        Group::Signs,
        CourseMark::Sign(Sign::Segno),
    ),
    course(
        "sign-coda",
        "Sign: Coda",
        Group::Signs,
        CourseMark::Sign(Sign::Coda),
    ),
    course(
        "sign-to-coda",
        "Sign: To Coda",
        Group::Signs,
        CourseMark::Sign(Sign::ToCoda),
    ),
    course(
        "sign-fine",
        "Sign: Fine",
        Group::Signs,
        CourseMark::Sign(Sign::Fine),
    ),
    course(
        "sign-dc",
        "Sign: D.C.",
        Group::Signs,
        CourseMark::Sign(Sign::Dc),
    ),
    course(
        "sign-dc-al-fine",
        "Sign: D.C. al Fine",
        Group::Signs,
        CourseMark::Sign(Sign::DcAlFine),
    ),
    course(
        "sign-dc-al-coda",
        "Sign: D.C. al Coda",
        Group::Signs,
        CourseMark::Sign(Sign::DcAlCoda),
    ),
    course(
        "sign-ds",
        "Sign: D.S.",
        Group::Signs,
        CourseMark::Sign(Sign::Ds),
    ),
    course(
        "sign-ds-al-fine",
        "Sign: D.S. al Fine",
        Group::Signs,
        CourseMark::Sign(Sign::DsAlFine),
    ),
    course(
        "sign-ds-al-coda",
        "Sign: D.S. al Coda",
        Group::Signs,
        CourseMark::Sign(Sign::DsAlCoda),
    ),
    length("length-1", "Whole note", "⌃1", "ctrl+1", 1),
    length("length-2", "Half note", "⌃2", "ctrl+2", 2),
    length("length-3", "Quarter note", "⌃3", "ctrl+3", 3),
    length("length-4", "Eighth note", "⌃4", "ctrl+4", 4),
    length("length-5", "16th note", "⌃5", "ctrl+5", 5),
    length("length-6", "32nd note", "⌃6", "ctrl+6", 6),
    length("length-7", "64th note", "⌃7", "ctrl+7", 7),
    length("length-8", "128th note", "⌃8", "ctrl+8", 8),
    key("dot", "Dot", Group::Rhythm, ".", EditorKey::Dot),
    key("tie", "Tie", Group::Rhythm, "T", EditorKey::Tie),
    key("rest", "Rest", Group::Rhythm, "R", EditorKey::Rest),
    when(
        key(
            "tuplet",
            "Tuplet…",
            Group::Rhythm,
            "/",
            EditorKey::Lens(LensKind::Tuplet),
        ),
        Rule::OnBeat,
    ),
    when(
        key("halve", "Halve", Group::Rhythm, "[", EditorKey::Halve),
        Rule::Halve,
    ),
    when(
        key("double", "Double", Group::Rhythm, "]", EditorKey::Double),
        Rule::Double,
    ),
    toggle("Hammer / pull", Group::LeftHand, "H", Toggle::HammerPull),
    lens("Slide…", Group::LeftHand, "S", LensKind::Slide),
    lens("Bend…", Group::LeftHand, "B", LensKind::Bend),
    toggle("Vibrato", Group::LeftHand, "V", Toggle::Vibrato),
    toggle("Trill", Group::LeftHand, "⇧T", Toggle::Trill),
    lens("Grace…", Group::LeftHand, "G", LensKind::Grace),
    lens("Harmonic…", Group::LeftHand, "N", LensKind::Harmonic),
    toggle("Tap", Group::LeftHand, "A", Toggle::Attack(Attack::Tap)),
    lens("Barre…", Group::LeftHand, "⇧B", LensKind::Barre),
    toggle("Palm mute", Group::RightHand, "P", Toggle::PalmMute),
    toggle("Let ring", Group::RightHand, "L", Toggle::LetRing),
    toggle("Dead note", Group::RightHand, "X", Toggle::Dead),
    toggle("Ghost note", Group::RightHand, "O", Toggle::Ghost),
    toggle("Slap", Group::RightHand, "K", Toggle::Attack(Attack::Slap)),
    toggle("Pop", Group::RightHand, "⇧K", Toggle::Attack(Attack::Pop)),
    toggle("Strum", Group::RightHand, "U", Toggle::Strum),
    lens("Arpeggio…", Group::RightHand, "E", LensKind::Arpeggio),
    lens("Rasgueado", Group::RightHand, "⇧U", LensKind::Rasgueado),
    lens("Rake…", Group::RightHand, "⇧X", LensKind::Rake),
    lens("Pick scrape…", Group::RightHand, "⇧P", LensKind::Scrape),
    toggle("Pick stroke", Group::RightHand, "I", Toggle::PickStroke),
    toggle(
        "Alt. picking",
        Group::RightHand,
        "⇧I",
        Toggle::AlternatePicking,
    ),
    toggle("Accent", Group::RightHand, ">", Toggle::Accent),
    toggle("Staccato", Group::RightHand, "'", Toggle::Staccato),
    toggle(
        "Tremolo pick",
        Group::RightHand,
        "⇧R",
        Toggle::TremoloPicking,
    ),
    lens("Whammy…", Group::RightHand, "W", LensKind::Whammy),
    lens("Swell…", Group::Controls, "⇧V", LensKind::Swell),
    lens("Wah…", Group::Controls, "⇧W", LensKind::Wah),
    lens("Left 1 2 3 4", Group::Fingering, "F", LensKind::LeftFinger),
    lens(
        "Right p i m a",
        Group::Fingering,
        "⇧F",
        LensKind::RightFinger,
    ),
    lens("Dynamic…", Group::Marks, "D", LensKind::Dynamic),
    lens("Sound…", Group::Marks, "C", LensKind::Sound),
    lens("Octave…", Group::Marks, "⇧O", LensKind::Octave),
    toggle("Hairpin", Group::Marks, "<", Toggle::Hairpin),
    toggle("Fermata", Group::Marks, "M", Toggle::Fermata),
    lens("Chord name…", Group::Marks, "", LensKind::ChordName),
    lens("Text…", Group::Marks, "", LensKind::Text),
    voice("voice-1", "Voice 1", "⌃⌥1", "ctrl+alt+1", 1),
    voice("voice-2", "Voice 2", "⌃⌥2", "ctrl+alt+2", 2),
    voice("voice-3", "Voice 3", "⌃⌥3", "ctrl+alt+3", 3),
    voice("voice-4", "Voice 4", "⌃⌥4", "ctrl+alt+4", 4),
    // No menu shortcut: the menu would take the spaces typed in the system's save panel.
    call("play-stop", "Play / Stop", Group::Play, "Space", |s, _| {
        s.toggle_play()
    }),
    call("play-pause", "Play / Pause", Group::Play, "", |s, _| {
        s.play_or_pause();
    }),
    call("stop", "Stop", Group::Play, "", |s, _| s.stop_playback()),
    call(
        "return-to-start",
        "Return to Start",
        Group::Play,
        "↩",
        AppState::return_to_start,
    ),
    call("loop", "Loop", Group::Play, "", |s, _| {
        s.toggle_loop();
    }),
    call("loop-song", "Loop Whole Song", Group::Play, "", |s, _| {
        s.loop_whole_song()
    }),
    call("metronome", "Metronome", Group::Play, "", |s, _| {
        s.change_settings(|settings| settings.metronome = !settings.metronome);
    }),
    call("count-in", "Count-In", Group::Play, "", |s, _| {
        s.change_settings(|settings| settings.count_in = !settings.count_in);
    }),
    call(
        "hear-as-written",
        "Hear Sounds As Written",
        Group::Play,
        "",
        |s, _| s.set_listening(Listening::AsWritten),
    ),
    call("hear-clean", "Hear All Clean", Group::Play, "", |s, _| {
        s.set_listening(Listening::Clean)
    }),
    call(
        "hear-distorted",
        "Hear All Distorted",
        Group::Play,
        "",
        |s, _| s.set_listening(Listening::Distorted),
    ),
    call("faster", "Faster", Group::Play, "", |s, _| {
        s.step_speed(true);
    }),
    call("slower", "Slower", Group::Play, "", |s, _| {
        s.step_speed(false);
    }),
    call("full-speed", "Full Speed", Group::Play, "", |s, _| {
        s.set_speed(100);
    }),
    call("volume-up", "Volume Up", Group::Play, "", |s, _| {
        s.step_volume(true);
    }),
    call("volume-down", "Volume Down", Group::Play, "", |s, _| {
        s.step_volume(false);
    }),
    call(
        "follow-playhead",
        "Follow Playhead",
        Group::Play,
        "",
        |s, _| {
            s.change_settings(|settings| {
                settings.follow_playhead = !settings.follow_playhead;
            });
        },
    ),
    shortcut(
        call("zoom-in", "Zoom In", Group::View, "⌘+", |s, tx| {
            s.zoom_in(tx)
        }),
        "mod+=",
    ),
    shortcut(
        call("zoom-out", "Zoom Out", Group::View, "⌘−", |s, tx| {
            s.zoom_out(tx)
        }),
        "mod+-",
    ),
    shortcut(
        call("zoom-reset", "Actual Size", Group::View, "⌘0", |s, tx| {
            s.zoom_reset(tx)
        }),
        "mod+0",
    ),
    shortcut(
        call(
            "command-palette",
            "Command Palette…",
            Group::View,
            "⌘K",
            |s, _| {
                s.toggle_commands();
            },
        ),
        "mod+k",
    ),
    call("about", "About TabSlinger", Group::Help, "", |s, _| {
        s.show_popup(Popup::About);
    }),
    call(
        "keyboard-shortcuts",
        "Keyboard Shortcuts",
        Group::Help,
        "?",
        |s, _| {
            s.show_popup(Popup::Keys);
        },
    ),
];

const fn quit(label: &'static str, keys: &'static str, accelerator: &'static str) -> Action {
    shortcut(
        call("quit", label, Group::File, keys, |_, tx| tx.request_quit()),
        accelerator,
    )
}

/// Windows has no socket for agents yet, so it has no setup to offer.
const CONNECT_AGENT: Action = call(
    "connect-agent",
    "Connect an Agent…",
    Group::Help,
    "",
    |s, _| s.show_connect_agent(),
);

const MAC_ACTIONS: &[Action] = &[CONNECT_AGENT];
const LINUX_ACTIONS: &[Action] = &[quit("Quit", "⌃Q", "ctrl+q"), CONNECT_AGENT];
const WINDOWS_ACTIONS: &[Action] = &[quit("Exit", "⌥F4", "alt+f4")];

/// What `platform` has beside the shared actions. The Mac's application menu has Quit already.
pub fn own_actions(platform: KeyPlatform) -> &'static [Action] {
    match platform {
        KeyPlatform::Mac => MAC_ACTIONS,
        KeyPlatform::Linux => LINUX_ACTIONS,
        KeyPlatform::Windows => WINDOWS_ACTIONS,
    }
}
