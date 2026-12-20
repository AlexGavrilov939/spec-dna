# Profiles: how strict the gate is

This page lets you choose a profile for your project, and change the severity of one code.

A code is an error, a warning or off. A new error fails `check`, and a warning never does.

| Profile | Choose it | What you get |
| --- | --- | --- |
| `lite` | for the first weeks in an old repository | Most codes are warnings, and some are off. An edit of an accepted decision stays an error |
| `standard` | for a normal project: it is the default | The gate of the change process blocks, and test reports count when you turn them on |
| `strict` | when a second person approves and accepts | Approvals count from the base branch only, and each change with a plan needs an acceptance record |

Set it in `spec-dna.toml`:

```toml
profile = "standard"
```

To change one rule and keep the rest, add it under `[rules]`:

```toml
[rules]
drift = "error"
SD704 = "warning"
```

A root can have its own profile, for example `lite` for a folder of old documents. A profile has no hidden effect on the files that `init` writes: each answer is a key that you can read.

In `lite`, `check` passes work that `standard` stops: code before an approved plan, a requirement that loses force, and the deletion of an unfinished change. [The example](../examples/gate/README.md) shows the 6 cases, and [Profiles](profiles.md) gives the severity of each code in each profile.

Next: [What the gate stops](../examples/gate/README.md).
