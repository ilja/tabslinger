//! The colours of every bundled theme, the messages of theme files that are refused, and the theme
//! files themselves.

use std::path::Path;
use std::{fs, io};

use rune::Color;
use rune_kit::{Kit, StateColors};
use tabslinger_ui::{ChromeColors, NamedTheme, ThemeRegistry, parse_rune_theme_json};

use crate::writer::Golden;

/// The bundled theme files, in the order they load.
const THEME_FILES: [&str; 8] = [
    "tabslinger-dark",
    "tabslinger-light",
    "ayu-classic",
    "ayu",
    "catppuccin",
    "easy-opaque",
    "framer-light",
    "nord",
];

/// Theme files that must be refused, and some that must not.
const SOURCES: [&str; 58] = [
    r"",
    r"{",
    r"[]",
    r"12",
    r"null",
    r#""x""#,
    r"{}",
    r"nul",
    r"tru",
    r#"{"a" 1}"#,
    r#"{"a":1,}"#,
    r"[1,]",
    r"{a:1}",
    r#"{"a":01}"#,
    r#"{"a":-}"#,
    r#"{"a":1.}"#,
    r#"{"a":1e}"#,
    r#"{"a":1e999}"#,
    r#"{"a":"x"#,
    r#"{"a":"\q"}"#,
    r#"{"a":"\u12g4"}"#,
    r#"{"a":"\ud800"}"#,
    r#"{"a":"\ud800\u0041"}"#,
    "{\"a\":\"tab\there\"}",
    r#"{"a":1} x"#,
    r#"{"a":1 "b":2}"#,
    r#"{"a":[1 2]}"#,
    r#"{
  "naïve": "é",
  "b": oops
}"#,
    r#"{"themes":[]}"#,
    r#"{"themes":7}"#,
    r#"{"themes":[7]}"#,
    r#"{"light":false}"#,
    r#"{"name":"Empty"}"#,
    r#"{"name":"Null","light":null,"dark":null}"#,
    r##"{"name":7,"light":{"bg":"#ffffff","fg":"#111111"}}"##,
    r##"{"light":{"fg":"#000000","accent":"#ff0000"}}"##,
    r##"{"dark":{"bg":"#000000","accent":"#ff0000"}}"##,
    r##"{"name":"BadHex","light":{"bg":"#éa","fg":"#111111"}}"##,
    r##"{"name":"BadHex","light":{"bg":"#fffa","fg":"#111111"}}"##,
    r##"{"name":"Quote \" and \\ and \n","light":{"bg":"#ggg","fg":"#111111"}}"##,
    r##"{"name":"BadSection","light":{"bg":"#ffffff","fg":"#111111"},"dark":[]}"##,
    r##"{"name":"BadToken","light":{"bg":"#ffffff","fg":"#111111","selection":12}}"##,
    r##"{"name":"P","palette":3,"light":{"bg":"#ffffff","fg":"#111111"}}"##,
    r##"{"name":"P","palette":{"a":3},"light":{"bg":"#ffffff","fg":"#111111"}}"##,
    r##"{"name":"P","palette":{"a":"#12"},"light":{"bg":"#ffffff","fg":"#111111"}}"##,
    r##"{"name":"P","palette":null,"light":{"bg":"#ffffff","fg":"#111111"}}"##,
    r##"{"name":"Unknown","light":{"bg":"paper","fg":"#111111"}}"##,
    r##"{"name":"Named","palette":{"paper":"cream"},"light":{"bg":"paper","fg":"#111111"}}"##,
    r##"{"name":"Sample Dark","light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#000","fg":"#fff","accent":"#f00"}}"##,
    r##"{"name":"Sample Light","dark":{"bg":"#00000080","fg":"#fffc","accent":"#ff000080"}}"##,
    r##"{"name":"Clear","dark":{"bg":"#10203080","fg":"#ffffffcc","accent":"#ff000080","border":"#ffffff00","muted-fg":"#303030","danger":"#ff8080","selection":"#ffffff20"}}"##,
    r##"{"name":"Twice","light":{"bg":"#000000","bg":"#ffffff","fg":"#111111"},"name":"Last"}"##,
    r##"{"family":"F","themes":[{"name":"One","light":{"bg":"#ffffff","fg":"#111111"}},{"name":"Two","family":"G","light":{"bg":"#ffffff","fg":"#111111"}}]}"##,
    r##"{"family":"F","themes":[{"name":"One","light":{"bg":"#ffffff","fg":"#111111"}},{"name":"Two"}]}"##,
    r##"{"themes":[{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"}}]}"##,
    r##"{"themes":[{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}},{"light":{"bg":"#ffffff","fg":"#111111"},"dark":{"bg":"#ffffff","fg":"#111111"}}]}"##,
    r"[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[",
    "\u{feff}{}",
];

pub fn write() -> io::Result<()> {
    let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/tabslinger-ui/themes");
    let sources = THEME_FILES
        .iter()
        .map(|name| fs::read_to_string(themes.join(format!("{name}.json"))))
        .collect::<io::Result<Vec<_>>>()?;
    let mut bundled = Golden::new("kit", "The bundled theme files, in the order they load.");
    bundled.strings("BUNDLED_THEME_SOURCES", &sources);
    bundled.save("kit/bundled_themes.blood")?;

    let registry = ThemeRegistry::builtin();
    let named: Vec<&NamedTheme> = registry
        .light_themes()
        .into_iter()
        .chain(registry.dark_themes())
        .collect();
    let lines = |colors: fn(&NamedTheme) -> String| -> Vec<String> {
        named.iter().map(|theme| colors(theme)).collect()
    };
    let mut golden = Golden::new(
        "kit",
        "The colours of the bundled themes and what bad ones say.",
    );
    golden.strings(
        "GOLDEN_THEMES",
        &lines(|theme| format!("{}|{}|{}", theme.name, theme.family, theme.is_dark())),
    );
    golden.strings("GOLDEN_PALETTES", &lines(|theme| palette(&theme.kit())));
    golden.strings("GOLDEN_PAPERS", &lines(|theme| palette(&theme.paper())));
    golden.strings("GOLDEN_CHROMES", &lines(|theme| chrome(&theme.chrome())));
    golden.strings(
        "GOLDEN_NEUTRALS",
        &[false, true].map(|dark| palette(&Kit::neutral(dark))),
    );
    golden.strings("THEME_SOURCES", &SOURCES.map(String::from));
    golden.strings("GOLDEN_THEME_ANSWERS", &SOURCES.map(answer));
    golden.save("kit/golden/theme_golden_tests.blood")
}

/// The names and colours of the themes in `source`, or why it is refused.
fn answer(source: &str) -> String {
    match parse_rune_theme_json(source, true) {
        Ok(themes) => themes
            .iter()
            .map(|theme| {
                let kit = theme.kit();
                format!(
                    "{}/{}/{} {}",
                    theme.name,
                    theme.family,
                    theme.is_dark(),
                    palette(&kit)
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
        Err(error) => error,
    }
}

fn hexes(colors: &[Color]) -> String {
    let hex: Vec<String> = colors.iter().map(|color| color.hex()).collect();
    hex.join(" ")
}

/// Every colour of a kit, in the order of the fields.
fn palette(kit: &Kit) -> String {
    let c = &kit.c;
    let state = |s: &StateColors| [s.bg, s.fg, s.border, s.icon];
    let mut colors = vec![
        c.page,
        c.bg_base,
        c.bg_deep,
        c.layer_01,
        c.layer_02,
        c.layer_03,
        c.layer_04,
        c.bg_inverse,
        c.bg_contrast,
        c.bg_button_neutral,
        c.bg_icon_button_contrast,
        c.bg_accent,
        c.submit_highlight,
        c.submit_hover,
        c.submit_fg,
        c.submit_icon,
        c.text_base,
        c.text_muted,
        c.text_faint,
        c.text_inverse,
        c.text_contrast,
        c.text_accent,
        c.icon_base,
        c.icon_muted,
        c.icon_faint,
        c.icon_inverse,
        c.icon_contrast,
        c.icon_accent,
        c.border_muted,
        c.border_base,
        c.border_strong,
        c.border_focus,
        c.hover,
        c.pressed,
        c.contrast_hover,
        c.contrast_pressed,
        c.scrim,
        c.depth_top,
        c.depth_bottom,
        c.white,
        c.black,
        c.knob,
        c.knob_on,
        c.surface_base,
        c.surface_weak,
        c.surface_hover,
        c.surface_raised,
        c.surface_raised_base,
        c.surface_raised_hover,
        c.surface_float,
        c.surface_disabled,
        c.border_weak,
        c.border_hover,
        c.border_active,
        c.border_disabled,
        c.text_strong,
        c.text_weak,
        c.text_invert_strong,
        c.icon_weaker,
        c.std_border,
        c.std_icon,
        c.std_icon_invert,
        c.std_icon_strong,
        c.std_text,
    ];
    colors.extend(state(&c.success));
    colors.extend(state(&c.warning));
    colors.extend(state(&c.danger));
    colors.extend(state(&c.info));
    hexes(&colors)
}

fn chrome(c: &ChromeColors) -> String {
    hexes(&[
        c.top_bar,
        c.strip,
        c.status_bar,
        c.panel,
        c.control_fill,
        c.control_border,
        c.strong_border,
        c.inset_well,
        c.kbd_bg,
        c.kbd_border,
        c.kbd_text,
        c.faint_text,
        c.selected_fill,
        c.selected_ring,
        c.accent,
        c.accent_ink,
        c.accent_soft,
        c.accent_text,
        c.accent_weak,
        c.link,
    ])
}
