@memo: Generated from the help text in crates/ascribe-cli/src/ by crates/ascribe-cli/src/docs.rs; edit the help text, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli docs` to rewrite it.
- `PAGE`: The page: a path from the current folder, or from the content root. With `#` and a heading's id after it, as a link writes it, only that heading's section: the heading and everything under it. Or `go:` and a permalink's name, for the help a product shows for it: its title, summary, and text, as the build's `_ascribe/help.json` has them, and its address.
- `--build <NAME>`: The build whose reader to show it as. Needed when `ascribe.toml` has more than one build.
- `--emit <OUTPUT>`: Which output to write the page as, one of `plain` (the default) or `site`, as `ascribe build --emit` names them. One output, not a list. Not for `go:<name>`, whose help has one form, nor `site` for a section, which is written in the plain form.
  - `plain`: Fully resolved CommonMark with no HTML.
  - `site`: Markdown plus web components, for an Astro site.
- `--frontmatter`: Write the page's frontmatter first, between `---` lines: under `--emit site`, the site output's. Nothing for `go:<name>` or a section, which have no frontmatter.
- @available: ascribe planned
  `--links <FORM>`: How to write a link to a page of the project: `site` (the default), as the page's address on the site, as the build writes it, or `path`, as the page's path from the content root and `#` and the heading's id, such as `guides/setup.md#install`, for docs read as files: `ascribe resolve` takes it back as it is. A link to a file or out of the project is written as it is either way. Not with `--emit site`, which writes what the site gets.
  - `site`: As the page's address on the site.
  - `path`: As the page's path from the content root.
- `--format <FORMAT>`: How to show the answer.
  - `text` (the default): Short text, for people and agents to read.
  - `json`: One JSON document, for tools.
