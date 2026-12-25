//! How `ascribe search` ranks a project's sections by how well they match
//! a query: BM25 over four fields, times the number of the query's words a
//! section has (decision #1465).
//!
//! A section is a page's text under one heading, read with the page's title
//! and description. Its fields are the title, the description, the heading,
//! and the rest of its text; the first three weigh [`FIELD_WEIGHT`], the
//! text one. Text is read in words: runs of letters and digits, with case
//! ignored unless the query matches it, and with a simple English ending
//! (`-ing`, `-ed`, `-es`, `-s`) taken off, so `signs`, `signed`, and
//! `signing` are `sign`. A phrase in quotes is matched as path order matches
//! it, as written and inside longer words, in each block of a field.
//!
//! A section with any word the query needs is a match. A stop word adds to
//! a section's score, by its own rarity, without counting as a word it has,
//! so `why` and `how` still help a question find its answer. A query of
//! only stop words needs them, as any other.
//!
//! This module scores; [`crate::search`] reads the sections and says what
//! each is.

use std::collections::HashMap;
use std::ops::Range;

use ascribe_resolve::reading::{Query, Word, is_stop_word};

/// How much more a word counts in the title, the description, or the
/// heading than in the text.
pub const FIELD_WEIGHT: f64 = 3.0;

/// BM25's term-frequency saturation.
const K1: f64 = 1.2;

/// BM25's length normalization.
const B: f64 = 0.75;

/// The endings taken off a word, longest first. A word keeps at least three
/// characters before the ending.
const ENDINGS: &[&str] = &["ing", "ed", "es", "s"];

/// Each field's weight: the title, the description, the heading, and the
/// text.
const WEIGHTS: [f64; 4] = [FIELD_WEIGHT, FIELD_WEIGHT, FIELD_WEIGHT, 1.0];

/// A word of a text, as ranking reads it, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The word, its case folded unless case is matched, its ending off.
    pub word: String,
    /// Its bytes in the text.
    pub range: Range<usize>,
}

/// The words of `text`: each run of letters and digits, folded to lower
/// case unless `case`, with its ending taken off.
pub fn tokens(text: &str, case: bool) -> Vec<Token> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                let raw = &text[s..i];
                let word = if case {
                    raw.to_owned()
                } else {
                    raw.to_lowercase()
                };
                out.push(Token {
                    word: stem(&word).to_owned(),
                    range: s..i,
                });
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// `word` with a simple English ending taken off: `-ing`, `-ed`, `-es`, or
/// `-s`, when at least three characters are left.
pub fn stem(word: &str) -> &str {
    let chars = word.chars().count();
    for ending in ENDINGS {
        if chars > ending.len() + 2
            && let Some(stem) = word.strip_suffix(ending)
        {
            return stem;
        }
    }
    word
}

/// A word or a phrase of the query, as its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    /// As the query writes it, a phrase in its quotes.
    pub written: String,
    /// Its words, in order: one for a word.
    pub words: Vec<String>,
    /// Whether a section needs it to match: false for a stop word.
    pub needed: bool,
    /// For a phrase, the phrase as path order matches it: as written,
    /// inside longer words too, so `"page type"` finds "page types".
    pub phrase: Option<Query>,
}

/// The terms of a query: each word of each word it writes (`llms.txt` is
/// two), and each phrase, once each.
pub fn terms(words: &[Word], case: bool) -> Vec<Term> {
    let mut out: Vec<Term> = Vec::new();
    let mut push = |term: Term| {
        if term.words.is_empty() {
            return;
        }
        match out
            .iter_mut()
            .find(|t| t.words == term.words && t.phrase.is_some() == term.phrase.is_some())
        {
            // The same word written twice, once needed: needed.
            Some(t) => t.needed |= term.needed,
            None => out.push(term),
        }
    };
    for word in words {
        if word.phrase {
            let written = format!("\"{}\"", word.text);
            push(Term {
                words: tokens(&word.text, case)
                    .into_iter()
                    .map(|t| t.word)
                    .collect(),
                needed: true,
                phrase: Query::parse(&written).ok().map(|q| q.matching_case(case)),
                written,
            });
            continue;
        }
        let parts = tokens(&word.text, case);
        for token in parts {
            let raw = &word.text[token.range.clone()];
            push(Term {
                written: raw.to_owned(),
                needed: !is_stop_word(raw),
                words: vec![token.word],
                phrase: None,
            });
        }
    }
    // A query whose words are all stop words needs them all.
    if !out.iter().any(|t| t.needed) {
        for term in &mut out {
            term.needed = true;
        }
    }
    out
}

/// What [`Index::score`] says of a section.
#[derive(Clone, Debug, PartialEq)]
pub struct Scored {
    /// The section, by its place in the index.
    pub section: usize,
    /// Its score: higher is better.
    pub score: f64,
    /// For each term, in [`terms`]' order, whether the section has it.
    pub has: Vec<bool>,
}

/// The sections, read for ranking.
#[derive(Debug, Default)]
pub struct Index {
    /// Each section's fields' words, in [`WEIGHTS`]' order.
    sections: Vec<[Vec<String>; 4]>,
    /// Each section's fields' texts, a block each, in [`WEIGHTS`]' order:
    /// where a phrase is looked for.
    texts: Vec<[Vec<String>; 4]>,
    /// Each field's average length, in words.
    average: [f64; 4],
}

impl Index {
    /// An index of no sections.
    pub fn new() -> Index {
        Index::default()
    }

    /// Adds a section, its fields' words and their texts, a block each, in
    /// [`WEIGHTS`]' order, and says its place.
    pub fn add(&mut self, fields: [Vec<String>; 4], texts: [Vec<String>; 4]) -> usize {
        self.sections.push(fields);
        self.texts.push(texts);
        self.sections.len() - 1
    }

    /// Each section that has a term it needs, with its score, best first;
    /// sections that score the same keep the order they were added in.
    pub fn score(&mut self, terms: &[Term]) -> Vec<Scored> {
        let n = self.sections.len();
        if n == 0 {
            return Vec::new();
        }
        for field in 0..4 {
            let words: usize = self.sections.iter().map(|s| s[field].len()).sum();
            // Precision lost past 2^52 words doesn't matter to an average.
            #[allow(clippy::cast_precision_loss)]
            let average = words as f64 / n as f64;
            self.average[field] = if average > 0.0 { average } else { 1.0 };
        }
        // How often each term is in each field of each section.
        let counts: Vec<Vec<[usize; 4]>> = self
            .sections
            .iter()
            .zip(&self.texts)
            .map(|(fields, texts)| {
                terms
                    .iter()
                    .map(|term| {
                        let mut c = [0; 4];
                        for f in 0..4 {
                            c[f] = match &term.phrase {
                                Some(phrase) => {
                                    texts[f].iter().map(|t| matches(phrase, t).len()).sum()
                                }
                                None => occurrences(&fields[f], &term.words),
                            };
                        }
                        c
                    })
                    .collect()
            })
            .collect();
        // How many sections have each term.
        let df: Vec<usize> = (0..terms.len())
            .map(|t| {
                counts
                    .iter()
                    .filter(|c| c[t].iter().any(|n| *n > 0))
                    .count()
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let total = n as f64;
        let mut scored = Vec::new();
        for (i, section) in counts.iter().enumerate() {
            let mut sum = 0.0;
            let mut matched = 0.0;
            let mut has = Vec::with_capacity(terms.len());
            for (t, term) in terms.iter().enumerate() {
                let present = section[t].iter().any(|n| *n > 0);
                has.push(present);
                if !present {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let df = df[t] as f64;
                let idf = (1.0 + (total - df + 0.5) / (df + 0.5)).ln();
                let mut s = 0.0;
                for f in 0..4 {
                    #[allow(clippy::cast_precision_loss)]
                    let tf = section[t][f] as f64;
                    if tf == 0.0 {
                        continue;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let len = self.sections[i][f].len() as f64;
                    let norm = K1 * (1.0 - B + B * len / self.average[f]);
                    s += WEIGHTS[f] * idf * tf * (K1 + 1.0) / (tf + norm);
                }
                sum += s;
                if term.needed {
                    matched += 1.0;
                }
            }
            if matched > 0.0 {
                scored.push(Scored {
                    section: i,
                    score: sum * matched,
                    has,
                });
            }
        }
        scored.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.section.cmp(&b.section)));
        scored
    }
}

/// How many times `phrase`'s words come in order in `words`.
fn occurrences(words: &[String], phrase: &[String]) -> usize {
    match phrase {
        [] => 0,
        [one] => words.iter().filter(|w| *w == one).count(),
        _ => words.windows(phrase.len()).filter(|w| *w == phrase).count(),
    }
}

/// Where `query`, a phrase, matches `text`, each match once, in order.
fn matches(query: &Query, text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(range) = query.find_from(text, from) {
        if range.end <= from || range.is_empty() {
            break;
        }
        from = range.end;
        out.push(range);
    }
    out
}

/// Where `terms` are in `text`, whose words are `tokens`: for each term,
/// the ranges it covers wherever it is, in order.
pub fn found(text: &str, tokens: &[Token], terms: &[Term]) -> HashMap<usize, Vec<Range<usize>>> {
    let mut at: HashMap<usize, Vec<Range<usize>>> = HashMap::new();
    for (t, term) in terms.iter().enumerate() {
        if let Some(phrase) = &term.phrase {
            let ranges = matches(phrase, text);
            if !ranges.is_empty() {
                at.insert(t, ranges);
            }
            continue;
        }
        let len = term.words.len();
        if len == 0 || tokens.len() < len {
            continue;
        }
        for (i, window) in tokens.windows(len).enumerate() {
            if window.iter().zip(&term.words).all(|(a, b)| &a.word == b) {
                let start = tokens[i].range.start;
                let end = tokens[i + len - 1].range.end;
                at.entry(t).or_default().push(start..end);
            }
        }
    }
    at
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ascribe_resolve::reading::Query;

    use super::*;

    fn words(text: &str) -> Vec<String> {
        tokens(text, false).into_iter().map(|t| t.word).collect()
    }

    fn query(text: &str) -> Vec<Term> {
        let q = Query::parse(text).unwrap();
        terms(&q.words(), false)
    }

    #[test]
    fn words_are_folded_and_lose_a_simple_ending() {
        assert_eq!(
            words("Signing signed SIGNS sign, llms.txt is its"),
            ["sign", "sign", "sign", "sign", "llm", "txt", "is", "its"]
        );
        assert_eq!(stem("uses"), "use");
        assert_eq!(stem("caches"), "cach");
        assert_eq!(stem("bed"), "bed", "three characters stay");
        assert_eq!(stem("café"), "café");
        let t = tokens("a café, ok", false);
        assert_eq!(t[1].range, 2..7);
    }

    #[test]
    fn stop_words_are_optional_unless_they_are_all_there_is() {
        let t = query("how do I install on windows");
        let needed: Vec<(&str, bool)> = t.iter().map(|t| (t.written.as_str(), t.needed)).collect();
        assert_eq!(
            needed,
            [
                ("how", false),
                ("do", false),
                ("I", false),
                ("install", true),
                ("on", false),
                ("windows", true)
            ]
        );
        assert!(query("how to").iter().all(|t| t.needed));
        let phrase = query("\"rate limits\" rate");
        assert_eq!(phrase[0].words, ["rate", "limit"]);
        assert_eq!(phrase[1].words, ["rate"]);
    }

    fn index(sections: &[[&str; 4]]) -> Index {
        let mut index = Index::new();
        for s in sections {
            index.add(s.map(words), s.map(|t| vec![t.to_owned()]));
        }
        index
    }

    #[test]
    fn a_section_with_more_of_the_words_comes_first() {
        let mut idx = index(&[
            ["Install", "", "On macOS", "Run brew install ascribe."],
            ["Install", "", "On Windows", "Run the installer."],
            ["Windows", "", "", "Paths on Windows use backslashes."],
        ]);
        let scored = idx.score(&query("install windows"));
        let order: Vec<usize> = scored.iter().map(|s| s.section).collect();
        assert_eq!(order[0], 1, "{scored:?}");
        assert_eq!(order.len(), 3, "any needed word is a match");
        assert_eq!(scored[0].has, [true, true]);
    }

    #[test]
    fn a_title_counts_more_than_text() {
        let mut idx = index(&[
            [
                "Other",
                "",
                "",
                "Mentions glossary once among many other words here.",
            ],
            ["Glossary", "", "", "Terms and their meanings."],
        ]);
        let scored = idx.score(&query("glossary"));
        assert_eq!(scored[0].section, 1);
    }

    #[test]
    fn a_stop_word_orders_but_does_not_match() {
        let mut idx = index(&[
            ["Why", "", "", "Why it fails."],
            ["Fails", "", "", "It fails."],
            ["Other", "", "", "Why not."],
        ]);
        let scored = idx.score(&query("why fails"));
        let order: Vec<usize> = scored.iter().map(|s| s.section).collect();
        assert_eq!(order, [0, 1], "section 2 has only the stop word");
    }

    #[test]
    fn a_phrase_matches_as_written_inside_longer_words_too() {
        let mut idx = index(&[
            ["A", "", "", "limit the rate"],
            ["B", "", "", "the rate limit"],
            ["C", "", "", "page types"],
        ]);
        let scored = idx.score(&query("\"rate limit\""));
        assert_eq!(scored.len(), 1);
        assert_eq!(scored[0].section, 1);
        let scored = idx.score(&query("\"page type\""));
        assert_eq!(scored.len(), 1, "as path order finds it");
        assert_eq!(scored[0].section, 2);
        let text = "the rate limits apply";
        let t = tokens(text, false);
        let at = found(text, &t, &query("\"rate limit\""));
        assert_eq!(at[&0].first(), Some(&(4..14)));
        assert_eq!(at[&0].len(), 1);
    }
}
