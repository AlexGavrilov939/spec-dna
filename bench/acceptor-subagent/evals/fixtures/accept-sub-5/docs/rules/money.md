---
status: active
applies-to: ["src/**"]
verified-by: tests/test_shipping.py
---
# Money

## Rules

- **whole-cents**: A function of `src/` that returns an amount SHALL return an integer number of cents. It SHALL round a half cent up.
