---
status: approved
---
# Make the front page readable on a phone

## Files

- `scripts/demo-record.sh` The recording in 3 screens.
- `tests/demo_recording.rs` The first frame.
- `docs/assets/demo.svg` The recording.
- `docs/assets/demo-dark.svg` The dark file of the recording.
- `docs/assets/how-it-works-narrow.svg` The vertical diagram.
- `docs/assets/how-it-works-narrow-dark.svg` The dark file of the vertical diagram.
- `README.md` The narrow sources and the table of 4 columns.
- `docs/concepts.md` The narrow sources.
- `docs/comparison.md` The full table with the 4 tools.
- `scripts/site.py` The narrow sources on the site.
- `tests/readme.rs` The width of the table and the narrow sources.
- `CHANGELOG.md` The line of the change.

## Order

- [x] t1: Write the tests of the first frame, the table and the narrow sources before the change. Files: `tests/demo_recording.rs`, `tests/readme.rs`. Verify: `cargo test --test demo_recording --test readme` fails before t2.
- [x] t2: Show the recording in 3 screens. Files: `scripts/demo-record.sh`, `docs/assets/demo.svg`, `docs/assets/demo-dark.svg`. Verify: `cargo test --test demo_recording`.
- [x] t3: Draw the vertical diagram. Files: `docs/assets/how-it-works-narrow.svg`, `docs/assets/how-it-works-narrow-dark.svg`. Verify: a look at both files at 390 px.
- [x] t4: Use the vertical diagram on a narrow screen. Files: `README.md`, `docs/concepts.md`, `scripts/site.py`. Verify: `scripts/site.py build`.
- [x] t5: Move the fourth tool of the table to the comparison page. Files: `README.md`, `docs/comparison.md`. Verify: `cargo test --test readme`, and a look at 390 px.
- [x] t6: Add the line of the change. Files: `CHANGELOG.md`. Verify: `cargo test --test changelog`.

## Risks

- A fact of the comparison gets lost. The comparison page keeps the full table and each source.
- The host drops the width query of a picture. A look at the pushed branch at 390 px finds it.

## Proof

CI passes, the site build passes, and screenshots at 390 px and 1280 px show the 3 fixes in the light and the dark theme.
