//! Fuzzy ranking of command names against what was typed.

/// The first letter of a word.
const WORD_START: i32 = 8;
/// The letter after the one before.
const RUN: i32 = 6;
/// The first letter of the label.
const LABEL_START: i32 = 3;
/// One point less for this many letters of label: a short name wins a tie.
const LETTERS_PER_POINT: usize = 8;

/// How well `query` names `label`; None when it does not. Every word of the query has its
/// letters in the label in order; the words may come in any order.
pub fn score(query: &str, label: &str) -> Option<i32> {
    let label: Vec<char> = label.to_lowercase().chars().collect();
    let words = query.to_lowercase();
    let mut total = -((label.len() / LETTERS_PER_POINT) as i32);
    for word in words.split_whitespace() {
        total += word_score(word, &label)?;
    }
    Some(total)
}

/// The best way to place the letters of `word` in `label`.
fn word_score(word: &str, label: &[char]) -> Option<i32> {
    // `best[j]`: the best score with the letters so far, the last of them at `j`.
    let mut best: Vec<Option<i32>> = Vec::new();
    for (index, letter) in word.chars().enumerate() {
        let mut next = vec![None; label.len()];
        // The best of the earlier letters ending at least two places back.
        let mut apart: Option<i32> = None;
        for at in 0..label.len() {
            if at >= 2 && index > 0 {
                apart = apart.max(best[at - 2]);
            }
            if label[at] != letter {
                continue;
            }
            let before = if index == 0 {
                Some(0)
            } else {
                let run = at.checked_sub(1).and_then(|at| best[at]);
                apart.max(run.map(|score| score + RUN))
            };
            next[at] = before.map(|score| score + place_score(label, at));
        }
        best = next;
    }
    best.into_iter().flatten().max()
}

fn place_score(label: &[char], at: usize) -> i32 {
    let starts_word = at == 0 || !label[at - 1].is_alphanumeric();
    1 + if starts_word { WORD_START } else { 0 } + if at == 0 { LABEL_START } else { 0 }
}

/// The indices of the labels that `query` names, best first. Ties, and an empty query, list
/// the `recent` ones first, newest first, then the rest as they come.
pub fn rank(query: &str, labels: &[&str], recent: &[usize]) -> Vec<usize> {
    let age = |index: usize| {
        recent
            .iter()
            .position(|&used| used == index)
            .unwrap_or(recent.len())
    };
    let mut found: Vec<(i32, usize, usize)> = labels
        .iter()
        .enumerate()
        .filter_map(|(index, label)| Some((-score(query, label)?, age(index), index)))
        .collect();
    if query.trim().is_empty() {
        found.iter_mut().for_each(|entry| entry.0 = 0);
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, index)| index).collect()
}

/// The bar number typed as "12", "bar 12" or "go to bar 12".
pub fn typed_bar(query: &str) -> Option<usize> {
    let query = query.trim().to_lowercase();
    let digits = query.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let before = query[..query.len() - digits.len()].trim();
    let names_a_bar = matches!(before, "" | "bar" | "go to bar" | "go to" | "go");
    digits.parse().ok().filter(|_| names_a_bar)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: [&str; 6] = [
        "Tremolo pick",
        "Palm mute",
        "Bar Settings…",
        "Bend…",
        "Go to B Verse",
        "Delete Track",
    ];

    fn ranked(query: &str, recent: &[usize]) -> Vec<&'static str> {
        rank(query, &LABELS, recent)
            .into_iter()
            .map(|index| LABELS[index])
            .collect()
    }

    #[test]
    fn letters_at_the_start_of_words_rank_first() {
        assert_eq!(ranked("pm", &[]), ["Palm mute"]);
        assert_eq!(ranked("be", &[])[0], "Bend…");
        assert_eq!(ranked("bs", &[])[0], "Bar Settings…");
        assert_eq!(ranked("zz", &[]), Vec::<&str>::new());
    }

    #[test]
    fn words_match_in_any_order() {
        assert_eq!(ranked("verse go", &[]), ["Go to B Verse"]);
        assert_eq!(ranked("track del", &[]), ["Delete Track"]);
    }

    #[test]
    fn recent_commands_come_first_when_nothing_else_tells_them_apart() {
        assert_eq!(
            ranked("", &[3, 5]),
            [
                "Bend…",
                "Delete Track",
                "Tremolo pick",
                "Palm mute",
                "Bar Settings…",
                "Go to B Verse"
            ]
        );
        assert_eq!(rank("a", &["Tab", "Tag"], &[1]), [1, 0]);
    }

    #[test]
    fn a_typed_number_names_a_bar() {
        for query in ["12", " bar 12", "Go to bar 12"] {
            assert_eq!(typed_bar(query), Some(12), "{query}");
        }
        for query in ["", "voice 2", "12x", "32nd"] {
            assert_eq!(typed_bar(query), None, "{query}");
        }
    }
}
