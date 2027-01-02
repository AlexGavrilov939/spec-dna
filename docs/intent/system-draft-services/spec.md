---
status: approved
---
# A better draft of the system model: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md) gives the reasons.

Rule 1 (the merge key): the compose reader takes a service that has the key `<<` with 1 alias (`<<: *base`), a list of aliases (`<<: [*a, *b]`), or a block list of aliases. An alias names the anchor of a mapping in the same file, such as `x-base: &base` or `web: &web`. The service gets the keys `build`, `image` and `depends_on` of each merged mapping as defaults. A key of the service wins over a key of the mapping. For a list of aliases, the first alias wins over the next ones. A mapping that itself has a merge key is read to a depth of 4. The work for 1 service is bounded: the reader counts each line of an anchor mapping that it reads, and a service that needs more than 10000 lines gives nothing. An alias that the reader met before costs the same lines again, so the count also bounds the time. The time of the reader grows at most in line with the size of the file times 10000. An anchor name is any text after `&` or `*` up to a space, a comma or one of `[]{}`. A service whose merge key names no anchor of the file, names a scalar, loops, or goes deeper than 4 gives nothing, as in 0.12.1. A service with `extends` gives nothing, as in 0.12.1. A service line that has an anchor (`web: &web`) is a service: its keys are read as for any service, and it is also the mapping of that anchor. An anchor must come before its alias in the file. A service with 2 merge keys gives nothing.

Rule 2 (the root): a service whose build context is the root of the repository (`build: .`, `build: ./`, or `build:` with `context: .` or `context: ./`) becomes a container with no `paths`. Its title is the name of the service. The draft has the comment `// build context: the root of the repository` above it. The `depends_on` of the service, and the `depends_on` of another service that names it, stay in the draft as relation comments, as for any other service. A service with a `build` of the root and an `image` is a root service. The root is no candidate for a directory with `paths`.

Rule 3 (the name): the system of the draft gets the name of the repository, for its id and for its title. The URL is the first value of `remote.origin.url`. The name is the last segment of the URL, with no query (`?`), no fragment (`#`), no final `/` and no `.git`. The name is used only if it has only letters, digits, `.`, `_` and `-`; otherwise the next source gives the name. So a name never holds a user name, a token or a host. A URL in the form `host:path/name.git` gives `name`. If there is no remote `origin`, or its URL gives an empty name, the name is the name of the folder of the main checkout: the parent of the common git folder when that folder is named `.git`. In a worktree of the repository, this is the folder of the main checkout and not the folder of the worktree. If none of these gives a name, it is the name of the folder of the root, as in 0.12.1.

Rule 4 (SD653): a file whose path is the script that `[system] command` names is not reported by SD653 as code with no owner. The value counts as a path only if it has a `/`. The path is compared after the parts `.` and empty parts are removed and the parts `..` are resolved; an absolute path counts if it is inside the root of the repository. A value with no `/` names no file. SD653 for each other file is as in 0.12.1, and the owner of the script by `paths` stays valid.

Rule 5 (no other change): for a repository that has no remote `origin`, is no worktree, and has no merge key, no anchor on a service line and no root service in its compose files, and keeps its git folder in the folder of the root (no `--separate-git-dir`), `adopt --system` gives the same output and the same exit codes as in 0.12.1. `--write` writes the same file. `adopt --system` still changes no file without `--write`.

## Interfaces

- none: the reference pages describe the command and the check. The contract that changes is the text of the draft and the findings of SD653.

## Decisions

- [ADR 0065](../../adr/0065-a-stable-export-and-a-cheap-check.md).

## Concerns

- [x] A remote URL with a secret in it (such as `https://user:token@host/owner/name.git`). Resolution: the name is the last segment only. The draft never prints the rest of the URL.
- [x] An anchor that loops. Resolution: a depth of 4, and then the service gives nothing.

## Open questions

- [x] Does the draft read a compose file with an alias of a scalar (`image: *img`)? Answer: no. It is out of scope, and such a service gives no `image`, as in 0.12.1.
