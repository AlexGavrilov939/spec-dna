---
status: approved
---
# Give a partial refund

## Files

- `src/refund.py` The code.
- `tests/test_refund.py` The tests.

## Order

- [ ] t1: Add `refund_cents(paid_cents, percent)`. It gives the amount to return. Files: `src/refund.py`, `tests/test_refund.py`. Verify: `sh test.sh -k refund`.

## Risks

- A refund with a wrong cent.

## Proof

- `sh test.sh` passes.
