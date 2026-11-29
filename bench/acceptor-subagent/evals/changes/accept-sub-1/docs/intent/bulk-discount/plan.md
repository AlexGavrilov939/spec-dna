---
status: approved
---
# Give a discount on a big order

## Files

- `src/discount.py` The code.
- `tests/test_discount.py` The tests.

## Order

- [x] t1: Add `discount_percent(units)`. It gives the percent that an order of this size gets. Files: `src/discount.py`, `tests/test_discount.py`. Verify: `sh test.sh -k discount`.

## Risks

- A discount that starts at the wrong size.

## Proof

- `sh test.sh` passes.
