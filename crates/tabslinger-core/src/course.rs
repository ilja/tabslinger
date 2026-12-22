//! Marks on master bars that change how the song is played: swing feel, and the signs and
//! jumps that send the player elsewhere.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::MasterBar;

/// How the off-beats of a pair of equal notes are placed. It holds until the next change.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Swing {
    #[default]
    Straight,
    /// Pairs of eighths are played 2:1.
    Eighths,
    /// Pairs of sixteenths are played 2:1.
    Sixteenths,
}

impl Swing {
    pub const ALL: [Self; 3] = [Self::Straight, Self::Eighths, Self::Sixteenths];

    pub fn name(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Eighths => "eighths",
            Self::Sixteenths => "sixteenths",
        }
    }
}

/// A sign at the start of a bar that a jump goes to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartSign {
    Segno,
    Coda,
}

/// A sign at the end of a bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndSign {
    /// Goes to the Coda, after a jump "al Coda".
    ToCoda,
    /// Ends the song, after a jump "al Fine".
    Fine,
    Dc,
    DcAlFine,
    DcAlCoda,
    Ds,
    DsAlFine,
    DsAlCoda,
}

/// Where a jump plays up to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Until {
    End,
    Fine,
    Coda,
}

impl EndSign {
    /// What a jump plays up to; None for a sign that is no jump.
    pub fn jump_until(self) -> Option<Until> {
        match self {
            Self::ToCoda | Self::Fine => None,
            Self::Dc | Self::Ds => Some(Until::End),
            Self::DcAlFine | Self::DsAlFine => Some(Until::Fine),
            Self::DcAlCoda | Self::DsAlCoda => Some(Until::Coda),
        }
    }

    /// True for D.S.; D.C. goes to the start of the song.
    pub fn goes_to_segno(self) -> bool {
        matches!(self, Self::Ds | Self::DsAlFine | Self::DsAlCoda)
    }
}

/// One sign as commands name it. A bar holds at most one at its start and one at its end.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Segno,
    Coda,
    ToCoda,
    Fine,
    Dc,
    DcAlFine,
    DcAlCoda,
    Ds,
    DsAlFine,
    DsAlCoda,
}

/// Which end of its bar a sign stands at.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SignPlace {
    Start,
    End,
}

impl SignPlace {
    pub fn word(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

/// The bar a D.S. at the end of bar `jump` goes to: the last Segno at or before it.
pub fn segno_for(bars: &[MasterBar], jump: usize) -> Option<usize> {
    bars.get(..=jump)?
        .iter()
        .rposition(|bar| bar.start_sign == Some(StartSign::Segno))
}

/// The bar a To Coda at the end of bar `from` goes to: the first Coda after it.
pub fn coda_for(bars: &[MasterBar], from: usize) -> Option<usize> {
    bars.iter()
        .skip(from + 1)
        .position(|bar| bar.start_sign == Some(StartSign::Coda))
        .map(|after| from + 1 + after)
}

/// A sign at its place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacedSign {
    Start(StartSign),
    End(EndSign),
}

impl Sign {
    pub const ALL: [Self; 10] = [
        Self::Segno,
        Self::Coda,
        Self::ToCoda,
        Self::Fine,
        Self::Dc,
        Self::DcAlFine,
        Self::DcAlCoda,
        Self::Ds,
        Self::DsAlFine,
        Self::DsAlCoda,
    ];

    pub fn placed(self) -> PlacedSign {
        use PlacedSign::{End, Start};
        match self {
            Self::Segno => Start(StartSign::Segno),
            Self::Coda => Start(StartSign::Coda),
            Self::ToCoda => End(EndSign::ToCoda),
            Self::Fine => End(EndSign::Fine),
            Self::Dc => End(EndSign::Dc),
            Self::DcAlFine => End(EndSign::DcAlFine),
            Self::DcAlCoda => End(EndSign::DcAlCoda),
            Self::Ds => End(EndSign::Ds),
            Self::DsAlFine => End(EndSign::DsAlFine),
            Self::DsAlCoda => End(EndSign::DsAlCoda),
        }
    }
}

impl Sign {
    /// The name commands use: "ds_al_coda".
    pub fn name(self) -> &'static str {
        match self {
            Self::Segno => "segno",
            Self::Coda => "coda",
            Self::ToCoda => "to_coda",
            Self::Fine => "fine",
            Self::Dc => "dc",
            Self::DcAlFine => "dc_al_fine",
            Self::DcAlCoda => "dc_al_coda",
            Self::Ds => "ds",
            Self::DsAlFine => "ds_al_fine",
            Self::DsAlCoda => "ds_al_coda",
        }
    }
}

impl From<StartSign> for Sign {
    fn from(sign: StartSign) -> Self {
        match sign {
            StartSign::Segno => Self::Segno,
            StartSign::Coda => Self::Coda,
        }
    }
}

impl From<EndSign> for Sign {
    fn from(sign: EndSign) -> Self {
        match sign {
            EndSign::ToCoda => Self::ToCoda,
            EndSign::Fine => Self::Fine,
            EndSign::Dc => Self::Dc,
            EndSign::DcAlFine => Self::DcAlFine,
            EndSign::DcAlCoda => Self::DcAlCoda,
            EndSign::Ds => Self::Ds,
            EndSign::DsAlFine => Self::DsAlFine,
            EndSign::DsAlCoda => Self::DsAlCoda,
        }
    }
}

/// The sign as a score writes it: "D.S. al Coda", "To Coda", "Fine".
impl fmt::Display for Sign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Segno => "Segno",
            Self::Coda => "Coda",
            Self::ToCoda => "To Coda",
            Self::Fine => "Fine",
            Self::Dc => "D.C.",
            Self::DcAlFine => "D.C. al Fine",
            Self::DcAlCoda => "D.C. al Coda",
            Self::Ds => "D.S.",
            Self::DsAlFine => "D.S. al Fine",
            Self::DsAlCoda => "D.S. al Coda",
        })
    }
}
