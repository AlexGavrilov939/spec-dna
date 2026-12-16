//! This module ranks sections against the words of a task, for
//! `spec-dna context --query`. It uses Okapi BM25 over the sections that it
//! gets, with a weight for the title of their document (ADR 0046, "The
//! rank"). The ranking is deterministic. It uses no network, no model and no
//! stored index.

use std::collections::HashMap;

/// English function words, which do not show the topic.
const STOP: &[&str] = &[
    "a", "about", "after", "all", "also", "an", "and", "any", "are", "as", "at", "be", "been",
    "before", "but", "by", "can", "could", "do", "does", "each", "for", "from", "had", "has",
    "have", "how", "if", "in", "into", "is", "it", "its", "may", "more", "must", "no", "not", "of",
    "on", "or", "other", "our", "should", "so", "some", "such", "than", "that", "the", "their",
    "them", "then", "there", "these", "they", "this", "those", "to", "under", "up", "use", "was",
    "we", "were", "what", "when", "where", "which", "while", "who", "why", "will", "with", "would",
    "you",
];

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// A heading word counts this many times.
const HEADING_WEIGHT: u32 = 3;
/// A term that the title of the document has adds this many times its inverse
/// document frequency to each section of the document that matches.
const TITLE_WEIGHT: f64 = 1.0;

/// A section to rank: the title of its document, its heading and its text.
pub struct Section<'a> {
    pub title: &'a str,
    pub heading: &'a str,
    pub body: &'a str,
}

/// Returns the lowercase words: runs of letters and digits in any script.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

/// The largest length of a term, in characters. `terms` cuts a longer word to
/// this length, so the match, the echo of the terms and the size of the output
/// have a bound that does not depend on the query. A real word is shorter.
pub const MAX_TERM_CHARS: usize = 64;

/// Returns the distinct terms of a query, in the order that they first occur.
/// A term is a word of at least 2 characters that is not a function word. A
/// word of more than `MAX_TERM_CHARS` characters is cut to that length before
/// the other checks, so 2 long words with the same start are 1 term.
pub fn terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in words(query) {
        let w: String = w.chars().take(MAX_TERM_CHARS).collect();
        if w.chars().count() >= 2 && !STOP.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// The largest number of terms that a search uses. The rank compares each word
/// of each section with each term, so the search time grows with the number of
/// terms. The agent text asks for 2 to 4 words in each search (ADR 0046), so 40
/// terms leave room for a whole task question. Each term has at most
/// `MAX_TERM_CHARS` characters, so the terms together have at most
/// `MAX_TERMS * MAX_TERM_CHARS` characters.
pub const MAX_TERMS: usize = 40;

/// Returns the terms of a query that the search uses, and the number of terms
/// that it does not use. The limit `MAX_TERMS` applies after `terms` drops
/// the function words and the repeats. The search keeps the first terms, in
/// the order that they first occur in the query.
pub fn limited_terms(query: &str) -> (Vec<String>, usize) {
    let mut out = terms(query);
    let ignored = out.len().saturating_sub(MAX_TERMS);
    out.truncate(MAX_TERMS);
    (out, ignored)
}

/// A word matches a term if they are equal. A word also matches a term if all
/// of these conditions are true:
///
/// - The common prefix has at least 4 characters.
/// - One of the 2 words is that prefix.
/// - The other one has at most 3 more characters.
///
/// Examples: `gate` and `gates`, `restart` and `restarting`.
///
/// If 1 of the 2 words has a letter outside ASCII, the second condition does
/// not apply, and each word has at most 3 more characters than the prefix
/// (ADR 0046). Thus 2 forms of an inflected word match, such as `клапаны` and
/// `клапана`.
fn matches(word: &str, term: &str) -> bool {
    if word == term {
        return true;
    }
    let prefix = word
        .chars()
        .zip(term.chars())
        .take_while(|(a, b)| a == b)
        .count();
    if prefix < 4 {
        return false;
    }
    let (w, t) = (word.chars().count() - prefix, term.chars().count() - prefix);
    w <= 3 && t <= 3 && (w == 0 || t == 0 || beyond_ascii(word) || beyond_ascii(term))
}

fn beyond_ascii(word: &str) -> bool {
    word.chars().any(|c| !c.is_ascii() && c.is_alphabetic())
}

/// Returns the score of each section for `terms`: its BM25 score, and for a
/// section that matches, the weight of each term that the title of its
/// document has. A section with no match scores 0.
pub fn bm25(terms: &[String], sections: &[Section]) -> Vec<f64> {
    let n = sections.len();
    if n == 0 || terms.is_empty() {
        return vec![0.0; n];
    }
    let mut tf = vec![vec![0u32; terms.len()]; n];
    let mut len = vec![0u32; n];
    for (i, s) in sections.iter().enumerate() {
        let weighted = words(s.heading)
            .map(|w| (w, HEADING_WEIGHT))
            .chain(words(s.body).map(|w| (w, 1)));
        for (w, weight) in weighted {
            len[i] += weight;
            for (k, t) in terms.iter().enumerate() {
                if matches(&w, t) {
                    tf[i][k] += weight;
                }
            }
        }
    }
    let avg = (len.iter().map(|&l| f64::from(l)).sum::<f64>() / n as f64).max(1.0);
    let idf: Vec<f64> = (0..terms.len())
        .map(|k| {
            let df = tf.iter().filter(|row| row[k] > 0).count() as f64;
            ((n as f64 - df + 0.5) / (df + 0.5) + 1.0).ln()
        })
        .collect();
    let mut titles: HashMap<&str, f64> = HashMap::new();
    (0..n)
        .map(|i| {
            if tf[i].iter().all(|&f| f == 0) {
                return 0.0;
            }
            let body: f64 = (0..terms.len())
                .filter(|&k| tf[i][k] > 0)
                .map(|k| {
                    let f = f64::from(tf[i][k]);
                    let norm = K1 * (1.0 - B + B * f64::from(len[i]) / avg);
                    idf[k] * f * (K1 + 1.0) / (f + norm)
                })
                .sum();
            let title = *titles.entry(sections[i].title).or_insert_with(|| {
                let found: Vec<String> = words(sections[i].title).collect();
                (0..terms.len())
                    .filter(|&k| found.iter().any(|w| matches(w, &terms[k])))
                    .map(|k| idf[k])
                    .sum()
            });
            body + TITLE_WEIGHT * title
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_drop_function_words_and_repeats() {
        assert_eq!(
            terms("Enable the feature gate by default; the GATE stays on in v1.35"),
            ["enable", "feature", "gate", "default", "stays", "v1", "35"]
        );
        assert_eq!(
            terms("ÜBERSICHT der Sitzung prüfen"),
            ["übersicht", "der", "sitzung", "prüfen"]
        );
        assert!(terms("a to of").is_empty());
    }

    #[test]
    fn the_limit_applies_after_function_words_and_repeats() {
        let word = |i: usize| format!("t{i}x");
        // 40 terms with repeats and function words between them: no term is lost.
        let mut query = String::new();
        for i in 0..MAX_TERMS {
            query.push_str(&format!("the {} a {} ", word(i), word(i / 2)));
        }
        let (kept, ignored) = limited_terms(&query);
        assert_eq!(kept.len(), MAX_TERMS);
        assert_eq!(ignored, 0);
        assert_eq!(kept, terms(&query));
        // 500 terms: the first 40 stay, in the order of their first occurrence.
        let query: Vec<String> = (0..500).map(word).collect();
        let (kept, ignored) = limited_terms(&query.join(" "));
        assert_eq!(kept, query[..MAX_TERMS]);
        assert_eq!(ignored, 460);
        assert_eq!(limited_terms("").1, 0);
    }

    #[test]
    fn near_forms_match() {
        assert!(matches("gates", "gate"));
        assert!(matches("restarting", "restart"));
        assert!(matches("settings", "setting"));
        assert!(!matches("pods", "pod"));
        assert!(!matches("gatekeeper", "gate"));
        assert!(!matches("other", "gate"));
    }

    #[test]
    fn a_letter_outside_ascii_lets_both_words_have_a_rest() {
        assert!(matches("клапаны", "клапана"));
        assert!(matches("клапан", "клапанами"));
        assert!(matches("ventilöffnung", "ventilöffner"));
        assert!(matches("prüfen", "prüfung"));
        // 1 word with such a letter is enough.
        assert!(matches("straße", "strasse"));
        // A prefix of 3 characters is too short, and a rest of 4 is too long.
        assert!(!matches("код", "кода"));
        assert!(!matches("полив", "поливальная"));
        assert!(!matches("клап", "клапанами"));
        // 2 ASCII words keep the old rule: 1 of them is the prefix.
        assert!(!matches("restarted", "restarting"));
        // Words of 2 scripts, with no panic.
        assert!(!matches("ééé", "abcd"));
        assert!(!matches("abcd", "ééé"));
    }

    fn section<'a>(title: &'a str, heading: &'a str, body: &'a str) -> Section<'a> {
        Section {
            title,
            heading,
            body,
        }
    }

    #[test]
    fn a_title_term_lifts_each_section_that_matches() {
        let t = terms("drain");
        let s = bm25(
            &t,
            &[
                section("Weekly steps", "Run", "Check the drain."),
                section("Drain care", "Run", "Check the drain."),
                section("Drain care", "Owner", "The farmer."),
            ],
        );
        assert!(s[1] > s[0], "{s:?}");
        // A title alone is no match.
        assert_eq!(s[2], 0.0);
    }

    #[test]
    fn ranks_the_section_that_matches() {
        let t = terms("restart backoff limit");
        let sections = || {
            [
                section("Pods", "Motivation", "Users want faster pods."),
                section(
                    "Pods",
                    "Backoff",
                    "The restart backoff has a limit of 300 seconds.",
                ),
                section("Pods", "Graduation", "Beta when tests pass."),
            ]
        };
        let s = bm25(&t, &sections());
        assert_eq!(s[0], 0.0);
        assert_eq!(s[2], 0.0);
        assert!(s[1] > 0.0);
        // The same input gives the same scores.
        assert_eq!(s, bm25(&t, &sections()));
    }
}
