//! Run fixtures: every `tests/fixtures/run/*.lex` program is compiled through
//! the CLI with `--emit exe`, executed, and its stdout, stderr and exit code
//! are snapshotted as `snapshots/run_fixtures__run_fixture@<file>.snap`.
//!
//! Add a run fixture by dropping a `.lex` file in `tests/fixtures/run/` and
//! accepting its new snapshot.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn run_fixture() {
    insta::glob!("fixtures/run/*.lex", |path| {
        insta::assert_snapshot!(run_fixture_report(path));
    });
}

fn run_fixture_report(fixture: &Path) -> String {
    let executable = compile_executable(fixture);
    let output = Command::new(&executable)
        .output()
        .unwrap_or_else(|err| panic!("failed to run {}: {err}", executable.display()));
    let _ = std::fs::remove_file(&executable);

    let exit = match output.status.code() {
        Some(code) => format!("exit code: {code}"),
        None => format!("terminated: {}", output.status),
    };
    format!(
        "{exit}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn compile_executable(fixture: &Path) -> PathBuf {
    let name = fixture
        .file_stem()
        .expect("run fixture has a file name")
        .to_string_lossy();
    let executable = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("run_fixtures")
        .join(name.as_ref());
    let output = Command::new(env!("CARGO_BIN_EXE_main"))
        .arg(fixture)
        .arg("--emit")
        .arg("exe")
        .arg("--output")
        .arg(&executable)
        .output()
        .expect("failed to run compiler");
    assert!(
        output.status.success(),
        "failed to compile {}:\n{}{}",
        fixture.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    executable
}
