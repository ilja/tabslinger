//! The song, its editor and its engraver for a window written in Blood. A key or a click runs the
//! same editor as in the app; the window asks for the systems it shows, as the text `dump_layout`
//! writes.

use tabslinger_core::{Document, EditorKey, EditorSession, long_sample_song, sample_song};
use tabslinger_engrave::{
    CursorGeometry, Engraver, LayoutOptions, Point, ScoreLayout, clamp_to_system, dump_layout,
    hit_test_system, voice_at,
};

pub struct Score {
    session: EditorSession,
    engraver: Engraver,
    layout: ScoreLayout,
}

impl Score {
    /// The sample song, repeated to `bars` bars; as it is with 0.
    pub fn open(bars: usize) -> Self {
        let song = match bars {
            0 => sample_song(),
            bars => long_sample_song(bars),
        };
        let mut engraver = Engraver::default();
        let layout = engraver.engrave(&song, 0, LayoutOptions::default(), Vec::new());
        Self {
            session: EditorSession::new(Document::new(song)),
            engraver,
            layout,
        }
    }

    /// True when the key changed the score and not only the cursor.
    pub fn press(&mut self, key: EditorKey) -> bool {
        let before = self.session.document().revision();
        // A key that cannot do anything here leaves all as it is.
        let _ = self.session.press(key);
        if self.session.document().revision() == before {
            return false;
        }
        let systems = std::mem::take(&mut self.layout.systems);
        let song = self.session.document().song();
        self.layout = self.engraver.engrave(song, 0, self.layout.options, systems);
        true
    }

    /// Puts the cursor where `at` lies on system `index`.
    pub fn click(&mut self, index: usize, at: Point) {
        let Some(system) = self.layout.systems.get(index) else {
            return;
        };
        let at = clamp_to_system(system, at);
        let active = self.session.cursor().voice;
        let voice = voice_at(system, at, active).unwrap_or(active);
        if let Some(hit) = hit_test_system(system, at, voice) {
            let cursor = self
                .session
                .cursor_in(hit.voice, hit.bar, hit.beat, hit.string);
            self.session.set_cursor(cursor);
        }
    }

    pub fn heights(&self) -> impl ExactSizeIterator<Item = f32> {
        self.layout.systems.iter().map(|s| s.height as f32)
    }

    /// System `index` alone, as text.
    pub fn system(&self, index: usize) -> String {
        let systems = self.layout.systems.get(index).cloned();
        dump_layout(&ScoreLayout {
            systems: systems.into_iter().collect(),
            ..ScoreLayout {
                options: self.layout.options,
                track: self.layout.track,
                height: self.layout.height,
                systems: Vec::new(),
            }
        })
    }

    pub fn cursor(&self) -> Option<CursorGeometry> {
        self.layout.locate_cursor(self.session.cursor_address())
    }
}

/// The key a code of the window stands for: digits are 0 to 9.
fn key(code: u32) -> Option<EditorKey> {
    Some(match code {
        0..=9 => EditorKey::Digit(code as u8),
        10 => EditorKey::Left,
        11 => EditorKey::Right,
        12 => EditorKey::Up,
        13 => EditorKey::Down,
        14 => EditorKey::Undo,
        15 => EditorKey::Redo,
        16 => EditorKey::Delete,
        17 => EditorKey::InsertBarAfter,
        _ => return None,
    })
}

/// # Safety
///
/// `ptr` must point to `len` values that nothing else uses during the call.
unsafe fn slice<'a, T>(ptr: *mut T, len: usize) -> &'a mut [T] {
    if len == 0 {
        return &mut [];
    }
    // SAFETY: as the caller promises.
    unsafe { std::slice::from_raw_parts_mut(ptr, len) }
}

/// # Safety
///
/// `score` must come from [`score_open`] and not be closed or in use.
unsafe fn opened<'a>(score: u64) -> &'a mut Score {
    // SAFETY: as the caller promises.
    unsafe { &mut *(score as *mut Score) }
}

/// Opens a score of `bars` bars; [`score_close`] frees it.
#[unsafe(no_mangle)]
pub extern "C" fn score_open(bars: u64) -> u64 {
    Box::into_raw(Box::new(Score::open(bars as usize))) as u64
}

/// # Safety
///
/// See [`opened`]; `score` is gone after the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_close(score: u64) {
    // SAFETY: as the caller promises.
    drop(unsafe { Box::from_raw(score as *mut Score) });
}

/// Returns 1 when the score changed.
///
/// # Safety
///
/// See [`opened`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_press(score: u64, code: u32) -> u32 {
    // SAFETY: as the caller promises.
    let score = unsafe { opened(score) };
    key(code).is_some_and(|key| score.press(key)).into()
}

/// # Safety
///
/// See [`opened`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_click(score: u64, system: u64, x: f32, y: f32) {
    let at = Point {
        x: x.into(),
        y: y.into(),
    };
    // SAFETY: as the caller promises.
    unsafe { opened(score) }.click(system as usize, at);
}

/// Writes the systems' heights and returns how many there are.
///
/// # Safety
///
/// See [`opened`] and [`slice`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_heights(score: u64, out: *mut f32, len: usize) -> u64 {
    // SAFETY: as the caller promises.
    let (score, out) = unsafe { (opened(score), slice(out, len)) };
    let heights = score.heights();
    let count = heights.len();
    out.iter_mut()
        .zip(heights)
        .for_each(|(out, height)| *out = height);
    count as u64
}

/// Writes system `index` as text and returns its length. Nothing is written when it is longer
/// than `len`.
///
/// # Safety
///
/// See [`opened`] and [`slice`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_system(score: u64, index: u64, out: *mut u8, len: usize) -> u64 {
    // SAFETY: as the caller promises.
    let (score, out) = unsafe { (opened(score), slice(out, len)) };
    let text = score.system(index as usize);
    if let Some(out) = out.get_mut(..text.len()) {
        out.copy_from_slice(text.as_bytes());
    }
    text.len() as u64
}

/// Writes the cursor's column and its box on the string, each as x, y, width and height, and
/// returns its system, or `u64::MAX` when it has no place.
///
/// # Safety
///
/// See [`opened`] and [`slice`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn score_cursor(score: u64, out: *mut f32, len: usize) -> u64 {
    // SAFETY: as the caller promises.
    let (score, out) = unsafe { (opened(score), slice(out, len)) };
    let Some(cursor) = score.cursor() else {
        return u64::MAX;
    };
    let numbers = [cursor.column, cursor.fret_box]
        .into_iter()
        .flat_map(|b| [b.at.x, b.at.y, b.width, b.height]);
    out.iter_mut()
        .zip(numbers)
        .for_each(|(out, number)| *out = number as f32);
    cursor.system as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_and_a_digit_change_one_system_and_undo_brings_it_back() {
        let mut score = Score::open(300);
        let systems: Vec<String> = (0..score.heights().len())
            .map(|i| score.system(i))
            .collect();
        score.click(0, Point { x: 1.0, y: 1.0 });
        let first = score.cursor().expect("a cursor");
        score.click(
            3,
            Point {
                x: 60.0,
                y: first.fret_box.at.y,
            },
        );
        let there = score.cursor().expect("a cursor");
        assert_eq!((first.system, there.system), (0, 3));

        assert!(score.press(EditorKey::Digit(5)));
        let changed: Vec<usize> = (0..systems.len())
            .filter(|&i| score.system(i) != systems[i])
            .collect();
        assert_eq!(changed, [3]);

        assert!(score.press(EditorKey::Undo));
        assert_eq!(score.system(3), systems[3]);
        assert!(!score.press(EditorKey::Right));
    }
}
