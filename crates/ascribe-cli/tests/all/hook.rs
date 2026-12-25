//! `ascribe agents hook`, by running the binary with each harness's hook
//! input on a small project in a temporary folder. Most tests check in the
//! hook's own process (`ASCRIBE_HOOK_SERVER=off`); `the_check_server_*`
//! goes through the server, with its file in a temporary cache folder.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

const MODEL: &str = "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n";
const CLEAN: &str = "---\ntitle: Home\n---\n\nSee [the guide](guide.md).\n";
const ERROR: &str = "---\ntitle: Guide\n---\n\nSee [nothing](missing.md).\n";
const WARNING: &str = "---\ntitle: Notes\n---\n\nSee {nothere}.\n";

/// A project in a git repository, with a clean page, a page with an
/// error, and a page with a warning, all committed.
fn project() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("ascribe.toml"), MODEL).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs/index.md"), CLEAN).unwrap();
    fs::write(root.join("docs/guide.md"), ERROR).unwrap();
    fs::write(root.join("docs/notes.md"), WARNING).unwrap();
    fs::write(root.join("README.md"), "# Not a page\n").unwrap();
    fs::write(root.join("docs/script.js"), "let x;\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-qm",
            "start",
        ],
    );
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(out.status.success(), "git {args:?} failed");
}

/// Runs the hook with `input` on standard input, checking in its own
/// process, or with `cache`, through the check server.
fn hook(args: &[&str], input: &str, cache: Option<&Path>) -> Output {
    hook_of(Path::new(env!("CARGO_BIN_EXE_ascribe")), args, input, cache)
}

/// Runs the hook through the check server until it answers: the first
/// hook starts the server, which may not answer in time.
fn served(args: &[&str], input: &str, cache: &Path) -> Output {
    for _ in 0..20 {
        let out = hook(args, input, Some(cache));
        assert_eq!(out.status.code(), Some(0));
        if !out.stdout.is_empty() {
            return out;
        }
    }
    panic!("the check server didn't answer");
}

/// Starts `command`, again while its binary is busy (`ETXTBSY`, on Linux):
/// a binary a test has just copied stays open for writing in a process
/// another test started during the copy, until that process runs its own
/// program, which is soon.
fn spawn(command: &mut Command) -> Child {
    for _ in 0..50 {
        match command.spawn() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(20));
            }
            started => return started.unwrap(),
        }
    }
    command.spawn().unwrap()
}

/// [`hook`], with the binary at `exe`.
fn hook_of(exe: &Path, args: &[&str], input: &str, cache: Option<&Path>) -> Output {
    let mut command = Command::new(exe);
    command
        .args(["agents", "hook"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match cache {
        Some(cache) => command
            .env("ASCRIBE_CACHE_DIR", cache)
            .env_remove("ASCRIBE_HOOK_SERVER"),
        None => command.env("ASCRIBE_HOOK_SERVER", "off"),
    };
    let mut child = spawn(&mut command);
    let stdout = read_until_closed(child.stdout.take().unwrap());
    let stderr = read_until_closed(child.stderr.take().unwrap());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let status = child.wait().unwrap();
    // The harness reads the hook's answer until its output closes: a check
    // server that kept the hook's output open would hold the agent up
    // until the server stopped, which an idle one does only after minutes.
    // So once the hook has exited, its output closes, however long the
    // hook took. The bound is only for the readers to see it on a loaded
    // runner, and far short of a server's lifetime.
    let closed = |output: Receiver<Vec<u8>>| {
        output
            .recv_timeout(Duration::from_secs(60))
            .expect("the hook's output stayed open after it exited")
    };
    Output {
        status,
        stdout: closed(stdout),
        stderr: closed(stderr),
    }
}

/// Reads `output` on a thread of its own, sending all of it once it closes.
fn read_until_closed(mut output: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        output.read_to_end(&mut all).unwrap();
        let _ = send.send(all);
    });
    receive
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// An absolute path, as a harness gives it, with the platform's
/// separators.
fn path(root: &Path, rel: &str) -> String {
    rel.split('/')
        .fold(root.to_path_buf(), |p, s| p.join(s))
        .display()
        .to_string()
}

/// Each harness's input after its tool wrote `file`.
fn edit_input(harness: &str, root: &Path, file: &str) -> String {
    let cwd = root.display().to_string();
    let file = path(root, file);
    match harness {
        "claude-code" => json!({
            "session_id": "s",
            "cwd": cwd,
            "hook_event_name": "PostToolUse",
            "tool_name": "Edit",
            "tool_input": { "file_path": file, "old_string": "a", "new_string": "b" },
            "tool_response": { "filePath": file },
        }),
        "codex" => json!({
            "session_id": "s",
            "cwd": cwd,
            "hook_event_name": "PostToolUse",
            "tool_name": "apply_patch",
            "tool_input": {
                "command": format!("*** Begin Patch\n*** Update File: {file}\n@@\n-a\n+b\n*** End Patch\n"),
            },
        }),
        "copilot" => json!({
            "sessionId": "s",
            "timestamp": 1,
            "cwd": cwd,
            "toolName": "edit",
            "toolArgs": json!({ "path": file, "old_str": "a", "new_str": "b" }).to_string(),
            "toolResult": { "resultType": "success", "textResultForLlm": "ok" },
        }),
        _ => unreachable!(),
    }
    .to_string()
}

fn stop_input(harness: &str, root: &Path, active: bool) -> String {
    let cwd = root.display().to_string();
    match harness {
        "copilot" => json!({
            "sessionId": "s",
            "timestamp": 1,
            "cwd": cwd,
            "stopReason": "end_turn",
            "stop_hook_active": active,
        }),
        _ => json!({
            "session_id": "s",
            "cwd": cwd,
            "hook_event_name": "Stop",
            "stop_hook_active": active,
        }),
    }
    .to_string()
}

const HARNESSES: [&str; 3] = ["claude-code", "codex", "copilot"];

/// What the harness reads after an edit: its `additionalContext`.
fn context(harness: &str, out: &Output) -> String {
    let value: Value = serde_json::from_str(&stdout(out)).unwrap();
    let context = match harness {
        "copilot" => &value["additionalContext"],
        _ => {
            assert_eq!(value["hookSpecificOutput"]["hookEventName"], "PostToolUse");
            &value["hookSpecificOutput"]["additionalContext"]
        }
    };
    context.as_str().unwrap().to_owned()
}

/// What the hook writes when it has nothing to say.
fn quiet(harness: &str, event: &str) -> &'static str {
    if harness == "codex" && event == "stop" {
        "{}\n"
    } else {
        ""
    }
}

fn assert_quiet(harness: &str, event: &str, out: &Output) {
    assert_eq!(out.status.code(), Some(0), "{harness}");
    assert_eq!(stdout(out), quiet(harness, event), "{harness}");
    assert!(
        out.stderr.is_empty(),
        "{harness}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn an_edit_with_an_error_tells_the_agent() {
    let dir = project();
    for harness in HARNESSES {
        let out = hook(
            &[harness],
            &edit_input(harness, dir.path(), "docs/guide.md"),
            None,
        );
        assert_eq!(out.status.code(), Some(0), "{harness}");
        assert!(out.stderr.is_empty(), "{harness}");
        assert_eq!(
            context(harness, &out),
            "`ascribe check docs/guide.md` reports 1 error:\n\
             docs/guide.md:5: [ASC036] `missing.md` doesn't exist\n\
             Checked build `site` only. Run `ascribe explain <code>` for any you don't recognize.\n",
            "{harness}"
        );
    }
}

#[test]
fn the_hook_names_the_projects_command() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("package.json"),
        r#"{"devDependencies": {"@ascribed/cli": "1.0.0"}}"#,
    )
    .unwrap();
    fs::write(root.join("pnpm-lock.yaml"), "").unwrap();
    let edit = edit_input("claude-code", root, "docs/guide.md");
    let out = hook(&["claude-code"], &edit, None);
    let text = context("claude-code", &out);
    assert!(
        text.starts_with("`pnpm exec ascribe check docs/guide.md` reports 1 error:"),
        "{text}"
    );
    assert!(
        text.contains("Run `pnpm exec ascribe explain <code>`"),
        "{text}"
    );
    // `--command`, as `sync --command` writes it, names another.
    let out = hook(&["claude-code", "--command", "bunx ascribe"], &edit, None);
    let text = context("claude-code", &out);
    assert!(
        text.starts_with("`bunx ascribe check docs/guide.md` reports 1 error:"),
        "{text}"
    );
    fs::write(root.join("docs/index.md"), ERROR).unwrap();
    let out = hook(
        &["claude-code", "--event", "stop"],
        &stop_input("claude-code", root, false),
        None,
    );
    let answer: Value = serde_json::from_str(&stdout(&out)).unwrap();
    let reason = answer["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("`pnpm exec ascribe check` reports"),
        "{reason}"
    );
}

#[test]
fn an_edit_with_no_errors_says_nothing() {
    let dir = project();
    for harness in HARNESSES {
        for file in ["docs/index.md", "docs/notes.md"] {
            let out = hook(&[harness], &edit_input(harness, dir.path(), file), None);
            assert_quiet(harness, "edit", &out);
        }
    }
}

#[test]
fn an_edit_outside_a_page_says_nothing() {
    let dir = project();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("notes.md"), "[x](missing.md)\n").unwrap();
    for harness in HARNESSES {
        for (root, file) in [
            (outside.path(), "notes.md"),
            (dir.path(), "README.md"),
            (dir.path(), "docs/script.js"),
            // Deleted, or never there.
            (dir.path(), "docs/gone.md"),
        ] {
            let out = hook(&[harness], &edit_input(harness, root, file), None);
            assert_quiet(harness, "edit", &out);
        }
        // A tool that writes no file.
        let out = hook(
            &[harness],
            r#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#,
            None,
        );
        assert_quiet(harness, "edit", &out);
    }
}

#[test]
fn malformed_input_is_for_the_user() {
    for harness in HARNESSES {
        for input in ["", "not json", "[1, 2]"] {
            let out = hook(&[harness], input, None);
            assert_eq!(out.status.code(), Some(1), "{harness}");
            assert!(out.stdout.is_empty(), "{harness}");
            assert!(
                String::from_utf8_lossy(&out.stderr)
                    .starts_with("ascribe agents hook: can't read the hook's input:"),
                "{harness}"
            );
        }
    }
}

#[test]
fn a_stop_with_nothing_changed_says_nothing() {
    // The project has an error, but the agent changed nothing.
    let dir = project();
    for harness in HARNESSES {
        let out = hook(
            &[harness, "--event", "stop"],
            &stop_input(harness, dir.path(), false),
            None,
        );
        assert_quiet(harness, "stop", &out);
    }
}

#[test]
fn a_stop_with_errors_keeps_the_agent_working_once() {
    let dir = project();
    fs::write(
        dir.path().join("docs/index.md"),
        format!("{CLEAN}\nAnd [more](gone.md).\n"),
    )
    .unwrap();
    for harness in HARNESSES {
        let out = hook(
            &[harness, "--event", "stop"],
            &stop_input(harness, dir.path(), false),
            None,
        );
        assert_eq!(out.status.code(), Some(0), "{harness}");
        let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
        assert_eq!(value["decision"], "block", "{harness}");
        assert_eq!(
            value["reason"],
            "`ascribe check` reports 2 errors and 1 warning:\n\
             docs/guide.md:5: [ASC036] `missing.md` doesn't exist\n\
             docs/index.md:7: [ASC036] `gone.md` doesn't exist\n\
             Fix these, then run `ascribe check`.\n",
            "{harness}"
        );
        // Already continuing because of it: let the agent stop.
        let out = hook(
            &[harness, "--event", "stop"],
            &stop_input(harness, dir.path(), true),
            None,
        );
        assert_quiet(harness, "stop", &out);
    }
}

#[test]
fn a_stop_with_no_errors_says_nothing() {
    let dir = project();
    fs::write(
        dir.path().join("docs/guide.md"),
        CLEAN.replace("guide.md", "index.md"),
    )
    .unwrap();
    fs::write(dir.path().join("docs/new.md"), WARNING).unwrap();
    for harness in HARNESSES {
        let out = hook(
            &[harness, "--event", "stop"],
            &stop_input(harness, dir.path(), false),
            None,
        );
        assert_quiet(harness, "stop", &out);
    }
}

#[test]
fn a_stop_outside_a_repository_checks_the_project_there() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("ascribe.toml"), MODEL).unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(dir.path().join("docs/guide.md"), ERROR).unwrap();
    let out = hook(
        &["claude-code", "--event", "stop"],
        &stop_input("claude-code", dir.path(), false),
        None,
    );
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(value["decision"], "block");
}

#[test]
fn the_check_server_answers_and_stops_with_its_project() {
    let dir = project();
    let cache = tempfile::tempdir().unwrap();
    let input = edit_input("claude-code", dir.path(), "docs/guide.md");
    let out = served(&["claude-code"], &input, cache.path());
    assert!(context("claude-code", &out).contains("[ASC036] `missing.md` doesn't exist"));
    // One folder for the project, one for the binary's version.
    let folders = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    };
    let projects = folders(&cache.path().join("hooks"));
    assert_eq!(projects.len(), 1, "{projects:?}");
    let versions = folders(&projects[0]);
    assert_eq!(versions.len(), 1, "{versions:?}");
    let server = versions[0].join("server.json");
    assert!(server.is_file());
    // An edit the server sees: the first error fixed, another made.
    fs::write(
        dir.path().join("docs/guide.md"),
        ERROR.replace("missing.md", "elsewhere.md"),
    )
    .unwrap();
    let out = served(&["claude-code"], &input, cache.path());
    let said = context("claude-code", &out);
    assert!(said.contains("`elsewhere.md` doesn't exist"), "{said}");
    assert!(!said.contains("`missing.md`"), "{said}");
    // With its project gone, it stops and removes its file (and its
    // folders, but on Windows the copy of the binary it ran from stays).
    drop(dir);
    // As below: the server looks once a second, and a loaded runner has
    // needed more than ten seconds for the look, the exit, and the removal.
    for _ in 0..600 {
        if !server.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("the check server didn't stop");
}

#[test]
fn an_edit_to_an_included_fragment_reports_the_page_that_includes_it() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("docs/setup.md"),
        "---\ntitle: Setup\n---\n\n## Set up\n@id: setup\n\n@include: _fragments/setup.md\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("docs/_fragments")).unwrap();
    fs::write(
        root.join("docs/_fragments/setup.md"),
        "## Set up again\n@id: setup\n",
    )
    .unwrap();
    let input = edit_input("claude-code", root, "docs/_fragments/setup.md");
    let here = hook(&["claude-code"], &input, None);
    let said = context("claude-code", &here);
    assert!(said.contains("docs/setup.md:8: [ASC020]"), "{said}");
    // The check server says the same.
    let cache = tempfile::tempdir().unwrap();
    let out = served(&["claude-code"], &input, cache.path());
    assert_eq!(context("claude-code", &out), said);
    // A file named in another case is the same file, where the system
    // doesn't tell them apart.
    if root.join("DOCS").exists() {
        let input = edit_input("claude-code", root, "docs/_fragments/SETUP.md");
        let out = served(&["claude-code"], &input, cache.path());
        assert!(context("claude-code", &out).contains("[ASC020]"));
    }
}

#[test]
fn a_stop_sees_changes_outside_the_agents_folder() {
    let dir = project();
    fs::create_dir_all(dir.path().join("docs/sub")).unwrap();
    fs::write(
        dir.path().join("docs/index.md"),
        format!("{CLEAN}\nAnd [more](gone.md).\n"),
    )
    .unwrap();
    let out = hook(
        &["claude-code", "--event", "stop"],
        &stop_input("claude-code", &dir.path().join("docs/sub"), false),
        None,
    );
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(value["decision"], "block");
    assert!(
        value["reason"]
            .as_str()
            .unwrap()
            .contains("`gone.md` doesn't exist"),
        "{value}"
    );
}

#[test]
fn a_stop_with_a_broken_model_keeps_the_agent_working() {
    let dir = project();
    fs::write(
        dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\n[project\n",
    )
    .unwrap();
    let out = hook(
        &["claude-code", "--event", "stop"],
        &stop_input("claude-code", dir.path(), false),
        None,
    );
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(value["decision"], "block");
    let reason = value["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("`ascribe check` can't check the project:\n"),
        "{reason}"
    );
    assert!(
        reason.ends_with("Fix this, then run `ascribe check`.\n"),
        "{reason}"
    );
}

#[test]
fn the_check_server_stops_when_its_binary_is_replaced() {
    let dir = project();
    let cache = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let exe = bin.path().join(
        Path::new(env!("CARGO_BIN_EXE_ascribe"))
            .file_name()
            .unwrap(),
    );
    fs::copy(env!("CARGO_BIN_EXE_ascribe"), &exe).unwrap();
    // First contact through the stop event, which waits twenty seconds for
    // an answer where an edit waits two. A hook that gets no answer in
    // time starts another server, and a server that comes up after the
    // binary is replaced below takes the new file for its own and runs on
    // until idle, so the fewer starts the better. A stop reports what
    // changed since the commit, so a change with an error gives it
    // something to say.
    fs::write(
        dir.path().join("docs/guide.md"),
        ERROR.replace("missing.md", "elsewhere.md"),
    )
    .unwrap();
    let input = stop_input("claude-code", dir.path(), false);
    let mut answered = false;
    for _ in 0..20 {
        let out = hook_of(
            &exe,
            &["claude-code", "--event", "stop"],
            &input,
            Some(cache.path()),
        );
        if !out.stdout.is_empty() {
            answered = true;
            break;
        }
    }
    assert!(answered, "the check server didn't answer");
    let project = fs::read_dir(cache.path().join("hooks"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    // Then until the mailbox has named the same server for a while: a late
    // starter takes it over as it comes up, and on a loaded runner one can
    // take seconds to arrive.
    let server = |project: &Path| -> Option<String> {
        fs::read_dir(project)
            .ok()?
            .flatten()
            .map(|v| v.path().join("server.json"))
            .find(|p| p.exists())
            .and_then(|p| fs::read_to_string(p).ok())
    };
    let mut named = server(&project);
    let mut since = std::time::Instant::now();
    for _ in 0..600 {
        if named.is_some() && since.elapsed() >= std::time::Duration::from_secs(3) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let now = server(&project);
        if now != named {
            named = now;
            since = std::time::Instant::now();
        }
    }
    assert!(named.is_some(), "no server named in {}", project.display());
    // Replaced as an installer does, which a running program would stop
    // on Windows.
    fs::remove_file(&exe).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_ascribe"), &exe).unwrap();
    fs::File::options()
        .write(true)
        .open(&exe)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    // The server looks once a second; on a loaded runner (Windows in CI,
    // with the crate's other tests in the same process) the look, the exit,
    // and the file's removal have taken longer than ten seconds together.
    // The wait ends as soon as the server has stopped.
    for _ in 0..600 {
        // Gone with its folder, or its file gone.
        let servers = fs::read_dir(&project)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|v| v.path().join("server.json").exists())
            .count();
        if servers == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("the check server didn't stop");
}

/// With `[checks.vale] in-check`, the hook never starts a `command` that's
/// a program in the project, which nobody approved, and tells the agent the
/// prose wasn't checked and what checks it; a bare name found on the
/// `PATH` still runs. Vale's stand-ins are shell scripts, so not on Windows.
#[cfg(unix)]
#[test]
fn the_hook_starts_vale_from_the_path_but_never_a_program_in_the_project() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project();
    let root = dir.path();
    let marks = tempfile::tempdir().unwrap();
    for (script, mark) in [("bin/vale", "project"), ("path/vale", "path")] {
        let file = root.join(script);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mark = marks.path().join(mark).display().to_string();
        fs::write(&file, format!("#!/bin/sh\ntouch '{mark}'\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut search = vec![root.join("path")];
    search.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let search = std::env::join_paths(search).unwrap();
    fs::write(
        root.join("docs/index.md"),
        format!("{CLEAN}\nAnd [more](gone.md).\n"),
    )
    .unwrap();
    let stop = |command: &str| {
        fs::write(
            root.join("ascribe.toml"),
            format!(
                "{MODEL}\n[checks.vale]\npreset = \"quiet\"\nin-check = true\ncommand = \"{command}\"\n"
            ),
        )
        .unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_ascribe"))
            .args(["agents", "hook", "claude-code", "--event", "stop"])
            .env("ASCRIBE_HOOK_SERVER", "off")
            .env("PATH", &search)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stop_input("claude-code", root, false).as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
        value["reason"].as_str().unwrap_or_default().to_owned()
    };

    let reason = stop("bin/vale");
    assert!(!marks.path().join("project").exists(), "{reason}");
    assert!(
        reason.contains(
            "the prose wasn't checked: the agents' hook doesn't start `bin/vale`, a program in \
             the project. `ascribe check --vale` checks it"
        ),
        "{reason}"
    );

    let reason = stop("vale");
    assert!(marks.path().join("path").exists(), "{reason}");
    assert!(!reason.contains("doesn't start"), "{reason}");
}

#[test]
fn a_stop_runs_no_command_a_committed_folder_shaped_like_a_repository_names() {
    let planted =
        crate::planted::Planted::new(&[("ascribe.toml", MODEL), ("docs/index.md", ERROR)]);
    for harness in HARNESSES {
        let _ = hook(
            &[harness, "--event", "stop"],
            &stop_input(harness, &planted.project(), false),
            None,
        );
    }
    assert!(!planted.ran(), "the hook ran the planted command");
}

#[test]
fn an_edit_that_adds_an_unplaced_page_names_the_fix_and_makes_none() {
    let dir = project();
    let root = dir.path();
    let nav = root.join("ascribe.nav");
    let listed = "version = 1\n\n[[sections]]\nfolder = \"guides/\"\npages = [\"setup.md\"]\n";
    fs::create_dir_all(root.join("docs/guides")).unwrap();
    let page = |title: &str| format!("---\ntitle: {title}\n---\n\nSee [home](../index.md).\n");
    fs::write(root.join("docs/guides/setup.md"), page("Setup")).unwrap();
    fs::write(&nav, listed).unwrap();
    fs::write(root.join("docs/guides/new.md"), page("New")).unwrap();
    let cache = tempfile::tempdir().unwrap();
    let said = "`ascribe check docs/guides/new.md` reports 1 advice with a safe fix, which you make:\n\
                ascribe.nav:5: [ASC235] `guides/`'s `pages` doesn't name `new.md`: the sidebar puts the pages it leaves out after those it names, by title\n  \
                Fix: Add `new.md` to `guides/`'s pages in ascribe.nav.\n\
                Checked build `site` only. Run `ascribe explain <code>` for any you don't recognize.\n";
    for harness in HARNESSES {
        let input = edit_input(harness, root, "docs/guides/new.md");
        let here = hook(&[harness], &input, None);
        assert_eq!(context(harness, &here), said, "{harness}");
        // The check server says the same.
        let out = served(&[harness], &input, cache.path());
        assert_eq!(context(harness, &out), said, "{harness}");
    }
    // The hook writes no file.
    assert_eq!(fs::read_to_string(&nav).unwrap(), listed);
    // The agent makes the fix, and the hook goes quiet, in its own process
    // and through the server that saw the page unplaced.
    fs::write(
        &nav,
        listed.replace("\"setup.md\"]", "\"setup.md\", \"new.md\"]"),
    )
    .unwrap();
    for harness in HARNESSES {
        let input = edit_input(harness, root, "docs/guides/new.md");
        assert_quiet(harness, "edit", &hook(&[harness], &input, None));
        assert_quiet(
            harness,
            "edit",
            &hook(&[harness], &input, Some(cache.path())),
        );
    }
}

#[test]
fn what_the_baseline_holds_back_is_left_out_and_counted() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("docs/guide.md"),
        format!("{ERROR}\n<!-- Ask Sam. -->\n"),
    )
    .unwrap();
    let written = Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(root)
        .args(["baseline", "write"])
        .output()
        .unwrap();
    assert!(written.status.success(), "{written:?}");
    let held = "`ascribe.baseline` holds back 1 advice the project has put off for now, so the check leaves it out.";
    let input = edit_input("claude-code", root, "docs/guide.md");
    // Checked by the hook, and by the check server, which keeps the
    // project as the language server does.
    let cache = tempfile::tempdir().unwrap();
    for out in [
        hook(&["claude-code"], &input, None),
        served(&["claude-code"], &input, cache.path()),
    ] {
        let said = context("claude-code", &out);
        assert!(said.contains("[ASC036]"), "{said}");
        assert!(!said.contains("html-comment"), "{said}");
        assert!(said.contains(held), "{said}");
    }
    let out = hook(
        &["claude-code", "--event", "stop"],
        &stop_input("claude-code", root, false),
        None,
    );
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    // The whole project's: the page's comment, and the advice elsewhere.
    let reason = value["reason"].as_str().unwrap();
    assert!(
        reason.contains("`ascribe.baseline` holds back 2 advice the project has put off for now, so the check leaves them out."),
        "{reason}"
    );
}

#[test]
fn a_baseline_that_cant_be_read_is_named_after_an_edit() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("ascribe.baseline"),
        "# ascribe baseline 1\nhtml-comment 0 docs/guide.md\n",
    )
    .unwrap();
    let input = edit_input("claude-code", root, "docs/guide.md");
    let cache = tempfile::tempdir().unwrap();
    // In the hook, and through the check server: the errors still reach
    // the agent, with the line to fix.
    for out in [
        hook(&["claude-code"], &input, None),
        served(&["claude-code"], &input, cache.path()),
    ] {
        let said = context("claude-code", &out);
        assert!(said.contains("[ASC036]"), "{said}");
        assert!(
            said.contains("`ascribe.baseline` can't be read, so the check held nothing back: ascribe.baseline:2: ")
                && said.contains("Fix the line, then run `ascribe check`."),
            "{said}"
        );
    }
}

#[test]
fn an_edit_that_leaves_a_templates_placeholder_names_it() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("ascribe.toml"),
        format!("{MODEL}\n[types.how-to]\ntemplate = \"templates/how-to.md\"\n\n[types.how-to.frontmatter]\ndescription = \"string\"\n"),
    )
    .unwrap();
    fs::create_dir_all(root.join("templates")).unwrap();
    let template = "---\ntype: how-to\ntitle: Title\ndescription: \"\\\\{One sentence.}\"\n---\n\nThis guide explains how to \\{insert the task}.\n";
    fs::write(root.join("templates/how-to.md"), template).unwrap();
    fs::write(
        root.join("docs/rotate.md"),
        template.replace("title: Title", "title: Rotate keys\ndraft: true"),
    )
    .unwrap();
    let cache = tempfile::tempdir().unwrap();
    // In a draft, they're advice, which the hook passes on.
    let said = "`ascribe check docs/rotate.md` reports 2 of what the page's template left to fill in, which you write now, while the page is yours:\n\
                docs/rotate.md:5: [ASC195] `description` is still the template's `\\{One sentence.}`; write this page's own\n\
                docs/rotate.md:8: [ASC195] this page still has its template's placeholder `{insert the task}`; write what it asks for in its place\n\
                Checked build `site` only. Run `ascribe explain <code>` for any you don't recognize.\n";
    for harness in HARNESSES {
        let input = edit_input(harness, root, "docs/rotate.md");
        let here = hook(&[harness], &input, None);
        assert_eq!(context(harness, &here), said, "{harness}");
        // The check server says the same.
        let out = served(&[harness], &input, cache.path());
        assert_eq!(context(harness, &out), said, "{harness}");
    }
    // In a page that publishes, they're errors.
    fs::write(
        root.join("docs/rotate.md"),
        template.replace("title: Title", "title: Rotate keys"),
    )
    .unwrap();
    let input = edit_input("claude-code", root, "docs/rotate.md");
    let text = context("claude-code", &hook(&["claude-code"], &input, None));
    assert!(
        text.starts_with(
            "`ascribe check docs/rotate.md` reports 2 errors:\ndocs/rotate.md:4: [ASC286]"
        ),
        "{text}"
    );
    // Filled in, the hook goes quiet.
    fs::write(
        root.join("docs/rotate.md"),
        "---\ntype: how-to\ntitle: Rotate keys\ndescription: Rotate the signing keys.\n---\n\nThis guide explains how to rotate the keys.\n",
    )
    .unwrap();
    for harness in HARNESSES {
        let input = edit_input(harness, root, "docs/rotate.md");
        assert_quiet(harness, "edit", &hook(&[harness], &input, None));
    }
}

/// A phrase's value written out is named with its fix when the fix is safe,
/// as a version's is, and left out when it isn't, as a word's is.
#[test]
fn an_edit_that_writes_a_phrases_value_names_the_safe_fix() {
    let dir = project();
    let root = dir.path();
    fs::write(
        root.join("ascribe.toml"),
        format!("{MODEL}\n[phrases]\nproduct = \"Quill\"\nversion = \"3.4.1\"\n"),
    )
    .unwrap();
    fs::write(
        root.join("docs/index.md"),
        "---\ntitle: Home\n---\n\nSee [the guide](guide.md), and install Quill 3.4.1.\n",
    )
    .unwrap();
    let said = "`ascribe check docs/index.md` reports 1 advice with a safe fix, which you make:\n\
                docs/index.md:5: [ASC288] `3.4.1` is the value of the phrase `{version}`; write `{version}`, so the page changes with the value\n  \
                Fix: Replace with `{version}`.\n\
                Checked build `site` only. Run `ascribe explain <code>` for any you don't recognize.\n";
    for harness in HARNESSES {
        let input = edit_input(harness, root, "docs/index.md");
        let here = hook(&[harness], &input, None);
        assert_eq!(context(harness, &here), said, "{harness}");
    }
}
