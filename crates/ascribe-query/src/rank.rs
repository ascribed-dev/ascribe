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
//! `signing` are `sign`. A word also matches the other forms of the same
//! English word, read by the Snowball stemmer, each weighing
//! [`STEM_WEIGHT`], so `page` finds "pages" and "paging" (#1527). A phrase
//! in quotes is matched as path order matches
//! it, as written and inside longer words, in each block of a field.
//!
//! A section with any word the query needs is a match. A stop word adds to
//! a section's score, by its own rarity, without counting as a word it has,
//! so `why` and `how` still help a question find its answer. A query of
//! only stop words needs them, as any other.
//!
//! A word of four or more characters that no section has is read as a
//! typo: as up to [`TYPO_WORDS`] words the sections have within one edit of
//! it, or two from eight characters, an edit being a letter added, taken
//! away, changed, or swapped with the next (Damerau-Levenshtein); the words
//! most sections have first, each weighing [`TYPO_WEIGHT`] (decision #1479).
//! A word the sections have is never read as another.
//!
//! A word that is a key of the project's `[search] synonyms`, as ranking
//! reads both, also searches for the words the key lists, each weighing
//! [`SYNONYM_WEIGHT`], and is never read as a typo (decision #1497).
//!
//! This module scores; [`crate::search`] reads the sections and says what
//! each is.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use ascribe_model::Synonym;
use ascribe_resolve::reading::{Query, Word, is_stop_word};
use rust_stemmers::{Algorithm, Stemmer};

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

/// How much another form of a word, one with the same Snowball stem, counts
/// against the word as written (#1527).
pub const STEM_WEIGHT: f64 = 0.25;

/// How much a word a typo is read as counts, against the word as written.
pub const TYPO_WEIGHT: f64 = 0.8;

/// How many words a typo is read as, at most.
pub const TYPO_WORDS: usize = 3;

/// How much a word a project lists for a reader's word counts, against the
/// word as written.
pub const SYNONYM_WEIGHT: f64 = 0.7;

/// The fewest characters a word has for it to be read as a typo.
const TYPO_SHORTEST: usize = 4;

/// The fewest characters a word has for two edits to reach another.
const TYPO_LONG: usize = 8;

/// Each field's weight: the title, the description, the heading, and the
/// text.
const WEIGHTS: [f64; 4] = [FIELD_WEIGHT, FIELD_WEIGHT, FIELD_WEIGHT, 1.0];

/// A word of a text, as ranking reads it, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The word, its case folded unless case is matched, its ending off.
    pub word: String,
    /// The word's Snowball stem, its case folded unless case is matched:
    /// what the other forms of the same word share.
    pub root: String,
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
                    root: root(&word).into_owned(),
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

/// `word`'s stem by the English Snowball stemmer: `pages`, `paging`, and
/// `page` are `page`. The stemmer reads lower case, so a word with capitals
/// is stemmed as its lower case, keeping its own case where the stem keeps
/// its letters: `Pages` is `Page`.
pub fn root(word: &str) -> Cow<'_, str> {
    let stemmer = Stemmer::create(Algorithm::English);
    if !word.chars().any(char::is_uppercase) {
        return stemmer.stem(word);
    }
    let lower = word.to_lowercase();
    let stemmed = stemmer.stem(&lower);
    // The letters the stem keeps from the start of the word, in the word's
    // own case; then the rest of the stem, which the stemmer wrote.
    let mut out = String::with_capacity(stemmed.len());
    let mut rest = stemmed.chars().peekable();
    for c in word.chars() {
        let mut folded = c.to_lowercase();
        let one = folded.next();
        if folded.next().is_some() || one.is_none() || rest.peek().copied() != one {
            break;
        }
        out.push(c);
        rest.next();
    }
    out.extend(rest);
    Cow::Owned(out)
}

/// A word or a phrase of the query, as its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    /// As the query writes it, a phrase in its quotes.
    pub written: String,
    /// Its words, in order: one for a word.
    pub words: Vec<String>,
    /// For a word, its Snowball stem, which [`Token::root`] is matched
    /// against: the other forms of the word, each weighing
    /// [`STEM_WEIGHT`]. `None` for a phrase.
    pub root: Option<String>,
    /// Whether a section needs it to match: false for a stop word.
    pub needed: bool,
    /// For a phrase, the phrase as path order matches it: as written,
    /// inside longer words too, so `"page type"` finds "page types".
    pub phrase: Option<Query>,
    /// When it's a word no section has, the words it's read as in its
    /// place, each weighing [`TYPO_WEIGHT`], most common first: set by
    /// [`Index::correct`].
    pub near: Vec<Near>,
    /// When it's a key of `[search] synonyms`, the words or phrases the
    /// project lists for it, each weighing [`SYNONYM_WEIGHT`]: set by
    /// [`synonyms`].
    pub also: Vec<Also>,
}

/// A word or a phrase a project lists for a reader's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Also {
    /// Its words, as ranking reads them, in order.
    pub words: Vec<String>,
    /// As `[search] synonyms` writes it.
    pub written: String,
}

/// A word a typo is read as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Near {
    /// The word, as ranking reads it.
    pub word: String,
    /// The word as the sections first write it, its case folded unless
    /// case is matched.
    pub written: String,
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
                root: None,
                phrase: Query::parse(&written).ok().map(|q| q.matching_case(case)),
                written,
                near: Vec::new(),
                also: Vec::new(),
            });
            continue;
        }
        let parts = tokens(&word.text, case);
        for token in parts {
            let raw = &word.text[token.range.clone()];
            push(Term {
                written: raw.to_owned(),
                needed: !is_stop_word(raw),
                root: Some(token.root),
                words: vec![token.word],
                phrase: None,
                near: Vec::new(),
                also: Vec::new(),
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

/// Sets [`Term::also`] for each word of `terms` that is a key of
/// `synonyms`, both read as ranking reads a word, case folded: `Swagger`
/// and `swaggers` are the key `swagger`. A phrase in quotes is matched as
/// written, so it has none. `case` is whether case is matched, which the
/// listed words are then read with.
pub fn synonyms(terms: &mut [Term], synonyms: &[Synonym], case: bool) {
    if synonyms.is_empty() {
        return;
    }
    let keyed: Vec<(String, &Synonym)> = synonyms
        .iter()
        .map(|s| (stem(&s.word.to_lowercase()).to_owned(), s))
        .collect();
    for term in terms.iter_mut() {
        if term.phrase.is_some() || term.words.len() != 1 {
            continue;
        }
        let word = term.written.to_lowercase();
        let word = stem(&word);
        for (_, synonym) in keyed.iter().filter(|(key, _)| key == word) {
            for written in &synonym.words {
                let words: Vec<String> =
                    tokens(written, case).into_iter().map(|t| t.word).collect();
                if words.is_empty()
                    || words == term.words
                    || term.also.iter().any(|a| a.words == words)
                {
                    continue;
                }
                term.also.push(Also {
                    words,
                    written: written.clone(),
                });
            }
        }
    }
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
    /// The same words' Snowball stems, in the same order.
    roots: Vec<[Vec<String>; 4]>,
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
    pub fn add(&mut self, fields: [Vec<Token>; 4], texts: [Vec<String>; 4]) -> usize {
        self.roots
            .push(fields.each_ref().map(|f| f.iter().map(|t| t.root.clone()).collect()));
        self.sections
            .push(fields.map(|f| f.into_iter().map(|t| t.word).collect()));
        self.texts.push(texts);
        self.sections.len() - 1
    }

    /// Reads each word of `terms` that no section has, of four or more
    /// characters, as the words the sections have that are nearest it,
    /// setting its [`Term::near`]. A word with synonyms, or with another
    /// form a section has, is never read as a typo. `case` is whether case
    /// is matched.
    pub fn correct(&self, terms: &mut [Term], case: bool) {
        let mut vocabulary: HashMap<&str, usize> = HashMap::new();
        for fields in &self.sections {
            let mut seen: Vec<&str> = fields.iter().flatten().map(String::as_str).collect();
            seen.sort_unstable();
            seen.dedup();
            for word in seen {
                *vocabulary.entry(word).or_default() += 1;
            }
        }
        let roots: HashSet<&str> = self
            .roots
            .iter()
            .flatten()
            .flatten()
            .map(String::as_str)
            .collect();
        for term in terms.iter_mut() {
            let [word] = term.words.as_slice() else {
                continue;
            };
            if term.root.as_deref().is_some_and(|r| roots.contains(r)) {
                continue;
            }
            let length = word.chars().count();
            // A number or a code one digit off is another, not a typo.
            if term.phrase.is_some()
                || !term.also.is_empty()
                || length < TYPO_SHORTEST
                || word.chars().any(|c| c.is_numeric())
                || vocabulary.contains_key(word.as_str())
            {
                continue;
            }
            let most = if length >= TYPO_LONG { 2 } else { 1 };
            // The nearest words, most common first, then nearest, then in
            // alphabetical order, so the same words come every time.
            let mut near: Vec<(&str, usize, usize)> = vocabulary
                .iter()
                .filter(|(v, _)| v.chars().count().abs_diff(length) <= most)
                .filter_map(|(v, n)| {
                    // Under `--case`, a difference of case isn't an edit.
                    let distance = if case {
                        strsim::damerau_levenshtein(&word.to_lowercase(), &v.to_lowercase())
                    } else {
                        strsim::damerau_levenshtein(word, v)
                    };
                    (distance <= most).then_some((*v, *n, distance))
                })
                .collect();
            near.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)).then(a.0.cmp(b.0)));
            near.truncate(TYPO_WORDS);
            term.near = near
                .into_iter()
                .map(|(v, _, _)| Near {
                    word: v.to_owned(),
                    written: self.spelled(v, case).unwrap_or_else(|| v.to_owned()),
                })
                .collect();
        }
    }

    /// How the sections first write `word`, a word as ranking reads it.
    fn spelled(&self, word: &str, case: bool) -> Option<String> {
        self.texts.iter().flatten().flatten().find_map(|text| {
            tokens(text, case)
                .into_iter()
                .find(|t| t.word == word)
                .map(|t| {
                    let raw = &text[t.range];
                    if case {
                        raw.to_owned()
                    } else {
                        raw.to_lowercase()
                    }
                })
        })
    }

    /// Each section that has a term it needs, with its score, best first;
    /// sections that score the same keep the order they were added in. A
    /// term read as a typo scores as the best of the words it's read as,
    /// and one with synonyms as the best of itself and its synonyms.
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
        // What is looked for: each term's words, or the words it's read as,
        // its other forms, and its synonyms, each with its term, its weight,
        // and whether it's a stem, looked for in the stems.
        let mut sought: Vec<(usize, Vec<String>, Option<&Query>, f64, bool)> = Vec::new();
        for (t, term) in terms.iter().enumerate() {
            if term.near.is_empty() {
                sought.push((t, term.words.clone(), term.phrase.as_ref(), 1.0, false));
                if let Some(root) = &term.root {
                    sought.push((t, vec![root.clone()], None, STEM_WEIGHT, true));
                }
            }
            for near in &term.near {
                sought.push((t, vec![near.word.clone()], None, TYPO_WEIGHT, false));
            }
            for also in &term.also {
                sought.push((t, also.words.clone(), None, SYNONYM_WEIGHT, false));
            }
        }
        // How often each is in each field of each section.
        let counts: Vec<Vec<[usize; 4]>> = self
            .sections
            .iter()
            .zip(&self.roots)
            .zip(&self.texts)
            .map(|((fields, roots), texts)| {
                sought
                    .iter()
                    .map(|(_, words, phrase, _, stems)| {
                        let mut c = [0; 4];
                        for f in 0..4 {
                            c[f] = match phrase {
                                Some(phrase) => {
                                    texts[f].iter().map(|t| matches(phrase, t).len()).sum()
                                }
                                None if *stems => occurrences(&roots[f], words),
                                None => occurrences(&fields[f], words),
                            };
                        }
                        c
                    })
                    .collect()
            })
            .collect();
        // How many sections have each.
        let df: Vec<usize> = (0..sought.len())
            .map(|s| {
                counts
                    .iter()
                    .filter(|c| c[s].iter().any(|n| *n > 0))
                    .count()
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let total = n as f64;
        let mut scored = Vec::new();
        for (i, section) in counts.iter().enumerate() {
            // The best score of each term's words, by term.
            let mut best: BTreeMap<usize, f64> = BTreeMap::new();
            for (s, (t, _, _, weight, _)) in sought.iter().enumerate() {
                if !section[s].iter().any(|n| *n > 0) {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let df = df[s] as f64;
                let idf = (1.0 + (total - df + 0.5) / (df + 0.5)).ln();
                let mut score = 0.0;
                for f in 0..4 {
                    #[allow(clippy::cast_precision_loss)]
                    let tf = section[s][f] as f64;
                    if tf == 0.0 {
                        continue;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let len = self.sections[i][f].len() as f64;
                    let norm = K1 * (1.0 - B + B * len / self.average[f]);
                    score += WEIGHTS[f] * idf * tf * (K1 + 1.0) / (tf + norm);
                }
                let kept = best.entry(*t).or_insert(0.0);
                *kept = kept.max(score * weight);
            }
            let sum: f64 = best.values().sum();
            let matched = best.keys().filter(|t| terms[**t].needed).count();
            if matched > 0 {
                #[allow(clippy::cast_precision_loss)]
                let matched = matched as f64;
                scored.push(Scored {
                    section: i,
                    score: sum * matched,
                    has: (0..terms.len()).map(|t| best.contains_key(&t)).collect(),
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
        // The words it's read as, or itself and its synonyms.
        let sought: Vec<&[String]> = if term.near.is_empty() {
            std::iter::once(term.words.as_slice())
                .chain(term.also.iter().map(|a| a.words.as_slice()))
                .collect()
        } else {
            term.near
                .iter()
                .map(|near| std::slice::from_ref(&near.word))
                .collect()
        };
        let mut ranges = Vec::new();
        // Its other forms.
        if term.near.is_empty()
            && let Some(root) = &term.root
        {
            ranges.extend(
                tokens
                    .iter()
                    .filter(|t| &t.root == root)
                    .map(|t| t.range.clone()),
            );
        }
        for words in sought {
            let len = words.len();
            if len == 0 || tokens.len() < len {
                continue;
            }
            for (i, window) in tokens.windows(len).enumerate() {
                if window.iter().zip(words).all(|(a, b)| &a.word == b) {
                    ranges.push(tokens[i].range.start..tokens[i + len - 1].range.end);
                }
            }
        }
        if !ranges.is_empty() {
            ranges.sort_by_key(|r| (r.start, r.end));
            ranges.dedup();
            at.insert(t, ranges);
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
            index.add(s.map(|t| tokens(t, false)), s.map(|t| vec![t.to_owned()]));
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
    fn a_word_no_section_has_is_read_as_the_nearest_words_most_common_first() {
        let idx = index(&[
            ["Brew", "", "", "brew install"],
            ["Brew", "", "", "brew it"],
            ["Bred", "", "", "bred"],
            ["Configuration", "", "", "configuration"],
        ]);
        let mut terms = query("berw brew bre configuraiton confguraiton asc999 2031");
        idx.correct(&mut terms, false);
        let near =
            |t: usize| -> Vec<&str> { terms[t].near.iter().map(|n| n.written.as_str()).collect() };
        assert_eq!(near(0), ["brew"], "a swap is one edit; bred is two");
        assert!(near(1).is_empty(), "a word the sections have stays");
        assert!(near(2).is_empty(), "three letters stay");
        assert_eq!(near(3), ["configuration"]);
        assert_eq!(near(4), ["configuration"], "two edits from eight letters");
        assert!(near(5).is_empty(), "a word with a digit stays");
        assert!(near(6).is_empty(), "a number stays");
        let mut terms = query("brex");
        idx.correct(&mut terms, false);
        let near: Vec<&str> = terms[0].near.iter().map(|n| n.word.as_str()).collect();
        assert_eq!(near, ["brew", "bred"], "the most common first");
        // Under `--case`, a difference of case isn't an edit.
        let mut cased = Index::new();
        for s in [["Brew", "", "", "Brew"], ["Drew", "", "", "drew"]] {
            cased.add(
                s.map(|t| tokens(t, true)),
                s.map(|t| vec![t.to_owned()]),
            );
        }
        let q = Query::parse("brew").unwrap().matching_case(true);
        let mut cased_terms = super::terms(&q.words(), true);
        cased.correct(&mut cased_terms, true);
        let near: Vec<&str> = cased_terms[0]
            .near
            .iter()
            .map(|n| n.written.as_str())
            .collect();
        assert_eq!(near[0], "Brew", "the nearest first: no edit");
    }

    #[test]
    fn a_typo_scores_as_the_word_it_is_read_as_weighed_less() {
        let mut idx = index(&[
            ["Brew", "", "", "brew install"],
            ["Other", "", "", "nothing here"],
        ]);
        let exact = idx.score(&query("brew"));
        let mut terms = query("berw");
        idx.correct(&mut terms, false);
        let typo = idx.score(&terms);
        assert_eq!(typo.len(), 1);
        assert_eq!(typo[0].has, [true]);
        assert!((typo[0].score - exact[0].score * TYPO_WEIGHT).abs() < 1e-9);
        let text = "Run brew install.";
        let at = found(text, &tokens(text, false), &terms);
        assert_eq!(at[&0].first(), Some(&(4..8)));
        assert_eq!(at[&0].len(), 1);
    }

    fn synonym(word: &str, words: &[&str]) -> Synonym {
        Synonym {
            word: word.to_owned(),
            words: words.iter().map(|w| (*w).to_owned()).collect(),
            span: ascribe_core::Span::new(0, 0),
        }
    }

    #[test]
    fn a_word_with_synonyms_also_finds_them_weighed_less() {
        let mut idx = index(&[
            ["OpenAPI", "", "", "Reference pages from an OpenAPI spec."],
            ["Install", "", "", "Run the installer."],
        ]);
        let exact = idx.score(&query("openapi"));
        let mut terms = query("Swaggers");
        synonyms(&mut terms, &[synonym("swagger", &["openapi"])], false);
        assert_eq!(terms[0].also[0].words, ["openapi"]);
        idx.correct(&mut terms, false);
        assert!(
            terms[0].near.is_empty(),
            "a word with synonyms isn't a typo"
        );
        let scored = idx.score(&terms);
        assert_eq!(scored.len(), 1);
        assert_eq!(scored[0].has, [true]);
        assert!((scored[0].score - exact[0].score * SYNONYM_WEIGHT).abs() < 1e-9);
        // The places show the synonym.
        let text = "From an OpenAPI spec.";
        let at = found(text, &tokens(text, false), &terms);
        assert_eq!(at[&0], vec![Range { start: 8, end: 15 }]);
    }

    #[test]
    fn a_section_with_the_word_itself_comes_before_one_with_its_synonym() {
        let mut idx = index(&[
            ["Specs", "", "", "An OpenAPI spec."],
            ["Specs", "", "", "A Swagger spec."],
        ]);
        let mut terms = query("swagger");
        synonyms(&mut terms, &[synonym("swagger", &["openapi"])], false);
        let order: Vec<usize> = idx.score(&terms).iter().map(|s| s.section).collect();
        assert_eq!(order, [1, 0]);
    }

    #[test]
    fn a_synonym_can_be_a_phrase_and_a_quoted_phrase_has_none() {
        let mut idx = index(&[
            ["Model", "", "", "The content model is ascribe.toml."],
            ["Content", "", "", "Each page's content and its model."],
        ]);
        let mut terms = query("config");
        synonyms(&mut terms, &[synonym("config", &["content model"])], false);
        let scored = idx.score(&terms);
        assert_eq!(scored.len(), 1, "the words in order: {scored:?}");
        assert_eq!(scored[0].section, 0);
        let mut quoted = query("\"config\"");
        synonyms(&mut quoted, &[synonym("config", &["content model"])], false);
        assert!(quoted[0].also.is_empty());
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
