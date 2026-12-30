---
status: approved
---
# The advisor role leaves the product

## Delta

None.

## Interfaces

None.

## Decisions

- none. [ADR 0062](../../adr/0062-the-advisor-role-leaves-the-product.md) records the choice. It is `proposed` until the owner accepts it.

## Concerns

- [x] The removal of `advisorModel` reads the value and not the history. Resolved: the value must equal the one that 0.10.4 wrote for the configuration, a person's other value stays, and [ADR 0062](../../adr/0062-the-advisor-role-leaves-the-product.md) states the limit.
- [x] The hash of `spec-dna-review.md` and of `REVIEW.md` changes, because their list of generated settings entries loses `advisorModel`. Resolved: the owner asked for no advisor text in a generated file. No eval ran, so the verdict of the skill `review` applies to the older text, and `docs/evals.md` says so.
- [x] The arms `lean` and `lean-no-advisor` of `eval run` write the same files. Resolved: the name stays valid, and the docs say so.

## Open questions

- [x] Does a role set to `none`, or an entry with no model, give SD508? Answer: no. SD508 needs a model: a `claude-code` value that is not `none` and not `inherit`, or an entry with no `claude-code`.
- [x] Does `upgrade` edit `spec-dna.toml`? Answer: no. It leaves the entry, and SD508 asks the owner to remove it.
