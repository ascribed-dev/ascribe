//! `ascribe export`, by running the binary in temporary projects: the
//! build written into the folder `--to` names, with no statement and its
//! pages' titles ending with the documentation's name; the current line of
//! a versioned build; nothing written when the checks find an error; and a
//! folder `ascribe versions export` wrote refused, as that command refuses
//! one this wrote. What a page renders to is the archive's renderer, which
//! `crates/ascribe-emit/tests/` holds.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

/// One build, with no versions.
const MODEL: &str = r#"spec = "0.1"

[project]
content-root = "docs"

[builds.handbook]
"#;

/// Two lines of `prod` live, and a build versioned by it.
const VERSIONED: &str = r#"spec = "0.1"

[project]
content-root = "docs"

[dimensions.release]
values = ["prod"]

[releases.prod]
live = ["1.0", "1.1"]

[builds.site]
availability = "badge"
versions = "prod"
"#;

fn write(root: &Path, rel: &str, text: &str) {
    let path: PathBuf = rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    let path: PathBuf = rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s));
    fs::read_to_string(path).unwrap()
}

fn project(model: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "ascribe.toml", model);
    write(
        dir.path(),
        "docs/index.md",
        "---\ntitle: Team handbook\n---\n\nStart with [the setup](setup.md).\n",
    );
    write(
        dir.path(),
        "docs/setup.md",
        "---\ntitle: Setup\n---\n\nSet it up.\n",
    );
    dir
}

fn ascribe(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn code_of(out: &Output) -> i32 {
    out.status.code().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn export_writes_the_build_with_no_statement_and_the_docs_name_in_each_title() {
    let dir = project(MODEL);
    let out = ascribe(
        dir.path(),
        &["export", "--to", "dist/handbook", "--format", "json"],
    );
    assert_eq!(code_of(&out), 0, "{}", stderr(&out));
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["build"], "handbook");
    assert_eq!(json["name"], "Team handbook");
    assert_eq!(json["folder"], "dist/handbook");
    assert_eq!(json["contents"], "contents.html");
    assert_eq!(json["pages"], 2);
    let setup = read(dir.path(), "dist/handbook/setup.html");
    assert!(
        setup.contains("<title>Setup · Team handbook</title>"),
        "{setup}"
    );
    assert!(!setup.contains("archive-statement"), "{setup}");
    assert!(setup.contains("<meta name=\"robots\" content=\"noindex\">"));
    // The root page is the documentation's name, and isn't named twice.
    let index = read(dir.path(), "dist/handbook/index.html");
    assert!(index.contains("<title>Team handbook</title>"), "{index}");
    assert!(index.contains("href=\"./setup.html\""), "{index}");
    let manifest: Value =
        serde_json::from_str(&read(dir.path(), "dist/handbook/archive.manifest.json")).unwrap();
    assert_eq!(manifest["build"], "handbook");
    assert_eq!(manifest["emitter"], "export");
    // Again, into the same folder: its own export is replaced.
    let again = ascribe(dir.path(), &["export", "--to", "dist/handbook"]);
    assert_eq!(code_of(&again), 0, "{}", stderr(&again));
    assert!(
        stdout(&again)
            .contains("Wrote 2 pages to dist/handbook. Open dist/handbook/contents.html."),
        "{}",
        stdout(&again)
    );
}

#[test]
fn export_of_a_versioned_build_is_its_current_line() {
    let dir = project(VERSIONED);
    write(
        dir.path(),
        "docs/new.md",
        "---\ntitle: New\navailable: prod 1.1\n---\n\nNew in 1.1.\n",
    );
    let out = ascribe(dir.path(), &["export", "--to", "out", "--format", "json"]);
    assert_eq!(code_of(&out), 0, "{}", stderr(&out));
    let json: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["build"], "site");
    assert_eq!(json["pages"], 3);
    assert!(dir.path().join("out/new.html").exists());
    let manifest: Value =
        serde_json::from_str(&read(dir.path(), "out/archive.manifest.json")).unwrap();
    assert_eq!(manifest["build"], "site");
}

#[test]
fn export_and_versions_export_each_refuse_the_others_folder() {
    let dir = project(VERSIONED);
    let archived = ascribe(
        dir.path(),
        &["versions", "export", "prod 1.0", "--to", "archive"],
    );
    assert_eq!(code_of(&archived), 0, "{}", stderr(&archived));
    let before = read(dir.path(), "archive/archive.manifest.json");
    let out = ascribe(dir.path(), &["export", "--to", "archive"]);
    assert_eq!(code_of(&out), 2);
    assert!(
        stderr(&out).contains("holds what `ascribe versions export` wrote"),
        "{}",
        stderr(&out)
    );
    assert_eq!(read(dir.path(), "archive/archive.manifest.json"), before);

    let exported = ascribe(dir.path(), &["export", "--to", "export"]);
    assert_eq!(code_of(&exported), 0, "{}", stderr(&exported));
    let before = read(dir.path(), "export/archive.manifest.json");
    let out = ascribe(
        dir.path(),
        &["versions", "export", "prod 1.0", "--to", "export"],
    );
    assert_eq!(code_of(&out), 2);
    assert!(
        stderr(&out).contains("holds what `ascribe export` wrote"),
        "{}",
        stderr(&out)
    );
    assert_eq!(read(dir.path(), "export/archive.manifest.json"), before);
}

#[test]
fn export_refuses_a_folder_that_isnt_its_own() {
    let dir = project(MODEL);
    write(dir.path(), "out/keep.txt", "mine");
    let out = ascribe(dir.path(), &["export", "--to", "out"]);
    assert_eq!(code_of(&out), 2);
    assert!(stderr(&out).contains("isn't empty"), "{}", stderr(&out));
    assert_eq!(read(dir.path(), "out/keep.txt"), "mine");
}

#[test]
fn export_with_errors_writes_nothing_and_exits_1() {
    let dir = project(MODEL);
    write(
        dir.path(),
        "docs/setup.md",
        "---\ntitle: Setup\n---\n\nSee [a page](missing.md).\n",
    );
    let out = ascribe(dir.path(), &["export", "--to", "out"]);
    assert_eq!(code_of(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("so nothing was exported; `ascribe check --build handbook` lists it"),
        "{}",
        stderr(&out)
    );
    assert!(stdout(&out).contains("missing.md"), "{}", stdout(&out));
    assert!(!dir.path().join("out").exists());
}

#[test]
fn export_needs_build_when_there_are_two() {
    let model = format!("{MODEL}\n[builds.other]\n\n[editor]\nbuild = \"handbook\"\n");
    let dir = project(&model);
    let out = ascribe(dir.path(), &["export", "--to", "out"]);
    assert_eq!(code_of(&out), 2);
    assert!(!dir.path().join("out").exists());
    let out = ascribe(dir.path(), &["export", "--to", "out", "--build", "other"]);
    assert_eq!(code_of(&out), 0, "{}", stderr(&out));
    let unknown = ascribe(dir.path(), &["export", "--to", "out", "--build", "nope"]);
    assert_eq!(code_of(&unknown), 2);
}
