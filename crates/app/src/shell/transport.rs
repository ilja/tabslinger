//! The transport in the top bar: to start, stop, play, loop, the counter with the tempo, the
//! speed, the metronome, the sound switch, the count-in and the volume.

use rune::{Color, El, LineCap, Shape, Tx};
use rune_kit::{Kit, Slider};
use tabslinger_sound::PlayState;
use tabslinger_ui::{
    ChromeColors, SPACE_4, SPACE_8, bar_button, disabled_unless, frame_text, key_names, mono_text,
};

use crate::app_settings::Listening;
use crate::app_state::AppState;
use crate::playback::{FASTEST, SLOWEST};

const HEIGHT: f32 = 32.0;
const GAP: f32 = 2.0;
const RADIUS: f32 = 7.0;
const BUTTON: (f32, f32) = (28.0, 26.0);
const ICON_SIZE: f32 = 16.0;
const COUNTER_RADIUS: f32 = 5.0;
const COUNTER_PADDING: (f32, f32) = (9.0, 3.0);
const COUNTER_GAP: f32 = 10.0;
const SPEED_WIDTH: f32 = 40.0;
const STEP_SIZE: (f32, f32) = (18.0, 22.0);
const VOLUME_WIDTH: f32 = 70.0;
const SOUND_STEP_WIDTH: f32 = 52.0;
const SEPARATOR: (f32, f32) = (1.0, 18.0);

/// What the transport shows.
pub struct Transport {
    pub state: PlayState,
    pub looping: bool,
    pub metronome: bool,
    pub listening: Listening,
    pub count_in: bool,
    pub volume: u8,
    pub speed: u16,
    /// Bar, beat and ticks of the playhead, or of the cursor while the song stands.
    pub counter: String,
    pub tempo_bpm: u16,
}

impl Transport {
    pub fn of(state: &AppState, cursor_counter: String, cursor_tempo: u16) -> Self {
        let (counter, tempo_bpm) = state
            .playhead_counter()
            .unwrap_or((cursor_counter, cursor_tempo));
        Self {
            state: state.player.state(),
            looping: state.looping(),
            metronome: state.settings.metronome,
            listening: state.settings.listening,
            count_in: state.settings.count_in,
            volume: state.settings.volume,
            speed: state.player.speed(),
            counter,
            tempo_bpm,
        }
    }
}

/// A compact transport leaves out the volume and the count-in, which the Play menu has. With
/// `steps_sounds` the sound switch is one button that steps through its choices.
pub fn transport(
    view: &Transport,
    compact: bool,
    steps_sounds: bool,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let ink = kit.c.text_base;
    let running = view.state.is_running();
    let (play_name, play_icon) = if running {
        ("Pause", pause(ink))
    } else {
        ("Play", play(ink))
    };
    let stopped = view.state == PlayState::Stopped;
    let mut row = rune::row()
        .key("transport")
        .label("Transport")
        .h(HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .gap(GAP)
        .px(SPACE_4)
        .radius(RADIUS)
        .border(1.0, chrome.strong_border)
        .child(
            icon_button(
                "transport-start",
                "Return to Start",
                "↩",
                skip_back(ink),
                kit,
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| s.return_to_start(tx)),
        )
        .child(disabled_unless(
            icon_button("transport-stop", "Stop", "", stop(ink), kit)
                .on_press(|s: &mut AppState| s.stop_playback()),
            !stopped,
        ))
        .child(
            icon_button("transport-play", play_name, "⇧Space", play_icon, kit)
                .on_press(|s: &mut AppState| s.play_or_pause()),
        )
        .child(
            toggle_button("transport-loop", "Loop", view.looping, repeat, kit, chrome)
                .on_press(AppState::toggle_loop),
        )
        .child(counter(view, kit, chrome))
        .child(speed(view.speed, kit, chrome))
        .child(separator(chrome))
        .child(
            toggle_button(
                "transport-metronome",
                "Metronome",
                view.metronome,
                metronome,
                kit,
                chrome,
            )
            .on_press(|s: &mut AppState| {
                s.change_settings(|settings| settings.metronome = !settings.metronome);
            }),
        )
        .child(sound_switch(view.listening, steps_sounds, kit, chrome));
    if !compact {
        row = row
            .child(
                toggle_button(
                    "transport-count-in",
                    "Count-In",
                    view.count_in,
                    count_in,
                    kit,
                    chrome,
                )
                .on_press(|s: &mut AppState| {
                    s.change_settings(|settings| settings.count_in = !settings.count_in);
                }),
            )
            .child(separator(chrome))
            .child(volume(view.volume, kit));
    }
    row
}

/// The sound every track is heard in. A choice other than as written is filled with the
/// accent, so that nobody wonders why a song sounds different.
fn sound_switch(listening: Listening, step: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let segment = |key: &str, choice: Listening, words: &str, width: f32| {
        let chosen = choice == listening;
        let heard = chosen && choice != Listening::AsWritten;
        let (fill, ink) = if heard {
            (Some(chrome.accent), chrome.accent_ink)
        } else if chosen && !step {
            (Some(chrome.selected_fill), kit.c.text_base)
        } else {
            (None, kit.c.text_muted)
        };
        let button = bar_button(key, listening_name(choice), kit)
            .w(width)
            .h(STEP_SIZE.1)
            .center()
            .checked(chosen)
            .child(frame_text(words.to_string(), 11.0, 600.0, ink));
        match fill {
            Some(fill) => button.fill(fill),
            None => button,
        }
    };
    let row = rune::row()
        .key("transport-sound")
        .label("Sound heard")
        .shrink_by(0.0)
        .items_center()
        .mx(SPACE_4)
        .radius(COUNTER_RADIUS)
        .border(1.0, chrome.strong_border);
    if step {
        let at = Listening::ALL.iter().position(|&c| c == listening);
        let next = Listening::ALL[(at.unwrap_or(0) + 1) % Listening::ALL.len()];
        let words = match listening {
            Listening::AsWritten => "Written",
            Listening::Clean => "Clean",
            Listening::Distorted => "Dist.",
        };
        let button = segment("transport-sound-step", listening, words, SOUND_STEP_WIDTH)
            .help(format!(
                "{}; press for {}",
                listening_name(listening),
                listening_name(next)
            ))
            .on_press(move |s: &mut AppState| s.set_listening(next));
        return row.child(button);
    }
    row.children(Listening::ALL.map(|choice| {
        let (key, words, width) = match choice {
            Listening::AsWritten => ("transport-sound-written", "As written", 68.0),
            Listening::Clean => ("transport-sound-clean", "Clean", 42.0),
            Listening::Distorted => ("transport-sound-distorted", "Dist.", 36.0),
        };
        segment(key, choice, words, width)
            .help(listening_name(choice).to_string())
            .on_press(move |s: &mut AppState| s.set_listening(choice))
    }))
}

fn listening_name(listening: Listening) -> &'static str {
    match listening {
        Listening::AsWritten => "Sounds as written",
        Listening::Clean => "All tracks heard clean",
        Listening::Distorted => "All tracks heard distorted",
    }
}

fn icon_button(key: &str, name: &str, keys: &str, icon: Shape, kit: &Kit) -> El {
    let help = if keys.is_empty() {
        name.to_string()
    } else {
        format!("{name} ({})", key_names(keys))
    };
    bar_button(key, name, kit)
        .size(BUTTON.0, BUTTON.1)
        .center()
        .help(help)
        .child(rune::canvas(icon).size(ICON_SIZE, ICON_SIZE))
}

fn toggle_button(
    key: &str,
    name: &str,
    on: bool,
    icon: fn(Color) -> Shape,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let ink = if on { chrome.link } else { kit.c.text_muted };
    let button = icon_button(key, name, "", icon(ink), kit).checked(on);
    if on {
        button.fill(chrome.selected_fill)
    } else {
        button
    }
}

fn counter(view: &Transport, kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .key("transport-counter")
        .shrink_by(0.0)
        .items_center()
        .gap(COUNTER_GAP)
        .mx(SPACE_4)
        .px(COUNTER_PADDING.0)
        .py(COUNTER_PADDING.1)
        .radius(COUNTER_RADIUS)
        .fill(chrome.inset_well)
        .border(1.0, kit.c.border_base)
        .child(mono_text(
            view.counter.clone(),
            13.5,
            500.0,
            chrome.kbd_text,
        ))
        .child(
            rune::row()
                .items_center()
                .gap(SPACE_4)
                .child(mono_text(
                    view.tempo_bpm.to_string(),
                    13.5,
                    400.0,
                    chrome.kbd_text,
                ))
                .child(frame_text("BPM", 9.5, 400.0, chrome.faint_text)),
        )
}

/// The speed with a step down and up; a press on the number goes back to full speed.
fn speed(percent: u16, kit: &Kit, chrome: &ChromeColors) -> El {
    let step = |key: &str, name: &str, sign: &str, faster: bool| {
        bar_button(key, name, kit)
            .size(STEP_SIZE.0, STEP_SIZE.1)
            .center()
            .help(name.to_string())
            .on_press(move |s: &mut AppState| s.step_speed(faster))
            .child(mono_text(sign, 13.0, 400.0, chrome.kbd_text))
    };
    let ink = if percent == 100 {
        kit.c.text_muted
    } else {
        chrome.accent_text
    };
    rune::row()
        .shrink_by(0.0)
        .items_center()
        .child(disabled_unless(
            step("transport-slower", "Slower", "−", false),
            percent > SLOWEST,
        ))
        .child(
            bar_button("transport-speed", "Full Speed", kit)
                .w(SPEED_WIDTH)
                .h(STEP_SIZE.1)
                .center()
                .help("Speed; press for full speed".to_string())
                .on_press(|s: &mut AppState| s.set_speed(100))
                .child(mono_text(format!("{percent}%"), 12.0, 400.0, ink)),
        )
        .child(disabled_unless(
            step("transport-faster", "Faster", "+", true),
            percent < FASTEST,
        ))
}

fn volume(volume: u8, kit: &Kit) -> El {
    Slider::new("transport-volume", f32::from(volume))
        .range(0.0..=100.0)
        .step(1.0)
        .keyboard_step(5.0)
        .label("Volume")
        .hide_label()
        .width(VOLUME_WIDTH)
        .value_text(format!("{volume}%"))
        .on_change_tx(|s: &mut AppState, value: f32, _: bool, _: &mut Tx| {
            let volume = value.round() as u8;
            if volume != s.settings.volume {
                s.change_settings(|settings| settings.volume = volume);
            }
        })
        .build(kit)
        .px(SPACE_8)
}

fn separator(chrome: &ChromeColors) -> El {
    rune::el()
        .size(SEPARATOR.0, SEPARATOR.1)
        .shrink_by(0.0)
        .mx(SPACE_4)
        .fill(chrome.strong_border)
}

fn skip_back(color: Color) -> Shape {
    Shape::new()
        .rect([2.0, 3.0, 2.0, 10.0], color)
        .fill([[14.0, 3.0], [14.0, 13.0], [5.0, 8.0]], color)
}

fn stop(color: Color) -> Shape {
    Shape::new().rounded_rect([2.0, 2.0, 12.0, 12.0], 2.0, color)
}

fn play(color: Color) -> Shape {
    Shape::new().fill([[3.0, 1.0], [15.0, 8.0], [3.0, 15.0]], color)
}

fn pause(color: Color) -> Shape {
    Shape::new()
        .rect([3.0, 2.0, 3.5, 12.0], color)
        .rect([9.5, 2.0, 3.5, 12.0], color)
}

fn repeat(color: Color) -> Shape {
    let top = [[2.0, 8.0], [2.0, 4.0], [13.0, 4.0]];
    let bottom = [[14.0, 8.0], [14.0, 12.0], [3.0, 12.0]];
    Shape::new()
        .stroke_with(top, false, 1.5, LineCap::Round, color)
        .stroke_with(bottom, false, 1.5, LineCap::Round, color)
        .fill([[11.0, 1.0], [15.0, 4.0], [11.0, 7.0]], color)
        .fill([[5.0, 9.0], [1.0, 12.0], [5.0, 15.0]], color)
}

fn metronome(color: Color) -> Shape {
    let body = [[5.5, 2.0], [10.5, 2.0], [13.0, 14.0], [3.0, 14.0]];
    Shape::new()
        .stroke_with(body, true, 1.5, LineCap::Round, color)
        .line([8.0, 11.0], [13.0, 3.0], 1.5, LineCap::Round, color)
}

/// Four beats counted before the start: three strokes and a longer one.
fn count_in(color: Color) -> Shape {
    let tick = |shape: Shape, x: f32, top: f32| {
        shape.line([x, top], [x, 12.0], 1.8, LineCap::Round, color)
    };
    let shape = [(2.0, 7.0), (6.0, 7.0), (10.0, 7.0)]
        .into_iter()
        .fold(Shape::new(), |shape, (x, top)| tick(shape, x, top));
    tick(shape, 14.0, 3.0)
}
