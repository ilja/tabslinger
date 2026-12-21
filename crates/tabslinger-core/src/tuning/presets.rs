//! The named tunings.

use super::Tuning;

/// A named tuning with a stable id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TuningPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub tuning: Tuning,
}

/// A preset from its open pitches, listed from string 1 (highest) to string 6.
const fn preset(id: &'static str, label: &'static str, open_midi: [u8; 6]) -> TuningPreset {
    TuningPreset {
        id,
        label,
        tuning: Tuning { open_midi },
    }
}

pub const TUNING_PRESETS: &[TuningPreset] = &[
    preset("standard", "Standard", [64, 59, 55, 50, 45, 40]),
    preset("half_step_down", "Half step down", [63, 58, 54, 49, 44, 39]),
    preset("full_step_down", "Full step down", [62, 57, 53, 48, 43, 38]),
    preset("drop_d", "Drop D", [64, 59, 55, 50, 45, 38]),
    preset("drop_c", "Drop C", [62, 57, 53, 48, 43, 36]),
    preset("double_drop_d", "Double drop D", [62, 59, 55, 50, 45, 38]),
    preset("dadgad", "DADGAD", [62, 57, 55, 50, 45, 38]),
    preset("open_g", "Open G", [62, 59, 55, 50, 43, 38]),
    preset("open_d", "Open D", [62, 57, 54, 50, 45, 38]),
    preset("open_e", "Open E", [64, 59, 56, 52, 47, 40]),
    preset("open_a", "Open A", [64, 61, 57, 52, 45, 40]),
    preset("open_c", "Open C", [64, 60, 55, 48, 43, 36]),
];

/// The tuning of preset `id`.
pub fn tuning_preset(id: &str) -> Option<Tuning> {
    TUNING_PRESETS
        .iter()
        .find(|preset| preset.id == id)
        .map(|preset| preset.tuning)
}

impl Tuning {
    /// The preset with these pitches.
    pub fn preset(self) -> Option<&'static TuningPreset> {
        TUNING_PRESETS.iter().find(|preset| preset.tuning == self)
    }

    /// The preset's label, else "Custom".
    pub fn label(self) -> &'static str {
        self.preset().map_or("Custom", |preset| preset.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_pitch_name;

    #[test]
    fn preset_pitches_match_their_string_names() {
        for (id, expected) in [
            ("standard", "E2 A2 D3 G3 B3 E4"),
            ("half_step_down", "Eb2 Ab2 Db3 Gb3 Bb3 Eb4"),
            ("full_step_down", "D2 G2 C3 F3 A3 D4"),
            ("drop_d", "D2 A2 D3 G3 B3 E4"),
            ("drop_c", "C2 G2 C3 F3 A3 D4"),
            ("double_drop_d", "D2 A2 D3 G3 B3 D4"),
            ("dadgad", "D2 A2 D3 G3 A3 D4"),
            ("open_g", "D2 G2 D3 G3 B3 D4"),
            ("open_d", "D2 A2 D3 F#3 A3 D4"),
            ("open_e", "E2 B2 E3 G#3 B3 E4"),
            ("open_a", "E2 A2 E3 A3 C#4 E4"),
            ("open_c", "C2 G2 C3 G3 C4 E4"),
        ] {
            let midi: Vec<u8> = expected
                .split(' ')
                .rev()
                .map(|name| parse_pitch_name(name).unwrap())
                .collect();
            assert_eq!(tuning_preset(id).unwrap().open_midi.to_vec(), midi, "{id}");
        }
    }

    #[test]
    fn a_tuning_names_its_preset_or_custom() {
        assert_eq!(tuning_preset("drop_d").unwrap().label(), "Drop D");
        let custom = Tuning {
            open_midi: [64, 59, 55, 50, 45, 41],
        };
        assert_eq!(custom.label(), "Custom");
        assert_eq!(tuning_preset("nope"), None);
    }
}
