---
status: approved
---
# A front door that a new developer can use alone

## Files

- `README.md` The first screen.
- `docs/**` The pages and the diagrams.
- `examples/**` The page that shows what the gate stops, with its script.
- `site/**` The navigation and the look of the site.
- `scripts/site.py` The edit link of a page.
- `scripts/demo-replay.sh` It reads pages that move.
- `tests/cli.rs` It reads a page that moves.
- `tests/examples.rs` It runs the commands of the pages.
- `tests/readme.rs` The contract of the README.
- `tests/reference.rs` The reference pages against the binary.
- `CONTRIBUTING.md` The rules of the docs.
- `AGENTS.md` The same rule, short.
- `CHANGELOG.md` The entry.
- `.claude/agents/ownership.md` The rows of new paths.
- `.claude/agents/init-engineer.md` It names a page that moves.
- `.github/workflows/build.yml` A comment names a page that moves.

## Order

- [ ] t1: Write the README and draw the diagrams. Files: `README.md`, `docs/assets/banner.svg`, `docs/assets/how-it-works.svg`. Verify: `cargo test --test readme`.
- [ ] t2: Put the site into 4 parts. Files: `site/SUMMARY.md`, `scripts/site.py`, `docs/README.md`. Verify: `python3 scripts/site.py links`.
- [ ] t3: Give each page one job. Files: `docs/quickstart.md`, `docs/gate.md`, `docs/guides/change.md`. Verify: `python3 scripts/site.py links`.
- [ ] t4: Run the commands of the pages in the tests. Files: `tests/examples.rs`, `tests/reference.rs`, `examples/gate/run.sh`. Verify: `cargo test`.
- [ ] t5: Record the rules and the change. Files: `CHANGELOG.md`, `CONTRIBUTING.md`, `AGENTS.md`. Verify: `cargo test --test changelog`.

## Risks

- The pull request of 0.10.0 changes many of the same pages, so the two branches will conflict.
- The binary and the ADRs name headings of pages. Each moved section keeps its heading, with a link.

## Proof

The tests pass. Each command block of the README and of the Start and Guide pages runs with the released binary. New readers, with the docs alone, do one change from `init` to `finish`.
