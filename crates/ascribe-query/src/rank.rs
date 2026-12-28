//! How `ascribe search` ranks a project's sections by how well they match
//! a query: BM25 over four fields, times the number of the query's words a
//! section has (decision #1465).
//!
//! A section is a page's text under one heading, read with the page's title
//! and description. Its fields are the title, the description, the heading,
//! and the rest of its text; the first three weigh [`FIELD_WEIGHT`], the
//! text one. On a long page, two more fields give a section the subject it
//! belongs to: the headings above it, weighing [`PARENTS_WEIGHT`], and the
//! opening of the subject it's in, weighing [`OPENING_WEIGHT`]; on any other
//! page they're empty ([`crate::search`] fills them, decision #1584). Text is read in words: runs of letters and digits, with case
//! ignored unless the query matches it, and with a simple English ending
//! (`-ing`, `-ed`, `-es`, `-s`) taken off, so `signs`, `signed`, and
//! `signing` are `sign`. A phrase in quotes is matched as path order matches
//! it, as written and inside longer words unless `--word`, in each block of
//! a field.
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

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use ascribe_model::Synonym;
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

/// How much a word counts in the headings a section is under, on a long
/// page, against the text.
pub const PARENTS_WEIGHT: f64 = 1.5;

/// How much a word counts in the opening of the subject a section is in, on
/// a long page, against the text.
pub const OPENING_WEIGHT: f64 = 1.0;

/// How many fields a section has.
pub const FIELDS: usize = 6;

/// The first of the fields only a long page's sections have.
const LONG_FIELDS: usize = 4;

/// A section's fields, in [`WEIGHTS`]' order: the title, the description,
/// the heading, the text, the headings it's under, and its subject's
/// opening.
pub type Fields<T> = [T; FIELDS];

/// Each field's weight, in [`Fields`]' order.
const WEIGHTS: Fields<f64> = [
    FIELD_WEIGHT,
    FIELD_WEIGHT,
    FIELD_WEIGHT,
    1.0,
    PARENTS_WEIGHT,
    OPENING_WEIGHT,
];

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
    each_word(text, case, |word, range| {
        out.push(Token {
            word: word.to_owned(),
            range,
        });
    });
    out
}

/// Calls `found` with each word of `text`, as [`tokens`] reads it, and its
/// bytes in the text, without a string of its own for each.
fn each_word(text: &str, case: bool, mut found: impl FnMut(&str, Range<usize>)) {
    let mut folded = String::new();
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
                    raw
                } else if raw.is_ascii() {
                    folded.clear();
                    folded.push_str(raw);
                    folded.make_ascii_lowercase();
                    folded.as_str()
                } else {
                    // Lower case that depends on where a letter is, as a
                    // final sigma's, is the whole word's.
                    folded = raw.to_lowercase();
                    folded.as_str()
                };
                found(stem(word), s..i);
                start = None;
            }
            _ => {}
        }
    }
}

/// The words of `text` a heading or a title is compared to a whole query
/// by: its words as [`tokens`] reads them, without the stop words, or all of
/// them when every one is a stop word, as a query of only stop words needs
/// them all (decision #1608).
pub fn whole_words(text: &str, case: bool) -> Vec<String> {
    let mut all = Vec::new();
    let mut kept = Vec::new();
    each_word(text, case, |word, range| {
        if !text.get(range).is_some_and(is_stop_word) {
            kept.push(word.to_owned());
        }
        all.push(word.to_owned());
    });
    if kept.is_empty() { all } else { kept }
}

/// The characters that end a sentence or a clause, which a query word
/// written last in one has and the name it is doesn't: [`written`] takes
/// them off the end first.
const SENTENCE_ENDS: &[char] = &['.', ',', ';', ':', '!', '?'];

/// A word of the query as written, when ranking's reading of it drops
/// something the reader typed: a character joined to its letters and
/// digits, as in `depth=`, `--depth`, `depth()`, or `llms.txt`, or the
/// backticks around it, as in `` `depth` ``. `None` for a phrase in quotes,
/// for a word of only letters, digits, and apostrophes, as `what's`, and
/// for a word with none of them. A sentence's ending is taken off first,
/// unless the word is in backticks, so `depth?` is the word `depth`.
/// Search lists a section that has it as written, matched as a phrase in
/// quotes is, before every section that has only its words (decision
/// #1619).
pub fn written(word: &Word) -> Option<String> {
    if word.phrase {
        return None;
    }
    let unquoted = word.text.trim_matches('`');
    let quoted = unquoted.len() != word.text.len();
    let text = if quoted {
        unquoted
    } else {
        unquoted.trim_end_matches(SENTENCE_ENDS)
    };
    if !text.chars().any(char::is_alphanumeric) {
        return None;
    }
    let plain = text
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}'));
    (quoted || !plain).then(|| text.to_owned())
}

/// `word` with a simple English ending taken off: `-ing`, `-ed`, `-es`, or
/// `-s`, when at least three characters are left. After `-ing` or `-ed`, a
/// doubled consonant other than `l`, `s`, or `z` loses its last letter when
/// more than three characters are left, so "dropped" is `drop` and
/// "running" is `run`, while "called" stays `call`.
pub fn stem(word: &str) -> &str {
    let chars = word.chars().count();
    for ending in ENDINGS {
        if chars > ending.len() + 2
            && let Some(stem) = word.strip_suffix(ending)
        {
            if matches!(*ending, "ing" | "ed") {
                return undouble(stem);
            }
            return stem;
        }
    }
    word
}

/// `stem` without its last letter when it ends in a doubled consonant
/// other than `l`, `s`, or `z` and has more than three characters.
fn undouble(stem: &str) -> &str {
    match stem.as_bytes() {
        [.., b, c] if b == c && doubles(*c) && stem.chars().count() > 3 => &stem[..stem.len() - 1],
        _ => stem,
    }
}

/// Whether a consonant doubled before `-ed` or `-ing` is one letter of the
/// word: `p` in "dropped", but not `l` in "called".
fn doubles(letter: u8) -> bool {
    letter.is_ascii_alphabetic()
        && !matches!(
            letter.to_ascii_lowercase(),
            b'a' | b'e' | b'i' | b'o' | b'u' | b'l' | b's' | b'z'
        )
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
    /// inside longer words too unless whole words are matched, so
    /// `"page type"` finds "page types" without `--word`.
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
/// two), and each phrase, once each. `case` is whether case is matched,
/// and `word` whether a phrase matches only as whole words (`--word`).
pub fn terms(words: &[Word], case: bool, word: bool) -> Vec<Term> {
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
    for asked in words {
        if asked.phrase {
            let written = format!("\"{}\"", asked.text);
            push(Term {
                words: tokens(&asked.text, case)
                    .into_iter()
                    .map(|t| t.word)
                    .collect(),
                needed: true,
                phrase: Query::parse(&written)
                    .ok()
                    .map(|q| q.matching_case(case).whole_words(word)),
                written,
                near: Vec::new(),
                also: Vec::new(),
            });
            continue;
        }
        let parts = tokens(&asked.text, case);
        for token in parts {
            let raw = &asked.text[token.range.clone()];
            push(Term {
                written: raw.to_owned(),
                needed: !is_stop_word(raw),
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

/// Words, each numbered the first time it's met: a project's sections
/// write the same few thousand words again and again, so each is kept once.
#[derive(Debug, Default)]
pub struct Vocabulary {
    /// Each word, once, by its number.
    words: Vec<String>,
    /// Each word's number in `words`.
    numbers: HashMap<String, u32>,
}

impl Vocabulary {
    /// The words of `text`, as [`tokens`] reads them, each by its number.
    pub fn words(&mut self, text: &str, case: bool) -> Vec<u32> {
        let mut out = Vec::new();
        each_word(text, case, |word, _| out.push(self.number(word)));
        out
    }

    /// The number of `word`, given it if it has none yet.
    fn number(&mut self, word: &str) -> u32 {
        if let Some(&n) = self.numbers.get(word) {
            return n;
        }
        // A project has fewer than 2^32 different words.
        #[allow(clippy::cast_possible_truncation)]
        let n = self.words.len() as u32;
        self.words.push(word.to_owned());
        self.numbers.insert(word.to_owned(), n);
        n
    }

    /// The number of `word`, if it has one.
    fn known(&self, word: &str) -> Option<u32> {
        self.numbers.get(word).copied()
    }
}

/// The sections, read for ranking.
#[derive(Debug, Default)]
pub struct Index<'t> {
    /// Every word of the sections, numbered.
    vocabulary: Vocabulary,
    /// Each section's fields' words, by number, in [`WEIGHTS`]' order.
    sections: Vec<Fields<Vec<u32>>>,
    /// Whether a section has each word, by its number: a word can be
    /// numbered and in no section, read in a page none of whose text is one.
    present: Vec<bool>,
    /// Each section's fields' texts, a block each, in [`WEIGHTS`]' order:
    /// where a phrase is looked for.
    texts: Vec<Fields<Vec<&'t str>>>,
    /// Each field's average length, in words.
    average: Fields<f64>,
}

impl<'t> Index<'t> {
    /// An index of no sections.
    pub fn new() -> Index<'t> {
        Index::default()
    }

    /// The words of `text`, as [`tokens`] reads them, each by its number
    /// in the index, for [`Index::add`].
    #[cfg(test)]
    pub fn words(&mut self, text: &str, case: bool) -> Vec<u32> {
        self.vocabulary.words(text, case)
    }

    /// The index's number for each of `other`'s words, by `other`'s number:
    /// words read apart, as on another thread, numbered for [`Index::add`].
    pub fn absorb(&mut self, other: &Vocabulary) -> Vec<u32> {
        other
            .words
            .iter()
            .map(|word| self.vocabulary.number(word))
            .collect()
    }

    /// The number of `word`, if a text has it.
    fn known(&self, word: &str) -> Option<u32> {
        self.vocabulary.known(word)
    }

    /// Adds a section, its fields' words, numbered by [`Index::words`], and
    /// their texts, a block each, in [`WEIGHTS`]' order, and says its place.
    pub fn add(&mut self, fields: Fields<Vec<u32>>, texts: Fields<Vec<&'t str>>) -> usize {
        for &n in fields.iter().flatten() {
            let n = n as usize;
            if n >= self.present.len() {
                self.present.resize(n + 1, false);
            }
            if let Some(present) = self.present.get_mut(n) {
                *present = true;
            }
        }
        self.sections.push(fields);
        self.texts.push(texts);
        self.sections.len() - 1
    }

    /// Whether the section `section`, by its place, has `phrase` in its
    /// title, its description, its heading, or its text, matched as a
    /// phrase in quotes is: its own fields, not those a long page gives it
    /// from the headings it's under (decision #1619).
    pub fn has_phrase(&self, section: usize, phrase: &Query) -> bool {
        self.texts.get(section).is_some_and(|texts| {
            texts[..LONG_FIELDS]
                .iter()
                .flatten()
                .any(|text| phrase.find_in(text).is_some())
        })
    }

    /// Reads each word of `terms` that no section has, of four or more
    /// characters, as the words the sections have that are nearest it,
    /// setting its [`Term::near`]. A word with synonyms is never read as a
    /// typo. `case` is whether case is matched.
    pub fn correct(&self, terms: &mut [Term], case: bool) {
        let has = |word: &str| {
            self.known(word)
                .and_then(|n| self.present.get(n as usize))
                .is_some_and(|present| *present)
        };
        // A word to read as a typo: one word, not a phrase, with no
        // synonyms, long enough, with no digit, and in no section. A number
        // or a code one digit off is another, not a typo.
        let typo = |term: &Term| match term.words.as_slice() {
            [word] => {
                term.phrase.is_none()
                    && term.also.is_empty()
                    && word.chars().count() >= TYPO_SHORTEST
                    && !word.chars().any(|c| c.is_numeric())
                    && !has(word)
            }
            _ => false,
        };
        if !terms.iter().any(typo) {
            return;
        }
        // How many sections have each word, by its number.
        let mut sections = vec![0usize; self.vocabulary.words.len()];
        let mut seen: Vec<u32> = Vec::new();
        for fields in &self.sections {
            seen.clear();
            seen.extend(fields.iter().flatten());
            seen.sort_unstable();
            seen.dedup();
            for &n in &seen {
                if let Some(count) = sections.get_mut(n as usize) {
                    *count += 1;
                }
            }
        }
        let vocabulary: Vec<(&str, usize)> = self
            .vocabulary
            .words
            .iter()
            .zip(&sections)
            .filter(|(_, n)| **n > 0)
            .map(|(word, n)| (word.as_str(), *n))
            .collect();
        for term in terms.iter_mut() {
            if !typo(term) {
                continue;
            }
            let [word] = term.words.as_slice() else {
                continue;
            };
            let length = word.chars().count();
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
        for field in 0..FIELDS {
            let words: usize = self.sections.iter().map(|s| s[field].len()).sum();
            // A long page's fields are averaged over the sections that have
            // them: every short page has them empty, and how many short
            // pages a project has doesn't change how long they are.
            let of = if field < LONG_FIELDS {
                n
            } else {
                self.sections
                    .iter()
                    .filter(|s| !s[field].is_empty())
                    .count()
            };
            // Precision lost past 2^52 words doesn't matter to an average.
            #[allow(clippy::cast_precision_loss)]
            let average = words as f64 / of.max(1) as f64;
            self.average[field] = if average > 0.0 { average } else { 1.0 };
        }
        // What is looked for: each term's words, or the words it's read as,
        // and its synonyms, each with its term and its weight.
        let mut sought: Vec<(usize, &[String], Option<&Query>, f64)> = Vec::new();
        for (t, term) in terms.iter().enumerate() {
            if term.near.is_empty() {
                sought.push((t, &term.words, term.phrase.as_ref(), 1.0));
            }
            for near in &term.near {
                sought.push((t, std::slice::from_ref(&near.word), None, TYPO_WEIGHT));
            }
            for also in &term.also {
                sought.push((t, &also.words, None, SYNONYM_WEIGHT));
            }
        }
        // Each one's words by number; `None` when a word is in no text, so
        // no section has it.
        let numbered: Vec<Option<Vec<u32>>> = sought
            .iter()
            .map(|(_, words, _, _)| words.iter().map(|w| self.known(w)).collect())
            .collect();
        // How often each is in each field of each section.
        let counts: Vec<Vec<Fields<usize>>> = self
            .sections
            .iter()
            .zip(&self.texts)
            .map(|(fields, texts)| {
                sought
                    .iter()
                    .zip(&numbered)
                    .map(|((_, _, phrase, _), words)| {
                        let mut c = [0; FIELDS];
                        for f in 0..FIELDS {
                            c[f] = match (phrase, words) {
                                (Some(phrase), _) => {
                                    texts[f].iter().map(|t| matches(phrase, t).len()).sum()
                                }
                                (None, Some(words)) => occurrences(&fields[f], words),
                                (None, None) => 0,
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
            for (s, (t, _, _, weight)) in sought.iter().enumerate() {
                if !section[s].iter().any(|n| *n > 0) {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let df = df[s] as f64;
                let idf = (1.0 + (total - df + 0.5) / (df + 0.5)).ln();
                let mut score = 0.0;
                for f in 0..FIELDS {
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
fn occurrences(words: &[u32], phrase: &[u32]) -> usize {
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
        terms(&q.words(), false, false)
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
    fn a_doubled_consonant_before_ed_or_ing_is_one_letter() {
        assert_eq!(stem("dropped"), "drop");
        assert_eq!(stem("running"), "run");
        assert_eq!(stem("called"), "call", "l stays doubled");
        assert_eq!(stem("missed"), "miss", "s stays doubled");
        assert_eq!(stem("buzzed"), "buzz", "z stays doubled");
        assert_eq!(stem("added"), "add", "three characters stay");
        assert_eq!(stem("seeded"), "seed", "a vowel isn't a consonant");
        assert_eq!(stem("drops"), "drop");
        assert_eq!(words("Dropped drop running"), ["drop", "drop", "run"]);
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

    fn index<'t>(sections: &[[&'t str; 4]]) -> Index<'t> {
        let long: Vec<[&'t str; FIELDS]> = sections
            .iter()
            .map(|&[title, description, heading, text]| [title, description, heading, text, "", ""])
            .collect();
        long_index(&long)
    }

    /// An index of sections with every field, a long page's sections'.
    fn long_index<'t>(sections: &[[&'t str; FIELDS]]) -> Index<'t> {
        let mut index = Index::new();
        for s in sections {
            let fields = s.map(|t| index.words(t, false));
            index.add(fields, s.map(|t| vec![t]));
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
    fn a_subsection_has_the_words_of_the_headings_it_s_under() {
        // A long page's sections: `## Storage lockers`, and under it
        // `### Why we dropped them`, which scores its parent's heading too.
        let mut idx = long_index(&[
            [
                "Handbook",
                "",
                "Storage lockers",
                "A bag in a locker.",
                "",
                "",
            ],
            [
                "Handbook",
                "",
                "Why we dropped them",
                "They cost too much.",
                "Storage lockers",
                "A bag in a locker.",
            ],
        ]);
        let scored = idx.score(&query("why storage lockers dropped"));
        assert_eq!(scored[0].section, 1, "{scored:?}");
        assert_eq!(scored[0].has, [true, true, true, true]);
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
        for s in [
            ["Brew", "", "", "Brew", "", ""],
            ["Drew", "", "", "drew", "", ""],
        ] {
            let fields = s.map(|t| cased.words(t, true));
            cased.add(fields, s.map(|t| vec![t]));
        }
        let q = Query::parse("brew").unwrap().matching_case(true);
        let mut cased_terms = super::terms(&q.words(), true, false);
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
