#!/usr/bin/env bash
# Run `cargo test --workspace` (plus any extra cargo test arguments) on Linux.
#
# From Windows, run it inside the default WSL distribution from the root of
# any checkout or worktree:
#
#     wsl.exe -e bash scripts/wsl-test.sh [cargo test args...]
#
# wsl.exe starts in the translated current directory (/mnt/c/...) and returns
# the script's exit code to Windows. Build output goes to a per-checkout
# CARGO_TARGET_DIR inside the Linux filesystem so it never clashes with the
# Windows `target/` and avoids slow writes to /mnt/c. Set CARGO_TARGET_DIR to
# override it.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# wsl.exe -e does not start a login shell, so rustup's PATH entry is missing.
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi
for tool in cargo cc; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "wsl-test: '$tool' not found in this Linux environment; see docs/testing.md" >&2
        exit 127
    fi
done

if [ -z "${CARGO_TARGET_DIR:-}" ]; then
    checkout_id="$(basename "$repo_root")-$(printf '%s' "$repo_root" | sha256sum | cut -c1-12)"
    export CARGO_TARGET_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/lexion/target/$checkout_id"
fi

echo "wsl-test: $repo_root (target: $CARGO_TARGET_DIR)" >&2
exec cargo test --workspace "$@"
