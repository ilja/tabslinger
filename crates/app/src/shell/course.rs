//! Swing and the signs from the Bar menu and the command palette, on the cursor's bar.

use tabslinger_core::{
    Author, ClearSign, Command, EndSign, PlacedSign, SetSign, SetSwing, Sign, SignPlace, StartSign,
    Swing,
};

use crate::app_state::AppState;

/// What a course action puts on a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseMark {
    Swing(Swing),
    /// A sign the bar has is taken off again.
    Sign(Sign),
}

/// The marks of one bar, as the menu checks them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BarCourse {
    pub swing: Swing,
    pub start_sign: Option<StartSign>,
    pub end_sign: Option<EndSign>,
}

impl BarCourse {
    pub fn holds(self, mark: CourseMark) -> bool {
        match mark {
            CourseMark::Swing(swing) => self.swing == swing,
            CourseMark::Sign(sign) => match sign.placed() {
                PlacedSign::Start(sign) => self.start_sign == Some(sign),
                PlacedSign::End(sign) => self.end_sign == Some(sign),
            },
        }
    }
}

impl AppState {
    pub fn bar_course(&self) -> BarCourse {
        let session = self.open.session();
        let bar = &session.document().song().bars[session.cursor().bar];
        BarCourse {
            swing: bar.swing,
            start_sign: bar.start_sign,
            end_sign: bar.end_sign,
        }
    }

    /// Put `mark` on the cursor's bar as one undo step; a refusal shows in the status bar.
    pub fn mark_course(&mut self, mark: CourseMark) {
        let bar = u32::try_from(self.open.session().cursor().bar).expect("bar index fits u32") + 1;
        let held = self.bar_course().holds(mark);
        let command = match mark {
            CourseMark::Swing(swing) => Command::SetSwing(SetSwing { bar, swing }),
            CourseMark::Sign(sign) if held => Command::ClearSign(ClearSign {
                bar,
                at: Some(match sign.placed() {
                    PlacedSign::Start(_) => SignPlace::Start,
                    PlacedSign::End(_) => SignPlace::End,
                }),
            }),
            CourseMark::Sign(sign) => Command::SetSign(SetSign { bar, sign }),
        };
        let applied = self.open.session_mut().edit_document(|document| {
            document.apply_all(Author::User, "Bar settings", std::slice::from_ref(&command))
        });
        match applied {
            Ok(_) => self.refresh_score(),
            Err(step) => self.report_until_a_key(step.error.to_string()),
        }
    }
}
