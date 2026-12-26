@memo: Generated from the help text in crates/ascribe-cli/src/ by crates/ascribe-cli/src/docs.rs; edit the help text, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli docs` to rewrite it.
- `[PATH]`: The page or fragment, or a folder for the pages in it and under it: a path from the current folder, or from the content root. Without one, every page, in the navigation's order.
- @available: ascribe planned
  `--depth <N>`: Show headings down to this level only: 1 is each page's title alone, and 2 adds its `##` headings.
- `--build <NAME>`: Show only the pages and headings this build publishes.
- `--format <FORMAT>`: How to show the answer.
  - `text` (the default): Short text, for people and agents to read.
  - `json`: One JSON document, for tools.
