//! How the dialogs look.

use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, Dialog, Field, Kit, SegmentedControl, Select, SelectAppearance,
    SelectOption, SelectState, Switch, TextInput,
};
use tabslinger_core::{
    EndSign, KeepOnRetune, Key, Mode, Sign, SongDraft, StartSign, Swing, TUNING_PRESETS,
    TimeSignature, TrackSound, note_midi,
};
use tabslinger_ui::{SPACE_8, SPACE_12, SPACE_16};

use super::{Form, Opened};
use crate::app_state::AppState;

const SONG_WIDTH: f32 = 720.0;
const BAR_WIDTH: f32 = 420.0;
const REPORT_WIDTH: f32 = 440.0;
const SELECT_MENU_HEIGHT: f32 = 320.0;
const TERM_WIDTH: f32 = 72.0;
/// The select value that shows the fields for typing a value.
const OTHER: &str = "other";
/// The select value of a bar end without a sign.
const NONE: &str = "none";

const COMMON_METERS: [(u8, u8); 8] = [
    (4, 4),
    (3, 4),
    (2, 4),
    (2, 2),
    (6, 8),
    (12, 8),
    (5, 4),
    (7, 8),
];

/// Circle-of-fifths positions that list the keys of one mode in the order of their names,
/// C♭ to B for major and A♭ to G♯ for minor.
const KEYS_BY_NAME: [i8; 15] = [-7, 0, 7, -5, 2, -3, 4, -1, 6, -6, 1, -4, 3, -2, 5];

pub(super) fn is_common_meter(sig: TimeSignature) -> bool {
    COMMON_METERS.contains(&(sig.numerator, sig.denominator))
}

/// Mount the open dialog and the retune report into `layer`.
pub fn song_dialog_view(state: &AppState, layer: &mut Vec<El>) {
    let kit = state.appearance.kit();
    match &state.song_dialogs.form.opened {
        Some((_, Opened::Song(..))) => song_dialog(state, kit, layer),
        Some((_, Opened::Track(before, _))) => track_dialog(state, kit, before, layer),
        Some((_, Opened::Bar { bar, .. })) => bar_dialog(state, kit, *bar, layer),
        None => {}
    }
    if let Some(report) = &state.song_dialogs.report {
        report_dialog(kit, report, layer);
    }
}

fn song_dialog(state: &AppState, kit: &Kit, layer: &mut Vec<El>) {
    let form = &state.song_dialogs.form;
    let mut menus = Vec::new();
    let song = column()
        .child(entry(
            kit,
            "Title",
            input("Title", &form.title, |f| &mut f.title).autofocus(),
        ))
        .child(entry(
            kit,
            "Subtitle",
            input("Subtitle", &form.subtitle, |f| &mut f.subtitle),
        ))
        .child(entry(
            kit,
            "Artist",
            input("Artist", &form.artist, |f| &mut f.artist),
        ))
        .child(entry(
            kit,
            "Tempo",
            input("Tempo", &form.tempo, |f| &mut f.tempo),
        ))
        .child(labelled(kit, "Key", key_select(form, kit, &mut menus)))
        .child(meter_entry(form, kit, &mut menus));
    let track = track_column(state, kit, &mut menus, false);
    let body = row()
        .w_full()
        .gap(SPACE_16)
        .items_start()
        .child(song)
        .child(track);
    mount(kit, "Song Settings", SONG_WIDTH, body, form, layer);
    // The open list draws above the dialog.
    layer.append(&mut menus);
}

fn track_dialog(state: &AppState, kit: &Kit, before: &SongDraft, layer: &mut Vec<El>) {
    let mut menus = Vec::new();
    let body = row()
        .w_full()
        .child(track_column(state, kit, &mut menus, true));
    let title = format!("Track Settings — Track {}", before.track + 1);
    mount(
        kit,
        &title,
        BAR_WIDTH,
        body,
        &state.song_dialogs.form,
        layer,
    );
    layer.append(&mut menus);
}

/// The track's part; `focus_name` puts the keys on its first field.
fn track_column(state: &AppState, kit: &Kit, menus: &mut Vec<El>, focus_name: bool) -> El {
    let form = &state.song_dialogs.form;
    let mut name = input("Track name", &form.track_name, |f| &mut f.track_name);
    if focus_name {
        name = name.autofocus();
    }
    let mut track = column()
        .child(entry(kit, "Track name", name))
        .child(entry(
            kit,
            "Instrument",
            input("Instrument", &form.instrument, |f| &mut f.instrument),
        ))
        .child(labelled(kit, "Tuning", tuning_select(form, kit, menus)));
    if form.preset.is_none() {
        track.push_child(string_entries(form, kit));
    }
    track.push_child(entry(
        kit,
        "Capo",
        input("Capo", &form.capo, |f| &mut f.capo),
    ));
    if asks_what_to_keep(state) {
        track.push_child(labelled(kit, "Notes", keep_control(form, kit)));
    }
    track.push_child(labelled(kit, "Starting sound", sound_control(form, kit)));
    track.push_child(labelled(kit, "Double take", double_take_switch(form, kit)));
    track.push_child(entry(
        kit,
        "Volume",
        input("Volume", &form.volume, |f| &mut f.volume),
    ));
    track
}

fn sound_control(form: &Form, kit: &Kit) -> El {
    let choices = [TrackSound::Clean, TrackSound::Distorted];
    let selected = choices.iter().position(|&choice| choice == form.sound);
    SegmentedControl::new(&["Clean", "Distorted"], selected)
        .label("Starting sound")
        .on_pick(move |state: &mut AppState, index: usize, _: &mut Tx| {
            state.song_dialogs.form.sound = choices[index];
        })
        .build(kit)
}

fn double_take_switch(form: &Form, kit: &Kit) -> El {
    Switch::new(form.double_take)
        .label("Double take")
        .hide_label()
        .on_toggle(|state: &mut AppState| {
            let form = &mut state.song_dialogs.form;
            form.double_take = !form.double_take;
        })
        .build(kit)
        .key("Double take")
}

/// Two columns of groups: how the bar is timed, and how the song goes through it.
fn bar_dialog(state: &AppState, kit: &Kit, bar: u32, layer: &mut Vec<El>) {
    let form = &state.song_dialogs.form;
    let mut menus = Vec::new();
    let time = column()
        .child(heading(kit, "Time"))
        .child(entry(
            kit,
            "Tempo",
            input("Tempo", &form.tempo, |f| &mut f.tempo).autofocus(),
        ))
        .child(labelled(kit, "Key", key_select(form, kit, &mut menus)))
        .child(meter_entry(form, kit, &mut menus))
        .child(labelled(kit, "Swing", swing_control(form, kit)))
        .child(entry(
            kit,
            "Section name",
            input("Section name", &form.section, |f| &mut f.section),
        ));
    let course = repeat_entries(column().child(heading(kit, "Repeats and signs")), form, kit)
        .child(labelled(
            kit,
            "At the start",
            start_sign_select(form, kit, &mut menus),
        ))
        .child(labelled(
            kit,
            "At the end",
            end_sign_select(form, kit, &mut menus),
        ));
    let body = row()
        .w_full()
        .gap(SPACE_16)
        .items_start()
        .child(time)
        .child(course);
    let title = format!("Bar Settings — Bar {bar}");
    mount(kit, &title, SONG_WIDTH, body, form, layer);
    layer.append(&mut menus);
}

fn heading(kit: &Kit, title: &'static str) -> El {
    text(title).font(kit.ty.ui_medium).color(kit.c.text_muted)
}

fn swing_control(form: &Form, kit: &Kit) -> El {
    let selected = Swing::ALL.iter().position(|&swing| swing == form.swing);
    SegmentedControl::new(&["Straight", "8ths", "16ths"], selected)
        .label("Swing")
        .on_pick(|state: &mut AppState, index: usize, _: &mut Tx| {
            state.song_dialogs.form.swing = Swing::ALL[index];
        })
        .build(kit)
}

fn start_sign_select(form: &Form, kit: &Kit, menus: &mut Vec<El>) -> El {
    let signs = [StartSign::Segno, StartSign::Coda];
    sign_select(
        ("settings-start-sign", "At the start"),
        signs.map(|sign| (sign, Sign::from(sign))),
        form.start_sign,
        &form.start_sign_picker,
        |f| &mut f.start_sign_picker,
        |form, sign| form.start_sign = sign,
        kit,
        menus,
    )
}

fn end_sign_select(form: &Form, kit: &Kit, menus: &mut Vec<El>) -> El {
    use EndSign as E;
    let signs = [
        E::ToCoda,
        E::Fine,
        E::Dc,
        E::DcAlFine,
        E::DcAlCoda,
        E::Ds,
        E::DsAlFine,
        E::DsAlCoda,
    ];
    sign_select(
        ("settings-end-sign", "At the end"),
        signs.map(|sign| (sign, Sign::from(sign))),
        form.end_sign,
        &form.end_sign_picker,
        |f| &mut f.end_sign_picker,
        |form, sign| form.end_sign = sign,
        kit,
        menus,
    )
}

/// "None" and the signs one end of a bar can hold.
#[expect(
    clippy::too_many_arguments,
    reason = "one select: its names, choices, value, state and setter"
)]
fn sign_select<T: Copy + PartialEq + 'static, const N: usize>(
    (key, label): (&str, &str),
    signs: [(T, Sign); N],
    current: Option<T>,
    open: &SelectState,
    lens: fn(&mut Form) -> &mut SelectState,
    set: fn(&mut Form, Option<T>),
    kit: &Kit,
    menus: &mut Vec<El>,
) -> El {
    let mut options = vec![SelectOption::new(NONE, "None")];
    options.extend(
        signs
            .iter()
            .map(|(_, sign)| SelectOption::new(sign.name(), sign.to_string())),
    );
    let chosen = signs
        .iter()
        .find(|(value, _)| Some(*value) == current)
        .map_or(NONE, |(_, sign)| sign.name());
    picker(key, label, options, chosen, open, lens)
        .on_choose(move |state: &mut AppState, id: &str, _: &mut Tx| {
            let value = signs
                .iter()
                .find(|(_, sign)| sign.name() == id)
                .map(|&(value, _)| value);
            set(&mut state.song_dialogs.form, value);
        })
        .build(kit, menus)
}

/// The repeat signs and the ending of the bar.
fn repeat_entries(mut body: El, form: &Form, kit: &Kit) -> El {
    let start = sign_switch("Repeat start", form.repeat_start, kit, |f| {
        &mut f.repeat_start
    });
    let end = sign_switch("Repeat end", form.repeat_end, kit, |f| &mut f.repeat_end);
    body.push_child(
        row()
            .w_full()
            .gap(SPACE_16)
            .child(column().child(labelled(kit, "Repeat start", start)))
            .child(column().child(labelled(kit, "Repeat end", end))),
    );
    if form.repeat_end {
        body.push_child(entry(
            kit,
            "Times played",
            input("Times played", &form.times, |f| &mut f.times),
        ));
    }
    body.child(entry(
        kit,
        "Ending numbers",
        input("Ending numbers", &form.ending, |f| &mut f.ending).placeholder("1, 2"),
    ))
    .child(entry(
        kit,
        "Ending's last bar",
        input("Ending's last bar", &form.ending_last_bar, |f| {
            &mut f.ending_last_bar
        }),
    ))
}

/// A switch of the form, named for tests and screen readers.
fn sign_switch(label: &'static str, on: bool, kit: &Kit, lens: fn(&mut Form) -> &mut bool) -> El {
    Switch::new(on)
        .label(label)
        .hide_label()
        .on_toggle(move |state: &mut AppState| {
            let value = lens(&mut state.song_dialogs.form);
            *value = !*value;
        })
        .build(kit)
        .key(label)
}

fn mount(kit: &Kit, title: &str, width: f32, body: El, form: &Form, layer: &mut Vec<El>) {
    let mut content = col().w_full().gap(SPACE_12).child(body);
    if let Some(error) = &form.error {
        content.push_child(
            text(error.clone())
                .font(kit.ty.ui)
                .color(kit.c.danger.fg)
                .wrap()
                .w_full(),
        );
    }
    let footer = row()
        .gap(SPACE_8)
        .child(
            Button::new("Cancel")
                .on_press(AppState::close_song_dialog)
                .build(kit)
                .key("song-dialog-cancel"),
        )
        .child(
            Button::new("OK")
                .variant(ButtonVariant::Contrast)
                .on_press(AppState::accept_song_dialog)
                .build(kit)
                .key("song-dialog-ok")
                .default_button(),
        );
    Dialog::new("song-dialog", title)
        .open(true)
        .width(width)
        .fit()
        .body_padded(true)
        .body_scrollable(true)
        .child(content)
        .footer(footer)
        .on_close(AppState::close_song_dialog)
        .build(kit, layer);
}

fn report_dialog(kit: &Kit, report: &str, layer: &mut Vec<El>) {
    let close = |state: &mut AppState| state.song_dialogs.report = None;
    let ok = Button::new("OK")
        .variant(ButtonVariant::Contrast)
        .on_press(close)
        .build(kit)
        .key("retune-report-ok")
        .default_button()
        .autofocus();
    Dialog::alert("retune-report", "Some notes did not fit")
        .open(true)
        .width(REPORT_WIDTH)
        .fit()
        .description(report.to_owned())
        .close_button(false)
        .footer(ok)
        .on_close(close)
        .build(kit, layer);
}

fn column() -> El {
    col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(SPACE_12)
}

fn labelled(kit: &Kit, label: &str, control: El) -> El {
    Field::new().label(label).control(control).build(kit)
}

/// A text input bound to a field of the form; focusing it selects its text.
fn input(label: &str, edit: &TextEdit, lens: fn(&mut Form) -> &mut TextEdit) -> TextInput {
    TextInput::new(edit)
        .label(label)
        .width(None)
        .select_all_on_focus(true)
        .on_edit(move |state: &mut AppState| lens(&mut state.song_dialogs.form))
}

fn entry(kit: &Kit, label: &str, input: TextInput) -> El {
    labelled(kit, label, input.build(kit).key(label))
}

/// A select of the form, bound to its open state.
fn picker(
    key: &str,
    label: &str,
    options: Vec<SelectOption>,
    current: &str,
    open: &SelectState,
    lens: fn(&mut Form) -> &mut SelectState,
) -> Select {
    Select::options(key, options)
        .appearance(SelectAppearance::Field)
        .fill()
        .max_height(SELECT_MENU_HEIGHT)
        .label(label)
        .current(Some(current))
        .open_state(open, move |state: &mut AppState| {
            lens(&mut state.song_dialogs.form)
        })
}

fn key_select(form: &Form, kit: &Kit, menus: &mut Vec<El>) -> El {
    let group = |mode, name: &'static str| {
        KEYS_BY_NAME.into_iter().map(move |fifths| {
            let key = Key::new(fifths, mode).expect("fifths are in range");
            SelectOption::new(key.label(), key.label()).group(name)
        })
    };
    let options = group(Mode::Major, "Major")
        .chain(group(Mode::Minor, "Minor"))
        .collect();
    let current = form.key.map(Key::label).unwrap_or_default();
    picker(
        "settings-key",
        "Key",
        options,
        &current,
        &form.key_picker,
        |f| &mut f.key_picker,
    )
    .on_choose(|state: &mut AppState, id: &str, _: &mut Tx| {
        state.song_dialogs.form.key = id.parse().ok();
    })
    .build(kit, menus)
}

fn meter_text(sig: TimeSignature) -> String {
    format!("{}/{}", sig.numerator, sig.denominator)
}

fn meter_entry(form: &Form, kit: &Kit, menus: &mut Vec<El>) -> El {
    let common = || {
        COMMON_METERS
            .iter()
            .filter_map(|&(top, bottom)| TimeSignature::new(top, bottom))
    };
    let mut options: Vec<SelectOption> = common()
        .map(|sig| SelectOption::new(meter_text(sig), meter_text(sig)))
        .collect();
    options.push(SelectOption::new(OTHER, "Other…"));
    let current = form.meter.map_or_else(|| OTHER.to_owned(), meter_text);
    let select = picker(
        "settings-meter",
        "Time signature",
        options,
        &current,
        &form.meter_picker,
        |f| &mut f.meter_picker,
    )
    .on_choose(move |state: &mut AppState, id: &str, _: &mut Tx| {
        let form = &mut state.song_dialogs.form;
        form.meter = common().find(|&sig| meter_text(sig) == id);
        if let Some(sig) = form.meter {
            form.set_meter_terms(sig);
        }
    })
    .build(kit, menus);
    let mut controls = row().w_full().gap(SPACE_8).items_center().child(select);
    if form.meter.is_none() {
        let term = |label: &'static str, edit, lens: fn(&mut Form) -> &mut TextEdit| {
            let input = input(label, edit, lens).width(Some(TERM_WIDTH));
            input.build(kit).key(label)
        };
        controls = controls
            .child(term("Beats per bar", &form.numerator, |f| &mut f.numerator))
            .child(text("/").font(kit.ty.ui).color(kit.c.text_muted))
            .child(term("Beat value", &form.denominator, |f| {
                &mut f.denominator
            }));
    }
    labelled(kit, "Time signature", controls)
}

fn tuning_select(form: &Form, kit: &Kit, menus: &mut Vec<El>) -> El {
    let mut options: Vec<SelectOption> = TUNING_PRESETS
        .iter()
        .map(|preset| SelectOption::new(preset.id, preset.label))
        .collect();
    options.push(SelectOption::new(OTHER, "Custom"));
    let current = form.preset.map_or(OTHER, |preset| preset.id);
    picker(
        "settings-tuning",
        "Tuning",
        options,
        current,
        &form.tuning_picker,
        |f| &mut f.tuning_picker,
    )
    .on_choose(|state: &mut AppState, id: &str, _: &mut Tx| {
        let form = &mut state.song_dialogs.form;
        form.preset = TUNING_PRESETS.iter().find(|preset| preset.id == id);
        if let Some(preset) = form.preset {
            form.set_strings(preset.tuning.open_midi);
        }
    })
    .build(kit, menus)
}

/// The six note names, the lowest string first.
fn string_entries(form: &Form, kit: &Kit) -> El {
    let mut strings = row().w_full().gap(SPACE_8);
    for (index, edit) in form.strings.iter().enumerate() {
        let label = format!("String {}", 6 - index);
        let input = TextInput::new(edit)
            .label(label.clone())
            .width(None)
            .select_all_on_focus(true)
            .invalid(note_midi(&edit.text).is_none())
            .on_edit(move |state: &mut AppState| &mut state.song_dialogs.form.strings[index])
            .build(kit)
            .key(label);
        strings.push_child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(input));
    }
    labelled(kit, "Strings, low to high", strings)
}

fn asks_what_to_keep(state: &AppState) -> bool {
    let form = &state.song_dialogs.form;
    let Some((_, Opened::Song(before, _) | Opened::Track(before, _))) = &form.opened else {
        return false;
    };
    form.song_draft(before)
        .asks_what_to_keep(before, state.open.document().song())
}

fn keep_control(form: &Form, kit: &Kit) -> El {
    let choices = [KeepOnRetune::Frets, KeepOnRetune::Pitches];
    let selected = choices.iter().position(|&choice| choice == form.keep);
    SegmentedControl::new(&["Keep frets", "Keep pitches"], selected)
        .label("Notes")
        .on_pick(move |state: &mut AppState, index: usize, _: &mut Tx| {
            state.song_dialogs.form.keep = choices[index];
        })
        .build(kit)
}
