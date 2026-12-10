---
status: approved
---
# `init` writes the globs of the note in `watch-paths`: plan

## Files

- `docs/adr/0040-the-class-floor-and-classify.md` The dated entry of 2026-12-10 (rule 5).
- `src/init.rs` The detected list of `watch-paths` for a new configuration (rules 1 to 3).
- `src/detect.rs` Only if a function that maps the list is new.
- `docs/init.md` The section "The keys of the class floor": the example and the text of the list.
- `docs/config.md` The text of `watch-paths` that names the literal paths of `init`, if it has one.
- `tests/init_profiles.rs` The tests of the detected list, and the new test of rule 1.
- `tests/golden/` Each golden file or fixture of `init` that holds a literal `watch-paths`.
- `scripts/demo-replay.sh` and `docs/quickstart.md` Only if they show such a line.

## Order

The rules are in the spec. `R:` names the responsible agent of each task.

- [x] t1: Write the tests and commit them before the code: a repository that tracks `AGENTS.md` and `sub/AGENTS.md` gives `watch-paths = ["**/AGENTS.md"]`; `.config/nextest.toml`, a hook file and a rule folder keep the text of rule 2; `init --reconfigure` and `upgrade` keep a literal list byte for byte. R: `test-engineer`. Files: `tests/init_profiles.rs`. Verify: `cargo test --test init_profiles` fails on the new test before t3.
- [x] t2: Write the dated entry in ADR 0040, at most 790 characters, so the ADR has no SD702. R: `architect`. Files: `docs/adr/0040-the-class-floor-and-classify.md`. Verify: `spec-dna check` gives no new code for the ADR.
- [x] t3: Map the detected list through `detect::proposed_glob` when `init` writes a new configuration, with each text once. R: `init-engineer`. Files: `src/init.rs`, `src/detect.rs`. Verify: `cargo test --test init_profiles` passes.
- [x] t4: Write the rule in the reference pages and fix each example and golden file that shows a literal list. R: `docs-editor`. Files: `docs/init.md`, `docs/config.md`, `tests/golden/`. Verify: `pre-commit run --all-files` and `cargo test` pass.
- [x] t5: Run the independent check of the finished work with `checker`. R: `checker`. Files: none: the check edits no file. Verify: the report of `checker` has no open high item.
- [ ] t6: Write the acceptance record, and run `spec-dna finish init-watch-globs --dry-run`, read the diff, then run `spec-dna finish init-watch-globs`. R: `acceptor` for the record; the main session for `finish`. Files: `docs/intent/init-watch-globs/acceptance.toml`. Verify: `spec-dna finish init-watch-globs --dry-run` passes.

## Risks

- A project that created its configuration with 0.9.1 or earlier keeps its literal list. The notes of the release say it.
- In `strict`, a routine change that edits a vendored `AGENTS.md` can get an error of SD917 that it did not get before. Rule 4 and the docs say it.
- The answers key `change-watch-paths` stays literal, so a scripted `init` gets the list that it wrote.

## Proof

- `cargo test --test init_profiles`.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
