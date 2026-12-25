---
status: approved
---
# A query term that is a key or an id finds it first: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules.

Rule 1 (the pieces): `context --query` cuts the text of the query at white space. It cuts each piece of these characters at both ends: `"`, `'`, a backtick, `,`, `;`, `:`, `.`, `(`, `)`, `[`, `]`, `<`, `>`, `?` and `!`. A piece is empty after the cut: it is dropped. The terms of the query (the words) do not change.

Rule 2 (an exact piece): a piece is exact when it is equal to the id of a document, or to the key of a requirement of a document. The compare is exact: the case of a letter counts. A document that is a stub, a generated index or a document that moved has no exact piece. The query names at most the first 5 documents that its pieces give, in the order of the pieces, then in the order of the documents. The other exact pieces are not used.

Rule 3 (a search): in a search with no target, a document that an exact piece names is in the list that its type gives (rules for each target, summaries, documents, inactive documents, research and on-request documents), also when no section of it matches the words, and it comes first in that list, in the order of rule 2. Its item names the section of the requirement for a key. For an id it names the document, with the best section that matches, as for any other document. The limits of the lists do not drop it, and it takes the place of the last document of the list that has a limit. A document of the first list stays in the first list. A document of another area (`--group`) is not added.

Rule 4 (a target): in a request with a target or `--path` and `--query`, the section of a requirement that an exact key names ranks before each other section that matches. For an exact id, each section of that document that the plan has ranks so, in the order of the document. Such a section counts as a match for the short entries. The plan itself does not change: a section that the plan has not is not added.

Rule 5 (the notes): a query that has an exact piece has no note "the query has no terms" or "no document matches the query". A query with no exact piece has the notes of 0.10.0.

Rule 6 (no other change): a query with no exact piece gives the output of 0.10.0, text and `--json`. The line `query:` of the first line shows the words only.

## Interfaces

- None: no interface document describes `context`, and `docs/commands.md` describes it. The contract that changes is the rank of `context --query`.
