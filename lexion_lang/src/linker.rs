//! Links relocatable objects into executables with the system C compiler.

use lexion_lib::miette;
use lexion_lib::miette::Diagnostic;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use thiserror::Error;

/// The environment variable naming the C compiler used as the linker driver.
pub const CC_ENV: &str = "CC";
/// The C compiler used when `$CC` is unset or empty.
pub const DEFAULT_CC: &str = "cc";

#[derive(Debug, Error, Diagnostic)]
pub enum LinkError {
    #[error("C compiler `{compiler}` was not found: {source}")]
    #[diagnostic(help("install a C toolchain or set $CC to a C compiler"))]
    CompilerNotFound {
        compiler: String,
        #[source]
        source: io::Error,
    },
    #[error("failed to run C compiler `{compiler}`: {source}")]
    CompilerFailedToStart {
        compiler: String,
        #[source]
        source: io::Error,
    },
    #[error("linking with `{compiler}` failed ({status})\nlinker output:\n{output}")]
    LinkFailed {
        compiler: String,
        status: ExitStatus,
        output: String,
    },
}

/// A C compiler driver, `$CC` or `cc`, invoked as `<cc> <object> -o <output>`.
///
/// `$CC` may carry leading arguments separated by whitespace, such as
/// `gcc -no-pie`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemLinker {
    program: String,
    args: Vec<String>,
}

impl SystemLinker {
    pub fn new(command: &str) -> Self {
        let mut parts = command.split_whitespace().map(String::from);
        let program = parts.next().unwrap_or_else(|| String::from(DEFAULT_CC));
        Self {
            program,
            args: parts.collect(),
        }
    }

    /// The linker named by `$CC`, falling back to `cc`.
    pub fn from_env() -> Self {
        let command = std::env::var_os(CC_ENV)
            .map(|value| value.to_string_lossy().into_owned())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| String::from(DEFAULT_CC));
        Self::new(command.as_str())
    }

    pub fn program(&self) -> &str {
        self.program.as_str()
    }

    pub fn link(&self, object: &Path, output: &Path) -> Result<(), LinkError> {
        let result = Command::new(&self.program)
            .args(&self.args)
            .arg(object)
            .arg("-o")
            .arg(output)
            .output();
        let result = match result {
            Ok(result) => result,
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Err(LinkError::CompilerNotFound {
                    compiler: self.program.clone(),
                    source,
                });
            }
            Err(source) => {
                return Err(LinkError::CompilerFailedToStart {
                    compiler: self.program.clone(),
                    source,
                });
            }
        };
        if result.status.success() {
            return Ok(());
        }
        let mut output = String::from_utf8_lossy(&result.stderr).into_owned();
        output.push_str(&String::from_utf8_lossy(&result.stdout));
        Err(LinkError::LinkFailed {
            compiler: self.program.clone(),
            status: result.status,
            output: output.trim_end().to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_compiler_command_into_program_and_arguments() {
        let linker = SystemLinker::new("gcc -no-pie");

        assert_eq!(linker.program(), "gcc");
        assert_eq!(linker.args, vec![String::from("-no-pie")]);
    }

    #[test]
    fn empty_compiler_command_falls_back_to_cc() {
        assert_eq!(SystemLinker::new("  ").program(), DEFAULT_CC);
    }

    #[test]
    fn missing_compiler_is_reported_by_name() {
        let error = SystemLinker::new("lexion-missing-cc")
            .link(Path::new("missing.o"), Path::new("missing"))
            .unwrap_err();

        assert!(matches!(error, LinkError::CompilerNotFound { .. }));
        assert!(error.to_string().contains("lexion-missing-cc"));
    }
}
