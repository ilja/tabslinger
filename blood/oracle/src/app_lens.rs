//! Every lens of the app from its opening to its closing, and the song it leaves.

use std::io;

use tabslinger_core::{
    Author, Command, Document, EditorKey, EditorSession, LensDraft, LensKey, LensKind, LensTargets,
    TextDraft, TextKind, encode_song, sample_song, technique_song, technique_status,
};

use crate::editor::{LENSES, keys_text, lens_keys, open_draft};
use crate::random::Random;
use crate::song_text::hash;
use crate::writer::Golden;

/// Cases of each lens.
const CASES: u64 = 8;

/// The commands of one way to close a lens, and the name of the step.
fn closing(how: &str, draft: &dyn LensDraft) -> (String, Vec<Command>) {
    let label = draft.label();
    match how {
        "enter" => (label.into(), draft.commands()),
        "leave" if draft.untouched_new() => (label.into(), Vec::new()),
        "leave" => (label.into(), draft.commands_on_leaving()),
        "escape" => (label.into(), Vec::new()),
        _ => (format!("Remove {}", label.to_lowercase()), draft.removal()),
    }
}

/// "<song>\t<bar> <beat> <string>[ <bar> <beat>]\t<lens>\t<keys>\t<how>\t<step>\t<hash of the
/// song file>". The step is "-" when the closing made none. None where the lens does not open.
fn case(random: &mut Random, kind: LensKind, number: u64) -> Option<String> {
    let technique = random.chance(50);
    let song = if technique {
        technique_song()
    } else {
        sample_song()
    };
    let mut session = EditorSession::new(Document::new(song));
    let bar = random.below(session.document().song().bars.len());
    let beat = random.below(4);
    let string = u8::try_from(random.below(6) + 1).expect("a string");
    session.set_cursor(session.cursor_at(bar, beat, Some(string)));
    let mut place = format!("{bar} {beat} {string}");
    if random.chance(30) {
        let end = random.below(6);
        session.extend_to(session.cursor_at(bar, end, None));
        place.push_str(&format!(" {bar} {end}"));
    }
    let targets = LensTargets::of(&session);
    if technique_status(EditorKey::Lens(kind), &targets)
        .blocked
        .is_some()
    {
        return None;
    }
    let mut used = Vec::new();
    let mut words = String::new();
    let text_kind = match kind {
        LensKind::ChordName => Some(TextKind::ChordName),
        LensKind::Text => Some(TextKind::Text),
        _ => None,
    };
    let draft: Box<dyn LensDraft> = if let Some(text) = text_kind {
        let mut draft = TextDraft::open(targets, text)?;
        if number != 0 {
            words = random.pick(&["Em7", "let it ring", "½ é", " "]).into();
            draft.set_text(&words);
        }
        Box::new(draft)
    } else {
        let mut draft = open_draft(kind, targets)?;
        // The first case of each lens closes it untouched.
        let count = if number == 0 { 0 } else { 6 };
        used = lens_keys(random, kind, count);
        used.retain(|key: &LensKey| draft.press(*key));
        draft
    };
    let how = match number {
        0 => "enter",
        _ => random.pick(&["enter", "enter", "leave", "remove", "escape"]),
    };
    let (label, commands) = closing(how, &*draft);
    let applied = commands.is_empty()
        || session
            .edit_document(|document| document.apply_all(Author::User, &label, &commands))
            .is_ok();
    let step = match session.document().history().last() {
        _ if !applied => "!".into(),
        Some(step) => step.label.clone(),
        None => "-".into(),
    };
    let keys = if text_kind.is_some() {
        words
    } else {
        keys_text(&used)
    };
    let song = hash(&[encode_song(session.document().song())]);
    Some(format!(
        "{}\t{place}\t{kind:?}\t{keys}\t{how}\t{step}\t{song}",
        usize::from(technique)
    ))
}

pub fn write() -> io::Result<()> {
    let mut random = Random(9000);
    let mut lines = Vec::new();
    for kind in LENSES {
        for number in 0..CASES {
            let line = (0..500).find_map(|_| case(&mut random, kind, number));
            lines.push(line.expect("a place where the lens opens"));
        }
    }
    let mut golden = Golden::new(
        "app",
        "Each lens from its opening to its closing, and the song after it.",
    );
    golden.strings("GOLDEN_LENS_USES", &lines);
    golden.save("app/golden/lens_golden_tests.blood")
}
