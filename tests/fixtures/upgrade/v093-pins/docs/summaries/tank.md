---
rests-on:
  - decisions/tank/0002-night-fill@9abb7e7c07c02a7b
  - decisions/tank/0003-float-span@ae3e00f80b8f0452
  - decisions/tank/0004-float-fence@20e89bbcd9da9949
  - decisions/tank/0005-quote-ref@fab1be12f1d4d0c5
  - decisions/tank/0006-plain-link@470dcf7c1381cb31
  - research/tank/level-escaped@aa42b18ace83a319
  - research/tank/level-footnote@676cab99531b9441
  - research/tank/level-plain@310966f3b828eb4d
  - research/tank/level-quote@c24e3e77ebdcd8f3
---
# Tank

The tank fills at night.

The level falls by 2 cm in a night.[^1]

[^1]: The level is the value of the float. See [the drip rule](../requirements/valves.md).

Write the link as text: `[level](tank.md)` is no link in this summary.

```md
[level](../requirements/valves.md)
```

> See the [drip decision][drip] for the order of the lines.
>
> [drip]: ../decisions/0001-drip-first.md

The text \[level\](tank.md) is no link here.

See [the drip decision](../decisions/0001-drip-first.md) and [the valves][v].

[v]: ../requirements/valves.md
