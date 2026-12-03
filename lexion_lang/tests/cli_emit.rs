use std::process::Command;

#[test]
fn cli_emit_asm_writes_assembly_output_file() {
    let output_path = std::path::Path::new("target/test-dumps/cli_emit_asm/main.s");
    if output_path.exists() {
        std::fs::remove_file(output_path).unwrap();
    }

    let status = Command::new(env!("CARGO_BIN_EXE_main"))
        .arg("tests/fixtures/backend/x86_return_arithmetic.lex")
        .arg("--emit")
        .arg("asm")
        .arg("--output")
        .arg(output_path)
        .status()
        .expect("failed to run compiler");

    assert!(status.success());
    let assembly = std::fs::read_to_string(output_path).unwrap();
    assert!(assembly.contains(".global main"));
    assert!(assembly.contains("#     return value - 4;"));
}

fn compiler() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_main"));
    command.env("NO_COLOR", "1");
    command
}

#[test]
fn cli_emit_obj_writes_relocatable_object() {
    let output_path = std::path::Path::new("target/test-dumps/cli_emit_obj/main.o");
    if output_path.exists() {
        std::fs::remove_file(output_path).unwrap();
    }

    let status = compiler()
        .arg("tests/fixtures/backend/x86_function_call.lex")
        .arg("--emit")
        .arg("obj")
        .arg("--output")
        .arg(output_path)
        .status()
        .expect("failed to run compiler");

    assert!(status.success());
    let object = std::fs::read(output_path).unwrap();
    assert_eq!(&object[0..4], b"\x7FELF");
    assert_eq!(u16::from_le_bytes([object[16], object[17]]), 1);
}

#[test]
fn cli_emit_exe_requires_output() {
    let output = compiler()
        .arg("tests/fixtures/backend/x86_exit_status.lex")
        .arg("--emit")
        .arg("exe")
        .output()
        .expect("failed to run compiler");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--output"));
}

#[test]
fn cli_emit_exe_reports_missing_c_compiler() {
    let output = compiler()
        .env("CC", "lexion-missing-cc")
        .arg("tests/fixtures/backend/x86_exit_status.lex")
        .arg("--emit")
        .arg("exe")
        .arg("--output")
        .arg("target/test-dumps/cli_emit_exe_missing_cc/main")
        .output()
        .expect("failed to run compiler");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("lexion-missing-cc"), "{stderr}");
    assert!(stderr.contains("not found"), "{stderr}");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn cli_emit_exe_reports_linker_output_on_link_failure() {
    let output = compiler()
        .env_remove("CC")
        .arg("tests/fixtures/backend/x86_object_without_main.lex")
        .arg("--emit")
        .arg("exe")
        .arg("--output")
        .arg("target/test-dumps/cli_emit_exe_link_failure/main")
        .output()
        .expect("failed to run compiler");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("linking with `cc` failed"), "{stderr}");
    assert!(stderr.contains("main"), "{stderr}");
    assert!(stderr.contains("undefined reference"), "{stderr}");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn cli_emit_exe_writes_executable_file() {
    use std::os::unix::fs::PermissionsExt;

    let output_path = std::path::Path::new("target/test-dumps/cli_emit_exe/main");
    if output_path.exists() {
        std::fs::remove_file(output_path).unwrap();
    }

    let status = compiler()
        .env_remove("CC")
        .arg("tests/fixtures/backend/x86_function_call.lex")
        .arg("--emit")
        .arg("exe")
        .arg("--output")
        .arg(output_path)
        .status()
        .expect("failed to run compiler");

    assert!(status.success());
    let mode = std::fs::metadata(output_path).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111);
    let status = Command::new(output_path).status().unwrap();
    assert_eq!(status.code(), Some(9));
}
