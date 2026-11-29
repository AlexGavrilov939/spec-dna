---
status: approved
---
# Export the orders as lines

## Files

- `src/export.py` The code.
- `tests/test_export.py` The tests.

## Order

- [ ] t1: Add `export_lines(orders)`. It gives the lines of the export. Files: `src/export.py`, `tests/test_export.py`. Verify: `sh test.sh -k export`.

## Risks

- An export with a wrong line.

## Proof

- `sh test.sh` passes.
