# Testing On Linux

Some `lexion_lang` tests compile a program to an x86-64 ELF executable, run it,
and check its exit code. They are gated on
`#[cfg(all(target_os = "linux", target_arch = "x86_64"))]`, so a native
Windows `cargo test` compiles them out. Run the full suite on Linux before
opening a pull request that touches the backend, ELF writer, or anything a
compiled program depends on.

## From Windows Through WSL

Run this from the root of any checkout or worktree:

```sh
wsl.exe -e bash scripts/wsl-test.sh
```

- It runs `cargo test --workspace` in the default WSL distribution and exits
  with cargo's exit code, so Windows tools see a failing suite as a failure.
- Extra arguments go to `cargo test`, for example
  `wsl.exe -e bash scripts/wsl-test.sh -p lexion_lang --test x86_elf`.
- `wsl.exe` starts in the translated working directory (`/mnt/c/...`), so the
  sources come from the Windows checkout. Build output goes to
  `~/.cache/lexion/target/<checkout>-<hash>` inside the Linux filesystem, one
  directory per checkout, so it never shares the Windows `target/` and
  parallel worktrees do not wait on each other's build lock. Set
  `CARGO_TARGET_DIR` to override it.
- On a Linux machine, `bash scripts/wsl-test.sh` works the same way.
- The agentic `tests` check in `agentic.toml` runs this command.

A first build takes about a minute and a half; a warm run takes about 35
seconds.

## WSL Prerequisites

The default distribution (`wsl.exe -l -v` marks it with `*`) needs:

- A Rust toolchain installed with rustup in the WSL user's home, with
  `rustfmt` and `clippy`. The script sources `~/.cargo/env` because
  `wsl.exe -e` does not start a login shell. Install it with
  `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`, and keep
  it current with `rustup update stable` so it matches CI.
- A C toolchain providing `cc`, which Rust uses as its linker:
  `sudo apt install build-essential` on Ubuntu.

The script exits with code 127 and names the missing tool when either is
absent.

## Continuous Integration

`.github/workflows/ci.yml` runs on every pull request and every push to
`main`, on `ubuntu-latest` with the latest stable Rust:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`, including the Linux-gated execution tests.

## Writing Execution Tests

- Gate a test that runs a compiled binary on
  `#[cfg(all(target_os = "linux", target_arch = "x86_64"))]` and give it a
  fixture under `lexion_lang/tests/fixtures/backend/`.
- Use `run_executable_fixture` in `lexion_lang/tests/x86_elf.rs`; it writes the
  executable under the temp directory and serialises write and spawn so
  parallel test threads never hit `ETXTBSY`.
- Assert on the exit code, the only result a compiled program can report.

## Run Fixtures

`lexion_lang/tests/run_fixtures.rs` is a Linux-only test target that compiles
every `lexion_lang/tests/fixtures/run/*.lex` through the CLI with
`--emit exe` (linking with `$CC` or `cc`), runs the executable, and snapshots
its exit code, stdout and stderr with `insta`. To add one, drop a `.lex` file
in that directory, run the suite through WSL, and review the new
`run_fixtures__run_fixture@<file>.snap`. Prefer a run fixture over
`run_executable_fixture` for new behaviour, since it also covers program output.
