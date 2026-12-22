//! What each chooser offers, with the key that picks it.

use super::{ChooserOption, ChooserValue};
use crate::{Dynamic, LeftFinger, Ottava, Rasgueado, RightFinger, TrackSound};

const fn option(
    value: ChooserValue,
    key: char,
    label: &'static str,
    name: &'static str,
) -> ChooserOption {
    ChooserOption {
        value,
        key,
        label,
        name,
    }
}

macro_rules! options {
    ($wrap:ident: $($value:ident $key:literal $label:literal $name:literal,)*) => {
        &[$(option(ChooserValue::$wrap($wrap::$value), $key, $label, $name),)*]
    };
}

pub(super) const LEFT: &[ChooserOption] = options![LeftFinger:
    Thumb 't' "T" "Thumb",
    Index '1' "1" "Index",
    Middle '2' "2" "Middle",
    Ring '3' "3" "Ring",
    Little '4' "4" "Little",
];

pub(super) const RIGHT: &[ChooserOption] = options![RightFinger:
    P 'p' "p" "Thumb",
    I 'i' "i" "Index",
    M 'm' "m" "Middle",
    A 'a' "a" "Ring",
    C 'c' "c" "Little",
];

pub(super) const RASGUEADO: &[ChooserOption] = options![Rasgueado:
    Ii '1' "ii" "down, up",
    Mi '2' "mi" "two fingers",
    MiiTriplet '3' "mii" "triplet",
    MiiAnapaest '4' "mii" "anapaest",
    PmpTriplet '5' "pmp" "triplet",
    PmpAnapaest '6' "pmp" "anapaest",
    PeiTriplet '7' "pei" "triplet",
    PeiAnapaest '8' "pei" "anapaest",
    PaiTriplet '9' "pai" "triplet",
    PaiAnapaest 'a' "pai" "anapaest",
    AmiTriplet 'b' "ami" "triplet",
    AmiAnapaest 'c' "ami" "anapaest",
    Ppp 'd' "ppp" "thumb",
    Amii 'e' "amii" "four strokes",
    Amip 'f' "amip" "four strokes",
    Eami 'g' "eami" "four strokes",
    Eamii 'h' "eamii" "five strokes",
    Peami 'i' "peami" "five strokes",
];

pub(super) const DYNAMIC: &[ChooserOption] = options![Dynamic:
    Ppp '1' "ppp" "Softest",
    Pp '2' "pp" "Very soft",
    P '3' "p" "Soft",
    Mp '4' "mp" "Medium soft",
    Mf '5' "mf" "Medium loud",
    F '6' "f" "Loud",
    Ff '7' "ff" "Very loud",
    Fff '8' "fff" "Loudest",
];

const fn octave(sign: Ottava, key: char, label: &'static str, name: &'static str) -> ChooserOption {
    option(ChooserValue::Octave(Some(sign)), key, label, name)
}

pub(super) const OCTAVE: &[ChooserOption] = &[
    octave(Ottava::Up8, '1', "8va", "written lower"),
    octave(Ottava::Down8, '2', "8vb", "written higher"),
    octave(Ottava::Up15, '3', "15ma", "two lower"),
    octave(Ottava::Down15, '4', "15mb", "two higher"),
    option(ChooserValue::Octave(None), '5', "None", "as it sounds"),
];

const fn sound(
    sound: TrackSound,
    key: char,
    label: &'static str,
    name: &'static str,
) -> ChooserOption {
    option(ChooserValue::Sound(Some(sound)), key, label, name)
}

pub(super) const SOUND: &[ChooserOption] = &[
    sound(TrackSound::Clean, '1', "Clean", "from here on"),
    sound(TrackSound::Distorted, '2', "Distorted", "from here on"),
    option(ChooserValue::Sound(None), '3', "None", "no mark here"),
];

pub(super) const SOUND_OF_SELECTION: &[ChooserOption] = &[
    sound(TrackSound::Clean, '1', "Clean", "in the selection"),
    sound(TrackSound::Distorted, '2', "Distorted", "in the selection"),
    option(ChooserValue::Sound(None), '3', "None", "no marks in it"),
];
