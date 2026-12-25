//! `ascribe.addresses` and the commands around it, by running the binary in
//! a temporary repository holding `examples/astro-site` with
//! `[consumer] host = "netlify"`: recording a move, the check against a
//! base, the bases it can't read, and what the build writes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// The example, as its repository has it.
fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/astro-site")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create a directory");
    for entry in fs::read_dir(from).expect("read a directory") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy a file");
        }
    }
}

/// A repository whose root is the example's project, with Netlify as its
/// host, committed on `main`.
fn repo() -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    write_project(dir.path());
    commit(dir.path(), "first");
    dir
}

/// The example's model, with Netlify as its host, its content, and its
/// API's spec.
fn write_project(root: &Path) {
    let model = fs::read_to_string(example().join("ascribe.toml")).expect("the model");
    fs::write(
        root.join("ascribe.toml"),
        model.replace("agents = true\n", "agents = true\nhost = \"netlify\"\n"),
    )
    .expect("write the model");
    copy(&example().join("content"), &root.join("content"));
    copy(&example().join("api"), &root.join("api"));
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "protocol.file.allow=always",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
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

/// Both streams, for a failed assertion.
fn both(output: &Output) -> String {
    format!("{}{}", stdout(output), stderr(output))
}

/// The project with `ascribe.addresses`, committed on `main`, and a branch
/// `restructure` where the setup guide is renamed and that's committed.
fn renamed() -> TempDir {
    let dir = repo();
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert_eq!(
        stdout(&out),
        "Wrote ascribe.addresses. Moves are recorded from now on.\n"
    );
    commit(dir.path(), "Keep the addresses we publish");
    git(dir.path(), &["switch", "-q", "-c", "restructure"]);
    let out = ascribe(
        dir.path(),
        &[
            "rename",
            "content/Guides/My Setup.md",
            "content/Guides/Setup.md",
        ],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert!(
        stdout(&out).contains("recorded the move in ascribe.addresses\n"),
        "{}",
        both(&out)
    );
    commit(dir.path(), "Rename the setup guide");
    dir
}

fn site_file(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(".ascribe/build/site/site").join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const PAIRS: &str = "/docs/guides/my-setup /docs/guides/setup 301\n\
    /docs/guides/my-setup.md /docs/guides/setup.md 301\n";

/// The project's permalinks' rules, after the pairs and the retired
/// addresses: each dimension as a query parameter serves the forwarding
/// page, and the address otherwise leads to its section with a 301.
const PERMALINKS: &str = "/docs/go/options pm=:pm /docs/go/options 200!\n\
    /docs/go/options deployment=:deployment /docs/go/options 200!\n\
    /docs/go/options /docs/reference/options 301!\n\
    /docs/go/weave-config pm=:pm /docs/go/weave-config 200!\n\
    /docs/go/weave-config deployment=:deployment /docs/go/weave-config 200!\n\
    /docs/go/weave-config /docs/guides/setup#weave-config 301!\n";

#[test]
fn a_recorded_move_passes_and_a_deleted_page_is_reported() {
    let dir = renamed();
    let addresses = fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file");
    assert!(
        addresses.contains("[moved]\n\"Guides/My Setup.md\" = \"Guides/Setup.md\"\n"),
        "{addresses}"
    );
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert!(!both(&out).contains("address-lost"), "{}", both(&out));

    git(
        dir.path(),
        &["rm", "-q", "content/Guides/Teams/Share a loom.md"],
    );
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_ne!(code(&out), 0, "{}", both(&out));
    assert!(
        both(&out).contains(
            "Guides/Teams/Share a loom.md was published at /docs/guides/teams/share-a-loom and \
             /docs/guides/teams/share-a-loom.md, and nothing publishes them now"
        ),
        "{}",
        both(&out)
    );
    // Retiring it is a decision, and the check passes.
    let out = ascribe(
        dir.path(),
        &[
            "addresses",
            "retire",
            "Guides/Teams/Share a loom.md",
            "--reason",
            "Sharing is in the setup guide now.",
        ],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));

    let out = ascribe(dir.path(), &["build"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    // Then the retired page's addresses, each serving its page with a 404.
    assert_eq!(
        site_file(dir.path(), "_ascribe/host/_redirects"),
        format!(
            "{PAIRS}/docs/guides/teams/share-a-loom /docs/_ascribe/gone/guides/teams/share-a-loom 404\n\
             /docs/guides/teams/share-a-loom.md /docs/_ascribe/gone/guides/teams/share-a-loom 404\n\
             {PERMALINKS}"
        )
    );
    let redirects = site_file(dir.path(), "_ascribe/redirects.json");
    assert!(
        redirects.contains("\"from\": \"/docs/guides/my-setup\""),
        "{redirects}"
    );
    assert!(
        redirects.contains("\"path\": \"/docs/guides/teams/share-a-loom\""),
        "{redirects}"
    );
}

/// The seam: once the move is merged and the base has moved past it, the
/// base has the new page, the check has nothing to report, and the build
/// still writes the redirect, from the file alone.
#[test]
fn a_merged_move_keeps_its_redirect_once_the_base_moves_past_it() {
    let dir = renamed();
    git(dir.path(), &["switch", "-q", "main"]);
    git(dir.path(), &["merge", "-q", "--ff-only", "restructure"]);
    fs::write(dir.path().join("README.md"), "Later work.\n").expect("write a file");
    commit(dir.path(), "Later");
    git(dir.path(), &["switch", "-q", "-c", "later"]);
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    let out = ascribe(dir.path(), &["build"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert_eq!(
        site_file(dir.path(), "_ascribe/host/_redirects"),
        format!("{PAIRS}{PERMALINKS}")
    );
}

#[test]
fn a_shallow_clone_with_no_merge_base_says_the_addresses_werent_compared() {
    let dir = renamed();
    let clone = tempfile::tempdir().expect("a temporary directory");
    let url = format!("file://{}", dir.path().display());
    git(
        clone.path(),
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--no-single-branch",
            "--branch",
            "restructure",
            &url,
            "work",
        ],
    );
    let work = clone.path().join("work");
    let out = ascribe(&work, &["check", "--base", "origin/main"]);
    assert!(
        both(&out).contains("the addresses weren't compared with the base:"),
        "{}",
        both(&out)
    );
    let out = ascribe(
        &work,
        &["check", "--base", "origin/main", "--deny-warnings"],
    );
    assert_ne!(code(&out), 0, "{}", both(&out));
}

#[test]
fn an_exact_base_thats_not_there_says_the_addresses_werent_compared() {
    let dir = renamed();
    let out = ascribe(
        dir.path(),
        &[
            "check",
            "--base",
            "0123456789abcdef0123456789abcdef01234567",
            "--base-exact",
        ],
    );
    assert!(
        both(&out).contains("the addresses weren't compared with the base:"),
        "{}",
        both(&out)
    );
}

#[test]
fn a_base_with_no_project_published_nothing_to_keep() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    fs::write(dir.path().join("README.md"), "Before the docs.\n").expect("write a file");
    commit(dir.path(), "first");
    git(dir.path(), &["switch", "-q", "-c", "docs"]);
    write_project(dir.path());
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    commit(dir.path(), "Add the docs");
    // It says nothing was compared, and isn't a warning.
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    // The base is named by the revision asked for, and the commit compared.
    let text = both(&out);
    assert!(
        text.contains("the addresses weren't compared with the base: `main` (")
            && text.contains(") has no Ascribe project here, so it published nothing to keep"),
        "{text}"
    );
}

/// `ascribe report` counts what `ascribe check` reports, the addresses
/// compared with the base included: here, by default, with `main`, which
/// has no project yet.
#[test]
fn the_report_counts_the_addresses_compared_with_the_base_as_the_check_does() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    fs::write(dir.path().join("README.md"), "Before the docs.\n").expect("write a file");
    commit(dir.path(), "first");
    git(dir.path(), &["switch", "-q", "-c", "docs"]);
    write_project(dir.path());
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));

    let check = ascribe(dir.path(), &["check", "--format", "json"]);
    let check: serde_json::Value = serde_json::from_slice(&check.stdout).expect("the check's JSON");
    let diagnostics = check["diagnostics"].as_array().expect("diagnostics");
    let count = |severity: &str| {
        diagnostics
            .iter()
            .filter(|d| d["severity"] == severity)
            .count()
    };
    assert!(
        diagnostics
            .iter()
            .any(|d| d["slug"] == "addresses-base-unreadable"),
        "{check:#}"
    );

    let report = ascribe(dir.path(), &["report", "problems", "--format", "json"]);
    assert_eq!(code(&report), 0, "{}", both(&report));
    let report: serde_json::Value =
        serde_json::from_slice(&report.stdout).expect("the report's JSON");
    let summary = &report["problems"]["summary"];
    assert_eq!(
        (
            summary["errors"].as_u64(),
            summary["warnings"].as_u64(),
            summary["advice"].as_u64()
        ),
        (
            Some(count("error") as u64),
            Some(count("warning") as u64),
            Some(count("advice") as u64)
        ),
        "{report:#}"
    );
    let checks = report["problems"]["by_check"]["items"]
        .as_array()
        .expect("by check");
    assert!(
        checks
            .iter()
            .any(|c| c["slug"] == "addresses-base-unreadable"),
        "{report:#}"
    );
}

/// The project with `ascribe.addresses` on `main`, and a branch where a
/// page is moved with `git mv` and another deleted, as phase 2's goal has
/// it.
fn reorganized() -> TempDir {
    let dir = repo();
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    commit(dir.path(), "Keep the addresses we publish");
    git(dir.path(), &["switch", "-q", "-c", "reorganize"]);
    fs::create_dir_all(dir.path().join("content/Start")).expect("a folder");
    git(
        dir.path(),
        &[
            "mv",
            "content/Guides/My Setup.md",
            "content/Start/My Setup.md",
        ],
    );
    git(dir.path(), &["rm", "-q", "content/Reference/Options.md"]);
    dir
}

#[test]
fn a_move_git_sees_is_recorded_from_git_and_a_deleted_page_is_offered_its_fixes() {
    let dir = reorganized();
    let out = ascribe(dir.path(), &["check", "--base", "main", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("the report");
    let lost: Vec<&serde_json::Value> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|d| d["slug"] == "address-lost")
        .collect();
    assert_eq!(lost.len(), 2, "{}", both(&out));
    let titles = |d: &serde_json::Value| -> Vec<String> {
        d["fixes"]
            .as_array()
            .expect("fixes")
            .iter()
            .map(|f| f["title"].as_str().expect("a title").to_owned())
            .collect()
    };
    // The moved page: git's renames, which are safe.
    assert_eq!(
        titles(lost[0])[0],
        "git sees it renamed to Start/My Setup.md: record git's renames, as `ascribe addresses move --from-git` does"
    );
    assert_eq!(lost[0]["fixes"][0]["applicability"], "safe");
    // The deleted page: forwarded to the page most like it, or retired.
    let deleted = titles(lost[1]);
    assert!(
        deleted[0].starts_with("Forward it to the page most like it, "),
        "{deleted:?}"
    );
    assert!(
        deleted
            .last()
            .expect("a fix")
            .starts_with("Retire it, and write why"),
        "{deleted:?}"
    );

    let out = ascribe(
        dir.path(),
        &["addresses", "move", "--from-git", "--base", "main"],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert_eq!(
        stdout(&out),
        "Recorded 1 move git sees: Guides/My Setup.md → Start/My Setup.md.\n"
    );
    let out = ascribe(dir.path(), &["check", "--base", "main"]);
    let text = both(&out);
    assert!(!text.contains("Guides/My Setup.md was published"), "{text}");
    assert!(
        text.contains("Reference/Options.md was published"),
        "{text}"
    );
    // Recorded once: again, there's nothing to record.
    let out = ascribe(
        dir.path(),
        &["addresses", "move", "--from-git", "--base", "main"],
    );
    assert!(
        stdout(&out)
            .starts_with("git sees no move of a page whose addresses are lost, against `main`"),
        "{}",
        both(&out)
    );
}

/// A page renamed and edited a little is a rename git sees; a copy isn't a
/// move, since the page it was copied from is still there.
#[test]
fn from_git_records_a_rename_with_an_edit_and_not_a_copy() {
    let dir = reorganized();
    let moved = dir.path().join("content/Start/My Setup.md");
    let text = fs::read_to_string(&moved).expect("the moved page");
    fs::write(&moved, format!("{text}\nOne more line.\n")).expect("edit the page");
    fs::copy(
        dir.path().join("content/index.md"),
        dir.path().join("content/Start/index.md"),
    )
    .expect("copy a page");
    git(dir.path(), &["add", "-A"]);
    let out = ascribe(
        dir.path(),
        &[
            "addresses",
            "move",
            "--from-git",
            "--base",
            "main",
            "--format",
            "json",
        ],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("the report");
    assert_eq!(
        report["moves"],
        serde_json::json!([{ "key": "Guides/My Setup.md", "value": "Start/My Setup.md" }]),
        "{report}"
    );
    assert_eq!(report["written"], true, "{report}");
}

#[test]
fn check_fix_records_git_s_renames() {
    let dir = reorganized();
    let out = ascribe(dir.path(), &["check", "--base", "main", "--fix"]);
    let text = both(&out);
    assert!(!text.contains("Guides/My Setup.md was published"), "{text}");
    let addresses = fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file");
    assert!(
        addresses.contains("\"Guides/My Setup.md\" = \"Start/My Setup.md\""),
        "{addresses}"
    );
}

#[test]
fn deleting_the_file_the_base_has_is_an_error() {
    let dir = renamed();
    fs::remove_file(dir.path().join("ascribe.addresses")).expect("remove it");
    commit(dir.path(), "Stop keeping the addresses");
    let out = ascribe(dir.path(), &["check", "--base", "main"]);
    assert_ne!(code(&out), 0, "{}", both(&out));
    assert!(
        both(&out).contains("ascribe.addresses was deleted, and the base has it, with 0 entries"),
        "{}",
        both(&out)
    );
    // Compared with its own head, the deletion is the decision.
    let out = ascribe(dir.path(), &["check", "--base", "HEAD"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
}

/// The project with the example's `ascribe.addresses`, which moves and
/// retires permalinks, committed on `main`, and a branch `handbook` where
/// `base-path` is `/handbook/` and that's committed.
fn rebased() -> TempDir {
    let dir = repo();
    fs::copy(
        example().join("ascribe.addresses"),
        dir.path().join("ascribe.addresses"),
    )
    .expect("copy the addresses");
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    commit(dir.path(), "Keep the addresses we publish");
    git(dir.path(), &["switch", "-q", "-c", "handbook"]);
    let model = fs::read_to_string(dir.path().join("ascribe.toml")).expect("the model");
    fs::write(
        dir.path().join("ascribe.toml"),
        model.replace("base-path = \"/docs/\"", "base-path = \"/handbook/\""),
    )
    .expect("write the model");
    commit(dir.path(), "Publish the docs as the handbook");
    dir
}

/// Phase 3's goal: the base path changed is one warning, its fix records
/// it, and the build forwards every address under the old base path, each
/// page, Markdown version, permalink, and `llms.txt`; and still does once
/// the base has moved past the change.
#[test]
fn a_base_path_changed_is_recorded_and_every_address_under_it_forwarded() {
    let dir = rebased();
    let out = ascribe(dir.path(), &["check", "--base", "main"]);
    let text = both(&out);
    assert!(
        text.contains(
            "Warning: base-path changed from \"/docs/\" to \"/handbook/\", so 14 addresses moved, 5 of them permalinks"
        ) && text.contains("Help: Record the settings change: `ascribe check --fix`"),
        "{text}"
    );
    assert_eq!(text.matches("address-lost").count(), 1, "{text}");

    let out = ascribe(dir.path(), &["check", "--fix"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    let addresses = fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file");
    assert!(
        addresses.contains("[former]\nbase-path = [\"/docs/\"]\n"),
        "{addresses}"
    );
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    commit(dir.path(), "Record the base path");

    let forwarded = |dir: &Path| {
        let out = ascribe(dir, &["build"]);
        assert_eq!(code(&out), 0, "{}", both(&out));
        let host = site_file(dir, "_ascribe/host/_redirects");
        for line in [
            "/docs /handbook 301\n",
            "/docs/guides/my-setup /handbook/guides/my-setup 301\n",
            "/docs/guides/my-setup.md /handbook/guides/my-setup.md 301\n",
            "/docs/go/options /handbook/go/options 301\n",
            "/docs/go/legacy-sync /handbook/go/legacy-sync 301\n",
            "/docs/llms.txt /handbook/llms.txt 301\n",
        ] {
            assert!(host.contains(line), "{line} in {host}");
        }
        host
    };
    let before = forwarded(dir.path());

    // Merged, with the base moved past it: nothing to report, and the same
    // redirects, from the file alone.
    git(dir.path(), &["switch", "-q", "main"]);
    git(dir.path(), &["merge", "-q", "--ff-only", "handbook"]);
    fs::write(dir.path().join("README.md"), "Later work.\n").expect("write a file");
    commit(dir.path(), "Later");
    git(dir.path(), &["switch", "-q", "-c", "later"]);
    let out = ascribe(dir.path(), &["check", "--base", "main", "--deny-warnings"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert_eq!(forwarded(dir.path()), before);
}

#[test]
fn moving_permalinks_out_of_ascribe_toml_loses_no_address_of_the_base() {
    let dir = repo();
    let model = fs::read_to_string(dir.path().join("ascribe.toml")).expect("the model");
    fs::write(
        dir.path().join("ascribe.toml"),
        format!(
            "{model}\n[permalinks.retired]\nlegacy-sync = {{ reason = \"Removed in 3.0\" }}\n\n[permalinks.aliases]\nconfig = \"weave-config\"\n"
        ),
    )
    .expect("write the model");
    commit(dir.path(), "Retire a permalink in ascribe.toml");
    git(dir.path(), &["switch", "-q", "-c", "moved"]);
    let out = ascribe(dir.path(), &["addresses", "init"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    commit(dir.path(), "Move the permalinks to ascribe.addresses");
    // The base's `[permalinks]` is read as if it were moved too: nothing
    // it published is lost, and the base reads.
    let out = ascribe(dir.path(), &["check", "--base", "main"]);
    let text = both(&out);
    assert!(!text.contains("address-lost"), "{text}");
    assert!(!text.contains("addresses-base-unreadable"), "{text}");
    assert!(!text.contains("weren't compared"), "{text}");
}

#[test]
fn a_name_moved_to_an_alias_keeps_the_alias_and_an_unknown_name_is_refused() {
    let dir = repo();
    fs::copy(
        example().join("ascribe.addresses"),
        dir.path().join("ascribe.addresses"),
    )
    .expect("copy the file");
    // `go:config` is an alias of `go:weave-config`: moving another name to
    // it keeps it.
    let out = ascribe(
        dir.path(),
        &["addresses", "move", "go:another", "go:config", "--force"],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    let file = fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file");
    assert!(file.contains("\"go:another\" = \"go:config\"\n"), "{file}");
    assert!(
        file.contains("\"go:config\" = \"go:weave-config\"\n"),
        "{file}"
    );

    // A name the project neither declares nor records is refused, and the
    // file stays as it was.
    let before = fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file");
    let out = ascribe(dir.path(), &["addresses", "move", "go:x", "go:typo"]);
    assert_eq!(code(&out), 2, "{}", both(&out));
    assert_eq!(
        stderr(&out),
        "error: `go:typo` isn't a permalink of the project: no page declares it, and ascribe.addresses doesn't record it\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("ascribe.addresses")).expect("the file"),
        before
    );
}

#[test]
fn with_config_a_page_s_path_is_read_from_the_current_folder() {
    // The project is `site/`, run from the folder above it: a path from
    // here names the page, not a path of that name in the content root.
    let dir = tempfile::tempdir().expect("a temporary directory");
    let site = dir.path().join("site");
    fs::create_dir(&site).expect("create the project's folder");
    write_project(&site);
    let out = ascribe(dir.path(), &["addresses", "init", "--config", "site"]);
    assert_eq!(code(&out), 0, "{}", both(&out));
    let content = site.join("content");
    fs::rename(
        content.join("Guides/My Setup.md"),
        content.join("Guides/Setup.md"),
    )
    .expect("move the page");
    fs::remove_file(content.join("Reference/Options.md")).expect("remove the page");

    let out = ascribe(
        dir.path(),
        &[
            "addresses",
            "move",
            "--force",
            "--config",
            "site",
            "site/content/Guides/My Setup.md",
            "site/content/Guides/Setup.md",
        ],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    let out = ascribe(
        dir.path(),
        &[
            "addresses",
            "retire",
            "--force",
            "--config",
            "site",
            "site/content/Reference/Options.md",
            "--reason",
            "Merged into the guide",
        ],
    );
    assert_eq!(code(&out), 0, "{}", both(&out));
    assert_eq!(
        stdout(&out),
        "Recorded in ascribe.addresses: Reference/Options.md was retired.\n"
    );

    let file = fs::read_to_string(site.join("ascribe.addresses")).expect("the file");
    assert!(
        file.contains("\"Guides/My Setup.md\" = \"Guides/Setup.md\"\n"),
        "{file}"
    );
    assert!(
        file.contains("\"Reference/Options.md\" = \"Merged into the guide\"\n"),
        "{file}"
    );
    assert!(!file.contains("site/content"), "{file}");
}
