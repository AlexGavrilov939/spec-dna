---
status: approved
---
# A query term that is a key or an id finds it first: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1 (the pieces): `context --query` cuts the text of the query at white space. It cuts each piece of these characters at both ends: `"`, `'`, a backtick, `,`, `;`, `:`, `.`, `(`, `)`, `[`, `]`, `<`, `>`, `?` and `!`. A piece is empty after the cut: it is dropped. The terms of the query (the words) do not change.

Rule 2 (an exact piece): a piece is exact when it is equal to the id of a document, or to the key of a requirement of a document. The compare is exact: the case of a letter counts. A document that is a stub, a generated index or a document that moved has no exact piece. An id gives its document. A key gives the section of its requirement. The query reads its first 100 pieces. It names each document that they give, in the order of the pieces, then in the order of the documents. The limits of the lists of a search cut the names in a search, and the plan cuts them in a request with a target. A named document can have an id and several keys. A piece that is the id of a document and also a key of the same document gives both items. The pieces after the 100th are not used.

Rule 3 (a search): in a search with no target, a document that an exact piece names is in the list that its type gives (rules for each target, summaries, documents, inactive documents, research and on-request documents), also when no section of it matches the words, and it comes first in that list. The exact documents of one list are in the order of the words: the best one first, and the id breaks a tie. An exact document takes a place of the limit of its list, and the limit holds: a list that exact documents fill keeps the best ones, and it adds no document by the rule of 90%. The count that decides which documents of the first list match is the count of 0.10.0: an exact document does not change it. Its item names the section of its first key. For an id only, it names the best section that matches the words, as for any other document. A document of the first list stays in the first list, and it comes first there. Its item names the section of an exact key. When the first list is in short, that section is the first of the sections that match. A document of another area (`--group`) is not added.

Rule 4 (a target): in a request with a target or `--path` and `--query`, the section of a requirement that an exact key names ranks before each other section that matches. Such a section counts as a match for the short entries. An exact id does not change the rank: the words rank the sections. The plan itself does not change: a section that the plan has not is not added.

Rule 5 (the notes): a search that has an exact piece that names a document of the search has no note "the query has no terms" and no note "no document matches the query". A document of another area does not count. A query with no such piece has the notes of 0.10.0.

Rule 6 (no other change): a query with no exact piece gives the output of 0.10.0, text and `--json`. The line `query:` of the first line shows the words only.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the rank of `context --query`.
