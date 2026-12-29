//! The command output the docs show, in `tests/output/`: each file is what
//! `ascribe` prints for a project made here, and the pages take it from the
//! file with `@snippet`. This test runs each command and fails when a file is
//! out of date; run it with `ASCRIBE_BLESS=1` to rewrite them.
//!
//! The repositories are committed at a fixed time by a fixed author, so their
//! commits are the same on every run. What still differs from one run to the
//! next is replaced: the version, with the `{version}` phrase the pages
//! substitute, and the temporary directory, with a home directory's path.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const BLESS: &str = "ASCRIBE_BLESS=1 cargo test -p ascribe-cli --test all output::";

/// Where the repository in a JSON report is said to be.
const ROOT: &str = "/home/me/lantern";

fn output_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/output")
}

/// Compares `text` with `tests/output/<name>`, or writes it there when
/// blessing. Trailing spaces are dropped, and the file ends with a newline.
fn expect(name: &str, text: &str) {
    let mut text: String = text
        .lines()
        .map(|l| format!("{}\n", l.trim_end()))
        .collect();
    if text.is_empty() {
        text.push('\n');
    }
    let path = output_dir().join(name);
    if std::env::var_os("ASCRIBE_BLESS").is_some() {
        fs::create_dir_all(output_dir()).unwrap();
        fs::write(&path, &text).unwrap();
        return;
    }
    let committed = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("tests/output/{name} is missing; run `{BLESS}`"))
        .replace("\r\n", "\n");
    assert!(
        committed == text,
        "tests/output/{name} isn't what ascribe prints; run `{BLESS}` and check the diff\n--- ascribe\n{text}"
    );
}

/// A JSON report with its version and repository root made the same on every
/// run.
fn json(output: &Output) -> String {
    let text = stdout(output);
    let value: serde_json::Value = serde_json::from_str(&text).expect("the report is JSON");
    // Every command writes the release alone, without the `+dev` and commit
    // a build from a checkout adds to `--version` (decision #1253).
    let written = value
        .pointer("/ascribe_version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    assert_eq!(written, env!("CARGO_PKG_VERSION"), "{text}");
    let version = format!("\"ascribe_version\": \"{written}\"");
    assert!(text.contains(&version), "{text}");
    let mut text = text.replace(&version, "\"ascribe_version\": \"{version}\"");
    if let Some(root) = value.pointer("/repository/root") {
        let written = format!("\"root\": {root}");
        assert!(text.contains(&written), "{text}");
        text = text.replace(&written, &format!("\"root\": \"{ROOT}\""));
    }
    text
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Mira Okafor",
            "-c",
            "user.email=mira@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .env("GIT_AUTHOR_DATE", "2026-10-01T12:00:00+00:00")
        .env("GIT_COMMITTER_DATE", "2026-10-01T12:00:00+00:00")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

fn write(root: &Path, rel: &str, text: &str) {
    let path: PathBuf = rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s));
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Runs `ascribe` and expects it to exit with `code`.
fn run(dir: &Path, args: &[&str], code: i32) -> Output {
    let out = ascribe(dir, args);
    assert_eq!(
        out.status.code(),
        Some(code),
        "ascribe {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

/// A repository with `main` checked out.
fn repository() -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    git(dir.path(), &["init", "-q"]);
    dir
}

/// Copies the files under `from` into `to`.
fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// `ascribe check` on `examples/quill`, with a link to a page's route on line
/// 7 of `keys.md`: the command reference's text, JSON, concise, and prompt
/// output.
/// `ascribe init` in an empty folder: what it says, and the `ascribe.toml`
/// it writes, which the command reference shows.
#[test]
fn init() {
    let dir = tempfile::tempdir().unwrap();
    let out = run(dir.path(), &["init"], 0);
    expect("init.txt", &stdout(&out));
    expect(
        "init-ascribe.toml",
        &fs::read_to_string(dir.path().join("ascribe.toml")).unwrap(),
    );
    let dir = tempfile::tempdir().unwrap();
    expect(
        "init.json",
        &json(&run(dir.path(), &["init", "--format", "json"], 0)),
    );
}

#[test]
fn check() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        dir.path(),
    );
    let keys = dir.path().join("docs").join("keys.md");
    let text = fs::read_to_string(&keys).unwrap().replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[9], "@id: create-key",
        "examples/quill/docs/keys.md changed"
    );
    lines[9] = "See [Install](/install-agent/).";
    fs::write(&keys, lines.join("\n") + "\n").unwrap();

    expect("check.txt", &stdout(&run(dir.path(), &["check"], 0)));
    expect(
        "check.json",
        &json(&run(dir.path(), &["check", "--format", "json"], 0)),
    );
    expect(
        "check-concise.txt",
        &stdout(&run(
            dir.path(),
            &["check", "docs/keys.md", "--format", "concise"],
            0,
        )),
    );
    expect(
        "check-prompt.txt",
        &stdout(&run(
            dir.path(),
            &["check", "docs/keys.md", "--format", "prompt"],
            0,
        )),
    );
    // Outside a repository, the paths are from the project's root.
    let github = stdout(&run(
        dir.path(),
        &["check", "docs/keys.md", "--format", "github"],
        0,
    ));
    assert!(
        github.starts_with("::warning file=docs/keys.md,line=10,"),
        "{github}"
    );
}

/// `ascribe check` and `ascribe fmt --check` with `--format github`, on
/// `examples/quill` in the `handbook/` folder of a repository: the paths are
/// from the repository's root, as GitHub reads them.
#[test]
fn github_annotations() {
    let repo = repository();
    let project = repo.path().join("handbook");
    fs::create_dir_all(&project).unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        &project,
    );
    let keys = project.join("docs").join("keys.md");
    let text = fs::read_to_string(&keys).unwrap().replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[9], "@id: create-key",
        "examples/quill/docs/keys.md changed"
    );
    lines[9] = "See [Install](/install-agent/).";
    fs::write(&keys, lines.join("\n") + "\n").unwrap();
    commit(repo.path(), "Add the handbook");

    expect(
        "check-github.txt",
        &stdout(&run(&project, &["check", "--format", "github"], 0)),
    );
    // From the repository's root, as a workflow runs it, the paths are the
    // same.
    let from_root = stdout(&run(
        repo.path(),
        &["check", "--config", "handbook", "--format", "github"],
        0,
    ));
    expect("check-github.txt", &from_root);

    write(
        &project,
        "docs/keys.md",
        &format!(
            "{}\n@note{{ type = tip }}:Rotate keys yearly.\n",
            lines.join("\n")
        ),
    );
    expect(
        "fmt-check-github.txt",
        &stdout(&run(&project, &["fmt", "--check", "--format", "github"], 1)),
    );
    // `--format github` is only for `--check`.
    let out = run(&project, &["fmt", "--format", "github"], 2);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--check"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The project `ascribe diff` is shown on: a product's docs in `docs/`, with a
/// build for its cloud edition that leaves out the self-managed pages.
const LANTERN: &str = r#"spec = "0.1"

[dimensions.deployment]
values = ["cloud", "self-managed"]
versionless = ["cloud"]

[builds.site]

[builds.cloud]
variants = { deployment = "cloud" }
availability = { filter = "cloud" }
"#;

const PREREQS: &str = "You need:\n\n- Lantern agent 2.2 or later\n- A Lantern Cloud account\n";

const GETTING_STARTED: &str = "---
title: Get started
---

Lantern sends your services' logs to one place.

## Before you start

Check what your servers have.

@include: _fragments/prereqs.md
";

const ROLLOUTS: &str = "---
title: Roll out the agent
available: self-managed
---

Roll the agent out to a few servers first, then to the rest.

## Pick the first servers

Pick servers that see little traffic.

Tag each one with `canary`.

## Install

Install the agent on the tagged servers.

Watch their logs for an hour.

## Roll back

Remove the agent from the tagged servers.

Restart each server.

## Finish

Install the agent everywhere else.
";

/// `ROLLOUTS`, with five blocks changed, three added, one removed, and one
/// moved.
const ROLLOUTS_NOW: &str = "---
title: Roll out the agent
available: self-managed
---

Roll the agent out to a few servers first, then to all the others.

## Pick the first servers

Pick servers that see little traffic and run the newest release.

Tag each one with `canary`.

## Install the agent

Install the agent on the tagged servers, one at a time.

Restart each server.

Watch their logs for a day.

Check the error rate in the dashboard.

## Roll back

Remove the agent from the tagged servers, and its configuration.

Send us the logs.

## Finish

Install the agent everywhere else.

Untag the servers.
";

const LIMITS: &str = "---
title: Limits
available: self-managed
---

Each agent sends at most 10,000 lines a second.
";

const SCHEDULES: &str = "---
title: Schedules
available: self-managed
---

Send logs on a schedule instead of as they're written.
";

/// The lantern repository: the docs on `main`, a `feature` branch checked
/// out, and a commit on `main` since it branched.
fn lantern() -> TempDir {
    let dir = repository();
    let root = dir.path();
    write(root, "README.md", "# Lantern\n");
    write(root, "docs/ascribe.toml", LANTERN);
    write(root, "docs/docs/_fragments/prereqs.md", PREREQS);
    write(root, "docs/docs/getting-started.md", GETTING_STARTED);
    write(root, "docs/docs/guides/rollouts.md", ROLLOUTS);
    write(root, "docs/docs/reference/limits.md", LIMITS);
    commit(root, "Write the docs");
    git(root, &["checkout", "-q", "-b", "feature"]);
    git(root, &["checkout", "-q", "main"]);
    write(root, "README.md", "# Lantern\n\nLogs, in one place.\n");
    commit(root, "Describe Lantern");
    git(root, &["checkout", "-q", "feature"]);
    dir
}

/// The agent's new version, in the fragment every page's prerequisites come
/// from.
fn new_agent(root: &Path) {
    write(
        root,
        "docs/docs/_fragments/prereqs.md",
        &PREREQS.replace("2.2", "2.4"),
    );
}

/// `ascribe diff`'s text output, for a change to every kind of thing.
#[test]
fn diff_text() {
    let dir = lantern();
    let root = dir.path();
    write(
        root,
        "docs/docs/_fragments/prereqs.md",
        &(PREREQS.replace("2.2", "2.4") + "- Port 4318 open\n"),
    );
    write(root, "docs/docs/guides/rollouts.md", ROLLOUTS_NOW);
    write(root, "docs/docs/guides/schedules.md", SCHEDULES);
    write(
        root,
        "docs/docs/reference/limits.md",
        &LIMITS.replace("title: Limits", "title: Rate limits"),
    );
    commit(root, "Document the new agent");
    let docs = root.join("docs");
    expect(
        "diff.txt",
        &stdout(&run(&docs, &["diff", "--base", "main"], 0)),
    );
}

/// `ascribe diff <PAGE>`: one page's changes, block by block.
#[test]
fn diff_page() {
    let dir = lantern();
    let root = dir.path();
    write(root, "docs/docs/guides/rollouts.md", ROLLOUTS_NOW);
    commit(root, "Rework the rollout");
    let docs = root.join("docs");
    expect(
        "diff-page.txt",
        &stdout(&run(
            &docs,
            &["diff", "docs/guides/rollouts.md", "--base", "main"],
            0,
        )),
    );
}

/// `ascribe diff --format json`, for a change that reaches a page through a
/// fragment.
#[test]
fn diff_json() {
    let dir = lantern();
    let root = dir.path();
    new_agent(root);
    commit(root, "Require the new agent");
    let docs = root.join("docs");
    expect(
        "diff.json",
        &json(&run(
            &docs,
            &[
                "diff", "--base", "main", "--build", "site", "--format", "json",
            ],
            0,
        )),
    );
}

/// `ascribe diff --format prompt` about a page that changed through a
/// fragment: what the review guide and the agents guide show.
#[test]
fn diff_prompt() {
    let dir = lantern();
    let root = dir.path();
    new_agent(root);
    commit(root, "Require the new agent");
    let docs = root.join("docs");
    expect(
        "diff-prompt.txt",
        &stdout(&run(
            &docs,
            &[
                "diff",
                "docs/getting-started.md",
                "--base",
                "main",
                "--build",
                "site",
                "--format",
                "prompt",
            ],
            0,
        )),
    );
}

/// Code with tagged regions, as a page takes it.
const CLIENT: &str = "from lantern import Client, load_token


def connect(host, port):
    # :snippet-start: connect
    client = Client(host, port)
    client.authenticate(load_token())  # :remove:
    client.open()
    # :snippet-end:
    return client


def send(client, lines):
    # :snippet-start: retry
    for line in lines:
        client.send(line)
    # :snippet-end:
";

/// `CLIENT`, with `connect` opening the client with a timeout, and `send`
/// retrying.
const CLIENT_NOW: &str = "from lantern import Client, load_token


def connect(host, port):
    # :snippet-start: connect
    client = Client(host, port)
    client.authenticate(load_token())  # :remove:
    client.timeout = 30
    client.open(retries=3)
    # :snippet-end:
    return client


def send(client, lines):
    # :snippet-start: retry
    for line in lines:
        for attempt in range(3):
            try:
                client.send(line)
                break
            except TimeoutError:
                continue
    # :snippet-end:
";

const SERVICE_MODEL: &str = r#"spec = "0.1"

[sources.code]
path = ".."
include = ["service/**"]
"#;

const INSTALL: &str = "---
title: Install
---

Connect to the server:

@snippet: code:service/client.py#connect
";

const RETRIES: &str = "---
title: Retries
---

Sending a line can time out:

@snippet: code:service/client.py#retry
";

/// The drift guide's report: one example changed alone, and one with its page.
#[test]
fn drift_guide() {
    let dir = repository();
    let root = dir.path();
    write(root, "service/client.py", CLIENT);
    write(root, "docs/ascribe.toml", SERVICE_MODEL);
    write(root, "docs/docs/install.md", INSTALL);
    write(root, "docs/docs/guides/retries.md", RETRIES);
    commit(root, "Document the client");
    git(root, &["checkout", "-q", "-b", "feature"]);
    git(root, &["checkout", "-q", "main"]);
    write(root, "README.md", "# Lantern\n");
    commit(root, "Add a README");
    // As a CI checkout has it: the base branch only as `origin/main`.
    let main = String::from_utf8(
        Command::new("git")
            .current_dir(root)
            .args(["rev-parse", "main"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    git(
        root,
        &["update-ref", "refs/remotes/origin/main", main.trim()],
    );
    git(root, &["checkout", "-q", "feature"]);
    write(root, "service/client.py", CLIENT_NOW);
    write(
        root,
        "docs/docs/guides/retries.md",
        &RETRIES.replace(
            "can time out:",
            "can time out, so try each line three times:",
        ),
    );
    commit(root, "Retry");
    let docs = root.join("docs");
    expect(
        "drift-guide.txt",
        &stdout(&run(&docs, &["drift", "--base", "origin/main"], 0)),
    );
}

/// A content model whose regions the command reference's pages show.
const QUILL_MODEL: &str = r#"spec = "0.1"

# :snippet-start: dimensions
[dimensions.pm]
values = ["npm", "pnpm"]
# :snippet-end:

# :snippet-start: builds
[builds.site]
variants = "switch"
# :snippet-end:
"#;

/// `QUILL_MODEL`, with a dimension value added and a build's settings changed.
const QUILL_MODEL_NOW: &str = r#"spec = "0.1"

# :snippet-start: dimensions
[dimensions.pm]
label = "Package manager"
values = ["npm", "pnpm", "yarn"]
labels = { yarn = "Yarn" }

# :snippet-end:

# :snippet-start: builds
[builds.site]
variants = "switch"
availability = "badge"
# :snippet-end:
"#;

const CONTENT_MODEL_PAGE: &str = "---
title: ascribe.toml
---

Declare the dimensions your pages vary by:

@snippet: code:examples/quill/ascribe.toml#dimensions
";

const REVIEW_PAGE: &str = "---
title: Review
---

The review report renders the site build:

@snippet: code:examples/quill/ascribe.toml#builds
";

/// The command reference's report: every group.
#[test]
fn drift_reference() {
    let dir = lantern_with_code();
    let root = dir.path();
    write(root, "examples/quill/ascribe.toml", QUILL_MODEL_NOW);
    write(
        root,
        "service/client.py",
        &CLIENT.replace("snippet-start: connect", "snippet-start: open"),
    );
    write(
        root,
        "docs/docs/guides/review.md",
        &REVIEW_PAGE.replace(
            "renders the site build",
            "renders the site build, with badges",
        ),
    );
    commit(root, "Change the examples");
    let docs = root.join("docs");
    expect(
        "drift.txt",
        &stdout(&run(&docs, &["drift", "--base", "main"], 0)),
    );
}

/// A repository with code in `service/` and `examples/`, and docs that show
/// it, with a `feature` branch checked out and a commit on `main` since it
/// branched.
fn lantern_with_code() -> TempDir {
    let dir = repository();
    let root = dir.path();
    write(root, "service/client.py", CLIENT);
    write(root, "examples/quill/ascribe.toml", QUILL_MODEL);
    write(
        root,
        "docs/ascribe.toml",
        &SERVICE_MODEL.replace(r#"["service/**"]"#, r#"["examples/**", "service/**"]"#),
    );
    write(root, "docs/docs/guides/install.md", INSTALL);
    write(root, "docs/docs/guides/review.md", REVIEW_PAGE);
    write(
        root,
        "docs/docs/reference/content-model.md",
        CONTENT_MODEL_PAGE,
    );
    commit(root, "Document the examples");
    git(root, &["checkout", "-q", "-b", "feature"]);
    git(root, &["checkout", "-q", "main"]);
    write(root, "README.md", "# Lantern\n");
    commit(root, "Add a README");
    git(root, &["checkout", "-q", "feature"]);
    dir
}

/// `ascribe check` on `examples/getting-started`, the getting started guide's
/// project, which links to a page it doesn't have yet. It's checked in a copy
/// outside any repository: its `ascribe.addresses` is compared with a base in
/// one, and whether this repository's checkout has a base would change the
/// report.
#[test]
fn getting_started() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/getting-started"),
        dir.path(),
    );
    expect(
        "getting-started-check.txt",
        &stdout(&run(dir.path(), &["check"], 1)),
    );
}

/// The guide to bringing existing docs over, step by step, on a copy of
/// `examples/existing-docs` committed first, as the guide asks: `ascribe
/// init`, which adopts its pages, and the `ascribe.toml` it writes; `ascribe
/// check --fix`; then, once the guide's two edits are made, `ascribe baseline
/// write` and `ascribe check`, which still has the advice that the base has
/// no project; and, once the project is committed, a clean `ascribe check`.
#[test]
fn existing_docs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/existing-docs"),
        root,
    );
    // Committed before `init`, as the guide's reader is asked to, so the git
    // guard lets `--fix` write, and the check's base, `main`, has the pages
    // and no project.
    git(root, &["init", "-q"]);
    commit(root, "Write the docs");
    expect("init-existing.txt", &stdout(&run(root, &["init"], 0)));
    expect(
        "init-existing-ascribe.toml",
        &fs::read_to_string(root.join("ascribe.toml")).unwrap(),
    );
    expect(
        "init-existing-fix.txt",
        &stdout(&run(root, &["check", "--fix", "--format", "concise"], 1)),
    );
    let page = root.join("docs/guides/troubleshooting.md");
    let text = fs::read_to_string(&page).unwrap();
    fs::write(
        &page,
        format!("---\ntitle: When a page doesn't load\n---\n\n{text}"),
    )
    .unwrap();
    let page = root.join("docs/guides/alerts.md");
    let text = fs::read_to_string(&page).unwrap();
    assert!(text.contains("(../install.html)"), "{text}");
    fs::write(&page, text.replace("(../install.html)", "(../install.md)")).unwrap();
    expect(
        "init-existing-baseline.txt",
        &stdout(&run(root, &["baseline", "write"], 0)),
    );
    expect(
        "init-existing-check.txt",
        &stdout(&run(root, &["check", "--format", "concise"], 0)),
    );
    commit(root, "Start using Ascribe");
    expect(
        "init-existing-committed.txt",
        &stdout(&run(root, &["check", "--format", "concise"], 0)),
    );
}

/// `ascribe resolve` on `examples/platforms`, the guide to content that
/// varies: its one page, for each of the project's two builds.
#[test]
fn platforms() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platforms");
    for build in ["site", "windows"] {
        expect(
            &format!("platforms-{build}.txt"),
            &stdout(&run(
                &example,
                &["resolve", "docs/install.md", "--build", build],
                0,
            )),
        );
    }
}

fn file_url(dir: &Path) -> String {
    let text = dir.display().to_string().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

/// Where the code's repository is said to be, in place of the `file:` URL of
/// the temporary folder it's in.
const API: &str = "https://github.com/lantern/api";

/// `ascribe sources fetch` and `status` in a new docs project, then
/// `ascribe sources update` after three commits to the code repository: the
/// command reference's examples.
#[test]
fn sources_update() {
    let api = repository();
    write(
        api.path(),
        "src/auth.rs",
        "// :snippet-start: login\nfn login() {}\n// :snippet-end:\n",
    );
    write(api.path(), "examples/login.sh", "lantern login\n");
    commit(api.path(), "Add login");

    let docs = repository();
    let cache = tempfile::tempdir().unwrap();
    let model = format!(
        "spec = \"0.1\"\n\n[sources.api]\ngit = \"{}\"\nbranch = \"main\"\ninclude = [\"src/**\", \"examples/**\"]\n",
        file_url(api.path())
    );
    write(docs.path(), "ascribe.toml", &model);
    write(
        docs.path(),
        "docs/guides/auth.md",
        "---\ntitle: Sign in\n---\n\nLog in with:\n\n@snippet: api:src/auth.rs#login\n",
    );
    let sources = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ascribe"))
            .current_dir(docs.path())
            .args(args)
            .env("NO_COLOR", "1")
            .env("ASCRIBE_CACHE_DIR", cache.path())
            .output()
            .expect("run ascribe");
        assert_eq!(
            out.status.code(),
            Some(0),
            "ascribe {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    };
    let api_url = file_url(api.path());
    let shown = |text: String| text.replace(&api_url, API);
    // The note about a first copy goes to standard error, before the rest.
    let fetched = sources(&["sources", "fetch"]);
    expect(
        "sources-fetch.txt",
        &format!(
            "{}{}",
            String::from_utf8_lossy(&fetched.stderr),
            stdout(&fetched)
        ),
    );
    expect(
        "sources-status.txt",
        &shown(stdout(&sources(&["sources", "status"]))),
    );
    expect(
        "sources-status.json",
        &shown(json(&sources(&["sources", "status", "--format", "json"]))),
    );
    commit(docs.path(), "Document signing in");

    write(api.path(), "examples/sh/login.sh", "lantern login\n");
    fs::remove_file(api.path().join("examples").join("login.sh")).unwrap();
    commit(api.path(), "Rename the examples folder");
    write(api.path(), "README.md", "# API\n");
    commit(api.path(), "Document the client");
    write(
        api.path(),
        "src/auth.rs",
        "// :snippet-start: login\nfn login(user: &str) {}\n// :snippet-end:\n",
    );
    commit(api.path(), "Take a user when logging in");

    // The same update, in a copy of the docs, as JSON.
    let copy = tempfile::tempdir().unwrap();
    copy_tree(docs.path(), copy.path());
    expect(
        "sources-update.txt",
        &stdout(&sources(&["sources", "update"])),
    );
    let out = Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(copy.path())
        .args(["sources", "update", "--format", "json"])
        .env("NO_COLOR", "1")
        .env("ASCRIBE_CACHE_DIR", cache.path())
        .output()
        .expect("run ascribe");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    expect("sources-update.json", &shown(json(&out)));
}

/// `ascribe link` on a link to an operation of `examples/astro-site`'s
/// API, from its guide: the operation it names, and one it doesn't have.
#[test]
fn link_operation() {
    let dir = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/astro-site");
    fs::copy(
        example.join("ascribe.toml"),
        dir.path().join("ascribe.toml"),
    )
    .unwrap();
    for folder in ["api", "content"] {
        fs::create_dir_all(dir.path().join(folder)).unwrap();
        copy_tree(&example.join(folder), &dir.path().join(folder));
    }
    let guide = "content/Guides/Teams/Share a loom.md";
    expect(
        "link-operation.txt",
        &stdout(&run(
            dir.path(),
            &["link", "../../../api/openapi.yaml#getLoom", "--from", guide],
            0,
        )),
    );
    expect(
        "link-operation.json",
        &json(&run(
            dir.path(),
            &[
                "link",
                "../../../api/openapi.yaml#getLoom",
                "--from",
                guide,
                "--format",
                "json",
            ],
            0,
        )),
    );
    expect(
        "link-operation-missing.txt",
        &stdout(&run(
            dir.path(),
            &[
                "link",
                "../../../api/openapi.yaml#getLooms",
                "--from",
                guide,
            ],
            1,
        )),
    );
}

/// `ascribe check --format concise` on a JSON example whose value the
/// schema disagrees with: the output "Check a JSON example against its
/// schema" shows.
#[test]
fn check_api_example() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "ascribe.toml",
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n\n\
         [types.guide]\n\n[types.guide.frontmatter]\ntitle = \"string\"\n\n\
         [apis.users]\nspec = \"api/openapi.yaml\"\n\
         reference = { renderer = \"redoc\", at = \"/api\" }\n",
    );
    write(
        dir.path(),
        "api/openapi.yaml",
        "openapi: 3.1.0\ninfo:\n  title: Users\n  version: \"1.0\"\npaths:\n  /users:\n    post:\n\
         \x20     operationId: createUser\n      requestBody:\n        content:\n\
         \x20         application/json:\n            schema:\n              type: object\n\
         \x20             required: [name, email]\n              properties:\n\
         \x20               name: { type: string }\n\
         \x20               email: { type: string, format: email }\n\
         \x20     responses:\n        \"201\":\n          description: Created\n",
    );
    write(
        dir.path(),
        "docs/guides/users.md",
        "---\ntype: guide\ntitle: Create a user\n---\n\nSend the user's name and email:\n\n\
         ```json request=\"../../api/openapi.yaml#createUser\"\n\
         { \"name\": 42, \"email\": \"ada@example.com\" }\n```\n",
    );
    expect(
        "check-api-example.txt",
        &stdout(&run(dir.path(), &["check", "--format", "concise"], 1)),
    );
}

/// `ascribe rename` on a copy of `examples/quill`, run from its root: the
/// command reference's example.
#[test]
fn rename() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        dir.path(),
    );
    git(dir.path(), &["init", "-q"]);
    commit(dir.path(), "Quill");
    expect(
        "rename.txt",
        &stdout(&run(dir.path(), &["rename", "phrase:cloud", "hosted"], 0)),
    );
}

/// The commands that answer questions, on `examples/quill`, run from the
/// repository's root with paths into it: the command reference's examples.
#[test]
fn answers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let quill = "examples/quill";
    let keys = "examples/quill/docs/keys.md";
    let install = "examples/quill/docs/install-agent.md";

    expect(
        "explain.txt",
        &stdout(&run(&root, &["explain", "link-target-missing"], 0)),
    );
    expect(
        "explain.json",
        &json(&run(
            &root,
            &["explain", "link-target-missing", "--format", "json"],
            0,
        )),
    );
    expect("model.txt", &stdout(&run(&root, &["model", quill], 0)));
    expect(
        "model-builds.json",
        &json(&run(
            &root,
            &["model", quill, "--section", "builds", "--format", "json"],
            0,
        )),
    );
    expect("outline.txt", &stdout(&run(&root, &["outline", keys], 0)));
    expect(
        "outline.json",
        &json(&run(&root, &["outline", keys, "--format", "json"], 0)),
    );
    // With no page, every page's, in the navigation's order.
    expect(
        "outline-project.txt",
        &stdout(&run(&root, &["outline", "--config", quill], 0)),
    );
    // A page with a memo file about one of its sections.
    expect(
        "outline-memos.txt",
        &stdout(&run(&root, &["outline", install], 0)),
    );
    expect(
        "refs-memo.txt",
        &stdout(&run(
            &root,
            &["refs", "install-agent.md#install-agent", "--config", quill],
            0,
        )),
    );
    expect(
        "link.txt",
        &stdout(&run(
            &root,
            &["link", "keys.md#rotate-keys", "--from", install],
            0,
        )),
    );
    expect(
        "link-missing.txt",
        &stdout(&run(
            &root,
            &["link", "keys.md#rotate", "--from", install],
            1,
        )),
    );
    expect(
        "link.json",
        &json(&run(
            &root,
            &[
                "link",
                "keys.md#rotate-keys",
                "--from",
                install,
                "--format",
                "json",
            ],
            0,
        )),
    );
    expect(
        "refs.txt",
        &stdout(&run(
            &root,
            &["refs", "phrase:cloud", "--config", quill, "--limit", "3"],
            0,
        )),
    );
    expect(
        "refs-release.txt",
        &stdout(&run(
            &root,
            &["refs", "release:self-managed@3.5", "--config", quill],
            0,
        )),
    );
    expect(
        "refs.json",
        &json(&run(
            &root,
            &[
                "refs",
                "phrase:cloud",
                "--config",
                quill,
                "--limit",
                "3",
                "--format",
                "json",
            ],
            0,
        )),
    );
    expect(
        "resolve.txt",
        &stdout(&run(&root, &["resolve", keys, "--build", "cloud"], 0)),
    );
    expect(
        "resolve.json",
        &json(&run(
            &root,
            &["resolve", keys, "--build", "cloud", "--format", "json"],
            0,
        )),
    );
    let go = [
        "resolve",
        "go:prerequisites",
        "--build",
        "site",
        "--config",
        quill,
    ];
    expect("resolve-permalink.txt", &stdout(&run(&root, &go, 0)));
    expect(
        "resolve-permalink.json",
        &json(&run(&root, &[&go[..], &["--format", "json"]].concat(), 0)),
    );
    expect(
        "agents-index.json",
        &json(&run(
            &root,
            &[
                "agents", "index", "--config", quill, "--build", "cloud", "--format", "json",
            ],
            0,
        )),
    );
}

/// `ascribe resolve --emit site`, run from the repository's root: a page as
/// the site output writes it, with its frontmatter, for a line of a versioned
/// build, with glossary links, and a page the build doesn't publish; and the
/// two usage errors.
#[test]
fn resolve_site() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let quill = "examples/quill";
    let install = "examples/quill/docs/install-agent.md";
    let site = ["--build", "site", "--emit", "site"];

    // Tabs, notes, steps, an include, and a badge.
    let page = stdout(&run(&root, &[&["resolve", install][..], &site].concat(), 0));
    expect("resolve-site.txt", &page);
    // The reference page's example: the Connect section, whose tabs the
    // plain form writes as sections.
    let connect = page.find("## Connect to Quill").expect("a Connect section");
    let end = page[connect..].find("\n## ").expect("a section after it");
    expect("resolve-site-connect.txt", &page[connect..connect + end]);
    expect(
        "resolve-site.json",
        &json(&run(
            &root,
            &[&["resolve", install][..], &site, &["--format", "json"]].concat(),
            0,
        )),
    );
    // The site output's frontmatter: `type`, and the title's `formatted`
    // form.
    expect(
        "resolve-site-frontmatter.txt",
        &stdout(&run(
            &root,
            &[
                "resolve",
                "examples/astro-site/content/Reference/Options.md",
                "--emit",
                "site",
                "--frontmatter",
            ],
            0,
        )),
    );
    // A line of a versioned build: `available` as targets, and the links
    // under the line's base path.
    expect(
        "resolve-site-line.txt",
        &stdout(&run(
            &root,
            &[
                "resolve",
                "examples/quill/docs/upgrade.md",
                "--build",
                "site@3.4",
                "--emit",
                "site",
                "--frontmatter",
            ],
            0,
        )),
    );
    // A glossary link, with the term's definition as its title: the
    // paragraph it's in.
    let rollouts = stdout(&run(
        &root,
        &[
            "resolve",
            "examples/monorepo/docs/content/guides/rollouts.md",
            "--build",
            "site",
            "--emit",
            "site",
        ],
        0,
    ));
    let term = rollouts
        .split("\n\n")
        .find(|p| p.contains("data-ascribe-term="))
        .expect("a glossary link");
    expect("resolve-site-glossary.txt", term);
    // A page the build doesn't publish: no text, and the reason.
    let legacy = [
        "resolve",
        "examples/quill/docs/configure-legacy.md",
        "--build",
        "cloud",
        "--emit",
        "site",
    ];
    let dropped = run(&root, &legacy, 1);
    assert!(stdout(&dropped).is_empty());
    expect(
        "resolve-site-not-published.txt",
        &String::from_utf8_lossy(&dropped.stderr),
    );
    expect(
        "resolve-site-not-published.json",
        &json(&run(
            &root,
            &[&legacy[..], &["--format", "json"]].concat(),
            1,
        )),
    );
    // One output, not a list; and none for a permalink's help.
    expect(
        "resolve-emit-list.txt",
        &String::from_utf8_lossy(
            &run(
                &root,
                &[
                    "resolve",
                    install,
                    "--build",
                    "site",
                    "--emit",
                    "site,plain",
                ],
                2,
            )
            .stderr,
        ),
    );
    expect(
        "resolve-emit-permalink.txt",
        &String::from_utf8_lossy(
            &run(
                &root,
                &["resolve", "go:connect", "--config", quill, "--emit", "site"],
                2,
            )
            .stderr,
        ),
    );
}

/// A project of one page longer than 20,000 characters of text, where a
/// subsection, `### Rotate a key`, has the word "webhook" only in the
/// heading it's under, `## Webhooks`.
fn long_admin_guide() -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write(
        dir.path(),
        "ascribe.toml",
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n",
    );
    let mut page = String::from(
        "---\ntitle: Admin guide\n---\n\nRun and look after a Quill server.\n\n\
         ## Webhooks\n\nThe server posts an event to each webhook you add.\n\n\
         ### Rotate a key\n\nMake a new signing key, deploy it, then delete the old one.\n",
    );
    for n in 1..=250 {
        page.push_str(&format!(
            "\n## Backups {n}\n\nCopy the data folder to another disk each night, \
             and keep a week of copies before the oldest is removed.\n"
        ));
    }
    write(dir.path(), "docs/guide.md", &page);
    dir
}

/// `ascribe search` on `examples/quill`, run from the repository's root:
/// the command reference's examples.
#[test]
fn search() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let quill = "examples/quill";
    let path = |args: &[&'static str]| -> Vec<&'static str> {
        let mut all = vec!["search"];
        all.extend_from_slice(args);
        all.extend(["--order", "path"]);
        all
    };

    // Sections, best first.
    expect(
        "search.txt",
        &stdout(&run(
            &root,
            &["search", "how do I sign webhooks", "--config", quill],
            0,
        )),
    );
    expect(
        "search-ranked.json",
        &json(&run(
            &root,
            &[
                "search",
                "sign webhooks",
                "--config",
                quill,
                "--format",
                "json",
                "--limit",
                "2",
            ],
            0,
        )),
    );
    // A page's sections after its third, folded into a line (#1559).
    expect(
        "search-folded.txt",
        &stdout(&run(&root, &["search", "sync", "--config", quill], 0)),
    );
    // A section of a long page found by its parent heading's words names
    // the headings it's under (#1602).
    let long = long_admin_guide();
    expect(
        "search-parents.txt",
        &stdout(&run(long.path(), &["search", "rotate webhook keys"], 0)),
    );
    // Every place, in path order.
    expect(
        "search-path.txt",
        &stdout(&run(
            &root,
            &path(&["\"sign in to quill cloud\"", "--config", quill]),
            0,
        )),
    );
    // A fragment's line, found once with the page that shows it.
    expect(
        "search-fragment.txt",
        &stdout(&run(
            &root,
            &path(&["docs repository", "--config", quill]),
            0,
        )),
    );
    // A snippet's code, at the code file's line.
    expect(
        "search-snippet.txt",
        &stdout(&run(
            &root,
            &path(&["hello", "--config", "examples/tested"]),
            0,
        )),
    );
    // A page's title, at its key, before the rest.
    expect(
        "search-title.txt",
        &stdout(&run(
            &root,
            &path(&["\"upgrade the agent\"", "--config", quill]),
            0,
        )),
    );
    expect(
        "search-none.txt",
        &stdout(&run(&root, &["search", "zebra", "--config", quill], 1)),
    );
    // No block has both words: the closest places, and the word each
    // lacks.
    expect(
        "search-partial.txt",
        &stdout(&run(
            &root,
            &path(&["webhook signature", "--config", quill]),
            1,
        )),
    );
    // Kept to one page, and to whole words.
    expect(
        "search-scope.txt",
        &stdout(&run(
            &root,
            &path(&["key", "examples/quill/docs/keys.md", "--word"]),
            0,
        )),
    );
    expect(
        "search-summary.txt",
        &stdout(&run(
            &root,
            &["search", "agent", "--config", quill, "--summary"],
            0,
        )),
    );
    // Nothing matched: words other builds publish, and words the source
    // writes where no build publishes them.
    expect(
        "search-other-builds.txt",
        &stdout(&run(
            &root,
            &[
                "search",
                "\"point the agent at your server\"",
                "--build",
                "cloud",
                "--config",
                quill,
            ],
            1,
        )),
    );
    expect(
        "search-written.txt",
        &stdout(&run(&root, &path(&["\"{cloud}\"", "--config", quill]), 1)),
    );
    expect(
        "search.json",
        &json(&run(
            &root,
            &path(&[
                "\"sign in to quill cloud\"",
                "--config",
                quill,
                "--format",
                "json",
            ]),
            0,
        )),
    );
}

/// `ascribe agents sync` on `examples/quill` in a repository of its own:
/// the agents guide's list of what it writes, and who reads each file; then
/// `--check`'s JSON.
#[test]
fn agents_sync() {
    let dir = repository();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        dir.path(),
    );
    expect(
        "agents-sync.txt",
        &stdout(&run(dir.path(), &["agents", "sync"], 0)),
    );
    expect(
        "agents-sync-check.json",
        &json(&run(
            dir.path(),
            &["agents", "sync", "--check", "--format", "json"],
            0,
        )),
    );
}

/// `ascribe versions` on `examples/quill`, run from its folder: the
/// command reference's examples. The release is a dry run, so it writes
/// nothing there.
#[test]
fn versions() {
    let quill = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill");
    expect(
        "versions-list.txt",
        &stdout(&run(&quill, &["versions", "list"], 0)),
    );
    expect(
        "versions-list.json",
        &json(&run(&quill, &["versions", "list", "--format", "json"], 0)),
    );
    expect(
        "versions-changes.txt",
        &stdout(&run(
            &quill,
            &["versions", "changes", "self-managed 3.4", "3.5"],
            0,
        )),
    );
    expect(
        "versions-notes.md",
        &stdout(&run(
            &quill,
            &[
                "versions",
                "changes",
                "self-managed 3.4",
                "3.5",
                "--format",
                "markdown",
            ],
            0,
        )),
    );
    expect(
        "versions-changes.json",
        &json(&run(
            &quill,
            &[
                "versions",
                "changes",
                "self-managed 3.4",
                "3.5",
                "--format",
                "json",
            ],
            0,
        )),
    );
}

/// `ascribe versions export` on a copy of `examples/quill`, into a folder
/// in it: the command reference's example.
#[test]
fn versions_export() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        root,
    );
    expect(
        "versions-export.txt",
        &stdout(&run(
            root,
            &[
                "versions",
                "export",
                "self-managed 3.4",
                "--to",
                "archive/3.4",
                "--current",
                "https://docs.quill.dev/",
            ],
            0,
        )),
    );
    expect(
        "versions-export.json",
        &json(&run(
            root,
            &[
                "versions",
                "export",
                "self-managed 3.4",
                "--to",
                "archive/3.4",
                "--current",
                "https://docs.quill.dev/",
                "--format",
                "json",
            ],
            0,
        )),
    );
}

/// `ascribe export` on a copy of `examples/quill`, its `cloud` build into a
/// folder in it: the command reference's example.
#[test]
fn export() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        root,
    );
    expect(
        "export.txt",
        &stdout(&run(
            root,
            &["export", "--build", "cloud", "--to", "handbook"],
            0,
        )),
    );
    expect(
        "export.json",
        &json(&run(
            root,
            &[
                "export", "--build", "cloud", "--to", "handbook", "--format", "json",
            ],
            0,
        )),
    );
}

/// `ascribe versions release` on a copy of `examples/quill` that plans 3.6,
/// with a section marked `planned`: the command reference's example.
#[test]
fn versions_release() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        root,
    );
    let model = fs::read_to_string(root.join("ascribe.toml")).unwrap();
    let lines = "live = [\"3.4\", \"3.5\"]\n";
    assert!(model.contains(lines), "examples/quill lists its lines");
    let model = model.replacen(lines, &format!("{lines}planned = [\"3.6\"]\n"), 1);
    write(root, "ascribe.toml", &model);
    let keys = fs::read_to_string(root.join("docs/keys.md")).unwrap();
    write(
        root,
        "docs/keys.md",
        &format!(
            "{keys}\n## Sign in with SSO\n@available: self-managed planned\n\nKeys can be created by single sign-on.\n"
        ),
    );
    expect(
        "versions-release.txt",
        &stdout(&run(
            root,
            &[
                "versions",
                "release",
                "self-managed 3.6",
                "--next",
                "3.7",
                "--dry-run",
            ],
            0,
        )),
    );
    expect(
        "versions-release.json",
        &json(&run(
            root,
            &[
                "versions",
                "release",
                "self-managed 3.6",
                "--next",
                "3.7",
                "--dry-run",
                "--format",
                "json",
            ],
            0,
        )),
    );
}

/// `ascribe versions retire` on `examples/quill`, as a dry run, so it
/// writes nothing there: the command reference's example.
#[test]
fn versions_retire() {
    let quill = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill");
    expect(
        "versions-retire.txt",
        &stdout(&run(
            &quill,
            &[
                "versions",
                "retire",
                "self-managed 3.4",
                "--url",
                "https://archive.quill.dev/3.4/",
                "--dry-run",
                "--show-unused",
            ],
            0,
        )),
    );
    // The day it ended is today's, so the JSON is written as of a fixed one.
    let out = Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(&quill)
        .args([
            "versions",
            "retire",
            "self-managed 3.4",
            "--url",
            "https://archive.quill.dev/3.4/",
            "--dry-run",
            "--show-unused",
            "--format",
            "json",
        ])
        .env("NO_COLOR", "1")
        .env("ASCRIBE_TODAY", "2026-10-16")
        .output()
        .expect("run ascribe");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    expect("versions-retire.json", &json(&out));
}

/// `ascribe observe --check` on a copy of `examples/tested/code`, as it's
/// committed and after an example changes: the command reference's examples.
/// A run of the test itself isn't here, since it prints the test runner's
/// output and the machine's versions.
#[test]
fn observe_check() {
    let dir = tempfile::tempdir().unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tested/code"),
        dir.path(),
    );
    run(dir.path(), &["observe", "--check"], 0);
    let greet = dir.path().join("examples").join("greet.ts");
    let mut text = fs::read_to_string(&greet).unwrap();
    text.push_str("greet(\"again\");\n");
    fs::write(&greet, text).unwrap();
    let stale = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(stale.status.code(), Some(1));
    expect(
        "observe-check.txt",
        &format!(
            "{}{}",
            stdout(&stale),
            String::from_utf8_lossy(&stale.stderr)
        ),
    );
    let out = ascribe(dir.path(), &["observe", "--check", "--format", "json"]);
    assert_eq!(out.status.code(), Some(1));
    expect("observe-check.json", &json(&out));
}

/// A project with three permalinks and an alias, its list written, then one
/// permalink moved to another page and one removed: what `ascribe
/// permalinks` says about it, for the command reference.
#[test]
fn permalinks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "ascribe.toml", "spec = \"0.1\"\n");
    write(
        root,
        "ascribe.addresses",
        "version = 1\n\n[moved]\n\"go:config\" = \"go:weave-config\"\n\n[retired]\n",
    );
    write(
        root,
        "docs/guides/weave.md",
        "---\ntitle: Weaving\npermalink: weaving\n---\n\n## Configure the loom\n@id {permalink=true}: weave-config\n\nSet the loom up.\n\n## Rotate the keys\n@id {permalink=true}: rotate-keys\n\nRotate them.\n",
    );
    write(
        root,
        "docs/guides/security.md",
        "---\ntitle: Security\n---\n\nKeep the keys safe.\n",
    );
    // In a repository, with each step committed, so the git guard lets the
    // commands write.
    git(root, &["init", "-q"]);
    expect(
        "permalinks-sync-new.txt",
        &stdout(&run(root, &["permalinks", "sync"], 0)),
    );
    commit(root, "List the permalinks");

    // The section moves to a page of its own, and the other goes.
    write(
        root,
        "docs/guides/weave.md",
        "---\ntitle: Weaving\npermalink: weaving\n---\n\nSee the loom's reference.\n",
    );
    write(
        root,
        "docs/reference/loom.md",
        "---\ntitle: The loom\n---\n\n## Configure the loom\n@id {permalink=true}: weave-config\n\nSet the loom up.\n",
    );
    expect(
        "permalinks-list.txt",
        &stdout(&run(root, &["permalinks", "list"], 0)),
    );
    expect(
        "permalinks-list.json",
        &json(&run(root, &["permalinks", "list", "--format", "json"], 0)),
    );
    let check = ascribe(root, &["permalinks", "sync", "--check"]);
    assert_eq!(check.status.code(), Some(1));
    expect(
        "permalinks-sync-check.txt",
        &format!(
            "{}{}",
            String::from_utf8_lossy(&check.stderr),
            stdout(&check)
        ),
    );
    expect(
        "permalinks-sync.json",
        &json(&run(
            root,
            &["permalinks", "sync", "--check", "--format", "json"],
            1,
        )),
    );
    let sync = run(root, &["permalinks", "sync"], 0);
    expect(
        "permalinks-sync.txt",
        &format!("{}{}", String::from_utf8_lossy(&sync.stderr), stdout(&sync)),
    );
    commit(root, "Sync the permalinks");

    // A clone, not a copy: git can still be tidying `.git` after a commit,
    // and a file copied from there can be gone by the time it's read.
    let copy = tempfile::tempdir().unwrap();
    git(
        root,
        &["clone", "-q", ".", &copy.path().display().to_string()],
    );
    let retire = [
        "permalinks",
        "retire",
        "rotate-keys",
        "--reason",
        "Merged into the security guide",
    ];
    expect("permalinks-retire.txt", &stdout(&run(root, &retire, 0)));
    expect(
        "permalinks-retire.json",
        &json(&run(
            copy.path(),
            &[&retire[..], &["--format", "json"]].concat(),
            0,
        )),
    );

    let verify = [
        "permalinks",
        "verify",
        "weave-config",
        "config",
        "rotate-keys",
        "weave-colour",
        "--against",
        "ascribe.permalinks",
    ];
    expect(
        "permalinks-verify.txt",
        &String::from_utf8_lossy(&run(root, &verify, 1).stderr),
    );
    expect(
        "permalinks-verify.json",
        &json(&run(
            root,
            &[&verify[..], &["--format", "json"]].concat(),
            1,
        )),
    );
}

/// `ascribe templates` in a project `ascribe init` started: the set, one
/// template taken, and what's changed once the project edits its copy, for
/// the command reference.
#[test]
fn templates() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(root, &["init"], 0);
    // In a repository, with the project committed, so the git guard lets
    // eject change `ascribe.toml`.
    git(root, &["init", "-q"]);
    commit(root, "Start the docs");
    expect(
        "templates-list.txt",
        &stdout(&run(root, &["templates", "list"], 0)),
    );
    expect(
        "templates-list.json",
        &json(&run(root, &["templates", "list", "--format", "json"], 0)),
    );
    let copy = tempfile::tempdir().unwrap();
    git(
        root,
        &["clone", "-q", ".", &copy.path().display().to_string()],
    );
    // git keeps no empty folder: the content root `init` made.
    fs::create_dir_all(copy.path().join("docs")).unwrap();
    expect(
        "templates-eject.txt",
        &stdout(&run(root, &["templates", "eject", "how-to"], 0)),
    );
    expect(
        "templates-eject.json",
        &json(&run(
            copy.path(),
            &["templates", "eject", "how-to", "--format", "json"],
            0,
        )),
    );
    let template = root.join("templates").join("how-to.md");
    let mut text = fs::read_to_string(&template).unwrap();
    text.push_str("\n## See also\n\n- \\{A page to read next}\n");
    fs::write(&template, text).unwrap();
    expect(
        "templates-status.txt",
        &stdout(&run(root, &["templates", "status"], 0)),
    );
    expect(
        "templates-status.json",
        &json(&run(root, &["templates", "status", "--format", "json"], 0)),
    );
}

/// The docs in a product (`docs/content/permalinks/in-your-product.md`):
/// quill's build writes `_ascribe/help.json`, and its product's program,
/// run with Node, prints a permalink's title, summary, and address from it,
/// or exits 1 for a name the file doesn't have. With `--choose pm=pnpm`, it
/// prints the section with its pnpm arm chosen. Given its line's folder of
/// entries, it fetches the entry there first, and uses the bundled file when
/// the docs can't be reached, don't have the entry, or answer for another
/// line.
#[test]
fn help_in_a_product() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let quill = root.join("examples/quill");
    fs::create_dir_all(&quill).unwrap();
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill"),
        &quill,
    );
    run(root, &["build", "--config", "examples/quill"], 0);
    let file = "examples/quill/.ascribe/build/site/site/_ascribe/help.json";
    let help = |args: &[&str]| {
        Command::new("node")
            .current_dir(root)
            .arg("examples/quill/product/help.ts")
            .arg(file)
            .args(args)
            // Far longer than the 2 seconds a reader's product waits: on a
            // fresh Windows runner, the first fetch took 0.4 to 0.9 seconds,
            // and once the process stalled for 6, so the 2-second timer fired
            // and the bundled entry was printed (#1505).
            .env("QUILL_HELP_TIMEOUT_MS", "60000")
            .output()
            .expect("run node, which the repository's engines name")
    };
    let found = help(&["prerequisites"]);
    assert_eq!(
        found.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    expect("help-product.txt", &stdout(&found));
    let chosen = help(&["install-agent", "--choose", "pm=pnpm"]);
    assert_eq!(
        chosen.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&chosen.stderr)
    );
    expect("help-product-pnpm.txt", &stdout(&chosen));
    let missing = help(&["weave-config"]);
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(stdout(&missing), "No help for weave-config\n");

    // The entry as the docs serve it now: the bundled one, retitled.
    let bundled: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(file)).unwrap()).unwrap();
    let mut entry = serde_json::json!({
        "version": 1,
        "build": bundled["build"],
        "line": bundled["line"],
        "help": { "prerequisites": bundled["help"]["prerequisites"] },
    });
    entry["help"]["prerequisites"]["title"] = "Before you start".into();
    let answer = |status: &str, body: &serde_json::Value| {
        let (folder, server) = serve_once(status, &body.to_string());
        let out = help(&["prerequisites", &folder]);
        server.join().unwrap();
        out
    };
    let fetched = answer("200 OK", &entry);
    assert_eq!(fetched.status.code(), Some(0));
    assert!(
        stdout(&fetched).starts_with("Before you start\n"),
        "{}",
        stdout(&fetched)
    );
    let mut other_line = entry.clone();
    other_line["line"] = "3.4".into();
    assert_eq!(
        stdout(&answer("200 OK", &other_line)),
        stdout(&found),
        "another line's entry"
    );
    assert_eq!(
        stdout(&answer("404 Not Found", &serde_json::json!({}))),
        stdout(&found),
        "a line the docs no longer publish"
    );
    // Nothing listens on port 9 here, the discard port, so the fetch fails.
    assert_eq!(
        stdout(&help(&["prerequisites", "http://127.0.0.1:9/go/"])),
        stdout(&found),
        "the docs unreachable"
    );
}

/// A server on a free local port that answers one request with `status` and
/// `body` as JSON: the folder to fetch from, and its thread.
fn serve_once(status: &str, body: &str) -> (String, std::thread::JoinHandle<()>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let folder = format!("http://{}/go/", listener.local_addr().unwrap());
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        // The request's head, up to its blank line; a GET has no body.
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap() > 2 {
            line.clear();
        }
        reader.get_mut().write_all(response.as_bytes()).unwrap();
    });
    (folder, server)
}

/// The project "Define your page types and fields" takes from no types to
/// two, checked with `ascribe check --format concise` at each step the guide
/// shows: once the types are declared, once `team` is required, with a value
/// that isn't one of its list, and once every page has its fields; then
/// `ascribe report inventory` and `ascribe model --section types`.
#[test]
fn page_types() {
    const INSTALL: &str = "title: Install the agent\n\
        description: Install the agent on a server, and check that it reports in.\n---\n\n\
        Install the agent on each server it watches.\n\n@steps\n1. Download the agent.\n2. Start it, and check that it shows in the [API reference](api.md).\n";
    const API: &str = "title: API reference\n\
        description: Every endpoint the agent reports to.\n---\n\n\
        The agent reports to these endpoints once you [install it](install.md).\n";
    const MODEL: &str = "spec = \"0.1\"\n\n[frontmatter]\ndescription = \"string\"\n";
    const TEAM: &str = "team = { type = \"enum(docs, platform, support)\", role = \"owner\" }\n";
    const TYPES: &str = "\n[types.how-to.frontmatter]\n\
        audience = { type = \"enum(admin, developer)\", default = \"developer\" }\n\n[types.reference]\n";
    // `team:` goes after `title:`, where the guide's step 4 adds it, so the
    // line numbers in the snippets are the ones a reader gets.
    let with_team = |page: &str, team: &str| page.replacen('\n', &format!("\nteam: {team}\n"), 1);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let check = |name: &str, code: i32| {
        expect(
            name,
            &stdout(&run(root, &["check", "--format", "concise"], code)),
        );
    };

    write(
        root,
        "ascribe.toml",
        &format!("{MODEL}\n[types.how-to]\n\n[types.reference]\n"),
    );
    write(root, "docs/install.md", &format!("---\n{INSTALL}"));
    write(root, "docs/api.md", &format!("---\n{API}"));
    check("page-types-untyped.txt", 1);

    write(root, "ascribe.toml", &format!("{MODEL}{TEAM}{TYPES}"));
    write(
        root,
        "docs/install.md",
        &format!("---\ntype: how-to\n{INSTALL}"),
    );
    write(root, "docs/api.md", &format!("---\ntype: reference\n{API}"));
    check("page-types-missing.txt", 1);

    write(
        root,
        "docs/install.md",
        &format!("---\ntype: how-to\n{}", with_team(INSTALL, "platform")),
    );
    write(
        root,
        "docs/api.md",
        &format!("---\ntype: reference\n{}", with_team(API, "writers")),
    );
    check("page-types-not-listed.txt", 1);

    write(
        root,
        "docs/api.md",
        &format!("---\ntype: reference\n{}", with_team(API, "docs")),
    );
    check("page-types-checked.txt", 0);
    expect(
        "page-types-inventory.txt",
        &stdout(&run(root, &["report", "inventory"], 0)),
    );
    expect(
        "page-types-model.txt",
        &stdout(&run(root, &["model", "--section", "types"], 0)),
    );
}
