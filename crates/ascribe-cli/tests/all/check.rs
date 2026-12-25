//! `ascribe check`: output, JSON, and exit codes, by running the binary.

#![allow(clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// The content checks across the project are off: these tests are about
/// other things, and the conformance cases cover them.
const MODEL: &str = "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n\n[phrases]\nproduct = \"Quill\"\n\n[checks]\npage-orphan = \"off\"\nfragment-unused = \"off\"\nphrase-unused = \"off\"\nfeature-unused = \"off\"\nglossary-term-unused = \"off\"\nimage-unused = \"off\"\nimage-large = \"off\"\ntitle-duplicate = \"off\"\npage-opening-missing = \"off\"\n";

/// A project in a temporary directory: the model, and these `(path, text)`
/// files under `docs/`.
fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    fs::write(dir.path().join("ascribe.toml"), MODEL).expect("write the model");
    for (path, text) in files {
        write(&dir.path().join("docs").join(path), text);
    }
    dir
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("create directories");
    fs::write(path, text).expect("write a file");
}

fn ascribe(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(dir)
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .expect("run ascribe")
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("exited with a code")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const CLEAN: &str = "---\ntitle: Home\n---\n\nHello {product}.\n";
const WITH_ERROR: &str = "---\ntitle: Home\n---\n\n[Gone](gone.md)\n";
const WITH_WARNING: &str = "---\ntitle: Home\n---\n\nSee {nope}.\n";

#[test]
fn a_clean_project_exits_0() {
    let dir = project(&[("index.md", CLEAN)]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(stdout(&out).contains(
        "checked 1 file for every build, 0 with problems: 0 errors, 0 warnings, 0 advice"
    ));
}

#[test]
fn errors_exit_1_and_show_the_source() {
    let dir = project(&[("index.md", WITH_ERROR)]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 1);
    let text = stdout(&out);
    assert!(text.contains("ASC036"), "{text}");
    assert!(text.contains("`gone.md` doesn't exist"), "{text}");
    assert!(text.contains("docs/index.md:5:"), "{text}");
    assert!(text.contains("[Gone](gone.md)"), "the snippet: {text}");
    assert!(text.contains("1 error"), "{text}");
}

/// Three broken links: two whose help is the registry's, the same text, and
/// one whose help names the page it likely meant.
const REPEATED_HELP: &str =
    "---\ntitle: Home\n---\n\n[Gone](gone.md) [Also](also.md) [Guide](guide.md)\n";

#[test]
fn text_prints_a_codes_shared_help_once_and_points_back_to_it_after() {
    let dir = project(&[("index.md", REPEATED_HELP), ("guides.md", CLEAN)]);
    let text = stdout(&ascribe(dir.path(), &["check"]));
    let helps: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split_once("Help: ").map(|(_, help)| help))
        .collect();
    let [first, second, third] = helps[..] else {
        panic!("three helps: {text}");
    };
    assert!(
        !first.contains("as for ASC036"),
        "the first in full: {text}"
    );
    assert_eq!(
        second, "as for ASC036 above (ascribe explain ASC036)",
        "{text}"
    );
    assert!(
        third.contains("guides.md"),
        "help naming the occurrence stays: {text}"
    );
}

#[test]
fn json_keeps_every_diagnostics_help_in_full() {
    let dir = project(&[("index.md", REPEATED_HELP), ("guides.md", CLEAN)]);
    let text = stdout(&ascribe(dir.path(), &["check", "--format", "json"]));
    assert!(text.contains("\"help\""), "{text}");
    assert!(!text.contains("as for ASC036"), "{text}");
}

#[test]
fn warnings_exit_0_unless_denied() {
    let dir = project(&[("index.md", WITH_WARNING)]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 0, "{}", stdout(&out));
    assert!(stdout(&out).contains("1 warning"));
    let out = ascribe(dir.path(), &["check", "--deny-warnings"]);
    assert_eq!(code(&out), 1);
}

#[test]
fn exit_code_names_the_level_that_fails_and_deny_warnings_is_its_alias() {
    let dir = project(&[("index.md", WITH_WARNING)]);
    for (args, expected) in [
        (&["check", "--exit-code"][..], 0),
        (&["check", "--exit-code=error"][..], 0),
        (&["check", "--exit-code=warning"][..], 1),
        // The last one given wins, as an alias's would.
        (&["check", "--exit-code=error", "--deny-warnings"][..], 1),
        (&["check", "--deny-warnings", "--exit-code=error"][..], 0),
    ] {
        let out = ascribe(dir.path(), args);
        assert_eq!(code(&out), expected, "{args:?}: {}", stdout(&out));
    }
    // A level is given with `=`, so a path after `--exit-code` is a path.
    let out = ascribe(dir.path(), &["check", "--exit-code", "docs/index.md"]);
    assert_eq!(code(&out), 0, "{}", stdout(&out));
    let out = ascribe(dir.path(), &["check", "--exit-code=advice"]);
    assert_eq!(code(&out), 2, "advice never fails the check");
    let dir = project(&[("index.md", WITH_ERROR)]);
    let out = ascribe(dir.path(), &["check", "--exit-code"]);
    assert_eq!(code(&out), 1, "{}", stdout(&out));
}

#[test]
fn usage_errors_exit_2() {
    let dir = project(&[("index.md", CLEAN)]);
    for args in [
        vec!["check", "--no-such-flag"],
        vec!["check", "--format", "xml"],
        vec!["no-such-command"],
        vec![],
    ] {
        let out = ascribe(dir.path(), &args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
    }
}

#[test]
fn help_and_version_exit_0() {
    let dir = project(&[]);
    let out = ascribe(dir.path(), &["--version"]);
    assert_eq!(code(&out), 0);
    let version = stdout(&out);
    assert!(
        version.starts_with(&format!("ascribe {}", env!("CARGO_PKG_VERSION"))),
        "{version}"
    );
    // Neither a release nor a canary: a build like this one says so.
    if option_env!("ASCRIBE_RELEASE").is_none() && option_env!("ASCRIBE_COMMIT").is_none() {
        assert!(version.contains("+dev"), "{version}");
    }
    let out = ascribe(dir.path(), &["check", "--help"]);
    assert_eq!(code(&out), 0);
    assert!(stdout(&out).contains("--deny-warnings"));
}

#[test]
fn no_content_model_exits_2() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 2);
    assert!(stderr(&out).contains("ascribe.toml"), "{}", stderr(&out));
}

#[test]
fn a_content_model_with_errors_exits_2_and_shows_them() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        &dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\nbogus = 1\n",
    );
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 2);
    assert!(stdout(&out).contains("ascribe.toml:2"), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("nothing can be checked"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_mistake_in_checks_is_an_error_and_the_rest_is_checked() {
    let dir = project(&[("index.md", CLEAN)]);
    // A misspelt check, beside the entries that turn the content checks
    // across the project off: those stay in force.
    let model = format!("{MODEL}headng-duplicate = \"off\"\n");
    fs::write(dir.path().join("ascribe.toml"), model).expect("write the model");
    let out = ascribe(dir.path(), &["check", "--format", "concise"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let text = stdout(&out);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].starts_with("ascribe.toml:19: [ASC061] unknown key `headng-duplicate`"),
        "{lines:?}"
    );
    assert_eq!(lines.len(), 2, "only the mistake, and the count: {lines:?}");
    assert!(!stderr(&out).contains("warning:"), "{}", stderr(&out));

    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 1);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    assert_eq!(report["error"], serde_json::Value::Null);
    assert_eq!(report["diagnostics"][0]["code"], "ASC061");
}

#[test]
fn finds_the_model_in_a_parent_directory() {
    let dir = project(&[("guides/index.md", WITH_ERROR)]);
    let out = ascribe(&dir.path().join("docs/guides"), &["check"]);
    assert_eq!(code(&out), 1);
    assert!(
        stdout(&out).contains("docs/guides/index.md"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn config_names_the_model() {
    let dir = project(&[("index.md", CLEAN)]);
    let elsewhere = tempfile::tempdir().expect("a temporary directory");
    let config: PathBuf = dir.path().join("ascribe.toml");
    let out = ascribe(
        elsewhere.path(),
        &["check", "--config", config.to_str().expect("utf-8")],
    );
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    let out = ascribe(
        elsewhere.path(),
        &["--config", dir.path().to_str().expect("utf-8"), "check"],
    );
    assert_eq!(code(&out), 0, "a directory names the model in it");
    let out = ascribe(elsewhere.path(), &["check", "--config", "missing.toml"]);
    assert_eq!(code(&out), 2);
}

#[test]
fn a_project_nested_in_the_content_root_is_left_to_its_own_check() {
    let dir = project(&[
        ("index.md", CLEAN),
        ("nested/ascribe.toml", MODEL),
        ("nested/docs/bad.md", WITH_ERROR),
    ]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stdout(&out).contains(
            "checked 1 file for every build, 0 with problems: 0 errors, 0 warnings, 0 advice"
        ),
        "{}",
        stdout(&out)
    );
    // The nested project checks it.
    let nested = ascribe(&dir.path().join("docs").join("nested"), &["check"]);
    assert_eq!(code(&nested), 1, "{}", stdout(&nested));
    assert!(stdout(&nested).contains("ASC036"), "{}", stdout(&nested));
}

#[test]
fn a_content_root_above_the_project_keeps_the_projects_own_folder() {
    // The project is `ws/proj`, and its content root is `ws`.
    let dir = tempfile::tempdir().expect("a temporary directory");
    let ws = dir.path().join("ws");
    let proj = ws.join("proj");
    write(
        &proj.join("ascribe.toml"),
        &MODEL.replace(
            "content-root = \"docs\"",
            "content-root = \"..\"\noutput-dir = \"../../out\"",
        ),
    );
    write(&proj.join("own.md"), WITH_ERROR);
    write(&ws.join("index.md"), CLEAN);
    write(&ws.join("other").join("ascribe.toml"), MODEL);
    write(&ws.join("other").join("docs").join("bad.md"), WITH_ERROR);
    let out = ascribe(&proj, &["check"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains("checked 2 files for every build, 1 with problems: 1 error"),
        "{text}"
    );
    assert!(text.contains("own.md"), "{text}");
    assert!(!text.contains("bad.md"), "{text}");
}

#[test]
fn a_source_that_isnt_utf8_is_an_error_and_the_rest_is_checked() {
    // SPEC §8.2.
    let dir = project(&[("index.md", WITH_ERROR)]);
    fs::write(dir.path().join("docs/bad.md"), [0xff, 0xfe, 0x00]).expect("write bytes");
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 1);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let slugs: Vec<&str> = report["diagnostics"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|d| d["slug"].as_str())
        .collect();
    assert!(slugs.contains(&"source-unreadable"), "{slugs:?}");
    assert!(slugs.len() >= 2, "index.md is still checked: {slugs:?}");
}

#[test]
fn json_output_follows_the_documented_schema() {
    let dir = project(&[("index.md", WITH_ERROR), ("other.md", WITH_WARNING)]);
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 1);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    assert_eq!(report["schema_version"], 1);
    assert!(report["ascribe_version"].is_string());
    assert!(report["error"].is_null());
    assert_eq!(report["files_checked"], 2);
    assert_eq!(report["summary"]["errors"], 1);
    assert_eq!(report["summary"]["warnings"], 1);
    let diagnostics = report["diagnostics"].as_array().expect("an array");
    assert_eq!(diagnostics.len(), 2);
    let d = diagnostics
        .iter()
        .find(|d| d["slug"] == "link-target-missing")
        .expect("the missing link");
    assert_eq!(d["code"], "ASC036");
    assert_eq!(d["severity"], "error");
    assert_eq!(d["file"], "docs/index.md");
    assert_eq!(d["message"], "`gone.md` doesn't exist");
    assert_eq!(d["range"]["start"]["line"], 5);
    assert_eq!(d["range"]["start"]["column"], 8);
    assert_eq!(d["range"]["end"]["column"], 15);
    assert!(d["range"]["start"]["offset"].is_u64());
    assert!(d["related"].as_array().expect("an array").is_empty());
    assert!(d["fixes"].as_array().expect("an array").is_empty());
}

#[test]
fn json_output_carries_fixes_as_edits() {
    let dir = project(&[
        ("index.md", "---\ntitle: Home\n---\n\n[Keys](/keys/)\n"),
        ("keys.md", "---\ntitle: Keys\n---\n"),
    ]);
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 0, "a route is a warning");
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let fix = &report["diagnostics"][0]["fixes"][0];
    assert_eq!(fix["file"], "docs/index.md");
    assert_eq!(fix["edits"][0]["new_text"], "/keys.md");
    assert_eq!(fix["edits"][0]["range"]["start"]["column"], 8);
}

#[test]
fn an_image_checks_problem_is_located_at_the_images_path() {
    // Issue #1439: the image's file id wasn't in the report's files, so the
    // JSON gave `<file 1073741824>` and the text printed an error first.
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        &dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n",
    );
    write(
        &dir.path().join("docs/index.md"),
        "---\ntitle: Home\n---\n\nHi.\n",
    );
    fs::create_dir_all(dir.path().join("docs/images")).expect("create directories");
    fs::write(
        dir.path().join("docs/images/x.jpg"),
        [0xff, 0xd8, 0xff, 0xe0],
    )
    .expect("write the image");

    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let d = report["diagnostics"]
        .as_array()
        .expect("an array")
        .iter()
        .find(|d| d["code"] == "ASC159")
        .expect("the unused image");
    assert_eq!(d["file"], "docs/images/x.jpg");

    let out = ascribe(dir.path(), &["check"]);
    let text = format!("{}{}", stdout(&out), stderr(&out));
    assert!(text.contains("docs/images/x.jpg:1:1"), "{text}");
    assert!(!text.contains("<file "), "{text}");
    assert!(!text.contains("Unable to fetch"), "{text}");
}

#[test]
fn a_folder_of_unused_images_shows_five_related_places_and_counts_the_rest() {
    // Issue #1478: one problem for the folder, the first image its place
    // and the other seven its related places; the text shows five of them.
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        &dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n",
    );
    write(
        &dir.path().join("docs/index.md"),
        "---\ntitle: Home\n---\n\nHi.\n",
    );
    fs::create_dir_all(dir.path().join("docs/old")).expect("create directories");
    for i in 1..=8 {
        fs::write(
            dir.path().join(format!("docs/old/{i}.svg")),
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )
        .expect("write the image");
    }

    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let unused: Vec<&serde_json::Value> = report["diagnostics"]
        .as_array()
        .expect("an array")
        .iter()
        .filter(|d| d["code"] == "ASC159")
        .collect();
    assert_eq!(unused.len(), 1, "{unused:#?}");
    assert_eq!(unused[0]["file"], "docs/old/1.svg");
    let related: Vec<&str> = unused[0]["related"]
        .as_array()
        .expect("an array")
        .iter()
        .filter_map(|r| r["file"].as_str())
        .collect();
    let others: Vec<String> = (2..=8).map(|i| format!("docs/old/{i}.svg")).collect();
    assert_eq!(related, others);

    let out = ascribe(dir.path(), &["check"]);
    let text = stdout(&out);
    assert!(
        text.contains("no file shows or links to any of the 8 images in `docs/old`"),
        "{text}"
    );
    for shown in &others[..5] {
        assert!(text.contains(&format!("{shown}:1:1")), "{text}");
    }
    for left in &others[5..] {
        assert!(!text.contains(&format!("{left}:1:1")), "{text}");
    }
    assert!(
        text.contains("2 more related places, which `--format json` lists"),
        "{text}"
    );
}

#[test]
fn json_reports_a_project_that_did_not_load() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        &dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\nbogus = 1\n",
    );
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 2);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    assert!(report["error"].is_string());
    assert_eq!(report["diagnostics"][0]["file"], "ascribe.toml");
    assert_eq!(report["files_checked"], 0);
}

#[test]
fn json_reports_a_missing_model_as_an_error_object() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 2);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    assert!(
        report["error"]
            .as_str()
            .expect("a message")
            .contains("ascribe.toml")
    );
    assert!(
        report["diagnostics"]
            .as_array()
            .expect("an array")
            .is_empty()
    );
}

#[test]
fn the_quill_example_has_no_errors() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill");
    let out = ascribe(&example, &["check", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
}

#[test]
fn the_comparison_examples_ascribe_version_has_no_problems_and_is_canonical() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/comparison");
    for args in [&["check", "--deny-warnings"][..], &["fmt", "--check"][..]] {
        let out = ascribe(&example, args);
        assert_eq!(
            code(&out),
            0,
            "ascribe {}\n{}{}",
            args.join(" "),
            stdout(&out),
            stderr(&out)
        );
    }
}

#[test]
fn the_templates_example_has_no_problems_and_holds_what_eject_writes() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/templates");
    for args in [&["check", "--deny-warnings"][..], &["fmt", "--check"][..]] {
        let out = ascribe(&example, args);
        assert_eq!(
            code(&out),
            0,
            "ascribe {}\n{}{}",
            args.join(" "),
            stdout(&out),
            stderr(&out)
        );
    }
    // Advice too: each page began as a copy of its type's template, and has
    // nothing of it left.
    let out = ascribe(&example, &["check", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        report["diagnostics"],
        serde_json::json!([]),
        "examples/templates has something to report"
    );
    // The example was made by `ascribe templates eject`, with no name; when
    // the set changes, it's made again. It has a page of each type.
    for template in ascribe_templates::set().templates {
        let notes = template.notes().map(|n| n.name.to_owned());
        for name in [template.template.clone(), template.guide.clone()]
            .into_iter()
            .chain(notes)
        {
            let copy = fs::read_to_string(example.join("templates").join(&name)).unwrap();
            let text = ascribe_templates::NOTES
                .iter()
                .find(|n| n.name == name)
                .map_or_else(|| template.text(&name), |n| n.text);
            assert_eq!(
                copy, text,
                "examples/templates/templates/{name} isn't what `ascribe templates eject` writes; run it again in a copy of the example without its templates and types"
            );
        }
        let pages =
            fs::read_dir(example.join("docs").join(&template.name)).map_or(0, Iterator::count);
        assert!(
            pages > 0,
            "examples/templates has no page of the type {}",
            template.name
        );
    }
}

/// The projects of `examples/monorepo`, one nested in another's content root.
const MONOREPO_PROJECTS: [&str; 3] = ["docs", "handbook", "handbook/pages/security"];

#[test]
fn the_monorepo_examples_projects_have_no_problems_and_are_canonical() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/monorepo");
    for project in MONOREPO_PROJECTS {
        let dir = project
            .split('/')
            .fold(example.clone(), |dir, part| dir.join(part));
        for args in [&["check", "--deny-warnings"][..], &["fmt", "--check"][..]] {
            let out = ascribe(&dir, args);
            assert_eq!(
                code(&out),
                0,
                "{project}: ascribe {}\n{}{}",
                args.join(" "),
                stdout(&out),
                stderr(&out)
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Page-level checks and builds

const BUILDS_MODEL: &str = "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n\n[dimensions.deployment]\nvalues = [\"cloud\", \"self-managed\"]\nversionless = [\"cloud\", \"self-managed\"]\n\n[builds.site]\nvariants = \"switch\"\navailability = \"badge\"\n\n[builds.cloud]\nvariants = { deployment = \"cloud\" }\navailability = \"badge\"\n\n[checks]\npage-orphan = \"off\"\nfragment-unused = \"off\"\nphrase-unused = \"off\"\nfeature-unused = \"off\"\nglossary-term-unused = \"off\"\nimage-unused = \"off\"\nimage-large = \"off\"\ntitle-duplicate = \"off\"\npage-opening-missing = \"off\"\n";

fn builds_project(files: &[(&str, &str)]) -> TempDir {
    let dir = project(files);
    fs::write(dir.path().join("ascribe.toml"), BUILDS_MODEL).expect("write the model");
    dir
}

const DUPLICATE: &str = "---\ntitle: Home\n---\n\n## A\n@id: same\n\n## B\n@id: same\n";
const ONLY_SELF_MANAGED: &str =
    "---\ntitle: Home\n---\n\n@variant {deployment=self-managed}:\nSelf-managed only.\n@end\n";

#[test]
fn a_page_level_error_fails_the_check() {
    let dir = builds_project(&[("index.md", DUPLICATE)]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    assert!(stdout(&out).contains("id-duplicate"), "{}", stdout(&out));
    // Both builds have it, and it's reported once.
    assert_eq!(
        stdout(&out).matches("id-duplicate").count(),
        1,
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("1 error"), "{}", stdout(&out));
}

#[test]
fn a_problem_in_some_builds_names_them() {
    let dir = builds_project(&[("index.md", ONLY_SELF_MANAGED)]);
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 0, "a warning: {}{}", stdout(&out), stderr(&out));
    assert!(
        stdout(&out).contains("variant-no-arm-survives"),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("build `cloud`"), "{}", stdout(&out));
    assert!(stdout(&out).contains("1 warning"), "{}", stdout(&out));
}

#[test]
fn build_checks_one_build_only() {
    let dir = builds_project(&[("index.md", ONLY_SELF_MANAGED)]);
    let site = ascribe(dir.path(), &["check", "--build", "site"]);
    assert_eq!(code(&site), 0, "{}{}", stdout(&site), stderr(&site));
    assert!(stdout(&site).contains("0 warnings"), "{}", stdout(&site));
    let cloud = ascribe(
        dir.path(),
        &["check", "--build", "cloud", "--deny-warnings"],
    );
    assert_eq!(code(&cloud), 1, "{}{}", stdout(&cloud), stderr(&cloud));
    assert!(stdout(&cloud).contains("variant-no-arm-survives"));
}

#[test]
fn an_unknown_build_is_a_failure_that_lists_the_builds() {
    let dir = builds_project(&[("index.md", DUPLICATE)]);
    let out = ascribe(dir.path(), &["check", "--build", "nope"]);
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(stderr(&out).contains("no build `nope`"), "{}", stderr(&out));
    assert!(stderr(&out).contains("site, cloud"), "{}", stderr(&out));
}

#[test]
fn a_problem_in_a_fragment_is_at_the_include_site() {
    let dir = builds_project(&[
        ("_f.md", "See [it](index.md#gone).\n"),
        ("index.md", "---\ntitle: Home\n---\n\n@include: _f.md\n"),
    ]);
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("JSON");
    let diagnostics = json["diagnostics"].as_array().expect("a list");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    let d = &diagnostics[0];
    assert_eq!(d["slug"], "link-id-missing");
    assert_eq!(d["file"], "docs/index.md");
    assert_eq!(d["range"]["start"]["line"], 5);
    assert_eq!(d["related"][0]["file"], "docs/_f.md");
    // Both builds have it, so it names both; nothing about it is unpublished.
    assert_eq!(d["builds"], serde_json::json!(["site", "cloud"]));
    assert_eq!(d["unpublished"], false);
}

#[test]
fn json_names_the_builds_of_a_problem_and_leaves_file_level_ones_empty() {
    let dir = builds_project(&[
        ("index.md", ONLY_SELF_MANAGED),
        ("other.md", "---\ntitle: Other\n---\n\n[Gone](gone.md)\n"),
    ]);
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("JSON");
    let by_slug = |slug: &str| {
        json["diagnostics"]
            .as_array()
            .expect("a list")
            .iter()
            .find(|d| d["slug"] == slug)
            .unwrap_or_else(|| panic!("no {slug}: {json}"))
            .clone()
    };
    // In some builds only.
    let variant = by_slug("variant-no-arm-survives");
    assert_eq!(variant["builds"], serde_json::json!(["cloud"]));
    assert_eq!(variant["unpublished"], false);
    // File-level: no build.
    let missing = by_slug("link-target-missing");
    assert_eq!(missing["builds"], serde_json::json!([]));
    assert_eq!(missing["unpublished"], false);
}

// ---------------------------------------------------------------------------
// Checking some files: paths, standard input, the editor's build

/// A fragment with a broken link, included by three pages; `b.md` also has a
/// warning of its own, and `index.md` an error of its own.
fn paths_project() -> TempDir {
    project(&[
        ("_f.md", "See [it](index.md#gone).\n"),
        (
            "index.md",
            "---\ntitle: Home\n---\n\n@include: _f.md\n\n[Gone](gone.md)\n",
        ),
        ("guides/a.md", "---\ntitle: A\n---\n\n@include: ../_f.md\n"),
        (
            "guides/b.md",
            "---\ntitle: B\n---\n\n@include: ../_f.md\n\nSee {nope}.\n",
        ),
    ])
}

fn json_of(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output))
        .unwrap_or_else(|e| panic!("{e}: {}{}", stdout(output), stderr(output)))
}

fn diagnostics_of(report: &serde_json::Value) -> Vec<serde_json::Value> {
    report["diagnostics"].as_array().expect("a list").clone()
}

/// `(file, slug)` of each diagnostic, in order.
fn places(report: &serde_json::Value) -> Vec<(String, String)> {
    diagnostics_of(report)
        .iter()
        .map(|d| {
            (
                d["file"].as_str().expect("a file").to_owned(),
                d["slug"].as_str().expect("a slug").to_owned(),
            )
        })
        .collect()
}

fn place(file: &str, slug: &str) -> (String, String) {
    (file.to_owned(), slug.to_owned())
}

/// The diagnostics of a whole-project report that count for `paths`: those
/// whose file, or a related place's, is one of them or under one.
fn counting_for(report: &serde_json::Value, paths: &[&str]) -> Vec<serde_json::Value> {
    let under = |file: &serde_json::Value| {
        let file = file.as_str().expect("a file");
        paths
            .iter()
            .any(|p| file == *p || file.starts_with(&format!("{p}/")))
    };
    diagnostics_of(report)
        .into_iter()
        .filter(|d| {
            under(&d["file"])
                || d["related"]
                    .as_array()
                    .expect("a list")
                    .iter()
                    .any(|r| under(&r["file"]))
        })
        .collect()
}

#[test]
fn a_page_shows_its_own_problems_and_those_its_fragments_cause_on_it() {
    let dir = paths_project();
    let out = ascribe(
        dir.path(),
        &["check", "docs/guides/b.md", "--format", "json"],
    );
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let report = json_of(&out);
    assert_eq!(
        places(&report),
        [
            place("docs/guides/b.md", "phrase-undeclared"),
            place("docs/guides/b.md", "link-id-missing"),
        ]
    );
    let broken = &diagnostics_of(&report)[1];
    assert_eq!(broken["related"][0]["file"], "docs/_f.md");
    assert_eq!(broken["repeats"], 0);
    assert_eq!(report["files_checked"], 4);
    assert_eq!(report["files_reported"], 1);
    assert_eq!(report["summary"]["errors"], 1);
    assert_eq!(report["summary"]["warnings"], 1);
}

#[test]
fn the_diagnostics_are_the_whole_checks_that_count_for_the_paths_in_its_order() {
    let dir = paths_project();
    let whole = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    for paths in [
        &["docs/guides/b.md"][..],
        &["docs/guides"],
        &["docs/index.md", "docs/guides/a.md"],
        &["docs"],
        &["."],
    ] {
        let mut args = vec!["check"];
        args.extend(paths);
        args.extend(["--format", "json"]);
        let report = json_of(&ascribe(dir.path(), &args));
        let wanted: Vec<&str> = paths
            .iter()
            .map(|p| if *p == "." { "" } else { p })
            .collect();
        let expected = if wanted == [""] {
            diagnostics_of(&whole)
        } else {
            counting_for(&whole, &wanted)
        };
        assert_eq!(diagnostics_of(&report), expected, "{paths:?}");
    }
}

#[test]
fn a_directory_and_two_files_report_on_every_file_in_them() {
    let dir = paths_project();
    let report = json_of(&ascribe(
        dir.path(),
        &["check", "docs/guides", "--format", "json"],
    ));
    assert_eq!(
        places(&report),
        [
            place("docs/guides/b.md", "phrase-undeclared"),
            place("docs/guides/a.md", "link-id-missing"),
            place("docs/guides/b.md", "link-id-missing"),
        ]
    );
    assert_eq!(report["files_reported"], 2);

    let report = json_of(&ascribe(
        dir.path(),
        &[
            "check",
            "docs/index.md",
            "docs/guides/a.md",
            "--format",
            "json",
        ],
    ));
    assert_eq!(
        places(&report),
        [
            place("docs/index.md", "link-target-missing"),
            place("docs/guides/a.md", "link-id-missing"),
            place("docs/index.md", "link-id-missing"),
        ]
    );
    assert_eq!(report["files_reported"], 2);
}

#[test]
fn a_problem_in_a_fragment_is_shown_once_with_how_many_more_includes_have_it() {
    let dir = paths_project();
    let out = ascribe(dir.path(), &["check", "docs/_f.md", "--format", "json"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let report = json_of(&out);
    assert_eq!(
        places(&report),
        [place("docs/guides/a.md", "link-id-missing")]
    );
    let d = &diagnostics_of(&report)[0];
    assert_eq!(d["repeats"], 2, "at b.md and index.md too");
    assert_eq!(d["related"][0]["file"], "docs/_f.md");

    let text = stdout(&ascribe(dir.path(), &["check", "docs/_f.md"]));
    assert!(text.contains("(also at 2 other includes)"), "{text}");
    assert!(
        text.contains(
            "checked 4 files for every build, reported on 1 file in the paths, 1 with problems: 1 error, 0 warnings, 0 advice"
        ),
        "{text}"
    );
}

#[test]
fn a_path_that_does_not_exist_or_is_in_no_project_exits_2_naming_it() {
    let dir = paths_project();
    let out = ascribe(dir.path(), &["check", "docs/nope.md"]);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains("docs/nope.md doesn't exist"),
        "{}",
        stderr(&out)
    );

    let elsewhere = tempfile::tempdir().expect("a temporary directory");
    write(&elsewhere.path().join("page.md"), CLEAN);
    let page = elsewhere.path().join("page.md");
    let page = page.to_str().expect("utf-8");
    let out = ascribe(elsewhere.path(), &["check", page]);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains("isn't in an Ascribe project"),
        "{}",
        stderr(&out)
    );
    let out = ascribe(
        dir.path(),
        &["check", "docs/index.md", page, "--format", "json"],
    );
    assert_eq!(code(&out), 2);
    let report = json_of(&out);
    assert!(
        report["error"]
            .as_str()
            .expect("a message")
            .contains("isn't in the project"),
        "{report:#}"
    );
}

#[test]
fn a_path_from_the_repository_root_reports_what_the_projects_own_path_does() {
    let repo = tempfile::tempdir().expect("a temporary directory");
    let docs = repo.path().join("docs");
    write(
        &docs.join("ascribe.toml"),
        &MODEL.replace(
            "content-root = \"docs\"",
            "content-root = \".\"\noutput-dir = \"../out\"",
        ),
    );
    write(&docs.join("guides/install.md"), WITH_ERROR);
    write(&docs.join("index.md"), WITH_WARNING);
    let from_root = ascribe(
        repo.path(),
        &["check", "docs/guides/install.md", "--format", "json"],
    );
    let from_docs = ascribe(&docs, &["check", "guides/install.md", "--format", "json"]);
    assert_eq!(
        code(&from_root),
        1,
        "{}{}",
        stdout(&from_root),
        stderr(&from_root)
    );
    assert_eq!(stdout(&from_root), stdout(&from_docs));
    let report = json_of(&from_root);
    assert_eq!(
        places(&report),
        [place("guides/install.md", "link-target-missing")]
    );
    let d = &diagnostics_of(&report)[0];
    assert!(d["help"].as_str().is_some_and(|h| !h.is_empty()), "{d:#}");
    assert_eq!(d["docs"], "https://ascribed-dev.com/go/ASC036/");
    assert!(d["fixes"].is_array());
}

#[test]
fn paths_in_two_projects_exit_2() {
    let dir = project(&[
        ("index.md", CLEAN),
        ("nested/ascribe.toml", MODEL),
        ("nested/docs/bad.md", WITH_ERROR),
    ]);
    let out = ascribe(
        dir.path(),
        &["check", "docs/index.md", "docs/nested/docs/bad.md"],
    );
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stderr(&out).contains("check each project on its own"),
        "{}",
        stderr(&out)
    );
    // Its own project checks it.
    let out = ascribe(dir.path(), &["check", "docs/nested/docs/bad.md"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
}

/// Runs `ascribe` with `input` on standard input.
fn ascribe_with_input(dir: &Path, args: &[&str], input: &str) -> Output {
    use std::io::Write as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(dir)
        .args(args)
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run ascribe");
    // A usage error exits before reading it.
    let _ = child
        .stdin
        .take()
        .expect("standard input")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("wait for ascribe")
}

#[test]
fn standard_input_is_checked_as_a_new_file_without_writing_it() {
    let dir = paths_project();
    let out = ascribe_with_input(
        dir.path(),
        &[
            "check",
            "--stdin",
            "--path",
            "docs/guides/new.md",
            "--format",
            "json",
        ],
        "---
title: New
---

[Home](../index.md) and [gone](../gone.md).
",
    );
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    let report = json_of(&out);
    assert_eq!(
        places(&report),
        [place("docs/guides/new.md", "link-target-missing")]
    );
    assert_eq!(report["files_checked"], 5);
    assert_eq!(report["files_reported"], 1);
    assert!(!dir.path().join("docs/guides/new.md").exists());
}

#[test]
fn standard_input_replaces_a_files_text_on_disk_without_changing_it() {
    let dir = paths_project();
    let page = dir.path().join("docs/index.md");
    let before = fs::read_to_string(&page).expect("read");
    let out = ascribe_with_input(
        dir.path(),
        &[
            "check",
            "--stdin",
            "--path",
            "docs/index.md",
            "--format",
            "json",
        ],
        CLEAN,
    );
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(places(&json_of(&out)).is_empty());
    assert_eq!(fs::read_to_string(&page).expect("read"), before);
}

#[test]
fn standard_input_shows_only_its_files_problems_not_those_it_causes_elsewhere() {
    let dir = project(&[
        (
            "index.md",
            "---
title: Home
---

## Keep
@id: keep
",
        ),
        (
            "other.md",
            "---
title: Other
---

[Keep](index.md#keep)
",
        ),
    ]);
    let out = ascribe_with_input(
        dir.path(),
        &[
            "check",
            "--stdin",
            "--path",
            "docs/index.md",
            "--format",
            "json",
        ],
        CLEAN,
    );
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(places(&json_of(&out)).is_empty());
}

#[test]
fn standard_input_needs_one_path_to_a_source_file() {
    let dir = paths_project();
    for args in [
        &["check", "--stdin"][..],
        &["check", "--path", "docs/index.md"],
        &[
            "check",
            "--stdin",
            "--path",
            "docs/index.md",
            "docs/guides/a.md",
        ],
    ] {
        let out = ascribe_with_input(dir.path(), args, CLEAN);
        assert_eq!(code(&out), 2, "{args:?}: {}{}", stdout(&out), stderr(&out));
    }
    let out = ascribe_with_input(
        dir.path(),
        &["check", "--stdin", "--path", "notes.md"],
        CLEAN,
    );
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stderr(&out).contains("can't be a source file"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_editor_build_checks_one_build_and_says_which() {
    let dir = builds_project(&[("index.md", ONLY_SELF_MANAGED)]);
    let whole = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    assert_eq!(
        whole["builds_checked"],
        serde_json::json!(["site", "cloud"])
    );
    assert_eq!(
        places(&whole),
        [place("docs/index.md", "variant-no-arm-survives")]
    );

    let out = ascribe(dir.path(), &["check", "--editor-build", "--format", "json"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    let report = json_of(&out);
    assert_eq!(report["builds_checked"], serde_json::json!(["site"]));
    assert!(places(&report).is_empty(), "the site build keeps every arm");

    let text = stdout(&ascribe(dir.path(), &["check", "--editor-build"]));
    assert!(
        text.contains("page-level checks of build `site` only"),
        "{text}"
    );

    let out = ascribe(dir.path(), &["check", "--editor-build", "--build", "cloud"]);
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
}

#[test]
fn the_editor_build_for_some_files_reports_what_it_reports_for_the_project() {
    let dir = paths_project();
    let whole = json_of(&ascribe(
        dir.path(),
        &["check", "--editor-build", "--format", "json"],
    ));
    for path in ["docs/guides/b.md", "docs/_f.md", "docs/index.md"] {
        let report = json_of(&ascribe(
            dir.path(),
            &["check", path, "--editor-build", "--format", "json"],
        ));
        let mut expected = counting_for(&whole, &[path]);
        let mut got = diagnostics_of(&report);
        // A fragment's problem is collapsed into its first include.
        if path == "docs/_f.md" {
            expected.truncate(1);
            got[0]["repeats"] = serde_json::json!(0);
        }
        assert_eq!(got, expected, "{path}");
    }
}

#[test]
fn concise_output_is_a_line_per_diagnostic_grouped_by_file_and_cut_at_50() {
    let dir = paths_project();
    let out = ascribe(dir.path(), &["check", "--format", "concise"]);
    assert_eq!(code(&out), 1);
    assert_eq!(
        stdout(&out),
        concat!(
            "docs/guides/a.md:5: [ASC037] `index.md` has no heading with the id `gone`\n",
            "docs/guides/b.md:5: [ASC037] `index.md` has no heading with the id `gone`\n",
            "docs/guides/b.md:7: [ASC044] `{nope}` isn't a declared phrase, so its braces are literal text; declare it in [phrases], or write `\\{` to keep it literal\n",
            "docs/index.md:5: [ASC037] `index.md` has no heading with the id `gone`\n",
            "docs/index.md:7: [ASC036] `gone.md` doesn't exist\n",
            "checked 4 files for every build, 3 with problems: 4 errors, 1 warning, 0 advice\n",
        )
    );

    let many: String = (0..30)
        .map(|i| {
            format!(
                "See {{nope{i}}}.

"
            )
        })
        .collect();
    let page = format!(
        "---
title: Many
---

{many}"
    );
    let dir = project(&[("a.md", &page), ("b.md", &page)]);
    let out = ascribe(dir.path(), &["check", "--format", "concise"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    let text = stdout(&out);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 52, "{text}");
    assert!(lines[49].starts_with("docs/b.md:"), "{text}");
    assert_eq!(
        lines[50],
        "and 10 more: ascribe check --format concise --limit all"
    );
    assert_eq!(
        lines[51],
        "checked 2 files for every build, 2 with problems: 0 errors, 60 warnings, 0 advice"
    );
    // The command it names lists them all: the 50 shown, then exactly the
    // 10 left out, and nothing more.
    let command = lines[50].split_once(": ").unwrap().1;
    let words: Vec<&str> = command.split(' ').skip(1).collect();
    let all = stdout(&ascribe(dir.path(), &words));
    let all: Vec<&str> = all.lines().collect();
    assert_eq!(all.len(), 61, "{}", all.join("\n"));
    assert_eq!(all[..50], lines[..50]);
    assert!(all[50..60].iter().all(|l| l.starts_with("docs/b.md:")));
    let shown: std::collections::BTreeSet<&str> = lines[..50].iter().copied().collect();
    assert!(all[50..60].iter().all(|l| !shown.contains(l)), "{all:?}");
    assert_eq!(all[60], lines[51]);
    // Checking one file, the command keeps the path.
    let dir = project(&[("a.md", &format!("{page}{many}"))]);
    let text = stdout(&ascribe(
        dir.path(),
        &["check", "docs/a.md", "--format", "concise"],
    ));
    assert!(
        text.contains("\nand 10 more: ascribe check docs/a.md --format concise --limit all\n"),
        "{text}"
    );
}

#[test]
fn limit_sets_how_many_problems_the_concise_list_shows() {
    let many: String = (0..8).map(|i| format!("See {{nope{i}}}.\n\n")).collect();
    let page = format!("---\ntitle: Many\n---\n\n{many}");
    let dir = project(&[("a.md", &page)]);
    let concise = |limit: &str| {
        stdout(&ascribe(
            dir.path(),
            &["check", "--format", "concise", "--limit", limit],
        ))
    };
    let summary = "checked 1 file for every build, 1 with problems: 0 errors, 8 warnings, 0 advice";

    let three = concise("3");
    let lines: Vec<&str> = three.lines().collect();
    assert_eq!(lines.len(), 5, "{three}");
    assert!(
        lines[..3].iter().all(|l| l.starts_with("docs/a.md:")),
        "{three}"
    );
    assert_eq!(
        lines[3],
        "and 5 more: ascribe check --format concise --limit all"
    );
    assert_eq!(lines[4], summary);

    // `all`, or a limit as high as the count, lists them all, with no
    // command after them.
    let all = concise("all");
    assert_eq!(all.lines().count(), 9, "{all}");
    assert!(!all.contains("more:"), "{all}");
    assert_eq!(concise("8"), all);
    assert_eq!(concise("100"), all);
    // 0 lists none, and counts them.
    assert_eq!(
        concise("0"),
        format!("and 8 more: ascribe check --format concise --limit all\n{summary}\n")
    );

    // Neither a number nor `all`, or with another format or `--summary`,
    // it's a usage error.
    let out = ascribe(
        dir.path(),
        &["check", "--format", "concise", "--limit", "some"],
    );
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains("neither a number nor `all`"),
        "{}",
        stderr(&out)
    );
    let out = ascribe(dir.path(), &["check", "--limit", "3"]);
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr(&out),
        "error: --limit sets how many problems `--format concise` lists; add `--format concise`\n"
    );
    let out = ascribe(
        dir.path(),
        &["check", "--summary", "--format", "concise", "--limit", "3"],
    );
    assert_eq!(code(&out), 2);
}

#[test]
fn summary_counts_by_code_and_by_file_instead_of_listing() {
    let dir = paths_project();
    let text = stdout(&ascribe(dir.path(), &["check", "--summary"]));
    assert_eq!(
        text,
        concat!(
            "By code:\n",
            "  3  ASC037 link-id-missing (error)\n",
            "  1  ASC044 phrase-undeclared (warning)\n",
            "  1  ASC036 link-target-missing (error)\n",
            "By file:\n",
            "  2  docs/guides/b.md (1 error, 1 warning)\n",
            "  2  docs/index.md (2 errors, 0 warnings)\n",
            "  1  docs/guides/a.md (1 error, 0 warnings)\n",
            "To work through the first code: ascribe check --code ASC037\n",
            "checked 4 files for every build, 3 with problems: 4 errors, 1 warning, 0 advice\n",
        )
    );

    let report = json_of(&ascribe(
        dir.path(),
        &["check", "docs/guides", "--summary", "--format", "json"],
    ));
    assert!(places(&report).is_empty());
    assert_eq!(report["truncated"], true);
    assert_eq!(report["shown"], 0);
    assert_eq!(report["total"], 3);
    assert_eq!(
        report["next_command"],
        "ascribe check docs/guides --format json"
    );
    assert_eq!(report["summary"]["by_code"][0]["code"], "ASC037");
    assert_eq!(report["summary"]["by_code"][0]["count"], 2);
    assert_eq!(report["summary"]["by_file"][0]["file"], "docs/guides/b.md");
    assert_eq!(report["summary"]["by_file"][0]["warnings"], 1);

    let listed = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    assert_eq!(listed["truncated"], false);
    assert_eq!(listed["shown"], 5);
    assert_eq!(listed["total"], 5);
    assert!(listed["next_command"].is_null());
    assert!(listed["summary"].get("by_code").is_none());
}

#[test]
fn code_shows_only_the_problems_with_that_code() {
    let dir = paths_project();
    // By name or by code, in any case, and once however often it's named.
    let by_name = ascribe(
        dir.path(),
        &[
            "check",
            "--code",
            "phrase-undeclared",
            "--format",
            "concise",
        ],
    );
    assert_eq!(
        stdout(&by_name),
        concat!(
            "docs/guides/b.md:7: [ASC044] `{nope}` isn't a declared phrase, so its braces are literal text; declare it in [phrases], or write `\\{` to keep it literal\n",
            "checked 4 files for every build, 1 with problems for code `ASC044`: 0 errors, 1 warning, 0 advice\n",
        )
    );
    // The exit code is about what's shown: a warning alone doesn't fail.
    assert_eq!(code(&by_name), 0);
    let by_code = ascribe(
        dir.path(),
        &[
            "check", "--code", "asc044", "--code", "ASC044", "--format", "concise",
        ],
    );
    assert_eq!(stdout(&by_code), stdout(&by_name));

    let report = json_of(&ascribe(
        dir.path(),
        &[
            "check",
            "docs/guides",
            "--code",
            "ASC037",
            "--code",
            "link-target-missing",
            "--format",
            "json",
        ],
    ));
    assert_eq!(
        places(&report),
        [
            ("docs/guides/a.md".to_owned(), "link-id-missing".to_owned()),
            ("docs/guides/b.md".to_owned(), "link-id-missing".to_owned()),
        ]
    );
    assert_eq!(report["summary"]["errors"], 2);
    assert_eq!(report["summary"]["warnings"], 0);

    // With an error among what's shown, the check fails.
    assert_eq!(
        code(&ascribe(dir.path(), &["check", "--code", "ASC036"])),
        1
    );
}

#[test]
fn an_unknown_code_is_a_usage_error_naming_the_closest() {
    let dir = paths_project();
    let out = ascribe(dir.path(), &["check", "--code", "link-targt"]);
    assert_eq!(code(&out), 2);
    assert_eq!(
        stderr(&out),
        "error: --code: no diagnostic is `link-targt`; did you mean ASC036 link-target-missing?\n"
    );
    assert_eq!(stdout(&out), "");
}

#[test]
fn the_commands_a_narrowed_check_names_keep_its_codes() {
    // More than 50 of one code, and one of another.
    let many: String = (0..60).map(|i| format!("See {{nope{i}}}.\n\n")).collect();
    let page = format!("---\ntitle: Many\n---\n\n{many}[Gone](gone.md)\n");
    let dir = project(&[("a.md", &page), ("b.md", &page)]);
    let text = stdout(&ascribe(
        dir.path(),
        &[
            "check",
            "--code",
            "phrase-undeclared",
            "--format",
            "concise",
        ],
    ));
    assert!(
        text.contains("\nand 70 more: ascribe check --code ASC044 --format concise --limit all\n"),
        "{text}"
    );
    assert!(!text.contains("ASC036"), "{text}");

    let summary = stdout(&ascribe(
        dir.path(),
        &["check", "--code", "ASC044", "--summary", "--format", "json"],
    ));
    let report: serde_json::Value = serde_json::from_str(&summary).unwrap();
    assert_eq!(
        report["next_command"],
        "ascribe check --code ASC044 --format json"
    );

    let prompt = stdout(&ascribe(
        dir.path(),
        &[
            "check",
            "docs/a.md",
            "--code",
            "ASC036",
            "--format",
            "prompt",
        ],
    ));
    assert!(
        prompt.starts_with("Fix the 1 error `ascribe check` reports in `docs/a.md`."),
        "{prompt}"
    );
    assert!(!prompt.contains("ASC044"), "{prompt}");
    assert!(
        prompt.contains("run `ascribe check docs/a.md --code ASC036`"),
        "{prompt}"
    );
}

#[test]
fn summary_ends_with_the_command_for_the_first_code() {
    let dir = paths_project();
    let text = stdout(&ascribe(
        dir.path(),
        &["check", "docs/guides", "--summary", "--format", "concise"],
    ));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[lines.len() - 2],
        "To work through the first code: ascribe check docs/guides --code ASC037 --format concise",
        "{text}"
    );
    // The command lists that code's problems, and only those.
    let listed = stdout(&ascribe(
        dir.path(),
        &[
            "check",
            "docs/guides",
            "--code",
            "ASC037",
            "--format",
            "concise",
        ],
    ));
    assert_eq!(listed.lines().filter(|l| l.contains("[ASC037]")).count(), 2);
    assert_eq!(listed.lines().count(), 3, "{listed}");
    // Nothing to work through, nothing named.
    let clean = project(&[("index.md", "---\ntitle: Home\n---\n\nHello.\n")]);
    let text = stdout(&ascribe(clean.path(), &["check", "--summary"]));
    assert!(!text.contains("To work through"), "{text}");
}

#[test]
fn summary_lists_at_most_twenty_files() {
    let page = "---\ntitle: A\n---\n\nUse {nope}.\n";
    let names: Vec<String> = (0..25).map(|i| format!("p{i:02}.md")).collect();
    let pages: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), page)).collect();
    let dir = project(&pages);
    let text = stdout(&ascribe(dir.path(), &["check", "docs", "--summary"]));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[3], "   1  docs/p00.md (0 errors, 1 warning)",
        "{text}"
    );
    assert_eq!(
        lines[22], "   1  docs/p19.md (0 errors, 1 warning)",
        "{text}"
    );
    assert_eq!(
        lines[23],
        "  and 5 more files: ascribe check docs --summary --format json"
    );
    // The JSON lists them all.
    let report = json_of(&ascribe(
        dir.path(),
        &["check", "docs", "--summary", "--format", "json"],
    ));
    assert_eq!(
        report["summary"]["by_file"].as_array().map(Vec::len),
        Some(25)
    );
}

#[test]
fn every_fix_says_whether_it_is_safe() {
    let dir = project(&[
        (
            "index.md",
            "---
title: Home
---

[Keys](/keys/)

@notte: Hi.
",
        ),
        (
            "keys.md",
            "---
title: Keys
---
",
        ),
    ]);
    let report = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    let fixes: Vec<(String, String)> = diagnostics_of(&report)
        .iter()
        .flat_map(|d| {
            let slug = d["slug"].as_str().expect("a slug").to_owned();
            d["fixes"]
                .as_array()
                .expect("a list")
                .iter()
                .map(move |f| {
                    (
                        slug.clone(),
                        f["applicability"].as_str().expect("a label").to_owned(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        fixes,
        [
            ("link-route".to_owned(), "safe".to_owned()),
            ("directive-unknown".to_owned(), "unsafe".to_owned()),
        ]
    );
}

const ROUTE_LINKS: &str =
    "---\ntitle: Home\n---\n\n[Keys](/keys/) and [again](/keys/)\n\n@notte: Hi.\n";
const KEYS: &str = "---\ntitle: Keys\n---\n";

#[test]
fn fix_applies_the_safe_fixes_and_reports_whats_left() {
    let dir = project(&[("index.md", ROUTE_LINKS), ("keys.md", KEYS)]);
    let out = ascribe(
        dir.path(),
        &["check", "--fix", "--force", "--deny-warnings"],
    );
    let text = stdout(&out);
    assert!(
        text.starts_with("fixed 2 problems in docs/index.md\n"),
        "{text}"
    );
    assert!(
        text.ends_with("0 errors, 1 warning, 0 advice\n"),
        "what's left is the unsafe fix's problem: {text}"
    );
    assert_eq!(code(&out), 1, "the exit code is the check after the fixes");
    assert_eq!(
        fs::read_to_string(dir.path().join("docs/index.md")).expect("the page"),
        "---\ntitle: Home\n---\n\n[Keys](/keys.md) and [again](/keys.md)\n\n@notte: Hi.\n",
        "the unsafe fix isn't applied"
    );

    let again = ascribe(
        dir.path(),
        &["check", "--fix", "--force", "--format", "concise"],
    );
    assert!(
        !stdout(&again).contains("fixed"),
        "nothing is left to fix: {}",
        stdout(&again)
    );
}

#[test]
fn fix_leaves_a_term_off_its_glossary_page_and_its_fix_lists_the_page() {
    let reference = "---\ntitle: Reference\n---\n\n## Zone\n@term\n\nA part of a region.\n";
    let dir = project(&[
        (
            "index.md",
            "---\ntitle: Home\n---\n\nSee the [reference](reference.md).\n",
        ),
        ("reference.md", reference),
    ]);
    let model = dir.path().join("ascribe.toml");
    let with_comment = format!("# The content model.\n{MODEL}");
    fs::write(&model, &with_comment).expect("write the model");

    // Listing a page links its terms everywhere, so `--fix` doesn't.
    let out = ascribe(dir.path(), &["check", "--fix", "--force"]);
    assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
    assert!(!stdout(&out).contains("fixed"), "{}", stdout(&out));
    assert_eq!(fs::read_to_string(&model).expect("the model"), with_comment);

    // The fix the editor applies lists the page, and the error goes.
    let report = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    let found = diagnostics_of(&report);
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0]["slug"], "term-off-glossary-page");
    let fix = &found[0]["fixes"][0];
    assert_eq!(fix["applicability"], "unsafe");
    assert_eq!(fix["file"], "ascribe.toml");
    let edit = &fix["edits"][0];
    let at = |end: &str| {
        usize::try_from(edit["range"][end]["offset"].as_u64().expect("an offset"))
            .expect("an offset that fits")
    };
    let mut fixed = with_comment.clone();
    fixed.replace_range(
        at("start")..at("end"),
        edit["new_text"].as_str().expect("text"),
    );
    assert!(
        fixed.starts_with(&with_comment),
        "the rest is kept: {fixed}"
    );
    assert!(
        fixed.ends_with("\n[glossary]\npages = [\"reference.md\"]\n"),
        "{fixed}"
    );
    fs::write(&model, &fixed).expect("write the model");
    let out = ascribe(dir.path(), &["check"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
}

#[test]
fn fix_lists_what_it_applied_in_the_json() {
    let dir = project(&[("index.md", ROUTE_LINKS), ("keys.md", KEYS)]);
    let report = json_of(&ascribe(
        dir.path(),
        &["check", "--fix", "--force", "--format", "json"],
    ));
    let fixed = report["fixed"].as_array().expect("a list");
    assert_eq!(fixed.len(), 2);
    assert_eq!(fixed[0]["code"], "ASC041");
    assert_eq!(fixed[0]["slug"], "link-route");
    assert_eq!(fixed[0]["file"], "docs/index.md");
    assert_eq!(
        places(&report),
        [place("docs/index.md", "directive-unknown")]
    );

    let report = json_of(&ascribe(dir.path(), &["check", "--format", "json"]));
    assert!(report.get("fixed").is_none(), "left out without --fix");
}

#[test]
fn fix_with_paths_fixes_only_what_counts_for_them() {
    let dir = project(&[
        ("index.md", ROUTE_LINKS),
        ("other.md", ROUTE_LINKS),
        ("keys.md", KEYS),
    ]);
    let out = ascribe(dir.path(), &["check", "docs/other.md", "--fix", "--force"]);
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(stdout(&out).starts_with("fixed 2 problems in docs/other.md\n"));
    let page = |name: &str| fs::read_to_string(dir.path().join("docs").join(name)).expect("a page");
    assert!(page("other.md").contains("[Keys](/keys.md)"));
    assert_eq!(page("index.md"), ROUTE_LINKS);
}

#[test]
fn fix_removes_an_unused_acknowledgement_from_the_content_model_it_was_given() {
    let dir = project(&[("index.md", CLEAN)]);
    let model = format!(
        "{}\n[[intended]]\ncheck = \"phrase-unused\"\nphrase = \"product\"\nreason = \"Kept.\"\n",
        MODEL.replace("phrase-unused = \"off\"\n", "")
    );
    fs::remove_file(dir.path().join("ascribe.toml")).expect("remove the model");
    let config = dir.path().join("site.toml");
    write(&config, &model);
    let out = ascribe(
        dir.path(),
        &["check", "--config", "site.toml", "--fix", "--force"],
    );
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stdout(&out).starts_with("fixed 1 problem in ascribe.toml\n"),
        "{}",
        stdout(&out)
    );
    let fixed = fs::read_to_string(&config).expect("the model");
    assert!(!fixed.contains("[[intended]]"), "{fixed}");
    assert!(!dir.path().join("ascribe.toml").exists());
}

/// A project that declares two types, with a typed page and three that name
/// none: one with frontmatter, one without, both in `old/`, and one beside
/// the typed page.
fn untyped_project() -> TempDir {
    let dir = project(&[
        (
            "index.md",
            "---\ntype: guide\ntitle: Home\n---\n\nSee [old](old/a.md), [b](old/b.md), and [c](c.md).\n",
        ),
        ("old/a.md", "---\ntitle: A\n---\n\nOld text.\n"),
        ("old/b.md", "# B\n\nOld text.\n"),
        ("c.md", "---\ntitle: C\n---\n\nOld text.\n"),
    ]);
    let model = format!("{MODEL}\n[types.guide]\n\n[types.reference]\n");
    fs::write(dir.path().join("ascribe.toml"), model).expect("write the model");
    dir
}

fn page(dir: &TempDir, name: &str) -> String {
    fs::read_to_string(dir.path().join("docs").join(name)).expect("a page")
}

#[test]
fn fix_type_adds_the_type_to_every_page_that_names_none() {
    let dir = untyped_project();
    let before = ascribe(dir.path(), &["check", "--fix", "--force"]);
    assert_eq!(code(&before), 1, "--fix alone doesn't choose a type");
    assert!(!stdout(&before).contains("fixed"), "{}", stdout(&before));

    let out = ascribe(
        dir.path(),
        &["check", "--fix", "--type", "reference", "--force"],
    );
    assert!(
        stdout(&out).starts_with(
            "fixed 1 problem in docs/c.md\nfixed 1 problem in docs/old/a.md\nfixed 1 problem in docs/old/b.md\n"
        ),
        "{}",
        stdout(&out)
    );
    assert_eq!(
        page(&dir, "old/a.md"),
        "---\ntype: reference\ntitle: A\n---\n\nOld text.\n"
    );
    assert_eq!(
        page(&dir, "old/b.md"),
        "---\ntype: reference\n---\n\n# B\n\nOld text.\n"
    );
    assert!(
        page(&dir, "index.md").starts_with("---\ntype: guide\n"),
        "a page with a type keeps it"
    );
    // The type's fix gave `old/b.md` its frontmatter, so taking its heading
    // as the title is left for the next run.
    assert_eq!(code(&out), 1, "{}", stdout(&out));
    let again = ascribe(dir.path(), &["check", "--fix", "--force"]);
    assert_eq!(code(&again), 0, "{}{}", stdout(&again), stderr(&again));
    assert_eq!(
        page(&dir, "old/b.md"),
        "---\ntype: reference\ntitle: B\n---\n\nOld text.\n"
    );
}

#[test]
fn fix_type_writes_valid_frontmatter_in_the_pages_own_line_endings() {
    let dir = project(&[
        ("empty.md", "---\n---\n\nText.\n"),
        ("crlf.md", "---\r\ntitle: CRLF\r\n---\r\n\r\nText.\r\n"),
        ("bare-crlf.md", "Text.\r\n"),
        ("bom.md", "\u{feff}# Bom\n\nText.\n"),
    ]);
    let model = format!("{MODEL}\n[types.guide]\n\n[types.reference]\n");
    fs::write(dir.path().join("ascribe.toml"), model).expect("write the model");
    let out = ascribe(
        dir.path(),
        &[
            "check",
            "--code",
            "content-type-missing",
            "--fix",
            "--type",
            "guide",
            "--force",
        ],
    );
    assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    assert_eq!(
        page(&dir, "empty.md"),
        "---\ntype: guide\n---\n\nText.\n",
        "the type goes inside an empty block"
    );
    assert_eq!(
        page(&dir, "crlf.md"),
        "---\r\ntype: guide\r\ntitle: CRLF\r\n---\r\n\r\nText.\r\n"
    );
    assert_eq!(
        page(&dir, "bare-crlf.md"),
        "---\r\ntype: guide\r\n---\r\n\r\nText.\r\n"
    );
    assert_eq!(
        page(&dir, "bom.md"),
        "\u{feff}---\ntype: guide\n---\n\n# Bom\n\nText.\n",
        "the frontmatter goes after the byte-order mark"
    );
    // The heading is still the page's first block, so its fix is offered.
    let again = ascribe(dir.path(), &["check", "--fix", "--force"]);
    assert!(
        page(&dir, "bom.md").contains("title: Bom"),
        "{}",
        stdout(&again)
    );
}

#[test]
fn fix_type_with_paths_types_only_the_pages_under_them() {
    let dir = untyped_project();
    let out = ascribe(
        dir.path(),
        &[
            "check",
            "docs/old",
            "--fix",
            "--type",
            "reference",
            "--force",
        ],
    );
    assert!(
        stdout(&out).starts_with("fixed 1 problem in docs/old/a.md\n"),
        "{}",
        stdout(&out)
    );
    assert!(page(&dir, "old/a.md").contains("type: reference"));
    assert!(page(&dir, "old/b.md").contains("type: reference"));
    assert!(!page(&dir, "c.md").contains("type:"), "outside the path");
}

#[test]
fn fix_type_with_dry_run_lists_the_pages_and_changes_none() {
    let dir = untyped_project();
    let report = json_of(&ascribe(
        dir.path(),
        &[
            "check",
            "--fix",
            "--type",
            "guide",
            "--dry-run",
            "--format",
            "json",
        ],
    ));
    let fixed: Vec<(&str, &str)> = report["fixed"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|f| {
            (
                f["file"].as_str().expect("a file"),
                f["slug"].as_str().expect("a slug"),
            )
        })
        .collect();
    assert_eq!(
        fixed,
        [
            ("docs/c.md", "content-type-missing"),
            ("docs/old/a.md", "content-type-missing"),
            ("docs/old/b.md", "content-type-missing"),
        ]
    );
    assert!(!page(&dir, "c.md").contains("type:"), "nothing is written");
}

#[test]
fn fix_type_names_a_declared_type() {
    let dir = untyped_project();
    let out = ascribe(
        dir.path(),
        &["check", "--fix", "--type", "refrence", "--force"],
    );
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stderr(&out).contains(
            "`refrence` isn't a page type ascribe.toml declares; it declares `guide`, `reference`"
        ),
        "{}",
        stderr(&out)
    );
    assert!(!page(&dir, "c.md").contains("type:"));

    let untyped = project(&[("index.md", CLEAN)]);
    let out = ascribe(
        untyped.path(),
        &["check", "--fix", "--type", "guide", "--force"],
    );
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(
        stderr(&out).contains("declares no page types"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn type_needs_fix() {
    let dir = untyped_project();
    let out = ascribe(dir.path(), &["check", "--type", "reference"]);
    assert_eq!(code(&out), 2, "{}{}", stdout(&out), stderr(&out));
    assert!(stderr(&out).contains("--fix"), "{}", stderr(&out));
}

#[test]
fn fix_cannot_be_used_with_standard_input() {
    let dir = project(&[("index.md", CLEAN)]);
    let out = ascribe(
        dir.path(),
        &[
            "check",
            "--fix",
            "--force",
            "--stdin",
            "--path",
            "docs/index.md",
        ],
    );
    assert_eq!(code(&out), 2);
}

#[test]
fn prompt_format_writes_a_files_prompt_and_keeps_the_exit_code() {
    let dir = project(&[("index.md", WITH_ERROR), ("other.md", WITH_WARNING)]);
    let out = ascribe(
        dir.path(),
        &["check", "docs/index.md", "--format", "prompt"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.starts_with(
            "Fix the 1 error `ascribe check` reports in `docs/index.md`.\n\nWhere: docs/index.md\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("- 5: [ASC036] `gone.md` doesn't exist\n"),
        "{text}"
    );
    assert!(
        text.ends_with(
            "When you're done, run `ascribe check docs/index.md` and fix what it reports.\n"
        ),
        "{text}"
    );
}

#[test]
fn prompt_format_without_paths_writes_the_projects_prompt() {
    let dir = project(&[("index.md", WITH_ERROR), ("other.md", WITH_WARNING)]);
    let out = ascribe(dir.path(), &["check", "--format", "prompt"]);
    assert_eq!(code(&out), 1);
    let text = stdout(&out);
    assert!(
        text.starts_with(
            "Fix the 1 error and 1 warning `ascribe check` reports in this project.\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("- docs/index.md: 1 error\n- docs/other.md: 1 warning\n"),
        "{text}"
    );
}

/// A page whose memo says it's generated, with a warning whose fix would
/// edit it.
const GENERATED: &str = "---\ntitle: Keys\n---\n\n@memo: Generated from keys.toml by scripts/keys.ts; edit the keys, then run `node scripts/keys.ts` to rewrite it.\n[Keys](/keys/)\n";

/// What a prompt says of `docs/gen.md`, written from [`GENERATED`].
const GENERATED_SAID: &str = "`docs/gen.md` is generated, and the next run of what generates it rewrites it: don't edit it, but change what it's generated from and run the command again, as its memo says: Generated from keys.toml by scripts/keys.ts; edit the keys, then run `node scripts/keys.ts` to rewrite it.";

#[test]
fn prompt_format_says_a_generated_file_is_changed_where_it_is_generated_from() {
    let dir = project(&[("gen.md", GENERATED), ("keys.md", CLEAN)]);
    let out = ascribe(dir.path(), &["check", "--format", "prompt"]);
    assert_eq!(code(&out), 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(
        text.contains(&format!("- docs/gen.md: 1 warning. {GENERATED_SAID}\n")),
        "{text}"
    );

    let out = ascribe(dir.path(), &["check", "docs/gen.md", "--format", "prompt"]);
    let text = stdout(&out);
    assert!(
        text.contains(&format!("Where: docs/gen.md\n{GENERATED_SAID}\n")),
        "{text}"
    );
}

#[test]
fn a_problem_in_a_generated_file_names_its_memo_and_has_no_fix() {
    let dir = project(&[("gen.md", GENERATED), ("keys.md", CLEAN)]);
    let out = ascribe(dir.path(), &["check", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("valid JSON");
    let d = &report["diagnostics"][0];
    assert_eq!(d["file"], "docs/gen.md");
    assert!(d["fixes"].as_array().expect("an array").is_empty(), "{d}");
    let related = &d["related"][0];
    assert_eq!(related["file"], "docs/gen.md");
    assert_eq!(related["range"]["start"]["line"], 5);
    assert_eq!(
        related["message"],
        "This file is generated, and an edit to it is lost: Generated from keys.toml by scripts/keys.ts; edit the keys, then run `node scripts/keys.ts` to rewrite it."
    );

    // `--fix` leaves the file as its generator wrote it.
    ascribe(dir.path(), &["check", "--fix", "--force"]);
    assert_eq!(
        fs::read_to_string(dir.path().join("docs/gen.md")).expect("read the page"),
        GENERATED
    );
}

#[test]
fn prompt_format_writes_nothing_without_problems() {
    let dir = project(&[("index.md", CLEAN)]);
    let out = ascribe(dir.path(), &["check", "--format", "prompt"]);
    assert_eq!(code(&out), 0);
    assert_eq!(stdout(&out), "");
}

#[test]
fn prompt_format_on_standard_input_says_to_save_the_file() {
    use std::io::Write as _;
    use std::process::Stdio;
    let dir = project(&[("index.md", CLEAN)]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(dir.path())
        .args([
            "check",
            "--stdin",
            "--path",
            "docs/index.md",
            "--format",
            "prompt",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run ascribe");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(WITH_ERROR.as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("ascribe ends");
    assert_eq!(code(&out), 1);
    assert!(
        stdout(&out).contains(
            "Where: docs/index.md\nThe file has unsaved changes; save it before you start.\n"
        ),
        "{}",
        stdout(&out)
    );
}

#[test]
fn prompt_format_in_a_repository_names_the_projects_folder_and_agents_md() {
    let repo = tempfile::tempdir().expect("a temporary directory");
    fs::create_dir(repo.path().join(".git")).expect("a .git folder");
    write(&repo.path().join("AGENTS.md"), "# Rules\n");
    write(&repo.path().join("site/ascribe.toml"), MODEL);
    write(&repo.path().join("site/docs/index.md"), WITH_ERROR);
    let out = ascribe(
        repo.path(),
        &["check", "site/docs/index.md", "--format", "prompt"],
    );
    let text = stdout(&out);
    assert!(
        text.contains(
            "Where: site/docs/index.md\nPaths and commands here are from the repository's root.\nProject: site/\n"
        ),
        "{text}"
    );
    assert!(
        text.ends_with(
            "Follow the project's rules in `AGENTS.md`.\nWhen you're done, run `ascribe check site/docs/index.md` and fix what it reports.\n"
        ),
        "{text}"
    );
}
