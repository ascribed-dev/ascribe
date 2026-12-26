@memo: Generated from crates/ascribe-model/settings.toml by tests/conformance/tests/docs.rs; edit the registry, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.
| Key | Type | Default | Description |
|---|---|---|---|
| `synonyms` | table of arrays of strings | `{}` | Readers' words for the project's own: each key is a word a reader might search for, and its value the words or phrases the pages use for it, as in `swagger = ["openapi"]`. A query word that is a key also searches for its words, each counting a little less than the word itself, and it's never read as a typo. A key is one word, matched as a query word is: case ignored and a simple ending taken off, so `swagger` is also `Swagger` and `swaggers`. |
