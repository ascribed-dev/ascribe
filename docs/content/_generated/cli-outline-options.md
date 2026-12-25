@memo: Generated from the help text in crates/ascribe-cli/src/ by crates/ascribe-cli/src/docs.rs; edit the help text, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli docs` to rewrite it.
- `[PAGE]`: The page or fragment: a path from the current folder, or from the content root. Without one, every page, in the navigation's order.
- `--build <NAME>`: Show only the pages and headings this build publishes.
- `--format <FORMAT>`: How to show the answer.
  - `text` (the default): Short text, for people and agents to read.
  - `json`: One JSON document, for tools.
