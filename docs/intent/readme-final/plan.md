---
status: approved
---
# Finish the front page

## Files

- `README.md` The shorter front page in the new order.
- `docs/lifecycle.md` The new page of the stages.
- `docs/concepts.md` The full list of what the gate does not catch.
- `docs/quickstart.md` The table of the profiles.
- `docs/evidence.md` The verdicts of the skills and the result of the model team.
- `docs/README.md` The line of the new page.
- `site/SUMMARY.md` The new page in the navigation.
- `CONTRIBUTING.md` The new page can name an agent.
- `tests/readme.rs` The claims that a test can check.
- `Cargo.toml` The keywords, the categories and the files of the crate.
- `CHANGELOG.md` The line of the change.

## Order

- [ ] t1: Write the page of the stages and the list of the limits. Files: `docs/lifecycle.md`, `docs/concepts.md`. Verify: `scripts/site.py links`.
- [ ] t2: Move the profiles and the results to their pages. Files: `docs/quickstart.md`, `docs/evidence.md`. Verify: `scripts/site.py links`.
- [ ] t3: Write the front page and its test. Files: `README.md`, `tests/readme.rs`. Verify: `cargo test --test readme`.
- [ ] t4: Put the new page into the map and the navigation. Files: `docs/README.md`, `site/SUMMARY.md`, `CONTRIBUTING.md`. Verify: `scripts/site.py build`.
- [ ] t5: Set the metadata of the crate. Files: `Cargo.toml`. Verify: `cargo package --list`.
- [ ] t6: Add the line of the change. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog`.

## Risks

- A claim is stronger than the binary or than a measurement. A second agent checks each claim.
- A moved link breaks. The check of the links and the site build find it.

## Proof

CI passes on each pull request, the site build passes, and the front page has 130 lines or fewer.
