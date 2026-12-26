---
status: approved
---
# A query term that is a key or an id finds it first: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1 (the pieces): `context --query` cuts the text of the query at white space. It cuts each piece of these characters at both ends: `"`, `'`, a backtick, `,`, `;`, `:`, `.`, `(`, `)`, `[`, `]`, `<`, `>`, `?` and `!`. A piece is empty after the cut: it is dropped. The terms of the query (the words) do not change.

Rule 2 (an exact piece): a piece is exact when it is equal to the id of a document, or to the key of a requirement of a document. The compare is exact: the case of a letter counts. A document that is a stub, a generated index or a document that moved has no exact piece. An id gives its document. A key gives the section of its requirement. The query reads its first 100 pieces between white space: a piece that is empty after the cut counts too. It names each document that they give, in the order of the pieces, then in the order of the documents. Only a search uses the names. A named document can have an id and several keys. A piece that is the id of a document and also a key of the same document gives both items. The pieces after the 100th are not used.

Rule 3 (a search): in a search with no target, a document that an exact piece names is in the list that its type gives (rules for each target, summaries, documents, inactive documents, research and on-request documents), also when no section of it matches the words, and it comes first in that list. The exact documents of one list are in the order of the words: the best one first, and the id breaks a tie. A list keeps each document that it has in 0.10.0. An exact document that it has not is added, at most 5 for each list, so a list can be longer than its limit. The limit, the rule of 90% and the count that decides which documents of the first list match count the documents of 0.10.0 only. Its item names the section of its first key. For an id only, it names the best section that matches the words, as for any other document. A document of the first list stays in the first list, and it comes first there. Its item names the section of an exact key. When the first list is in short, that section follows the sections that match in 0.10.0, at most 5 are added. It has a place only when each line, each line of headings and each section of 0.10.0 keeps its room. A document of another area (`--group`) is not added.

Rule 4 (a target): a request with a target or `--path` does not use the exact pieces. Its output is the output of 0.10.0, text and `--json`.

Rule 5 (the notes): a search that has an exact piece that names a document of the search has no note "the query has no terms" and no note "no document matches the query". A document of another area does not count. A query with no such piece has the notes of 0.10.0.

Rule 6 (no other change): a query with no exact piece gives the output of 0.10.0, text and `--json`. The line `query:` of the first line shows the words only.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the rank of `context --query`.
