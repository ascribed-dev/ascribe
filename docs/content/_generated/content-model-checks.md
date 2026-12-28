@memo: Generated from crates/ascribe-model/settings.toml by tests/conformance/tests/docs.rs; edit the registry, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.
| Key | Type | Default | Description |
|---|---|---|---|
| `level` | string | the check's own level | The check's level: `"off"`, `"advice"`, `"warning"`, or `"error"`. Without it, the check keeps its own. |
| `skip` | array of patterns | `[]` | Files where the check isn't reported: patterns from the content root, written as `[project] exclude`'s are, such as `"guides/old-setup.md"` or `"archive/"`. The rest of the project keeps the check at its level. A problem of the check in a file one matches isn't reported, acknowledged, or held by the baseline. A pattern that matches no file under the content root is advice (`check-skip-unmatched`). |
