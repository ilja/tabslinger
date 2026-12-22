//! Light and dark themes: the two TabSlinger defaults, the bundled Rune theme files and user
//! theme files. Each theme yields the rune-kit `Kit` and the `ChromeColors` its frame draws with.

use std::{fs, path::Path};

use rune::Color;
use rune::rune_json::{self, Value};
use rune::theme::Theme;
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

use crate::chrome_colors::{ChromeColors, ThemeColors, ensure_readable, opaque_over};
use crate::tabslinger_theme::{accent as cursor_orange, dark_paper_kit, paper_kit};

pub const DEFAULT_LIGHT_THEME: &str = "Default Light";
pub const DEFAULT_DARK_THEME: &str = "Default Dark";

/// The theme files bundled with the app, in the order they load.
const BUNDLED_THEME_SOURCES: [&str; 8] = [
    include_str!("../themes/tabslinger-dark.json"),
    include_str!("../themes/tabslinger-light.json"),
    include_str!("../themes/ayu-classic.json"),
    include_str!("../themes/ayu.json"),
    include_str!("../themes/catppuccin.json"),
    include_str!("../themes/easy-opaque.json"),
    include_str!("../themes/framer-light.json"),
    include_str!("../themes/nord.json"),
];

/// Most variants one theme family may hold.
const MAX_THEME_VARIANTS: usize = 64;

/// Whether a theme draws on a light or a dark background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeAppearance {
    Light,
    Dark,
}

/// A theme with its display name, family, appearance and origin.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedTheme {
    pub name: String,
    pub family: String,
    pub appearance: ThemeAppearance,
    colors: ThemeColors,
    pub is_user: bool,
}

impl NamedTheme {
    /// Named like the built-in default of its appearance.
    pub fn takes_default_name(&self) -> bool {
        let default = match self.appearance {
            ThemeAppearance::Light => DEFAULT_LIGHT_THEME,
            ThemeAppearance::Dark => DEFAULT_DARK_THEME,
        };
        self.name == default
    }
}

impl NamedTheme {
    /// True for a dark theme.
    pub fn is_dark(&self) -> bool {
        self.appearance == ThemeAppearance::Dark
    }

    /// The rune-kit `Kit` this theme draws with.
    pub fn kit(&self) -> Kit {
        let mut kit = seed_kit(&self.colors, self.is_dark());
        let chrome = self.chrome_beside(&kit);
        kit.c.submit_fg = chrome.accent_ink;
        kit.c.submit_icon = chrome.accent_ink;
        kit.c.border_strong = chrome.strong_border;
        kit
    }

    /// The frame colours the kit has no token for.
    pub fn chrome(&self) -> ChromeColors {
        self.chrome_beside(&seed_kit(&self.colors, self.is_dark()))
    }

    /// The kit of the score page: beige paper in a light theme, the panel's colour in a dark one.
    pub fn paper(&self) -> Kit {
        if !self.is_dark() {
            return paper_kit();
        }
        let chrome = self.chrome();
        let ink = opaque_over(self.colors.card_fg, chrome.panel);
        dark_paper_kit(self.kit(), chrome.panel, ink, chrome.link)
    }

    fn chrome_beside(&self, kit: &Kit) -> ChromeColors {
        ChromeColors::resolve(&self.colors, kit.c.bg_accent, kit.c.text_muted)
    }
}

/// Builds a kit from a theme's colours. Seed colours are made opaque over the card background.
fn seed_kit(colors: &ThemeColors, dark: bool) -> Kit {
    let over_card = |color| opaque_over(color, colors.card_bg);
    let accent = colors.accent.map_or_else(cursor_orange, over_card);
    let mut kit = Kit::from_palette_focus(
        PaletteSeed {
            bg: over_card(colors.card_bg),
            fg: over_card(colors.card_fg),
            accent,
        },
        PaletteFocus::Accent,
    );
    tint_surfaces_like(&mut kit, over_card(colors.card_bg), dark);
    kit.dark = dark;
    kit.c.page = over_card(colors.page_bg);
    kit.c.bg_base = over_card(colors.card_bg);
    kit.c.text_base = colors.card_fg;
    kit.c.text_strong = colors.card_fg;
    if let Some(muted) = colors.muted_fg {
        kit.c.text_muted = ensure_readable(muted, colors.card_bg, kit.c.text_muted, 4.5);
    }
    if let Some(border) = colors.border.filter(|border| border.a > 0.0) {
        kit.c.border_base = border;
        kit.c.border_muted = border;
        kit.c.border_weak = border;
    }
    if let Some(danger) = colors.danger {
        kit.c.danger.fg = danger;
    }
    kit.c.bg_accent = accent;
    kit.c.text_accent = accent;
    kit.c.icon_accent = accent;
    kit.c.border_focus = accent;
    kit.c.border_active = accent;
    kit
}

/// Gives dialogs, menus and other raised surfaces the hue of the card. The kit takes the hue
/// of the text when that is the more colourful one, which put blue dialogs on beige panels.
fn tint_surfaces_like(kit: &mut Kit, card: Color, dark: bool) {
    let ink = if dark { Color::WHITE } else { Color::BLACK };
    let tinted = Kit::from_palette(PaletteSeed {
        bg: card,
        fg: ink,
        accent: ink,
    });
    let (to, from) = (&mut kit.c, tinted.c);
    to.layer_01 = from.layer_01;
    to.layer_02 = from.layer_02;
    to.layer_03 = from.layer_03;
    to.layer_04 = from.layer_04;
    to.bg_button_neutral = from.bg_button_neutral;
    to.surface_base = from.surface_base;
    to.surface_weak = from.surface_weak;
    to.surface_raised = from.surface_raised;
    to.surface_raised_base = from.surface_raised_base;
    to.surface_raised_hover = from.surface_raised_hover;
    to.surface_disabled = from.surface_disabled;
}

/// Parses a Rune JSON theme or a family of named variants.
///
/// A file with `light` and `dark` sections yields two themes whose names end in " Light" and
/// " Dark". A family holds at most 64 variants.
pub fn parse_rune_theme_json(src: &str, is_user: bool) -> Result<Vec<NamedTheme>, String> {
    let value =
        rune_json::parse_owned(src).map_err(|error| format!("Invalid theme JSON: {error}"))?;
    let Some(variants) = value.get("themes") else {
        return parse_theme_variant(&value, None, is_user);
    };
    let variants = variants
        .as_array()
        .filter(|variants| !variants.is_empty())
        .ok_or("Theme family requires a nonempty themes array")?;
    if variants.len() > MAX_THEME_VARIANTS {
        return Err(format!(
            "Theme family exceeds maximum of {MAX_THEME_VARIANTS} variants"
        ));
    }
    let family = value.get("family").and_then(Value::as_str);
    let mut themes = Vec::new();
    for variant in variants {
        themes.extend(parse_theme_variant(variant, family, is_user)?);
        if themes.len() > MAX_THEME_VARIANTS {
            return Err(format!(
                "Theme family exceeds maximum of {MAX_THEME_VARIANTS} variants"
            ));
        }
    }
    Ok(themes)
}

fn parse_theme_variant(
    value: &Value,
    inherited_family: Option<&str>,
    is_user: bool,
) -> Result<Vec<NamedTheme>, String> {
    if value.as_object().is_none() {
        return Err("Theme entry must be a JSON object".to_owned());
    }
    let base = value.get("name").and_then(Value::as_str).unwrap_or("theme");
    if let Some(palette) = value.get("palette")
        && !palette.is_null()
    {
        let map = palette
            .as_object()
            .ok_or_else(|| format!("Theme {base:?}: palette must be a JSON object"))?;
        validate_color_map(map, base, "palette")?;
    }
    let section = |key: &str| match value.get(key) {
        None => Ok(false),
        Some(entry) if entry.is_null() => Ok(false),
        Some(entry) => match entry.as_object() {
            Some(map) => validate_color_map(map, base, key).map(|()| true),
            None => Err(format!(
                "Theme {base:?}: {key} section must be a JSON object"
            )),
        },
    };
    let light = section("light")?;
    let dark = section("dark")?;
    if !light && !dark {
        return Err(format!(
            "Theme {base:?} requires a light or dark object section"
        ));
    }
    let family = value
        .get("family")
        .and_then(Value::as_str)
        .or(inherited_family)
        .unwrap_or(base);

    let mut themes = Vec::new();
    for (enabled, is_dark, appearance, suffix) in [
        (light, false, ThemeAppearance::Light, " Light"),
        (dark, true, ThemeAppearance::Dark, " Dark"),
    ] {
        if !enabled {
            continue;
        }
        let name = if light && dark {
            let stem = base
                .strip_suffix(" Light")
                .or_else(|| base.strip_suffix(" Dark"))
                .unwrap_or(base);
            format!("{stem}{suffix}")
        } else {
            base.to_owned()
        };
        let colors = Theme::from_value(value, is_dark)
            .and_then(|theme| ThemeColors::from_theme(&theme))
            .map_err(|error| format!("Theme {name:?}: {error}"))?;
        themes.push(NamedTheme {
            name,
            family: family.to_owned(),
            appearance,
            colors,
            is_user,
        });
    }
    Ok(themes)
}

/// Stores the default themes, the bundled theme files and user themes by appearance and name.
#[derive(Debug, Clone)]
pub struct ThemeRegistry {
    themes: Vec<NamedTheme>,
}

impl ThemeRegistry {
    /// The bundled theme files, the two defaults among them.
    pub fn builtin() -> Self {
        let mut registry = Self { themes: Vec::new() };
        for source in BUNDLED_THEME_SOURCES {
            registry.upsert_themes(
                parse_rune_theme_json(source, false).expect("Invalid bundled theme"),
            );
        }
        registry
    }

    /// The built-in themes plus every `*.json` file in `user_themes_dir`, oldest file first, so
    /// the latest import of a theme name wins, as it did when it was imported. Files that fail to
    /// read or parse are skipped and reported in the returned messages. A missing directory is not
    /// an error.
    pub fn load_with_user_dir(user_themes_dir: &Path) -> (Self, Vec<String>) {
        let mut registry = Self::builtin();
        let mut errors = Vec::new();
        let entries = match fs::read_dir(user_themes_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (registry, errors);
            }
            Err(error) => {
                errors.push(format!(
                    "Could not read themes at {}: {error}",
                    user_themes_dir.display()
                ));
                return (registry, errors);
            }
        };
        let mut paths = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => {
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "json") {
                        // A file without a readable time sorts first, by name.
                        let modified = entry
                            .metadata()
                            .and_then(|metadata| metadata.modified())
                            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                        paths.push((modified, path));
                    }
                }
                Err(error) => errors.push(format!(
                    "Could not read a theme entry at {}: {error}",
                    user_themes_dir.display()
                )),
            }
        }
        paths.sort();
        for (_, path) in paths {
            let result = fs::read_to_string(&path)
                .map_err(|error| error.to_string())
                .and_then(|source| parse_rune_theme_json(&source, true));
            match result {
                Ok(themes) => registry.upsert_themes(themes),
                Err(error) => {
                    errors.push(format!("Could not load theme {}: {error}", path.display()));
                }
            }
        }
        (registry, errors)
    }

    /// The light themes, alphabetical, with Default Light first.
    pub fn light_themes(&self) -> Vec<&NamedTheme> {
        self.themes_for_appearance(ThemeAppearance::Light, DEFAULT_LIGHT_THEME)
    }

    /// The dark themes, alphabetical, with Default Dark first.
    pub fn dark_themes(&self) -> Vec<&NamedTheme> {
        self.themes_for_appearance(ThemeAppearance::Dark, DEFAULT_DARK_THEME)
    }

    fn themes_for_appearance(
        &self,
        appearance: ThemeAppearance,
        default: &str,
    ) -> Vec<&NamedTheme> {
        let mut themes: Vec<_> = self
            .themes
            .iter()
            .filter(|theme| theme.appearance == appearance)
            .collect();
        themes.sort_by(|left, right| {
            (left.name != default, &left.name).cmp(&(right.name != default, &right.name))
        });
        themes
    }

    fn get_for_appearance(&self, appearance: ThemeAppearance, name: &str) -> Option<&NamedTheme> {
        self.themes
            .iter()
            .find(|theme| theme.appearance == appearance && theme.name == name)
    }

    /// The theme named `light_name` or `dark_name` for the appearance. An unknown name, or a name
    /// of the other appearance, falls back to that appearance's default.
    pub fn resolve(&self, dark: bool, light_name: &str, dark_name: &str) -> &NamedTheme {
        let (appearance, name, default) = if dark {
            (ThemeAppearance::Dark, dark_name, DEFAULT_DARK_THEME)
        } else {
            (ThemeAppearance::Light, light_name, DEFAULT_LIGHT_THEME)
        };
        self.get_for_appearance(appearance, name)
            .or_else(|| self.get_for_appearance(appearance, default))
            .expect("Theme registry contains both default theme names")
    }

    /// Replaces themes with the same appearance and name and appends the others. User themes
    /// never replace `Default Light` or `Default Dark`.
    pub fn upsert_themes(&mut self, themes: Vec<NamedTheme>) {
        for theme in themes {
            if theme.is_user && theme.takes_default_name() {
                continue;
            }
            if let Some(existing) = self.themes.iter_mut().find(|existing| {
                existing.appearance == theme.appearance && existing.name == theme.name
            }) {
                *existing = theme;
            } else {
                self.themes.push(theme);
            }
        }
    }
}

fn validate_hex_literal(value: &str) -> bool {
    let Some(hex_digits) = value.strip_prefix('#') else {
        return true;
    };
    matches!(hex_digits.len(), 3 | 6 | 8) && hex_digits.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate_color_map(
    map: &[(String, Value)],
    theme_name: &str,
    section: &str,
) -> Result<(), String> {
    for (token, raw) in map {
        let Some(text) = raw.as_str() else {
            return Err(format!(
                "Theme {theme_name:?}: {section}.{token} must be a color string"
            ));
        };
        if !validate_hex_literal(text) {
            return Err(format!(
                "Theme {theme_name:?}: invalid hex color {text:?} for {section}.{token}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome_colors::contrast;

    fn white() -> Color {
        Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }
    }

    fn black() -> Color {
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }
    }

    fn single_theme(src: &str) -> NamedTheme {
        let mut themes = parse_rune_theme_json(src, false).unwrap();
        assert_eq!(themes.len(), 1);
        themes.remove(0)
    }

    #[test]
    fn dialogs_have_the_hue_of_the_panels_in_every_theme() {
        for theme in &ThemeRegistry::builtin().themes {
            let kit = theme.kit();
            let hue = |color: Color| [color.r - color.g, color.g - color.b];
            let (dialog, panel) = (hue(kit.c.layer_01), hue(kit.c.bg_base));
            for (dialog, panel) in dialog.into_iter().zip(panel) {
                assert!((dialog - panel).abs() < 0.02, "{}", theme.name);
            }
        }
    }

    #[test]
    fn parses_single_theme_and_reads_its_colours() {
        let named = single_theme(
            r##"{
                "name": "Custom Light",
                "palette": {"paper": "#f0ede6"},
                "light": {
                    "bg": "#ffffff", "editor-bg": "paper", "fg": "#161616",
                    "accent": "#2045ff", "muted-bg": "#eeeeee", "border": "#bbbbbb",
                    "sidebar-fg": "#333333", "link": "#4242ff", "syntax-heading": "#223344"
                }
            }"##,
        );

        assert_eq!(named.name, "Custom Light");
        assert_eq!(named.family, "Custom Light");
        assert_eq!(named.appearance, ThemeAppearance::Light);
        let kit = named.kit();
        assert_eq!(kit.c.bg_base, Color::srgb(0xf0ede6));
        assert_eq!(kit.c.text_base, Color::srgb(0x161616));
        assert_eq!(kit.c.page, Color::srgb(0xffffff));
        assert_eq!(kit.c.bg_accent, Color::srgb(0x2045ff));
        assert_eq!(kit.c.border_base, Color::srgb(0xbbbbbb));
        assert_eq!(named.chrome().control_fill, Color::srgb(0xeeeeee));
    }

    #[test]
    fn parses_both_appearances_with_one_suffix_each() {
        let themes = parse_rune_theme_json(
            r##"{
                "name": "Sample Dark",
                "light": {"bg": "#ffffff", "fg": "#000000", "accent": "#ff0000"},
                "dark": {"bg": "#000000", "fg": "#ffffff", "accent": "#ff0000"}
            }"##,
            false,
        )
        .unwrap();

        assert_eq!(themes.len(), 2);
        assert_eq!(themes[0].name, "Sample Light");
        assert_eq!(themes[0].appearance, ThemeAppearance::Light);
        assert!(!themes[0].is_dark());
        assert_eq!(themes[1].name, "Sample Dark");
        assert_eq!(themes[1].appearance, ThemeAppearance::Dark);
        assert!(themes[1].is_dark());
        assert!(themes.iter().all(|theme| !theme.is_user));
    }

    #[test]
    fn parses_family_variants_with_inherited_and_explicit_family_names() {
        let themes = parse_rune_theme_json(
            r##"{
                "family": "Sample",
                "themes": [
                    {
                        "name": "One",
                        "light": {"bg": "#ffffff", "fg": "#000000", "accent": "#ff0000"}
                    },
                    {
                        "name": "Two",
                        "family": "Other",
                        "dark": {"bg": "#000000", "fg": "#ffffff", "accent": "#ff0000"}
                    }
                ]
            }"##,
            true,
        )
        .unwrap();

        assert_eq!(themes.len(), 2);
        assert_eq!(themes[0].name, "One");
        assert_eq!(themes[0].family, "Sample");
        assert_eq!(themes[1].name, "Two");
        assert_eq!(themes[1].family, "Other");
    }

    #[test]
    fn reports_invalid_json_missing_sections_and_missing_colours() {
        for (src, expected_error) in [
            ("{", "Invalid theme JSON"),
            (r#"{"themes":[]}"#, "nonempty themes array"),
            (r#"{"light":false}"#, "light section must be a JSON object"),
            (r#"{"name":"Empty"}"#, "light or dark object section"),
            (
                r##"{"light":{"fg":"#000000","accent":"#ff0000"}}"##,
                "editor-bg or bg",
            ),
            (
                r##"{"dark":{"bg":"#000000","accent":"#ff0000"}}"##,
                "editor-fg or fg",
            ),
        ] {
            let error = parse_rune_theme_json(src, true).unwrap_err();
            assert!(error.contains(expected_error), "{error}");
        }
    }

    #[test]
    fn rejects_non_ascii_short_hex_and_invalid_field_types_without_panicking() {
        for bad in ["#éa", "#fffa"] {
            let source =
                format!(r##"{{"name":"BadHex","light":{{"bg":"{bad}","fg":"#111111"}}}}"##);
            assert!(parse_rune_theme_json(&source, true).is_err(), "{bad}");
        }
        assert!(
            parse_rune_theme_json(
                r##"{"name":"BadSection","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#ff0000"},"dark":[]}"##,
                true,
            )
            .is_err()
        );
        assert!(
            parse_rune_theme_json(
                r##"{"name":"BadToken","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#ff0000","selection":12}}"##,
                true,
            )
            .is_err()
        );
    }

    #[test]
    fn bundled_theme_files_parse_and_builtin_lists_the_expected_names() {
        for source in BUNDLED_THEME_SOURCES {
            assert!(parse_rune_theme_json(source, false).is_ok());
        }

        let registry = ThemeRegistry::builtin();
        assert_eq!(registry.themes.len(), 22);
        for name in [
            "Nord Dark",
            "Framer Light",
            "Catppuccin Mocha",
            DEFAULT_LIGHT_THEME,
            DEFAULT_DARK_THEME,
        ] {
            assert!(
                registry.themes.iter().any(|theme| theme.name == name),
                "{name}"
            );
        }
    }

    #[test]
    fn every_bundled_theme_gives_a_readable_frame() {
        let registry = ThemeRegistry::builtin();
        for named in &registry.themes {
            assert!(!named.is_user);
            assert_readable(named);
        }
    }

    #[test]
    fn a_sparse_or_unreadable_user_theme_still_gives_a_readable_frame() {
        for source in [
            r##"{"name":"Sparse","dark":{"bg":"#101010","fg":"#eeeeee"}}"##,
            r##"{"name":"Clash","light":{"bg":"#ffffff","fg":"#111111","titlebar-bg":"#000000",
                "muted-bg":"#111111","statusbar-bg":"#101010","code-bg":"#000000",
                "kbd-bg":"#000000","accent":"#111111","accent-fg":"#000000","marker":"#fefefe",
                "selection":"#000000","link":"#ffffff"}}"##,
        ] {
            assert_readable(&single_theme(source));
        }
    }

    fn assert_readable(named: &NamedTheme) {
        let (kit, chrome) = (named.kit(), named.chrome());
        let text = kit.c.text_base;
        for (role, fg, bg) in [
            ("panel", text, chrome.panel),
            ("top bar", text, chrome.top_bar),
            ("strip", text, chrome.strip),
            ("status bar", text, chrome.status_bar),
            ("control", text, chrome.control_fill),
            ("well", text, chrome.inset_well),
            ("selected", text, chrome.selected_fill),
            ("kbd", chrome.kbd_text, chrome.kbd_bg),
            ("faint", chrome.faint_text, chrome.panel),
            ("accent ink", chrome.accent_ink, chrome.accent),
            ("soft", chrome.accent_soft, chrome.accent_ink),
            ("accent text", chrome.accent_text, chrome.status_bar),
            ("accent weak", chrome.accent_weak, chrome.control_fill),
            ("link", chrome.link, chrome.panel),
        ] {
            let ratio = contrast(fg, bg);
            assert!(ratio >= 3.0, "{} {role}: {ratio:.2}", named.name);
        }
        let paper = named.paper().c;
        for (role, fg, least) in [
            ("ink", paper.black, 3.0),
            ("subtitle", paper.text_muted, 3.0),
            ("bar number", paper.text_weak, 3.0),
            ("label", paper.text_faint, 2.5),
            ("staff", paper.icon_muted, 2.0),
            ("playhead", paper.info.fg, 3.0),
            ("cursor", paper.bg_accent, 2.0),
            ("short bar", paper.warning.fg, 3.0),
        ] {
            let ratio = contrast(fg, paper.white);
            assert!(ratio >= least, "{} paper {role}: {ratio:.2}", named.name);
        }
    }

    #[test]
    fn default_dark_gives_the_mockup_frame() {
        let registry = ThemeRegistry::builtin();
        let named = registry.resolve(true, DEFAULT_LIGHT_THEME, DEFAULT_DARK_THEME);
        let (kit, chrome) = (named.kit(), named.chrome());

        let hex = Color::srgb;
        assert_eq!(
            (kit.c.page, kit.c.bg_accent, kit.c.submit_fg),
            (hex(0x0f131a), hex(0xf28519), hex(0x1d1204))
        );
        assert_eq!(
            [
                chrome.top_bar,
                chrome.strip,
                chrome.status_bar,
                chrome.panel,
                chrome.control_fill,
                chrome.control_border,
                chrome.strong_border,
                chrome.inset_well,
                chrome.kbd_border,
                chrome.faint_text,
                chrome.selected_fill,
                chrome.selected_ring,
                chrome.link,
            ],
            [
                0x202733, 0x10141c, 0x10141c, 0x1a202b, 0x202836, 0x2f3a4c, 0x3a4658, 0x141922,
                0x45526a, 0x6c7a90, 0x31405a, 0x6f86ad, 0x79d8ec,
            ]
            .map(hex)
        );
    }

    #[test]
    fn the_paper_is_beige_in_the_light_and_the_panels_colour_in_the_dark() {
        let registry = ThemeRegistry::builtin();
        for named in registry.dark_themes() {
            assert_eq!(
                named.paper().c.white,
                named.chrome().panel,
                "{}",
                named.name
            );
        }
        for named in registry.light_themes() {
            assert_eq!(named.paper().c.white, Color::srgb(0xfbf8f0));
        }
    }

    #[test]
    fn registry_lists_and_resolves_theme_names() {
        let registry = ThemeRegistry::builtin();
        let light = registry.light_themes();
        let dark = registry.dark_themes();
        for (themes, default, appearance) in [
            (&light, DEFAULT_LIGHT_THEME, ThemeAppearance::Light),
            (&dark, DEFAULT_DARK_THEME, ThemeAppearance::Dark),
        ] {
            assert_eq!(themes[0].name, default);
            assert!(themes.iter().all(|theme| theme.appearance == appearance));
            assert!(
                themes[1..]
                    .windows(2)
                    .all(|pair| pair[0].name < pair[1].name)
            );
        }

        let light_name = &light[1].name;
        let dark_name = &dark[1].name;
        assert_eq!(
            registry.resolve(false, light_name, dark_name).name,
            *light_name
        );
        assert_eq!(
            registry.resolve(true, light_name, dark_name).name,
            *dark_name
        );
        assert_eq!(
            registry.resolve(true, light_name, light_name).name,
            DEFAULT_DARK_THEME
        );
        assert_eq!(
            registry.resolve(false, "Missing", dark_name).name,
            DEFAULT_LIGHT_THEME
        );
        assert_eq!(
            registry.resolve(true, light_name, "Missing").name,
            DEFAULT_DARK_THEME
        );
    }

    #[test]
    fn user_theme_named_like_a_default_does_not_replace_it() {
        let mut registry = ThemeRegistry::builtin();
        let spoofed = parse_rune_theme_json(
            r##"{"name":"Default Light","light":{"bg":"#101010","fg":"#f0f0f0","accent":"#ff0000"}}"##,
            true,
        )
        .expect("parse light theme named Default Light");
        registry.upsert_themes(spoofed);

        let resolved = registry.resolve(false, DEFAULT_LIGHT_THEME, DEFAULT_DARK_THEME);
        assert_eq!(resolved.kit().c.bg_base, Color::srgb(0xf7f8fa));
        assert!(!resolved.is_user);
    }

    #[test]
    fn load_with_user_dir_loads_valid_files_and_reports_invalid_ones() {
        let dir = std::env::temp_dir().join(format!(
            "tabslinger-themes-{}-load-with-user-dir",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("custom.json"),
            r##"{"name":"Custom Light","light":{"bg":"#ffffff","fg":"#000000","accent":"#ff0000"}}"##,
        )
        .unwrap();
        fs::write(dir.join("broken.json"), r#"{"name":"Broken"}"#).unwrap();

        let (registry, errors) = ThemeRegistry::load_with_user_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        assert!(
            registry
                .light_themes()
                .iter()
                .any(|theme| theme.name == "Custom Light")
        );
        let [error] = errors.as_slice() else {
            panic!("Expected one error, got {errors:?}");
        };
        assert!(error.contains("broken.json"), "{error}");
    }

    #[test]
    fn the_newest_file_wins_when_user_files_share_a_theme_name() {
        let dir = std::env::temp_dir().join(format!(
            "tabslinger-themes-{}-newest-file-wins",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // A second import of `Paper.json` is saved as `Paper-2.json`, which sorts first by name.
        let older = dir.join("Paper.json");
        let newer = dir.join("Paper-2.json");
        fs::write(
            &older,
            r##"{"name":"Paper","light":{"bg":"#000000","fg":"#ffffff"}}"##,
        )
        .unwrap();
        fs::write(
            &newer,
            r##"{"name":"Paper","light":{"bg":"#ffffff","fg":"#000000"}}"##,
        )
        .unwrap();
        let now = std::time::SystemTime::now();
        for (path, age) in [(&older, 60), (&newer, 0)] {
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(now - std::time::Duration::from_secs(age))
                .unwrap();
        }

        let (registry, errors) = ThemeRegistry::load_with_user_dir(&dir);
        let _ = fs::remove_dir_all(&dir);

        assert!(errors.is_empty(), "{errors:?}");
        let paper = registry.resolve(false, "Paper", DEFAULT_DARK_THEME);
        assert_eq!(paper.kit().c.bg_base, white());
    }

    #[test]
    fn file_theme_kit_takes_the_theme_colours() {
        let theme = single_theme(
            r##"{"name":"Plain Light","light":{"bg":"#ffffff","fg":"#000000","accent":"#ff0000"}}"##,
        );
        let kit = theme.kit();

        assert!(!kit.dark);
        assert_eq!(kit.c.page, white());
        assert_eq!(kit.c.bg_base, white());
        assert_eq!(kit.c.text_base, black());
        assert_eq!(kit.c.bg_accent, Color::srgb(0xff0000));
    }

    #[test]
    fn a_theme_without_an_accent_uses_the_cursor_orange() {
        let theme =
            single_theme(r##"{"name":"No Accent","light":{"bg":"#ffffff","fg":"#000000"}}"##);

        assert_eq!(theme.kit().c.bg_accent, Color::srgb(0xf28519));
        assert_eq!(theme.kit().c.bg_base, white());
    }
}
