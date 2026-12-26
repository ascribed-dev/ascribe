//! `[search]`: how `ascribe search` reads a query. `synonyms` lists readers'
//! words for the project's own: each key a word a reader might search for,
//! its value the words or phrases the pages use for it (decision #1497).
//! A key is one word, letters and digits, since a query is matched a word
//! at a time; its list isn't empty, and doesn't name the key itself, which
//! every word searches for already. How a key is matched to a query word,
//! case and endings, is `ascribe-query`'s.

use ascribe_core::diagnostics;

use crate::loader::Loader;
use crate::model::{SearchSettings, Synonym};
use crate::toml_util::{V, entries, join};

impl Loader<'_> {
    /// `[search]`: `synonyms`.
    pub(crate) fn search(&mut self, v: Option<&V<'_>>) -> SearchSettings {
        let mut out = SearchSettings::default();
        let Some(v) = v else { return out };
        let Some(t) = self.as_table("search", v) else {
            return out;
        };
        self.check_table("search", t, "search");
        let Some(synonyms) = t.get("synonyms") else {
            return out;
        };
        let Some(synonyms) = self.as_table("search.synonyms", synonyms) else {
            return out;
        };
        for (word, span, value) in entries(synonyms) {
            let path = join("search.synonyms", word);
            if word.is_empty() || !word.chars().all(char::is_alphanumeric) {
                self.push(
                    self.issue(diagnostics::MODEL_SEARCH_SYNONYM, span)
                        .with_variant("word")
                        .with_arg("key", path)
                        .with_arg("word", word),
                );
                continue;
            }
            let Some(listed) = self.strings(&path, value) else {
                continue;
            };
            if listed.is_empty() {
                self.push(
                    self.issue(diagnostics::MODEL_SEARCH_SYNONYM, span)
                        .with_variant("empty")
                        .with_arg("key", path)
                        .with_arg("word", word),
                );
                continue;
            }
            let mut words = Vec::new();
            for (n, (text, at)) in listed.into_iter().enumerate() {
                if !text.chars().any(char::is_alphanumeric) {
                    self.push(
                        self.issue(diagnostics::MODEL_EMPTY_TEXT, at)
                            .with_arg("key", format!("{path}[{n}]")),
                    );
                } else if text.trim().to_lowercase() == word.to_lowercase() {
                    self.push(
                        self.issue(diagnostics::MODEL_SEARCH_SYNONYM, at)
                            .with_arg("key", format!("{path}[{n}]"))
                            .with_arg("word", word),
                    );
                } else {
                    words.push(text);
                }
            }
            if !words.is_empty() {
                out.synonyms.push(Synonym {
                    word: word.to_owned(),
                    words,
                    span,
                });
            }
        }
        out
    }
}
