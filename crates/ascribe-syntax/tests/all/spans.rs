//! Every span in the tree covers exactly its source text, across every input
//! we have: the CommonMark examples (alone, and with directives around them),
//! the example projects, and every conformance case input.

use crate::support;

use ascribe_syntax::{BlockKind, InlineKind, ParseOptions, parse};
use support::{check_tree, markdown_files, repo_root};

fn options() -> ParseOptions {
    let mut schemas = ascribe_core::builtin_schemas();
    // A project widget with a text primary, so continuation lines get read.
    let mut widget = ascribe_core::Builtin::Note.schema();
    widget.name = "quill-demo".into();
    widget.origin = ascribe_core::Origin::Widget;
    schemas.push(widget);
    ParseOptions::new(schemas)
}

#[track_caller]
fn assert_exact(name: &str, source: &str) {
    let doc = parse(source, &options());
    let problems = check_tree(source, &doc);
    assert!(
        problems.is_empty(),
        "{name}: spans don't match the source:\n  {}\ninput: {:?}",
        problems.join("\n  "),
        source.chars().take(300).collect::<String>()
    );
}

#[test]
fn commonmark_examples() {
    let examples = ascribe_commonmark_suite::load_bundled_examples().expect("spec.json loads");
    assert_eq!(examples.len(), 652);
    for ex in &examples {
        assert_exact(&format!("commonmark example {}", ex.example), &ex.markdown);
    }
}

#[test]
fn commonmark_examples_beside_directive_lines() {
    let examples = ascribe_commonmark_suite::load_bundled_examples().expect("spec.json loads");
    for ex in &examples {
        let name = format!("commonmark example {} with directives", ex.example);
        let md = &ex.markdown;
        assert_exact(&name, &format!("@note {{type=tip}}: A tip.\n{md}\n@end\n"));
        assert_exact(&name, &format!("@id: x\n\n{md}@steps\n{md}"));
        assert_exact(
            &name,
            &format!("> @note: quoted\n> {}", md.replace('\n', "\n> ")),
        );
    }
}

#[test]
fn directives_in_every_container() {
    for source in [
        "- item\n  @note: in the item\n  continued\n- next\n",
        "1. Install\n  @note: two spaces, so outside the item\n",
        "> @note {type=caution}: in a quote\n> more text\n> @end\n",
        "- a\n\n  @include: x.md\n\n  @end\n",
        "> - @note: deep\n>   lazy\n",
        "@note:\n\n@end\n",
        "@note {type=tip}:   \t\n@end   \n",
        "@note: é → 😀 text\nnext é\n",
        "@note\r\n@id: x\r\n@note: a\r\nb\r\n",
        "@note: a\rb\r@end\r",
        "  @note: three spaces\n   @end\n",
        "\t@note: tab\n",
        "@id: abc  \n",
        "@include: my file.md\n",
        "@available: cloud, self-managed preview 3.4\nA paragraph.\n",
        "@quill-demo {a=b}: text\ncontinues\n\n@end\n",
        "@note {type=tip: broken\n",
        "@note hello: text\n@end foo\n@end: x\n@end {a=b}\n",
        "@warning: nope\n\nprose\n@availible\n",
        "---\ntitle: x\n---\n@note: after frontmatter\n",
        "---\n---\n",
        // A byte-order mark comes before the frontmatter, not in it (#1228).
        "\u{feff}---\ntitle: Test\n---\n",
        "\u{feff}---\r\n---\r\n@note: after\n",
        // An indented line after a link reference definition (#1230).
        "@steps\n[ref]: /docs/insta.\n Install the agent.\n",
        "[ref]: /x\n   Indented paragraph.\n",
        "[ref]: /x 'title'\n  next\n",
        "> [ref]: /x\n>  quoted\n",
        // A lazy continuation line after a definition in a block quote (#1377).
        ">[i]:e\n e",
        "> [multi]:\n>   {api}events\n  \"le\"\n  \"Title\"\n",
        "- > [ref]: /x\n   \t lazy\n",
        // A setext underline after definitions that were all of a paragraph's
        // text (#1392); the first is the fuzz crash, minimized.
        "[a]:a\n -",
        "[r]: p.png\n  --\n  |\n--|--\n]: p.png\n",
        "  [a]:a\n -\nb",
        "> [a]:a\n>   ===\n",
        "- [a]: /x\n    -\n  text\n",
        "[a]: /x\r\n[b]: /y\r\n   ---\r\n",
        // A lazy line of a text primary that is only a `>` indented four
        // spaces, which is text, not a marker (#1394); the first is the fuzz
        // crash, minimized.
        "@note: ]\n    >",
        "@note: a\n    > b\n    >\n",
        "> @note: a\n>     >\n",
        "- @note: a\n      >\n",
        "@note: a\n\t>\r\n  b\n",
        // An HTML block after a block quote's `>` and a tab the marker only
        // partly uses, with a line after it (#1699). The first is the fuzz
        // crash, the second triage's reduction of it.
        "---\ntitle: Tx\0\0losed note.\n@varianT {dlopyement=seei\t\t.@sni`\n@note:ve.\n>\t<?>@variant {deployment=seei\t\t,Us\t\t\t\t\t\t\t\t\t\t:\nOther.\n@end\n",
        "# T\n\n>\t<?>@variant {deployment=a\t\t,Us\t\t\t\t\t\t\t\t\t\t:\nOther.\n@end\n",
        ">\t<?>\nOther.\n",
        ">\t<!-- x -->\nOther.\n",
        ">\t<div>\n>\tx\n\nOther.\n",
        "- >\t<?>\n  Other.\n",
        "> >\t<?>\nOther.\n",
        // Link reference definitions: titles, several lines, containers, escapes.
        "[a]: /x\n[b]: <{api}y z> 'title'\n[c]:\n  {api}z\n  (t)\n\ntext\n",
        "- [a]: {api}x \"t\"\n  [b]: \\{x}\n\n  @note: after\n> [c]:\n> /y\n> \"z\"\n",
        "@note:\n  [é →]: /π \"😀\"\n@end\n[a]: /x\r\n\"t\"\r\n\r\n[b]:\r/y\r",
        "\t[a]: /x\n\n> \t[b]: /y\n",
        "@note: [a]: /x\n[b]: /y\n\n[c]: /z\n",
        // A lone carriage return ends a line wherever it is (#1121).
        "---\n\r\"\n---\n\n@note:{",
        "---\r\ntitle: x\rkind: y\r\n---\r\n@note: after\r",
        "[r]:[\r]",
        "[r]: /x\r[s]:[\r]\r\rtext\r",
        // An info string is trimmed of spaces and tabs, not other whitespace.
        "`````\u{c}\0\0\u{0}6\n",
        "~~~ \u{c}rust\u{c} \n~~~\n",
        // An unclosed container ends with its last line that isn't blank (#1122).
        "@memo:\n",
        "@memo:\n  - Not an item.\n\n   ",
        "@memo:\r\ntext  \r\n\r\n",
        "> @memo:\n> text\n>\n> \n",
        "- @memo:\n  text\n\n  \n",
        "@note:\n",
        "@note:\ntext\n\n  \n",
        "> @note:\n> text\n>\n",
        "@details: x\n@memo:\n",
        // An unclosed container or group ends where its last block does,
        // whitespace and all (#1194).
        "@note:\n~~~\n \n",
        "@note:\n    code\n \n",
        "@note:\n- a \n",
        "@note:\n> ~~~\n> \n",
        "@note:\n| a |\n| - |\n| b | \n",
        "@variant {pm=npm}:\nA.\n@variant {pm=yarn}:\n- b \n",
        "@note {t\u{19}pe=tip}  \nA paragraph.\n\n@steps  \n1. \0\0\0\0\0\0\0\rO\nPne.\n\n@note:\nTe-\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0 ph---\ntitrue\nnd {product}\n~~~\n \n",
        // A table takes its header line back out of a paragraph after any line ending (#1139).
        "cc8\r\n8\n:-",
        "cc8\r\n8\r\n:-",
        "cc8\r8\r:-",
        "a\r\nb\r\nc | d\r\n- | -\r\n",
        "a\rb\rc | d\r- | -\r",
        "> a\r\n> c | d\r\n> - | -\r\n",
        // A body row's cells are measured from the row's own indent, not the header's (#1149).
        " s\n:-\nc\n",
        " s\n:-\ncc\n",
        " \x0b\n:-\nc",
        "  a | b\n:- | -:\nc | d\n   e | f\n",
        "> s\n>:-\n>  cc\n",
        // A code span that starts on an indented continuation line and ends on the next (#1159).
        "x\n `\n`c",
        "\x0b\n `\na`c",
        "\0\r `\n`D",
        "x\n  ``a\n   b``c\n",
        "> x\n>  `a\n>   b` c\n",
        // A paragraph after a definition with an indented line takes none of
        // its indent (#1209).
        "[\n d]:g\ng\ns\n.",
        "[a]:\n   /x\nb\nc\nd\n",
        "[\n d]:g\ng\ns\n===\n",
        "> [\n>  d]:g\n> g\n> s\n> .\n",
        // A link whose destination, title, or label runs onto later lines
        // ends on the last of them, and the inlines after it are counted
        // from there (#1220).
        "---\ntitle+ a\n---\n\n![nOe](x.pngTw\n)o](x\n![Two](x.png)\n",
        "![a](x\n)\n![b](y)\n",
        "[a](x \"t\nu\")\n[b](y)\n",
        "[a](\nx\n\"t\"\n) [b](y)\nc\n",
        "[a](x\r\n)\r\n[b](y)\r\n",
        "[a][\nr]\n[b](y)\n\n[r]: /z\n",
        "![a](x\n){width=1}\n[b](y)\n",
        "x\n   [a](x\n   ) `c` [b](y)\n",
        "> [a](x\n>   ) [b](y)\n",
        "- [a](x\n  ) [b](y)\n",
        // A bare definition destination can end with `>` (#1232).
        "[ref]:>",
        "[r]: a>\n\n[r]\n",
        // A `]` in the destination of a link in alt text (#1234).
        "![F\n[I](/g\0al])T](x.png)\n",
        "---\ntitle: B\n---\u{10}\r\n\n![---\u{10}\n![Three](x.p(narpng){width=300=400}--\ntitle: Home\n--\u{fffd}-\n\n\n![Ful\n[Install](/guides/inst\0\0\0\0\0\0\0\0al])Three](x.png)\n",
        // A paragraph before a table keeps its `\|`, so what follows it
        // isn't a byte early (#1236).
        "a\\|b\nx\nb j\n--|",
        "a\\|b \\| c\r\nx\r\nb | j\r\n- | -\r\n",
        "> `a\\|b`\n> x\n> b j\n> --|\n",
        "@n b\0\0\0\\|n b\n--\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\|--\nbn- n- j\n--|",
        // A backslash escaped in a table cell doesn't escape the pipe after
        // it, so the inlines after `\\|` aren't a byte late (#1380).
        "y||\n-|-\n\\\\|*\0*",
        "a | b\n- | -\n\\\\| *c* | `d`\n",
        "a | b\n- | -\n\\\\\\| *c* \\\\\\\\| **d**\n",
        "| a |\n| - |\n| x \\\\\\\\|y *z* |\n",
        // A character of several bytes after `\|` in a cell doesn't move the
        // inline after it into the character (#1382).
        ":\n:-\n\\|\u{feff}[]()",
        "a | b\n- | -\n\\|é *c* | \\|日本 `d` [e](f)\n",
        "| a |\n| - |\n| \\|😀![x](y.png) \\\\\\|ü **z** |\n",
        "---\ntitle: Home\n---\n\n![Inline](p.png)\n\n![Attrs](p.png){width=600, height=---ie\n-ie:\n:-\n\u{3}title: T-\\|\u{feff}[InliPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPne](p.png)\n\n![Attrs](p.png){width=600, height=488}\n\n!e)\n\n<img src=\"m\n.\n",
    ] {
        assert_exact("container case", source);
    }
}

/// The paragraph a table takes its header line out of is CommonMark's: a
/// `\|` in its text is an escaped `|`, and one in a code span stays as
/// written, as it would with no table after it (#1236).
#[test]
fn a_paragraph_before_a_table_reads_its_pipes_as_commonmark_does() {
    let source = "a\\|b `c\\|d`\nx\nb j\n--|\n";
    let doc = parse(source, &options());
    assert!(check_tree(source, &doc).is_empty());
    let BlockKind::Paragraph(p) = &doc.blocks[0].kind else {
        panic!("not a paragraph: {:?}", doc.blocks[0].kind);
    };
    let text: Vec<_> = p
        .inlines
        .iter()
        .filter_map(|i| match &i.kind {
            InlineKind::Text(t) | InlineKind::Code(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, ["a|b ", "c\\|d", "x"]);
    assert!(matches!(doc.blocks[1].kind, BlockKind::Table(_)));
}

#[test]
fn appendix_b_and_examples() {
    let root = repo_root();
    let mut count = 0;
    for dir in [
        root.join("tests/conformance"),
        root.join("examples"),
        root.join("SPEC.md"),
    ] {
        let files = if dir.is_file() {
            vec![dir.clone()]
        } else {
            markdown_files(&dir)
        };
        for path in files {
            // A case may hold a file that isn't UTF-8 on purpose (SPEC §2.1).
            let source = match std::fs::read_to_string(&path) {
                Ok(source) => source,
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => continue,
                Err(e) => panic!("{}: {e}", path.display()),
            };
            assert_exact(&path.display().to_string(), &source);
            count += 1;
        }
    }
    assert!(count > 3, "found only {count} files");
}
