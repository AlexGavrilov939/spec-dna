---
status: approved
---
# Release candidate 0.8.2: plan

## Files

- `Cargo.toml` The version 0.8.2.
- `Cargo.lock` The version 0.8.2 of the package.
- `spec-dna.toml` The pin 0.8.2.
- `CHANGELOG.md` The section 0.8.2 with the upgrade notes from 0.8.1.
- `README.md` The version in the install line.
- `docs/quickstart.md` The examples that name the version.
- `docs/config.md` The examples that name the version, and the list of commands that the pin stops.
- `docs/guides/first-summary.md` The range of the roll-up codes that `lite` turns off.

## Order

The responsible agent of t1 and t2 is `release-engineer`, of t3 and t4 `release-engineer` with `docs-editor`, and of t5 `checker`.

- [ ] t1: Set the version 0.8.2 in `Cargo.toml` and `Cargo.lock`, and the pin 0.8.2 in `spec-dna.toml`, in one commit. Files: `Cargo.toml`, `Cargo.lock`, `spec-dna.toml`. Verify: `cargo run --quiet -- check` has 0 errors, and `spec-dna --version` prints 0.8.2. Hours: 1.
- [ ] t2: Write the section 0.8.2 of the CHANGELOG with the upgrade notes from 0.8.1, and set the version in `README.md` and `docs/quickstart.md`. Files: `CHANGELOG.md`, `README.md`, `docs/quickstart.md`, `docs/config.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [ ] t3: Prove `upgrade` on a fixture project that the 0.8.1 binary wrote, and on this repository: one commit, a second run that changes nothing, no new error of `check --all`. Files: none. Verify: the commands of the `Proof` section. Hours: 3.
- [ ] t4: Run the paired benchmark against v0.8.1 and write the ratio in the pull request and the report. Files: none. Verify: the median ratio of the field `full` is at most 1.10. Hours: 3.
- [ ] t5: Run `checker` on the whole diff since v0.8.1 and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish release-0-8-2 --dry-run`. Hours: 3.

## Risks

- The CHANGELOG date is the date of the candidate. If the tag waits for another day, the date is wrong, and the owner changes it with the tag.
- The release is immutable after the publication, so each check comes before the tag.
- A proof can find a defect. Then this change stops, the defect gets its own change, and the candidate is made again.
- The pin moves to 0.8.2 in the same commit as the version. Until the owner installs the candidate binary, a hook of the old binary refuses a commit.

## Proof

- `cargo run --quiet -- check` and `check --all` have no error, and the CHANGELOG has the section 0.8.2.
- `upgrade` of the candidate on a project that the 0.8.1 binary wrote, in the profiles `lite`, `standard` and `strict`: one commit, a second run that changes nothing, and no new error of `check --all`. The same on this repository.
- `python3 bench/tool/pair.py` against v0.8.1: the median ratio of `full` is at most 1.10.
- `checker` reports no open blocker on the diff since v0.8.1.
- `pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
