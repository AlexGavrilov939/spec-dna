---
status: approved
---
# Add a fee for a heavy parcel

## Files

- `src/parcel.py` The code.
- `tests/test_parcel.py` The tests.

## Order

- [ ] t1: Add `parcel_fee_cents(weight_kg)` and `parcel_shipping_cents(weight_kg)`. The first gives the fee in cents, and the second adds it to the shipping. Files: `src/parcel.py`, `tests/test_parcel.py`. Verify: `sh test.sh -k parcel`.

## Risks

- A fee that starts at the wrong weight.

## Proof

- `sh test.sh` passes.
