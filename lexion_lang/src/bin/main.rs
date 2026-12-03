use std::sync::Arc;

use clap::{Parser, ValueEnum};
use enumflags2::BitFlag;
use lexion_lang::compiler::{EmitTarget, LexionCompiler, LexionCompilerOptions};
use lexion_lang::linker::SystemLinker;
use lexion_lang::{CompilationError, Dump, DumpFlags};
use lexion_lib::miette;
use lexion_lib::miette::{NamedSource, Report};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(long_about = None)]
struct Args {
    filename: String,
    #[arg(long, default_value_t = Dump::empty().into())]
    dump: DumpFlags,
    #[arg(long, default_value_t = String::from("dump"))]
    dump_dir: String,
    #[arg(long, value_enum, default_value_t = EmitArg::Check)]
    emit: EmitArg,
    #[arg(long)]
    output: Option<PathBuf>,
}

struct Invocation {
    filename: String,
    options: LexionCompilerOptions,
    output: Option<PathBuf>,
    /// Link the emitted object into an executable with the system C compiler.
    link: bool,
}

impl Args {
    fn split(self) -> Invocation {
        Invocation {
            filename: self.filename,
            options: LexionCompilerOptions {
                dump_flags: self.dump,
                dump_dir: self.dump_dir.into(),
                emit: self.emit.into(),
                ..LexionCompilerOptions::default()
            },
            output: self.output,
            link: matches!(self.emit, EmitArg::Exe),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum EmitArg {
    Check,
    Asm,
    Elf64,
    /// An ELF64 relocatable object file.
    Obj,
    /// An executable linked from the object file by `$CC` (default `cc`).
    Exe,
}

impl From<EmitArg> for EmitTarget {
    fn from(value: EmitArg) -> Self {
        match value {
            EmitArg::Check => EmitTarget::Check,
            EmitArg::Asm => EmitTarget::X86Assembly,
            EmitArg::Elf64 => EmitTarget::X86Elf64,
            EmitArg::Obj | EmitArg::Exe => EmitTarget::X86Object,
        }
    }
}

fn main() -> miette::Result<()> {
    miette::set_hook(Box::new(|_| {
        Box::new(
            miette::MietteHandlerOpts::new()
                .force_graphical(true)
                .terminal_links(true)
                .context_lines(2)
                .color(true)
                .unicode(true)
                .break_words(true)
                .build(),
        )
    }))
    .expect("failed to initialize logging hook");
    run(Args::parse().split()).map_err(Report::new)
}

fn run(invocation: Invocation) -> Result<(), CompilationError> {
    let Invocation {
        filename,
        options,
        output: output_path,
        link,
    } = invocation;
    if link && output_path.is_none() {
        return Err(CompilationError::OutputRequired);
    }
    let source_code =
        Arc::new(std::fs::read_to_string(filename.as_str()).map_err(CompilationError::IO)?);
    let source = NamedSource::new(filename.as_str(), source_code);
    match LexionCompiler::new(options).exec(source) {
        Ok(output) => {
            if !output.diagnostics.is_empty() {
                println!("{:?}", Report::new(output.diagnostics));
            }
            if let Some(assembly) = output.assembly {
                match output_path.as_ref() {
                    Some(path) => write_output(path, assembly.as_str())?,
                    None => println!("{assembly}"),
                }
            }
            if let Some(executable) = output.executable {
                let Some(path) = output_path.as_ref() else {
                    return Err(CompilationError::OutputRequired);
                };
                write_output(path, executable.as_bytes())?;
            }
            if let Some(object) = output.object {
                let Some(path) = output_path.as_ref() else {
                    return Err(CompilationError::OutputRequired);
                };
                if link {
                    link_executable(path, object.as_bytes())?;
                } else {
                    write_output(path, object.as_bytes())?;
                }
            }
            Ok(())
        }
        Err(list) => {
            if !list.is_empty() {
                println!("{:?}", Report::new(list));
            }
            Err(CompilationError::CompilationFailed)
        }
    }
}

fn write_output(path: &Path, content: impl AsRef<[u8]>) -> Result<(), CompilationError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(CompilationError::IO)?;
    }
    std::fs::write(path, content).map_err(CompilationError::IO)
}

/// Writes the object next to nothing the user owns, links it with `$CC` (or
/// `cc`), and marks the result executable.
fn link_executable(path: &Path, object: &[u8]) -> Result<(), CompilationError> {
    let mut object_path = std::env::temp_dir();
    object_path.push(format!(
        "lexion-{}-{}.o",
        std::process::id(),
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    write_output(&object_path, object)?;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(CompilationError::IO)?;
    }
    let linked = SystemLinker::from_env().link(&object_path, path);
    let _ = std::fs::remove_file(&object_path);
    linked?;
    set_executable(path)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), CompilationError> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = std::fs::metadata(path)
        .map_err(CompilationError::IO)?
        .permissions();
    permissions.set_mode(permissions.mode() | 0o111);
    std::fs::set_permissions(path, permissions).map_err(CompilationError::IO)
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), CompilationError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_assembly_emit_mode() {
        let invocation = Args::parse_from([
            "lexion",
            "--emit",
            "asm",
            "--output",
            "target/test-dumps/out.s",
            "tests/fixtures/backend/x86_return_arithmetic.lex",
        ])
        .split();

        assert_eq!(invocation.options.emit, EmitTarget::X86Assembly);
        assert_eq!(
            invocation.output,
            Some(PathBuf::from("target/test-dumps/out.s"))
        );
        assert!(!invocation.link);
    }

    #[test]
    fn parses_elf64_emit_mode() {
        let invocation = Args::parse_from([
            "lexion",
            "--emit",
            "elf64",
            "--output",
            "target/test-dumps/out",
            "tests/fixtures/backend/x86_exit_status.lex",
        ])
        .split();

        assert_eq!(invocation.options.emit, EmitTarget::X86Elf64);
        assert_eq!(
            invocation.output,
            Some(PathBuf::from("target/test-dumps/out"))
        );
        assert!(!invocation.link);
    }

    #[test]
    fn parses_object_emit_mode() {
        let invocation = Args::parse_from([
            "lexion",
            "--emit",
            "obj",
            "--output",
            "target/test-dumps/out.o",
            "tests/fixtures/backend/x86_exit_status.lex",
        ])
        .split();

        assert_eq!(invocation.options.emit, EmitTarget::X86Object);
        assert!(!invocation.link);
    }

    #[test]
    fn parses_executable_emit_mode_as_linked_object() {
        let invocation = Args::parse_from([
            "lexion",
            "--emit",
            "exe",
            "--output",
            "target/test-dumps/out",
            "tests/fixtures/backend/x86_exit_status.lex",
        ])
        .split();

        assert_eq!(invocation.options.emit, EmitTarget::X86Object);
        assert!(invocation.link);
    }

    #[test]
    fn executable_emit_mode_requires_output() {
        let invocation = Args::parse_from([
            "lexion",
            "--emit",
            "exe",
            "tests/fixtures/backend/x86_exit_status.lex",
        ])
        .split();

        assert!(matches!(
            run(invocation),
            Err(CompilationError::OutputRequired)
        ));
    }
}
