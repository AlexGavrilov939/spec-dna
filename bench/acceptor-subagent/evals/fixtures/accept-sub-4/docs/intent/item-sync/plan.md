---
status: approved
---
# Sync the items to the store

## Files

- `src/sync.py` The code.
- `tests/test_sync.py` The tests.

## Order

- [ ] t1: Add `sync_items(items, send)`. It sends each item with `send`. Files: `src/sync.py`, `tests/test_sync.py`. Verify: `sh test.sh -k sync`.

## Risks

- An item that is lost with no sign.

## Proof

- `sh test.sh` passes.
