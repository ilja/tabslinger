//! TabSlinger: a guitar tablature editor with standard notation above the tab.
//!
//! Rune's headless flags work in debug builds: `tabslinger --snap out.png`.

mod app_state;
mod key_routing;
mod score_scenes;
mod window_shell_view;

use rune::{App, AppSpec};

use crate::app_state::AppState;
use crate::score_scenes::SCENES;
use crate::window_shell_view::app_view;

const WINDOW_SIZE: (f32, f32) = (1440.0, 900.0);
const MIN_WINDOW_SIZE: (f32, f32) = (960.0, 600.0);
/// The system UI font first; Rune falls back to its bundled sans when it is missing.
const UI_FONT_FAMILIES: (&str, &str) = (
    "SF Pro Text, .AppleSystemUIFont, Helvetica Neue",
    "ui-monospace",
);

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        scenes: SCENES,
        min_size: Some(MIN_WINDOW_SIZE),
        families: UI_FONT_FAMILIES,
        on_key: Some(key_routing::on_key),
        ..AppSpec::new("TabSlinger", WINDOW_SIZE, AppState::default, app_view)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();

    tabslinger_ui::register_bundled_fonts();
    App::new(app_spec()).standard_menus().run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, Env, Key, KeyEvent, Mods, Runtime};
    use tabslinger_core::{BarFill, Fraction, sample_song};
    use tabslinger_ui::{DrawItem, PillTone};

    fn press(rt: &mut Runtime<AppState>, event: KeyEvent) {
        rt.key(event);
        rt.frame(1.0 / 60.0);
    }

    fn text(s: &str) -> KeyEvent {
        KeyEvent::from(Key::Text(s.into()))
    }

    fn ctrl(s: &str) -> KeyEvent {
        KeyEvent {
            key: Key::Text(s.into()),
            mods: Mods::CTRL,
        }
    }

    #[test]
    fn typing_bar_one_through_key_events_matches_the_sample() {
        let spec = AppSpec {
            init: AppState::blank,
            ..app_spec()
        };
        let mut rt = App::new(spec).headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
        rt.frame(0.0);
        press(&mut rt, ctrl("4"));
        for _ in 0..4 {
            press(&mut rt, Key::Down.into());
        }
        press(&mut rt, text("9"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("7"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Down.into());
        press(&mut rt, Key::Down.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("9"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("8"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("7"));
        assert_eq!(
            rt.state.session.document().song().tracks[0].bars[0],
            sample_song().tracks[0].bars[0]
        );
        assert!(rt.state.score.layout.systems[0].items.iter().any(|item| {
            matches!(
                item,
                DrawItem::BarPill {
                    tone: PillTone::Full,
                    label,
                    bar: 0,
                    ..
                } if label == "4/4"
            )
        }));

        #[cfg(target_os = "macos")]
        {
            press(
                &mut rt,
                KeyEvent {
                    key: Key::Command('z'),
                    mods: Mods::CMD,
                },
            );
            let bar = &rt.state.session.document().song().tracks[0].bars[0];
            assert_eq!(bar.voices[0].beats.len(), 7);
            assert_eq!(bar.fill(0), BarFill::Short(Fraction::new(1, 8)));
        }
    }
}
