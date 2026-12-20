# Write and find documents

This page lets you add a requirement, a decision or a rule, link a test to it, and find what applies to a file.

## Write a document

The id of a document is its path under the root, without `.md`. For example, `docs/requirements/loans.md` has the id `requirements/loans`. Write a requirement as a list item with a bold key. Cite the code in an inline code span:

```md
# Loans

## Requirements

- **loan-period**: When a member borrows a book, the library SHALL set the due date 14 days later.

The code is in `src/library/loans.py` (`checkout_book()`).
```

A document needs no `type:` line in the folder of its layer. To set another type, write it in the front matter. Or use `spec-dna new` to write the document from the template of its type, in the folder of its layer:

```sh
spec-dna new requirements loans          # docs/requirements/loans.md
spec-dna new decision pump-choice        # docs/decisions/pump-choice.md
# docs/rules/water.md: rules that every change in its scope keeps
spec-dna new rule water
spec-dna new incident 2026-11-flooded-bed
spec-dna new terms                       # docs/terms.md: a top file has no id
spec-dna new intent add-drip-lines       # docs/intent/add-drip-lines/intent.md: one change
```

A new project has the small graph, with no layer for `procedure`, `interface` and `research`. `spec-dna layer add` adds a layer ([commands.md](../commands.md#layer-add)).

There are 16 types: `product`, `system`, `terms`, `roadmap`, `questions`, `rule`, `requirements`, `interface`, `decision`, `procedure`, `incident`, `research`, `intent`, `spec`, `plan` and `summary`. [types.md](../types.md) gives their statuses, required sections, budgets and templates. `context` serves the layers in the order of the graph, from the most stable layer. It never serves a `research` document unless a target names it.

To link a test to a requirement, write a `covers:` tag in a comment of the test. This works in any language:

```python
# covers: requirements/loans#loan-period
def test_due_date_is_14_days_later():
    ...
```

`check` resolves each tag. In the `standard` profile, an active requirement without a test gives a warning (SD608). `show requirements/loans` lists the evidence of each requirement.

## Find what applies, and check

```sh
# before you change a file: the sections that cite it
spec-dna context src/library/loans.py
spec-dna context requirements/loans     # a document, its dependencies and its decisions
spec-dna show requirements/loans#loan-period   # one section or requirement
spec-dna check                          # before a commit: exit 1 on a new error
# the project rules for a type: `[conventions]` in spec-dna.toml
spec-dna show --conventions decision
```

`check` warns when a change removes a path or an identifier that a document cites (SD606, SD607). Update that document in the same change. For an accepted decision, do not change its text. Add an amendment section (`## Amendments`) that names the new path or identifier. To make these warnings errors, set `[rules] drift = "error"`, or use the `strict` profile.

To change an accepted decision, do one of these actions:

- Amend the decision if its outcome stays. Add the detail, the limit or the new code path under `## Amendments`.
- Supersede the decision if its outcome changes. Write a new decision with `supersedes: [<old id>]`. Set the status of the old decision to `superseded`.

`check` lists the errors and the drift warnings first. Then it gives the fix of each listed code. For the prose lint warnings (SD801 to SD805), it gives one count for each code. `spec-dna check --lint` lists them. The lint runs in the `strict` profile only. `--lint` runs it in any profile, as a report that never fails the gate.

For another warning code with more than 10 diagnostics, such as SD608 on a mature corpus, `check` also gives one count. `spec-dna check --json` lists each diagnostic.

To rename, move or split a document, see [Move and split documents](move.md).

## Add a layer

A layer is a named set of documents. It has a folder (`requirements/`, `decisions/`) and the types of the documents in it. Question 2 of `init` chooses the layers:

- `small`: for fewer than 30 documents, also in a new project. It has the layers `foundation`, `pending`, `rules`, `requirements`, `decisions`, `intent` and `incidents`.
- `default`: for 30 documents or more. It adds the layers `interfaces`, `procedures` and `research`.
- `custom`: with `--reconfigure`, it keeps the `[layers]` tables of the current `spec-dna.toml`.

A document of a type that no layer has gives SD303. To add a layer later, run `spec-dna layer add <name> --types <type>`. Then run `spec-dna init`, so that the skill lists the types of the new layers. Commit `spec-dna.toml` and the skill as a change of their own (SD503). `spec-dna layer list` shows the layers.

Question 3 chooses the areas: the folders of `requirements/`. `init` proposes at most 8 areas, and only if it finds 2 or more. It takes them from the top folders of the roots that hold requirements and from the app folders. The answer `none` gives one folder. `init` never proposes a group.

Next: [Approve a change](approve.md).
