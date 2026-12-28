@memo: Generated from crates/ascribe-core/data/diagnostics.toml by tests/conformance/tests/docs.rs; edit the registry, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.
| Slug | Rule | Message |
|---|---|---|
| `model-search-synonym` | A key of `[search] synonyms` is one word, of letters and digits, its list isn't empty, and no word in it is the key itself. | `` `{key}` is `{word}`, the key itself; every word searches for itself already ``<br>`` `{key}` lists no words; list the words the pages use for `{word}`, or remove the key ``<br>`` `{key}`: `{word}` isn't one word; a query is matched a word at a time, so a key is letters and digits only `` |
