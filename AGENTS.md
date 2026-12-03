# Codex Guidance

Use the steering files in this repository as standing project instructions:

- [docs/instructions.md](docs/instructions.md) - general repository workflow, validation defaults, and task discipline.
- [docs/planning.md](docs/planning.md) - GitHub Projects tracking, linked issue requirements, task selection, and PR references.
- [docs/code-review.md](docs/code-review.md) - senior-developer review checklist, severity levels, and finding format.
- [docs/architecture.md](docs/architecture.md) - workspace structure, compiler pipeline, design patterns, and testing strategy.
- [docs/conventions.md](docs/conventions.md) - Rust coding conventions, diagnostics, parser grammar style, and validation tools.
- [docs/parsers.md](docs/parsers.md) - parser concepts, algorithms, grammar workflow, conflicts, and project mapping.
- [docs/compilers.md](docs/compilers.md) - compiler stages, AST production, semantic validation, IR, CFG, liveness, and backend notes.
- [docs/testing.md](docs/testing.md) - running the full test suite on Linux through WSL, its prerequisites, and CI.

When making repository changes, follow the branch, commit, and pull request rules in `docs/instructions.md`. Commit titles must start with exactly one of `refactor:`, `feat:`, `fix:`, `perf:`, `chore:`, or `docs:`.

Start new work from current `main` and target `main` with pull requests unless the user explicitly selects another base or an unmerged dependency requires it.

When editing steering docs, keep every `docs/*.md` file under 200 lines.

After a branch has been pushed or a PR has been opened, make review updates as normal follow-up commits on the same branch. Only rewrite published history for an intentional base-sync rebase or when the user explicitly asks; use `--force-with-lease` for a rebase push.

When asked what is or is not implemented, or asked to fetch or pick the next highest-priority task, consult the GitHub Project `Lexion` and its linked repository issues using the `agentic:engineering-tasks` skill and the `agentic` CLI. Use merged code and pull requests to verify implementation state.

Do not create Engineering Tasks for documentation- or process-only changes unless explicitly requested. Those pull requests should omit the `Engineering Tasks` section.

When the user says a PR was merged and asks to continue or move on, sync `main`, create a fresh work branch, select the highest-priority unblocked Engineering Task from the active Epic, implement it, validate it, push it, and open a PR.

For parser or grammar changes, check `docs/parsers.md` and run the language grammar conflict test. For compiler pipeline changes, check `docs/compilers.md` and add focused fixtures or snapshots around the affected stage.
