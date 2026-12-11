---
status: approved
---
# Present the repository to a new visitor

## Files

- `README.md` The new short front page.
- `install.sh` The install in one line.
- `Cargo.toml` The metadata of `cargo binstall`.
- `CHANGELOG.md` One short entry for each release.
- `docs/` The release pages, the install page, the guides, the internal folder and the amendment of ADR 0044.
- `site/` The configuration and the navigation of the site.
- `scripts/` The site build and the demo recording.
- `tests/` The tests of the install script, the demo, the links, the changelog and the 3 messages.
- `src/` The 3 low notes of the last review of 0.9.2.
- `.github/` The release notes, the site workflow and the templates.
- `.gitignore` The output of the site build.
- `CONTRIBUTING.md` The first contribution, and the form of the changelog.
- `AGENTS.md` The new place of the research notes.
- `CODE_OF_CONDUCT.md` The conduct rules.
- `SUPPORT.md` The place for a question.
- `SECURITY.md` The link to the install page.
- `.claude/agents/` The paths that move, and the release steps.
- `spec-dna.toml` The comment that names the design folder.
- `examples/` The link to the install step.

## Order

- [x] t1: Close the tails of 0.9.2: the 3 low notes, the amendment of ADR 0044, the old wording of the design and issue 217. Files: `src/`, `tests/`, `docs/`. Verify: a test for each message, and `check --all` with 0 errors.
- [x] t2: Add the files of a public repository: the conduct rules, the support page, the templates and the first contribution. Files: `CODE_OF_CONDUCT.md`, `SUPPORT.md`, `.github/`, `CONTRIBUTING.md`. Verify: `pre-commit run --all-files`.
- [x] t3: Add the install script, the metadata of `cargo binstall` and the install page. Files: `install.sh`, `Cargo.toml`, `tests/`, `docs/`, `SECURITY.md`. Verify: a test installs into a temporary home, and `shellcheck` passes.
- [x] t4: Keep one short entry for each release and move the long notes to release pages. Files: `CHANGELOG.md`, `docs/`, `.github/`, `tests/`, `CONTRIBUTING.md`, `.claude/agents/`. Verify: a test finds each old section in its release page.
- [x] t5: Move the internal pages and build the site with search. Files: `docs/`, `site/`, `scripts/`, `tests/`, `.github/`, `.gitignore`, `AGENTS.md`, `spec-dna.toml`. Verify: the build checks each link of the pages and of the site.
- [x] t6: Record the demo from the real binary. Files: `scripts/`, `docs/`, `tests/`. Verify: a test fails when the recording and the output differ.
- [x] t7: Write the new README. Files: `README.md`, `examples/`, `docs/`, `tests/`. Verify: at most 150 lines, and each command in it runs.

## Risks

- A moved page breaks a link of an accepted decision. `spec-dna mv` changes the links and keeps the old id as an alias.
- The release workflow reads the new changelog form for the first time at the next release. A test runs the same extraction.

## Proof

CI passes on each pull request. The site build passes and the site answers. `check --all` gives 0 errors.
