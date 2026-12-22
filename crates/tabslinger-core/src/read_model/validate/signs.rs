//! Signs that lead nowhere or that nothing leads to.

use serde::Serialize;

use crate::{EndSign, MasterBar, Sign, StartSign, Until, coda_for, segno_for};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SignWarning {
    /// "no_target" or "unused_sign".
    pub code: &'static str,
    pub bar: u32,
    pub message: String,
}

/// Every jump without its target and every sign that no jump uses, in bar order.
pub(super) fn sign_warnings(bars: &[MasterBar]) -> Vec<SignWarning> {
    let course = Course::of(bars);
    let mut warnings = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        let number = u32::try_from(index).expect("bar index fits u32") + 1;
        let mut warn = |code, message| {
            warnings.push(SignWarning {
                code,
                bar: number,
                message,
            });
        };
        if let Some(sign) = bar.start_sign {
            let used = match sign {
                StartSign::Segno => course
                    .ds_bars
                    .iter()
                    .any(|&ds| segno_for(bars, ds) == Some(index)),
                StartSign::Coda => course
                    .to_codas
                    .iter()
                    .any(|&from| coda_for(bars, from) == Some(index)),
            };
            if !used {
                let user = match sign {
                    StartSign::Segno => "D.S.",
                    StartSign::Coda => "To Coda",
                };
                warn(
                    "unused_sign",
                    format!("No {user} leads to this {}.", Sign::from(sign)),
                );
            }
        }
        let Some(sign) = bar.end_sign else {
            continue;
        };
        let named = Sign::from(sign);
        match sign {
            EndSign::ToCoda => {
                if coda_for(bars, index).is_none() {
                    warn("no_target", "To Coda has no Coda after it.".into());
                }
                if !course.al_coda {
                    warn(
                        "unused_sign",
                        "No D.C. or D.S. al Coda uses this To Coda.".into(),
                    );
                }
            }
            EndSign::Fine if !course.al_fine => {
                warn(
                    "unused_sign",
                    "No D.C. or D.S. al Fine uses this Fine.".into(),
                );
            }
            EndSign::Fine => {}
            _ => {
                if sign.goes_to_segno() && segno_for(bars, index).is_none() {
                    warn(
                        "no_target",
                        format!("{named} has no Segno at or before it."),
                    );
                }
                if sign.jump_until() == Some(Until::Fine) && !course.fine {
                    warn("no_target", format!("{named} has no Fine."));
                }
                if sign.jump_until() == Some(Until::Coda) && course.to_codas.is_empty() {
                    warn("no_target", format!("{named} has no To Coda."));
                }
            }
        }
    }
    warnings
}

/// Which signs the song holds.
struct Course {
    ds_bars: Vec<usize>,
    to_codas: Vec<usize>,
    fine: bool,
    al_fine: bool,
    al_coda: bool,
}

impl Course {
    fn of(bars: &[MasterBar]) -> Self {
        let ends = || {
            bars.iter()
                .enumerate()
                .filter_map(|(index, bar)| Some((index, bar.end_sign?)))
        };
        Self {
            ds_bars: ends()
                .filter(|(_, sign)| sign.goes_to_segno())
                .map(|(index, _)| index)
                .collect(),
            to_codas: ends()
                .filter(|&(_, sign)| sign == EndSign::ToCoda)
                .map(|(index, _)| index)
                .collect(),
            fine: ends().any(|(_, sign)| sign == EndSign::Fine),
            al_fine: ends().any(|(_, sign)| sign.jump_until() == Some(Until::Fine)),
            al_coda: ends().any(|(_, sign)| sign.jump_until() == Some(Until::Coda)),
        }
    }
}
