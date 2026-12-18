---
status: accepted
---
# 0002 Night fill

## Context and Problem Statement

The tank of the garden has one outlet for 2 beds.

## Considered Options

- Fill the tank at night.
- Fill the tank at noon.

## Decision Outcome

Chosen option: fill the tank at night, because the night has the least loss of water.

The level falls by 2 cm in a night.[^1]

[^1]: The level is the value of the float. See [the drip rule](../../requirements/valves.md).

## Consequences

- Good: the tank loses less water.
- Bad: the pump runs at night.

## Status

The schedule script follows this decision.

## Amendments
