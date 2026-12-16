---
status: accepted
---

# 0052. The layers that `init` adds for a root

## Context and Problem Statement

A project of fewer than 30 documents gets the small graph. It has no layer for `interface`, `procedure` and `research`. In 0.9.3, `init` wrote no root of such a type, and a mixed root lost a `default-type` of such a type ([D6 of the design of 0.6.0](../dev/0.6.0.md)). Then `check` gave SD303 for each document of such a folder.

How does `init` keep such a root, with a layer that has the keys and the edges of the default graph?

[ADR 0005](0005-layout-and-layers.md) has no room in its budget for this text, so this ADR amends it.

## Considered Options

1. `init` adds the layer of the default graph for the type, with its edges to the layers that the written graph has.
2. `init` adds the table that `spec-dna layer add <name> --types <type>` writes.
3. No change: `init` writes no such root, as in 0.9.3.

## Decision Outcome

Option 1.

- With the answer `small` or `default`, `init` adds a layer for each type that a root needs and that the graph does not have. A root of one type needs that type. A mixed root needs its `default-type`. Detection gives no root of another such type, so only `interface`, `procedure` and `research` can need a layer.
- The added layer is the layer of the default graph for that type, with its name, `keep`, `context` and limits. Its `moves-to` and `linked-from` lists name only the layers that the written graph has. This is the rule of the small graph ([config.md](../config.md#default-graph)). Thus an added `research` layer has `context = "on-request"`.
- If the default graph names the added layer in the `moves-to` or `linked-from` list of a written layer, that written layer names it too. Thus the layer `intent` moves to an added `interfaces` or `procedures` layer, so a delta can target it (SD914).
- The root stays as detection found it. One note names each added layer and its roots.
- `custom` adds no layer and changes no root. A tree that is past `init` can have a mixed root with no `default-type`. For it, `init` prints 2 commands, for one type at each run. The command `layer add` gives the same table and the same `moves-to` edges (`--moved-from`). A second command adds a root, with its `status`, for each folder of that type, because a layer has one `dir` only. Then `init` writes the hook of the new root. `init` changes no file for it.
- If `spec-dna.toml` has a `types` list, `init` adds the type of each added layer to the list, as `layer add` does. This is the only case where `init` changes `types`.

### Rejected

- Option 2: that table has `context = "always"` and no edges. The layer `intent` of the small graph does not move to it, so a delta to the new layer gives SD914. An added `research` layer then differs from the one of the default graph.
- Option 3: each document of such a folder gives SD303, or the root goes away.

### Consequences

- Good: a project with a folder of such a type gets no SD303, and the layer has the keys and the edges of the default graph.
- Bad: the answer `small` can give up to 10 layers. The note and the preview show each added table.
- Bad: an added `interfaces` layer is in the default of `high-risk-layers`, so a delta there makes a change higher-risk.
- Bad: `layer add` has no option for the `linked-from` list of another layer. After the printed command, the list of `incidents` does not name the new layer, so a link from the new layer to an incident can give SD901, a warning.

## Amends

ADR 0005 is accepted, so this ADR does not edit it. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0005, "Layer graph", "`init` proposes a small or a default graph by the number of documents. `layer add` adds a layer later": with the answer `small` or `default`, `init` also adds the layers of this ADR.
- D6 of the design of 0.6.0, "`init` writes a root only for a type that a layer has. A mixed root whose default type has no layer loses its `default-type`": `init` adds the layer, and the root keeps its type.
