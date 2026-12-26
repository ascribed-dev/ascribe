How `ascribe search` and the agents' tool `ascribe_search` read a query. `synonyms` lists the words readers use for the project's own: each key a word a reader might search for, and its value the words or phrases the pages use for it. [How a section is ranked](../../command/search.md#sections-best-first) is on `ascribe search`'s page.

```toml
[search.synonyms]
swagger = ["openapi"]
config = ["content model"]
autocomplete = ["completion"]
```

@include: ../../_generated/content-model-search.md
