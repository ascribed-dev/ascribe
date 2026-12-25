//! `ascribe observe`, by running the binary in temporary folders of code:
//! what it says before it runs anything, the observation it writes when the
//! test passes, that a failing test writes nothing and leaves the old
//! observation as it was, its JSON, and what it exits with when it can't
//! run; and that, with no terminal on standard input, it doesn't ask, and
//! runs nothing unless given `--yes`; and the outputs of `[[output]]`
//! commands it saves, what it records of them, that a command that ends
//! otherwise than expected, or prints nothing, writes nothing, and what
//! `--check` says of a saved output. The commands are ones `sh` and `cmd`
//! both run.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use ascribe_model::examples::Observation;
use serde_json::Value;

fn ascribe(dir: &Path, args: &[&str]) -> Output {
    // The folder isn't a repository, so a run that writes passes the git
    // guard with `--force`; `guard.rs` tests the guard.
    let writes = !args.iter().any(|a| matches!(*a, "--check" | "--dry-run"));
    Command::new(env!("CARGO_BIN_EXE_ascribe"))
        .current_dir(dir)
        .args(args)
        .args(writes.then_some("--force"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run ascribe")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn code_of(output: &Output) -> i32 {
    output.status.code().expect("exited with a code")
}

/// A folder of code whose config runs `test`, with one example written with
/// CRLF line endings and a file that isn't an example.
fn folder(test: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        format!(
            "include = [\"examples/**\"]\nignore = [\"examples/skip.ts\"]\ntest = \"{test}\"\n\n[environment]\ntool = {{ label = \"Tool\", command = \"echo v1.2.3\" }}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("examples/nested")).unwrap();
    fs::write(dir.path().join("examples/a.ts"), "a();\r\n").unwrap();
    fs::write(dir.path().join("examples/nested/b.txt"), "b\n").unwrap();
    fs::write(dir.path().join("examples/skip.ts"), "skip\n").unwrap();
    fs::write(dir.path().join("helper.ts"), "helper\n").unwrap();
    dir
}

const OBSERVATION: &str = "examples.observations/default.toml";

#[test]
fn a_passing_test_writes_what_it_passed_and_where() {
    let dir = folder("exit 0");
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    };
    assert_eq!(
        stdout(&output),
        format!(
            "Running the commands in ascribe.examples.toml:\n  test         exit 0\n  environment  echo v1.2.3\n\
             exit 0 passed.\nWrote {OBSERVATION}: 2 files, Tool 1.2.3 on {os}.\n"
        )
    );
    let text = fs::read_to_string(dir.path().join(OBSERVATION)).unwrap();
    let observation = Observation::parse(&text).unwrap();
    assert_eq!(observation.command.as_deref(), Some("exit 0"));
    assert_eq!(observation.value("tool"), Some("v1.2.3"));
    assert_eq!(observation.value("os"), Some(std::env::consts::OS));
    let files: Vec<&str> = observation.files.keys().map(String::as_str).collect();
    assert_eq!(files, ["examples/a.ts", "examples/nested/b.txt"]);
    // CRLF is read as LF.
    assert_eq!(
        observation.files["examples/a.ts"],
        ascribe_model::example_hash(b"a();\n")
    );
    // A second run writes the same file.
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    assert_eq!(
        fs::read_to_string(dir.path().join(OBSERVATION)).unwrap(),
        text
    );
}

/// Standard input here isn't a terminal, as in CI, a hook, or an agent's
/// shell: nobody is there to answer, so it lists the commands and runs
/// nothing without `--yes`, and with it runs them without asking. The
/// question itself is tested in `src/commands/observe.rs`.
#[test]
fn without_a_terminal_it_runs_nothing_unless_given_yes() {
    let dir = folder("echo ran > ran");
    let output = ascribe(dir.path(), &["observe"]);
    assert_eq!(code_of(&output), 2, "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("The commands in ascribe.examples.toml:\n"),
        "{}",
        stdout(&output)
    );
    assert!(stderr(&output).contains("`--yes`"), "{}", stderr(&output));
    assert!(!stderr(&output).contains("Run them?"));
    assert!(!dir.path().join("ran").exists());
    assert!(!dir.path().join(OBSERVATION).exists());

    // `--check` runs nothing, so it needs no `--yes`, and gives none: the
    // run after it still refuses.
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 1, "{}", stderr(&output));
    assert_eq!(code_of(&ascribe(dir.path(), &["observe"])), 2);

    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("Running the commands in ascribe.examples.toml:\n"),
        "{}",
        stdout(&output)
    );
    assert!(!stderr(&output).contains("Run them?"));
    assert!(dir.path().join("ran").exists());
    assert!(dir.path().join(OBSERVATION).exists());
}

/// A link to a folder `include` matches, as pnpm's `node_modules` is full
/// of, is skipped, and a link to a file is read where it leads.
#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_skipped() {
    let dir = folder("exit 0");
    fs::create_dir_all(dir.path().join("other")).unwrap();
    fs::write(dir.path().join("other/c.ts"), "c\n").unwrap();
    std::os::unix::fs::symlink("../other", dir.path().join("examples/linked")).unwrap();
    std::os::unix::fs::symlink("../helper.ts", dir.path().join("examples/helper.ts")).unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let text = fs::read_to_string(dir.path().join(OBSERVATION)).unwrap();
    let observation = Observation::parse(&text).unwrap();
    let files: Vec<&str> = observation.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "examples/a.ts",
            "examples/helper.ts",
            "examples/nested/b.txt"
        ]
    );
}

#[test]
fn a_failing_test_writes_nothing_and_exits_1() {
    let dir = folder("exit 0");
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    let before = fs::read(dir.path().join(OBSERVATION)).unwrap();
    fs::write(dir.path().join("examples/a.ts"), "changed();\n").unwrap();
    let config = fs::read_to_string(dir.path().join("ascribe.examples.toml")).unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        config.replace("exit 0", "exit 3"),
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 1);
    assert!(
        stderr(&output).contains("exit 3 failed (exit code 3); nothing was written"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(dir.path().join(OBSERVATION)).unwrap(), before);
    let leftovers: Vec<_> = fs::read_dir(dir.path().join("examples.observations"))
        .unwrap()
        .collect();
    assert_eq!(leftovers.len(), 1);
}

#[test]
fn json_has_the_commands_the_environment_and_the_files() {
    let dir = folder("exit 0");
    let output = ascribe(dir.path(), &["observe", "--yes", "--format", "json"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["config"], "ascribe.examples.toml");
    assert_eq!(json["environment"][0]["key"], "tool");
    assert_eq!(json["environment"][0]["kept"], "v1.2.3");
    assert_eq!(json["test"]["passed"], true);
    assert_eq!(json["test"]["exit_code"], 0);
    assert_eq!(json["observation"], OBSERVATION);
    assert_eq!(json["recorded"]["tool"], "v1.2.3");
    assert!(json["files"]["examples/a.ts"].is_string());
    assert!(
        json["tested"]
            .as_str()
            .unwrap()
            .starts_with("Tool 1.2.3 on ")
    );

    let failing = folder("exit 1");
    let output = ascribe(failing.path(), &["observe", "--yes", "--format", "json"]);
    assert_eq!(code_of(&output), 1);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["test"]["passed"], false);
    assert_eq!(json["observation"], Value::Null);
}

#[test]
fn it_runs_only_the_config_in_its_own_folder() {
    let dir = folder("exit 0");
    let output = ascribe(&dir.path().join("examples"), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 2);
    assert!(
        stderr(&output).contains("there's no ascribe.examples.toml in this folder"),
        "{}",
        stderr(&output)
    );
    assert!(!dir.path().join(OBSERVATION).exists());
}

#[test]
fn it_warns_when_no_source_of_the_project_above_reads_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let model =
        "spec = \"0.1\"\n\n[sources.code]\npath = \".\"\ninclude = [\"src/**\", \"examples/**\"]\n";
    fs::write(dir.path().join("ascribe.toml"), model).unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    let examples = dir.path().join("examples");
    fs::create_dir_all(&examples).unwrap();
    fs::write(
        examples.join("ascribe.examples.toml"),
        "include = [\"*.ts\"]\ntest = \"exit 0\"\n",
    )
    .unwrap();
    fs::write(examples.join("a.ts"), "a();\n").unwrap();

    // The observation is written, and the warning says why no page shows it.
    let output = ascribe(&examples, &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert!(examples.join(OBSERVATION).exists());
    assert_eq!(
        stderr(&output),
        "warning: [ASC285] `examples/ascribe.examples.toml` is below the root of source `code`, `.`, and only the `ascribe.examples.toml` at a source's root is read, so no page says what its examples were tested with; declare a source with `path = \"examples\"`, or move the file to `.`\n"
    );

    // Not with the check turned off.
    let off = format!("{model}\n[checks]\nexamples-config-unread = \"off\"\n");
    fs::write(dir.path().join("ascribe.toml"), off).unwrap();
    let output = ascribe(&examples, &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0);
    assert_eq!(stderr(&output), "");

    // Nor once a source's root is the folder.
    let declared = format!("{model}\n[sources.ex]\npath = \"examples\"\n");
    fs::write(dir.path().join("ascribe.toml"), declared).unwrap();
    let output = ascribe(&examples, &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0);
    assert_eq!(stderr(&output), "");
}

#[test]
fn a_config_that_cant_be_read_or_an_environment_that_cant_be_noted_is_2() {
    let dir = folder("exit 0");
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "include = []\ntest = \"exit 0\"\n",
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 2);
    assert_eq!(
        stderr(&output),
        "error: ascribe.examples.toml:1:11: `include` is empty, so no file is an example\n"
    );

    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "include = [\"**\"]\ntest = \"exit 0\"\n[environment]\ntool = { command = \"exit 4\" }\n",
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 2);
    assert!(stderr(&output).contains("`exit 4` failed (exit code 4)"));
    assert!(!dir.path().join(OBSERVATION).exists());
}

#[test]
fn a_name_writes_an_observation_of_its_own() {
    let dir = folder("exit 0");
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    let default = fs::read(dir.path().join(OBSERVATION)).unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes", "--name", "node-22"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert!(
        stdout(&output)
            .contains("Wrote examples.observations/node-22.toml: 2 files, Tool 1.2.3 on "),
        "{}",
        stdout(&output)
    );
    // A new observation says nothing about one it replaces, and the other is
    // as it was.
    assert!(!stdout(&output).contains("Since"), "{}", stdout(&output));
    assert_eq!(fs::read(dir.path().join(OBSERVATION)).unwrap(), default);
    assert!(
        dir.path()
            .join("examples.observations/node-22.toml")
            .exists()
    );

    for name in ["Node", "node_22", "../x", "x-", ""] {
        let output = ascribe(dir.path(), &["observe", "--yes", "--name", name]);
        assert_eq!(code_of(&output), 2, "{name}");
        assert!(
            stderr(&output).contains("isn't an observation's name"),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn a_run_says_what_changed_since_the_observation_it_replaces() {
    let dir = folder("exit 0");
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert!(
        stdout(&output).ends_with("Nothing changed since the observation it replaces.\n"),
        "{}",
        stdout(&output)
    );

    fs::write(dir.path().join("examples/a.ts"), "changed();\n").unwrap();
    fs::remove_file(dir.path().join("examples/nested/b.txt")).unwrap();
    fs::write(dir.path().join("examples/c.ts"), "c();\n").unwrap();
    let config = fs::read_to_string(dir.path().join("ascribe.examples.toml")).unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        config.replace("echo v1.2.3", "echo v1.3.0"),
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with(
            "Since the observation it replaces: added examples/c.ts; removed examples/nested/b.txt; changed examples/a.ts; tool was v1.2.3, now v1.3.0.\n"
        ),
        "{}",
        stdout(&output)
    );

    let config = fs::read_to_string(dir.path().join("ascribe.examples.toml")).unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        config.replace("echo v1.3.0", "echo v1.4.0"),
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes", "--format", "json"]);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        json["changes"],
        serde_json::json!({
            "added": [],
            "removed": [],
            "changed": [],
            "environment": [{ "key": "tool", "was": "v1.3.0", "now": "v1.4.0" }],
            "outputs": [],
        })
    );
    assert_eq!(json["check"], false);
}

/// `--check` starts no program: the config's `test` and its environment
/// command would both fail if they ran.
#[test]
fn check_runs_nothing_and_says_whether_the_observation_is_stale() {
    let dir = folder("exit 0");
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 1);
    assert_eq!(
        stdout(&output),
        "There's no examples.observations/default.toml, so no test run has covered the examples. Run `ascribe observe` here to test them.\n"
    );
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "include = [\"examples/**\"]\nignore = [\"examples/skip.ts\"]\ntest = \"exit 7\"\n\n[environment]\ntool = { command = \"exit 8\" }\n",
    )
    .unwrap();

    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "examples.observations/default.toml is current: 2 files as observed.\n"
    );
    assert_eq!(stderr(&output), "");

    // A change only to line endings isn't one.
    fs::write(dir.path().join("examples/a.ts"), "a();\n").unwrap();
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--check"])), 0);

    fs::write(dir.path().join("examples/a.ts"), "changed();\n").unwrap();
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 1);
    // The observation's hashes as a unified diff, then what's stale.
    let said = stdout(&output);
    assert!(
        said.starts_with(
            "--- a/examples.observations/default.toml\n+++ b/examples.observations/default.toml\n@@ "
        ),
        "{said}"
    );
    assert!(said.contains("\n-\"examples/a.ts\" = "), "{said}");
    assert!(said.contains("\n+\"examples/a.ts\" = "), "{said}");
    assert!(
        said.ends_with(
            "examples.observations/default.toml is stale: changed examples/a.ts. Run `ascribe observe` here to test the examples again.\n"
        ),
        "{said}"
    );
    let output = ascribe(dir.path(), &["observe", "--check", "--format", "json"]);
    assert_eq!(code_of(&output), 1);
    let json: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["check"], true);
    assert_eq!(json["current"], false);
    assert_eq!(json["test"], Value::Null);
    assert_eq!(json["changes"]["changed"][0], "examples/a.ts");

    // The name it compares is the one given.
    let output = ascribe(dir.path(), &["observe", "--check", "--name", "node-22"]);
    assert_eq!(code_of(&output), 1);
    assert!(
        stdout(&output).contains("Run `ascribe observe --name node-22` here"),
        "{}",
        stdout(&output)
    );
}

/// A folder whose config saves two outputs and has no test and no
/// `include`: one made from `src/`, and one of a command that's expected to
/// fail.
fn outputs_folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "[[output]]\ncommand = \"echo hello\"\nto = \"out/hello.txt\"\nfrom = [\"src/**\"]\n\n\
         [[output]]\ncommand = \"echo refused&& exit 1\"\nto = \"out/refused.txt\"\nstatus = 1\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/cli.rs"), "cli\n").unwrap();
    dir
}

/// A saved output's text, with the line ending `cmd`'s `echo` gives read as
/// LF.
fn saved(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn outputs_are_saved_and_recorded() {
    let dir = outputs_folder();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    };
    assert_eq!(
        stdout(&output),
        format!(
            "Running the commands in ascribe.examples.toml:\n  output       echo hello\n  output       echo refused&& exit 1\n\
             Saved what echo hello printed to out/hello.txt.\n\
             Saved what echo refused&& exit 1 printed to out/refused.txt.\n\
             Wrote {OBSERVATION}: 2 files, {os}.\n"
        )
    );
    assert_eq!(saved(dir.path(), "out/hello.txt"), "hello\n");
    assert_eq!(saved(dir.path(), "out/refused.txt"), "refused\n");

    let text = fs::read_to_string(dir.path().join(OBSERVATION)).unwrap();
    let observation = Observation::parse(&text).unwrap();
    assert!(text.contains("\nversion = 2\n"), "{text}");
    assert_eq!(observation.command, None);
    let files: Vec<&str> = observation.files.keys().map(String::as_str).collect();
    assert_eq!(files, ["out/hello.txt", "out/refused.txt"]);
    assert_eq!(
        observation.files["out/hello.txt"],
        ascribe_model::example_hash(b"hello\n")
    );
    let hello = &observation.outputs["out/hello.txt"];
    assert_eq!(hello.command, "echo hello");
    assert_eq!(hello.status, 0);
    assert_eq!(
        hello.from.keys().map(String::as_str).collect::<Vec<_>>(),
        ["src/cli.rs"]
    );
    assert_eq!(observation.outputs["out/refused.txt"].status, 1);
    assert!(observation.outputs["out/refused.txt"].from.is_empty());

    // Saved again, they're the same, and so is the observation.
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    assert!(
        stdout(&output).ends_with("Nothing changed since the observation it replaces.\n"),
        "{}",
        stdout(&output)
    );
    assert_eq!(
        fs::read_to_string(dir.path().join(OBSERVATION)).unwrap(),
        text
    );

    let output = ascribe(dir.path(), &["observe", "--format", "json", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["test"], Value::Null);
    assert_eq!(report["outputs"][0]["to"], "out/hello.txt");
    assert_eq!(report["outputs"][0]["passed"], true);
    assert_eq!(report["outputs"][1]["status"], 1);
    assert_eq!(report["outputs"][1]["exit_code"], 1);
}

#[test]
fn without_yes_no_output_command_runs() {
    let dir = outputs_folder();
    let output = ascribe(dir.path(), &["observe"]);
    assert_eq!(code_of(&output), 2, "{}", stderr(&output));
    assert!(
        stdout(&output).contains("  output       echo hello\n"),
        "{}",
        stdout(&output)
    );
    assert!(!dir.path().join("out").exists());
    assert!(!dir.path().join(OBSERVATION).exists());
}

#[test]
fn an_output_that_ends_otherwise_or_prints_nothing_writes_nothing() {
    let dir = outputs_folder();
    let config = |second: &str| {
        fs::write(
            dir.path().join("ascribe.examples.toml"),
            format!(
                "test = \"exit 0\"\n[[output]]\ncommand = \"echo first\"\nto = \"out/first.txt\"\n\n[[output]]\n{second}"
            ),
        )
        .unwrap();
    };

    config("command = \"echo second\"\nto = \"out/second.txt\"\nstatus = 2\n");
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 1, "{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        "echo second ended with exit code 0, not exit code 2, which its `[[output]]` expects; nothing was written, and the old observation and outputs are as they were.\n"
    );
    // The first ran as expected, and isn't written either.
    assert!(!dir.path().join("out").exists());
    assert!(!dir.path().join(OBSERVATION).exists());

    config("command = \"exit 0\"\nto = \"out/second.txt\"\n");
    let output = ascribe(dir.path(), &["observe", "--yes", "--format", "json"]);
    assert_eq!(code_of(&output), 1, "{}", stderr(&output));
    assert!(
        stderr(&output).contains("exit 0 printed nothing on standard output; add `2>&1`"),
        "{}",
        stderr(&output)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["outputs"][1]["passed"], false);
    assert_eq!(report["written"], false);
    assert!(!dir.path().join("out").exists());
    assert!(!dir.path().join(OBSERVATION).exists());

    // A failing test stops the run before any output command.
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "test = \"exit 3\"\n[[output]]\ncommand = \"echo ran> ran\"\nto = \"out/a.txt\"\n",
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 1, "{}", stderr(&output));
    assert!(!dir.path().join("ran").exists());

    // A `from` that matches no file is a mistake in the config.
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "[[output]]\ncommand = \"echo a\"\nto = \"out/a.txt\"\nfrom = [\"lib/**\"]\n",
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 2, "{}", stderr(&output));
    assert!(
        stderr(&output)
            .contains("`lib/**` in the `from` of the output saved to out/a.txt matches no file"),
        "{}",
        stderr(&output)
    );
    assert!(!dir.path().join("out").exists());

    // Neither a test nor an output.
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        "include = [\"**\"]\n",
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--yes"]);
    assert_eq!(code_of(&output), 2);
    assert_eq!(
        stderr(&output),
        "error: ascribe.examples.toml has no `test`, the line of shell that tests the examples, and no `[[output]]`, a command whose output it saves\n"
    );
}

#[test]
fn check_says_when_a_saved_output_is_stale() {
    let dir = outputs_folder();
    // Before any run, there's no observation.
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--check"])), 1);
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 0, "{}", stdout(&output));
    assert_eq!(
        stdout(&output),
        format!("{OBSERVATION} is current: 2 files as observed.\n")
    );

    // A file the output is made from changes, and nothing runs.
    fs::write(dir.path().join("src/cli.rs"), "cli, changed\n").unwrap();
    fs::write(dir.path().join("src/new.rs"), "new\n").unwrap();
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 1, "{}", stdout(&output));
    assert!(
        stdout(&output).ends_with(&format!(
            "{OBSERVATION} is stale: src/cli.rs, src/new.rs changed, which out/hello.txt is made from. Run `ascribe observe` here to test the examples again.\n"
        )),
        "{}",
        stdout(&output)
    );
    let output = ascribe(dir.path(), &["observe", "--check", "--format", "json"]);
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["current"], false);
    assert_eq!(
        report["changes"]["outputs"],
        serde_json::json!([{ "to": "out/hello.txt", "change": "from", "files": ["src/cli.rs", "src/new.rs"] }])
    );

    // A saved output that's gone, or edited by hand, or whose command
    // changed.
    assert_eq!(code_of(&ascribe(dir.path(), &["observe", "--yes"])), 0);
    fs::remove_file(dir.path().join("out/refused.txt")).unwrap();
    fs::write(dir.path().join("out/hello.txt"), "edited\n").unwrap();
    let text = fs::read_to_string(dir.path().join("ascribe.examples.toml")).unwrap();
    fs::write(
        dir.path().join("ascribe.examples.toml"),
        text.replace("echo hello", "echo hi"),
    )
    .unwrap();
    let output = ascribe(dir.path(), &["observe", "--check"]);
    assert_eq!(code_of(&output), 1, "{}", stdout(&output));
    assert!(
        stdout(&output).ends_with(&format!(
            "{OBSERVATION} is stale: changed out/hello.txt; out/hello.txt's command or status changed; out/refused.txt isn't there. Run `ascribe observe` here to test the examples again.\n"
        )),
        "{}",
        stdout(&output)
    );
}

/// A page shows a saved output as it does any tested example: with nothing
/// to report while it's current, and `example-stale`, naming the file it's
/// made from, once that changes.
#[test]
fn a_page_shows_a_saved_output_as_a_tested_example() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("ascribe.toml"),
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n\n[sources.code]\npath = \"code\"\n\n[checks]\npage-opening-missing = \"off\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(
        dir.path().join("docs/index.md"),
        "---\ntitle: Help\n---\n\n@snippet {lang=text}: code:out/hello.txt\n",
    )
    .unwrap();
    let code = dir.path().join("code");
    fs::create_dir_all(code.join("src")).unwrap();
    fs::write(code.join("src/cli.rs"), "cli\n").unwrap();
    fs::write(
        code.join("ascribe.examples.toml"),
        "[[output]]\ncommand = \"echo hello\"\nto = \"out/hello.txt\"\nfrom = [\"src/**\"]\n",
    )
    .unwrap();
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_ascribe"))
            .current_dir(dir.path())
            .args(["check", "--format", "concise"])
            .env("NO_COLOR", "1")
            .output()
            .expect("run ascribe")
    };

    let output = ascribe(&code, &["observe", "--yes"]);
    assert_eq!(code_of(&output), 0, "{}", stderr(&output));
    let output = check();
    assert!(!stdout(&output).contains("example-"), "{}", stdout(&output));
    assert_eq!(code_of(&output), 0, "{}", stdout(&output));

    fs::write(code.join("src/cli.rs"), "cli, changed\n").unwrap();
    let output = check();
    assert!(
        stdout(&output).contains(
            "`code:out/hello.txt` is a saved output, and `src/cli.rs`, which it's made from, changed after it was saved, so the page doesn't say what it was tested with; run `ascribe observe` in `code` to save it again"
        ),
        "{}",
        stdout(&output)
    );
}
