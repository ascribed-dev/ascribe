# comrak-ascribe: Ascribe's fork of comrak

This crate is [comrak](https://github.com/kivikakk/comrak), vendored and changed to parse Ascribe's block-level additions to CommonMark. comrak is licensed under the BSD 2-Clause license; its license is in [`COPYING`](COPYING) and applies to this crate, including Ascribe's changes.

## Upstream version

| | |
|---|---|
| Upstream | <https://github.com/kivikakk/comrak> |
| Release | **v0.55.0**, tag commit `6fbe87fafde3953a9f3bc582804318593d703805` (2026-09-06) |
| Vendored in | the commit "Vendor comrak v0.55.0 as crates/comrak-tessera" (the crate was renamed `comrak-ascribe` later), which is the unmodified upstream source |
| CommonMark | 0.31.2 (upstream's target) |

## Why fork

Ascribe changes CommonMark's block structure: a directive line interrupts a paragraph, is never a lazy continuation line, follows CommonMark's container rules, and, when it has a text primary, continues onto following lines as a paragraph does (SPEC §3.2, §3.4, §3.9). A raw container's opener keeps the lines up to its `@end` as text, as a fenced code block does (SPEC §3.5). These rules have to live inside the block parser. Walking the tree an unmodified parser produces can't recover the right structure: unmodified comrak folds an unindented `@note` into the list item above it, where Ascribe ends the list. comrak has no extension point for new block types, so the new block is added to a fork.

The alternative was markdown-rs, a state-machine CommonMark parser built for MDX. Adding a block construct there means writing a new construct in its tokenizer (states, events, and the resolver), integrating it with its document and flow content types, and teaching its event-to-tree conversion about it, and its extension points are designed around MDX's needs. It would also need its own fork, with its own merge burden, and the CommonMark baseline would have to be redone. In the comrak fork, every block-level requirement fits the existing block-parser model, which is a port of the CommonMark reference implementation: the CommonMark 0.31.2 suite passes 652 of 652 with the Ascribe option off and on (see [`tests/commonmark/README.md`](../../tests/commonmark/README.md)), upstream's own unit tests pass, and parsing a 7 MB document takes about 120 ms with the option on or off.

## What was vendored

From the v0.55.0 tag, unchanged except for the locations listed below:

- `src/` (all of it, including upstream's unit tests in `src/tests/` and their fixtures), except `src/main.rs`
- `build.rs`, `COPYING`, `rustfmt.toml`

Not vendored: `src/main.rs` (the CLI), `benches/`, `examples/`, `fuzz/`, `vendor/` (git submodules), `script/`, `www/`, `nix/`, and upstream's CI, changelog, and README.

## The manifest

`Cargo.toml` is Ascribe's own, derived from upstream's:

- The package is `comrak-ascribe`, version `0.55.0` (the upstream release), `publish = false`, license `BSD-2-Clause`. The library is `comrak_ascribe`.
- Upstream's `cli` and `syntect` features, their dependencies, and the `comrak` binary are gone. `default = []`. The `bon`, `shortcodes`, `phoenix_heex`, `attributes`, and `arbitrary` features remain and still build and pass upstream's tests (`cargo test -p comrak-ascribe --features bon,shortcodes,phoenix_heex,attributes,arbitrary`). The `syntect` `cfg`s left in the source are declared as expected `cfg` values so they don't warn.
- **Doctests are off** (`[lib] doctest = false`). Upstream's doctests import the crate as `comrak`, which no longer resolves. Upstream's unit tests still run.
- The crate doesn't use the workspace lints (upstream uses `unsafe` and `unwrap`). It allows `deprecated` and a few clippy lints that only upstream's code and tests trip under the workspace's `clippy -D warnings`, so that upstream code stays untouched.
- cargo-machete is told `phf` is used: only the entity table `build.rs` generates uses it.
- `rustfmt.toml` is upstream's, so `cargo fmt` formats vendored code as upstream does.

## Changed locations

Every change to an upstream file is marked in the code with a `// ASCRIBE:` comment. `grep -rn '// ASCRIBE:' src` lists them. Two files are wholly Ascribe's and have no upstream counterpart: [`src/ascribe.rs`](src/ascribe.rs) (the option, node, scanner, and HTML rendering) and [`src/parser/ascribe.rs`](src/parser/ascribe.rs) (the parser hooks). The test `tests/fork_md.rs` checks that this table's counts match the markers in the code.

| File | Markers | Where | What |
|---|---|---|---|
| `src/lib.rs` | 2 | module list | `pub mod ascribe;` |
| | | re-exports | `parse_document_with_definitions` |
| `src/nodes.rs` | 6 | `NodeValue` | The `AscribeLine(Box<NodeAscribeLine>)` variant, after `FrontMatter` |
| | | `NodeValue::block` | An Ascribe line is a block |
| | | `NodeValue::xml_node_name` | `ascribe_line` |
| | | `NodeValue::accepts_lines` | An Ascribe line takes its own line |
| | | `Node::can_contain_type` | An Ascribe line contains only its primary's paragraph |
| | | `Ast::line_offsets` | A public getter for the private `line_offsets`: where each of a block's lines starts after its containers' markers. `ascribe-syntax` places a text primary's lines with it, since only the block parser knows whether a `>` is a marker or a lazy line's text ([#1394](https://github.com/ascribed-dev/ascribe/issues/1394)) |
| `src/parser/options.rs` | 1 | `Extension` | The `ascribe: Option<Arc<AscribeOptions>>` option, after `front_matter_delimiter` |
| `src/parser/mod.rs` | 18 | module list | `mod ascribe;` |
| | | `check_open_blocks_inner` | An Ascribe line stays open while its primary's paragraph does, and a raw container's opener until a line that's only `@end` at its indent (`continues_raw_container`) |
| | | `open_new_blocks` | `handle_ascribe_line` in the chain of block starts, between block quotes and ATX headings |
| | | `open_new_blocks` | No block starts inside a raw container's opener, as none does in a code block (`holds_raw_lines`; changed condition) |
| | | `add_text_to_container` | A blank line in a raw container doesn't make its list loose, as one in a fenced code block doesn't |
| | | `add_text_to_container` | A lazy continuation line is added from its first non-space character, as every other paragraph line is (upstream adds it with its indent, so when link reference definitions are taken from before it, the paragraph starts on the spaces, [#1377](https://github.com/ascribed-dev/ascribe/issues/1377)). The inline parser drops a line's leading whitespace either way, so the output is the same. **Candidate to upstream** (comrak bug; tested by `tests/sourcepos.rs`) |
| | | `add_line` | An HTML block's line offset leaves out the spaces that stand in for a tab the line's container marker only partly used, so its end column, the last line's offset plus its length in the content, is the line's last byte (upstream counts the spaces, so after `>` and a tab the block ended past its line and overlapped the next block, [#1699](https://github.com/ascribed-dev/ascribe/issues/1699)). **Candidate to upstream** (comrak bug; tested by `tests/sourcepos.rs`) |
| | | `detect_setext_heading` | A text primary never becomes a setext heading (changed condition) |
| | | `detect_table` | A text primary never becomes a table header (changed condition) |
| | | `finalize_borrowed` | A text primary has no link reference definitions (changed statement) |
| | | `finalize_borrowed` | A paragraph that starts with link reference definitions starts on the first line after them, at that line's first character (upstream leaves its start position, and so every inline position in it, on the definitions), and its line offsets drop the definitions' lines, since the inline parser indexes them from the paragraph's first line (kept, an indented line of a definition gave its indent to the paragraph's line at the same index, [#1209](https://github.com/ascribed-dev/ascribe/issues/1209)). The start column is that line's too, since it can be indented differently from the definitions ([#1230](https://github.com/ascribed-dev/ascribe/issues/1230)). **Candidate to upstream** (comrak bug; tested by `tests/sourcepos.rs`) |
| | | `handle_setext_heading` | The same, for a setext heading's text. When the definitions were all of the text, there's no heading and the paragraph goes on with the underline's line, so it starts at that line's first non-space character (upstream leaves it at the definitions' column, so an indented line started on its spaces, [#1392](https://github.com/ascribed-dev/ascribe/issues/1392)). **Candidate to upstream**, with the row above (tested by `tests/sourcepos.rs`) |
| | | `parse_document` | Delegates to the new `parse_document_with_definitions`, which returns the link reference definitions the parser consumed along with the document (the body is upstream's, with the parser kept so its list can be taken) |
| | | `Parser::parse` | Borrows the parser (`&mut self`, was `mut self`) so the caller can take the definitions |
| | | `handle_front_matter` | Counts a lone `\r` as a line ending, as `parse` does when it splits the rest into lines (upstream counts only `\n`, so every line after a frontmatter with one is numbered one early, [#1121](https://github.com/ascribed-dev/ascribe/issues/1121)). **Candidate to upstream** (comrak bug) |
| | | `Parser` | Two fields: the definitions found so far, and the last one `parse_reference_inline` read |
| | | `resolve_reference_link_definitions` | Takes the content's first line and column offsets, and records each definition with its positions (`ascribe::locate`); the setext and paragraph call sites pass them |
| | | `parse_reference_inline` | `&mut self` (was `&self`); records the label, destination, and title ranges, and the cleaned values, in the field above. The parsing itself is unchanged |
| `src/parser/table.rs` | 3 | `try_inserting_table_header_paragraph` | The paragraph left before a table's header line ends after its last line's whole line ending (upstream skips one byte, so after `\r\n` the last line counts as empty and the paragraph's span ends where it starts, [#1139](https://github.com/ascribed-dev/ascribe/issues/1139)). **Candidate to upstream** (comrak bug; tested by `crates/ascribe-syntax/tests/all/spans.rs`) |
| | | `try_inserting_table_header_paragraph` | The paragraph left before a table's header line keeps its `\|` as written (upstream unescapes it to `|` as it does in a cell, so the paragraph's content is a byte shorter than its source for each one and every position after it is a byte early, and a `\|` in a code span there reads as `|`, [#1236](https://github.com/ascribed-dev/ascribe/issues/1236)). **Candidate to upstream** (comrak bug; tested by `crates/ascribe-syntax/tests/all/spans.rs`) |
| | | `try_opening_row` | A body row's cells are placed from the row's own first non-space column (upstream uses the table's start column, the header line's indent, so under an indented header a cell's span is off by the difference, [#1149](https://github.com/ascribed-dev/ascribe/issues/1149)). **Candidate to upstream** (comrak bug; tested by `crates/ascribe-syntax/tests/all/spans.rs`) |
| `src/parser/inlines.rs` | 8 | `close_bracket_match` | After an image, skips the attribute block that follows it directly (`![alt](src){width=600}`), so its contents are never parsed as emphasis, links, or code. The scan is `ascribe::image_attributes_len`, in Ascribe's own file |
| | | `Subject`, `Subject::new` | A `start_line` field: the block's first line, which its `line_offsets` are counted from |
| | | `adjust_node_newlines` | An inline that runs onto a later line takes that line's offset counted from the block's first line (upstream counts from the inline's own first line, so a code span that starts on an indented continuation line ends a column off per space of indent, and the text after it overlaps it, [#1159](https://github.com/ascribed-dev/ascribe/issues/1159)). **Candidate to upstream** (comrak bug; tested by `crates/ascribe-syntax/tests/all/spans.rs`) |
| | | `handle_potential_attribute` | The same, for an inline attribute block that ends on a later line (the `attributes` feature, which Ascribe doesn't turn on) |
| | | `close_bracket_match` | A link or image whose destination, title, or label runs onto later lines ends on the last of them, and the line count moves with it, as `adjust_node_newlines` does for a code span (upstream ends it on its text's last line and never counts the lines it skipped, so every inline after it in the block is placed lines early, [#1220](https://github.com/ascribed-dev/ascribe/issues/1220)). It takes the position after the link text, `after_text`, from its two callers in `handle_close_bracket`, each marked. **Candidate to upstream** (comrak bug; tested by `crates/ascribe-syntax/tests/all/spans.rs`) |
| `src/html.rs` | 1 | `format_node_default` | Renders an Ascribe line with `ascribe::render_html` |
| `src/cm.rs` | 2 | `CommonMarkFormatter::format_node` | Formats an Ascribe line |
| | | `CommonMarkFormatter::format_ascribe_line` | New method, after `format_front_matter` |
| `src/xml.rs` | 1 | `XmlFormatter::format_node` | A `raw` attribute on `ascribe_line` |
| `src/tests/sourcepos.rs` | 3 | `ASCRIBE_LINE`, `node_values`, `sourcepos` | Upstream's test requires a case for every node type |
| `src/tests/core.rs` | 1 | `link_sourcepos_newline_*_between_dest_and_title` | The three links end at their `)` on the second line, as `close_bracket_match` now places them ([#1220](https://github.com/ascribed-dev/ascribe/issues/1220)) |
| `src/tests/pathological.rs` | 1 | `pathological_emphases` | A 10 second timeout, was 4: the debug build passed 4 seconds on CI's Linux runner ([#157](https://github.com/ascribed-dev/ascribe/issues/157)) |

In total: 106 lines added and 6 changed in 9 upstream source files (57 of the added lines are code; the rest are comments), in 26 hunks, plus 13 lines in one upstream test and a longer timeout in another. The new arms sit next to long-standing neighbors (`Document`, `FrontMatter`, `Paragraph`, block quotes) rather than at the end of each `match`, because upstream appends its own new node types at the end.

Raw containers added 10 lines and changed 6 in `parser/mod.rs`, in 3 hunks (the `AscribeLine` arm of `check_open_blocks_inner` split by `raw_container`, a condition in `open_new_blocks`, and an arm in `add_text_to_container`), with the scanner and the hooks in Ascribe's own two files. They add no node and no `NodeValue` variant: the opener's `NodeAscribeLine` carries `raw_container`.

Link reference definition support added 68 lines and changed 7 in two upstream files, in 7 hunks (`lib.rs` and `parser/mod.rs`; about half the added lines are comments), and the definition types and `locate` in `src/ascribe.rs`. It adds no node and no `NodeValue` variant, and doesn't change what is parsed.

Also Ascribe's, outside `src/`: `Cargo.toml`, this file, and the spike tests in `tests/spike.rs`.

## Merging an upstream release

The likeliest conflicts are the upstream signatures changed to return link reference definitions: `Parser::parse` (`&mut self`, was `mut self`) and `resolve_reference_link_definitions` (an extra `origin` parameter, and its two call sites), plus `parse_reference_inline` (`&mut self`). Take upstream's version and reapply those changes from the table below.

Ascribe's changes are a patch against a pristine upstream release. To move to a new release:

1. **Branch**, and check the new release's changelog for changes to the block parser (`src/parser/mod.rs`), `NodeValue`, or the renderers.
2. **Recreate the Ascribe patch** against the release it's based on (the version in this file):

   ```sh
   git clone --depth 1 --branch v0.55.0 https://github.com/kivikakk/comrak /tmp/comrak-old
   rm /tmp/comrak-old/src/main.rs
   diff -ruN /tmp/comrak-old/src crates/comrak-ascribe/src > /tmp/ascribe.patch
   ```

   The patch holds only the changed locations above and the two Ascribe files. If it holds anything else, stop: something was changed without being recorded here.
3. **Replace the vendored source** with the new release's, leaving Ascribe's files in place:

   ```sh
   git clone --depth 1 --branch vX.Y.Z https://github.com/kivikakk/comrak /tmp/comrak-new
   rm -rf crates/comrak-ascribe/src
   cp -R /tmp/comrak-new/src crates/comrak-ascribe/src
   rm crates/comrak-ascribe/src/main.rs
   cp /tmp/comrak-new/{build.rs,COPYING,rustfmt.toml} crates/comrak-ascribe/
   ```

   Commit this state on its own ("Vendor comrak vX.Y.Z"), so the next merge has a pristine base to diff against.
4. **Reapply the patch**: `patch -p1 -d crates/comrak-ascribe -i /tmp/ascribe.patch`. Resolve any rejected hunk by hand at the equivalent place (`*.rej` files show them), keeping its `// ASCRIBE:` marker.
5. **Update the manifest** from the new release's `Cargo.toml`: dependency versions, `rust-version`, new features (declare any feature that pulls in the CLI or syntect as an expected `cfg` instead), and `version`.
6. **Check upstream's new block starts and paragraph rules.** A new block type that can interrupt a paragraph needs no change. A new rule that converts a paragraph into something else (as setext headings and tables do) needs the `ascribe::is_text_primary` guard, and a new `NodeValue` variant needs nothing from Ascribe.
7. **Run everything**: `cargo test -p comrak-ascribe` (upstream's tests and the spike tests), `cargo test -p ascribe-commonmark-suite` (the CommonMark suite against the fork, off and on), then the whole workspace with fmt and clippy. If the CommonMark version changed, update `tests/commonmark/spec.json` and rewrite the baselines.
8. **Update this file**: the version table, and the changed-locations table if anything moved.

A dry run of this procedure measured how the patch survives upstream churn, by applying the v0.55.0 patch to older releases (the same distance a merge forward would cover):

| Release | Released | Lines upstream changed between it and v0.55.0, in the six files Ascribe hooks into | Patch |
|---|---|---|---|
| v0.54.0 | 2026-07 | 6 | Applies cleanly |
| v0.52.0 | 2026-04 | 487 | Applies cleanly |
| v0.50.0 | 2026-01 | 1,169 | Applies cleanly, **builds with a one-line fix** (a renderer helper, `Context::lf`, that v0.50.0 lacks), and passes all of v0.50.0's unit tests (397, plus the 5 scanner tests) and all 22 spike tests |
| v0.45.0 | 2025-10 | 3,836, including 1,519 in `parser/mod.rs` | 20 of 22 hunks apply; 2 in `nodes.rs` are rejected |

The first version of the patch added each new `match` arm at the end, next to upstream's newest variant, and conflicted with every older release, because upstream appends its own new node types there. Moving Ascribe's arms next to long-standing neighbors (`Document`, `FrontMatter`, `Paragraph`) is what made it apply cleanly. Expect a merge to take an hour or two of mechanical work, plus reading upstream's changelog for new rules that convert a paragraph into something else, which would need the `is_text_primary` guard.

comrak is actively maintained (a minor release roughly monthly) and makes breaking API changes in minor releases. Vendoring insulates Ascribe from those until it chooses to merge, and nothing forces frequent merges: the fork only needs upstream for bug fixes and CommonMark spec updates.

## Things to know when changing the fork

- **Positions are line and column, not byte offsets.** comrak's sourcepos is 1-based line and byte column. `ascribe-syntax` converts them to byte offsets with its line index, and computes sub-spans (name, attributes, colon, primary) from `NodeAscribeLine::raw`, the node's start column, and `text_primary`. The edge cases are tabs, CRLF, and blockquote markers inside a multi-line primary. The primary's inline nodes already carry correct positions.
- **The primary is a paragraph in the tree.** Consumers must not treat an Ascribe line's child as a block of content. It's the directive's primary.
- **Head parsing is deliberately minimal here.** The fork only finds where a text primary starts: past an attribute block with quoted strings, and a `:`. A head it can't read (an unclosed `{`, text after the name) gets no primary, so it doesn't continue onto the next line. `crates/ascribe-syntax/src/head.rs` parses the whole head, and `tests/all/agreement.rs` there checks that it and this scanner agree on where the primary starts. Keep them in agreement.
- **Inline extensions** go into `parser/inlines.rs`, a 2,700-line hand-written inline parser with a byte-dispatch `match`. `{` is already dispatched there for another extension (Phoenix HEEx, off in Ascribe), and comrak's `attributes` feature already parses `{…}` after images and links, though with a different grammar (Pandoc style, not Ascribe's `key=value, key=value`).
- **comrak's CommonMark renderer isn't Ascribe-aware.** It drops the escape in `\@note`, so its output of that text is a directive. Ascribe's formatter must escape a line-initial `@keyword` (and `.` title lines and `{key}` phrases) itself if it reuses any of comrak's rendering.
- **Extensions Ascribe doesn't use aren't guarded.** With comrak's description-lists extension on, a text primary could still become a description term. Ascribe doesn't enable it; if it ever does, it needs the same guard.
