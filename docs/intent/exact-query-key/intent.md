---
status: accepted
class: higher-risk
---
# A query term that is a key or an id finds it first

## Intent

`spec-dna context --query no-public-release` splits the key of a requirement into the words `no`, `public` and `release`. `no` is a function word, so the query is the words `public release`. A tree where many documents talk about a public release fills the list with them, and the requirement with the key `no-public-release` is not in it. Two private projects found this with 0.10.0. An agent that knows the key, or the id of a document, cannot find it by that name.

After this change, a piece of the query that is exactly the key of a requirement, or the id of a document, finds that requirement or document first. A search with no target lists it first in its list, with the section of the requirement, also when its words have no match. A request with a target ranks the section of the requirement, or the sections of the document, before the other sections that match. The words of the query rank the other documents as before.

The class is `higher-risk`: the change edits the rank and the lists of `context` (the change set "Context plan or rank" of `.claude/agents/ownership.md`).

## Why now

0.10.0 made the search the first step of each task, so an exact name that the search cannot find is a defect in the first step. A fix in 0.10.1 comes before more projects move to 0.10.0.

## Out of scope

- A part of a key or of an id. Only a whole piece of the query counts.
- A key that two documents give, beyond the first 5 documents that the query names.
- A fuzzy match, a change of the words rank or of the function words.
- A section id (`doc#anchor`) as a query piece. The `show` command reads it.
