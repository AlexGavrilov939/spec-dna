---
status: approved
---
# Present spec-dna as a development process with a gate

## Files

- `README.md` The new front page.
- `tests/readme.rs` The claims of the front page that a test can check.
- `docs/comparison.md` The comparison and its sources.
- `docs/README.md` The line of the new page.
- `docs/concepts.md` The same frame as the front page.
- `site/SUMMARY.md` The new page in the navigation.
- `site/book.toml` The description of the site.
- `Cargo.toml` The description of the crate.
- `.github/social-preview.png` The preview image with the headline.
- `docs/assets/how-it-works.svg` The loop with the proof and the acceptance.
- `docs/assets/how-it-works-dark.svg` The dark file of the diagram.
- `scripts/demo-record.sh` The recording of one change.
- `docs/assets/demo.svg` The recording.
- `docs/assets/demo-dark.svg` The dark file of the recording.
- `tests/demo_recording.rs` The text that the recording must hold.
- `docs/quickstart.md` The first hour.
- `docs/install.md` The prompt for an agent and the update.
- `tests/examples.rs` The output blocks of the first hour.
- `scripts/release-notes.sh` The install and update commands of a release.
- `tests/changelog.rs` The form of the release notes.
- `CONTRIBUTING.md` The template of the release notes.
- `CHANGELOG.md` The line of the change.

## Order

- [x] t1: Write the front page and its test. Files: `README.md`, `tests/readme.rs`, `docs/comparison.md`. Verify: `cargo test --test readme`.
- [x] t2: Link the comparison and give the other pages the same frame. Files: `docs/README.md`, `docs/concepts.md`, `site/SUMMARY.md`. Verify: `scripts/site.py links`.
- [x] t3: Put the headline into the descriptions and the preview image. Files: `Cargo.toml`, `site/book.toml`, `.github/social-preview.png`. Verify: the image shows the headline.
- [x] t4: Redraw the diagram of one change. Files: `docs/assets/how-it-works.svg`, `docs/assets/how-it-works-dark.svg`. Verify: a look at both files on a desktop and a phone.
- [x] t5: Record the loop and its gate from the real binary. Files: `scripts/demo-record.sh`, `docs/assets/demo.svg`, `docs/assets/demo-dark.svg`. Verify: `cargo test --test demo_recording`.
- [x] t6: Change the test of the recording. Files: `tests/demo_recording.rs`. Verify: `cargo test --test demo_recording`.
- [x] t7: Write the first hour and the install with an agent. Files: `docs/quickstart.md`, `docs/install.md`, `tests/examples.rs`. Verify: `cargo test --test examples`, and one run of the prompt with an agent.
- [x] t8: Start the release notes with the install and update commands. Files: `scripts/release-notes.sh`, `tests/changelog.rs`, `CONTRIBUTING.md`. Verify: `cargo test --test changelog`.
- [x] t9: Add the line of the change. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog`.

## Risks

- A claim of the front page is stronger than the binary. Each claim about the gate has a run of the binary in each profile.
- A claim about another tool is wrong. Each cell comes from a page of that tool that was read on 2026-12-11.

## Proof

CI passes on each pull request, the site build passes, and `check --all` gives 0 errors.
