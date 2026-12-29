| Key | Its value | What it says |
|---|---|---|
| `type` | A page type's name | [What type the page is](../writing/frontmatter.md#a-pages-type) |
| `available` | An availability spec | Where the page applies, and its lifecycle state, as [`@available`](../writing/directives/available.md) says for a section |
| `variant` | A mapping of dimensions to values | Which [whole-page variant](../writing/frontmatter.md#whole-page-variants) of a page it is |
| `permalink` | A name | The page's [permalink](../writing/frontmatter.md#a-pages-permalink) |
| `listing` | `listed`, `unquoted`, or `unlisted` | Whether readers that aren't people are offered the page: [listing a page](../content-model/types.md#listing-a-page) |
| `replaces` | A link to a page | The page [it takes the place of](../writing/frontmatter.md#a-page-that-replaces-another) |
| `nav-label` | A string on one line | The page's [name in the sidebar](../navigation/index.md#a-page-s-label) and the previous and next links, when it's shorter than the title |
| `draft` | `true` or `false` | Whether the page is a [draft](../writing/frontmatter.md#a-draft), which no build publishes |
| `intended` | A list of `check` and `reason` | A check's problem in the page or fragment that's [intended](../writing/directives/intended.md) |
