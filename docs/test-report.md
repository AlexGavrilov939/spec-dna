# Test reports

This page lets you look up how a `covers:` tag binds to a test case, for the author of a test and of `spec-dna.toml`. It gives the rule that binds a `covers:` tag to a test case, and the code tree and the stamp. It also gives the setup of a hook, the report formats and the proof levels.

A tag is a claim of the author. With `[evidence] reports`, a tag proves a requirement only when a test case that binds to it passed in a fresh report. Without the key, nothing changes: a tag alone is evidence, as in 0.7.1. An empty list is the same as no key. The `lite` profile turns the codes of the reports off. `[evidence] reports` and the group `reports` of `[rules]` are the only switches.

## Turn the reports on

Set the key in a pull request of its own, because SD503 counts `spec-dna.toml` with each other file. [The change guide](guides/test-reports.md#turn-the-reports-on-in-2-pull-requests) gives the 2 pull requests.

Make 3 steps in the job that runs the tests ([the change guide](guides/test-reports.md#test-reports-in-ci) gives them with an example):

1. Run the tests so that they write a report. spec-dna reads 2 formats ([The report formats](#the-report-formats)).
2. Stamp the report with one of these commands:
    - The first choice is `spec-dna evidence run -- <test command>`. It runs the tests, so it does steps 1 and 2 in one process. It writes `<report>.stamp` next to each report that the run wrote. The stamp holds the hash of the code tree, the hash of the report bytes and the kind `run`.
    - The other choice is `spec-dna evidence stamp` after the tests, in the same job. It writes a stamp of the kind `plain`. It adds a warning where the report looks older than the code tree ([The code tree and the stamp](#the-code-tree-and-the-stamp)).
3. Run `spec-dna check --reports`. `finish` reads the reports when the key is set, with no option.

`check --reports` and `finish` read the reports from the disk, also when git ignores them. A report counts when each of these facts is true:

- it is readable;
- git does not track it;
- it has a stamp;
- the stamp names the current code tree and the bytes of the report.

A plain stamp can say that its report is older than the code tree. The report then still counts, and SD622 warns. Add the reports to `.gitignore`.

While `reports` is absent or empty, `spec-dna evidence run` runs its program, stamps nothing, warns and exits with the code of the program ([evidence run](commands.md#evidence-run)). `spec-dna evidence stamp` runs no program, and it exits with code 3.

A glob of `reports` is a path from the repository root. An absolute path, a drive letter and a `..` segment are errors of the configuration (exit code 3). A folder that does not exist has no report (SD613). A folder can exist while spec-dna cannot read it. This is an input error (exit code 4), because it must not look like a project with no report.

With no fresh report, each full tag is unbound. Thus SD616 or SD617 still tell that the requirement is unproven. This is also true when a setting makes SD613 to SD615 a warning or turns them off. A report can be in no root: its path is below no `[[roots]]` path. Such a report takes the severity of the project for SD613 to SD615. The requirement keeps the severity of its own root.

## How a tag binds to a test case

A tag binds to one of these:

- the test that it stands directly above;
- the case that `case:` names in full;
- the cases that a `case:` wildcard names.

[The rule of a bind](#the-rule-of-a-bind) says which cases of the reports prove that test. The sections below give the details.

### The test under the tag

The scan starts at the line after the tag and reads at most 50 lines. It skips these lines:

- a blank line;
- a comment line: `//`, `/*`, `*`, `--`, `<!--`, and `#` that does not start `#[`;
- a decorator, an annotation or an attribute: `@<name>` with an optional group `(...)`, `#[...]` or `[...]` at the start of a line. An item continues on the next lines while one of its brackets stays open. The count of the brackets ignores the text in quotes. When text stays after the items on a line, that text is the definition line. Thus `@Test fun closes() {` and `[Fact] public void ClosesOnTimeout()` are tests with an attribute.

The first other line is the definition line. A definition on the line of the tag, before the text `covers:`, is the test of the tag: `def test_x():  # covers: ...`. A tag that stands in a comment on its own line has no definition before it.

A call head can stand on 2 lines. A definition line can be a call head that ends with `(`. These are `it(`, `test(`, `specify(`, `it.skip(`, `it.each(rows)(`, or the head of a group such as `describe(`.

The scan then joins the next code line to it, and it reads the title from that line. Blank lines and comment lines between the 2 lines do not count. A head that the scan reads on 1 line reads the same on 2 lines. The line of the definition stays the line of the head.

The same layout of a group head (`describe(` with its title on the next code line) gives the group of a test below it. A head that ends with `.each(`, `.runIf(` or `.skipIf(` is no such head, because its `(` opens a table or a condition.

This layout is for the form call only. The forms `def`, `fn`, `func` and method have the name before the `(`, so a head over 2 lines has nothing to join. A name that stands on a line of its own, before its `(` (`it\n('closes'`), stays a limit (`no-test`).

A definition line with less indent than the tag ends the scope of the tag. A tag in the body of a test thus stands above no test, also when the next test follows.

The definition line is a test when one form of this closed list matches it. The first form that matches decides.

| Form | Languages | The definition line | The name of the test |
| --- | --- | --- | --- |
| `def` | Python | `def <name>(` or `async def <name>(` | `<name>` |
| `fn` | Rust | `fn <name>(`, after any of `pub`, `pub(crate)`, `async`, `const` and `unsafe` | `<name>` |
| `func` | Go | `func <Name>(`, or `func (<receiver>) <Name>(` | `<Name>` |
| call | JavaScript, TypeScript, Ruby, Kotlin | `it`, `test`, `specify`, `example` or `scenario`, with any of `.only`, `.skip`, `.todo`, `.concurrent`, `.failing`, `.fails` and `.sequential`. It can also have `.runIf(<condition>)` and `.skipIf(<condition>)` with the condition on the same line. Then come `(` or a space, and a literal in `'`, `"` or a backtick. The literal can stand on the next code line when the line of the call ends with `(`. In Kotlin, `fun`, a text in backticks, then `(` | the text of the literal, or the text in the backticks |
| method | Java, Kotlin, C#, PHP, Scala | a word and `(`, where an annotation or an attribute came before, or where the line has `void`, `fun`, `function` or `def` before the word. | the word |
| explicit | each | `case:<name>` in the tag, or a wildcard `case:<text>*` | `<name>`, or each name that starts with `<text>` |

A tag binds no case in these 3 cases:

| Reason | The tag | Fix |
| --- | --- | --- |
| `no-test` | The definition line matches no form. These are an import, a statement in the body of a test, or a helper function that a runner does not collect | Put the tag on the line above one test, or add `case:"<name>"` |
| `group` | The definition line opens a group. The line has `describe`, `context` or `suite` (also `RSpec.describe` and `test.describe`). Or it has `class`, `object`, `mod`, `impl`, `module` or `namespace` with a space. A tag above a group binds no test of the group, and `check --reports` gives SD623 for it, also when the requirement has other proof | Put the tag above each test of the group, or add `case:"<name>"` |
| `template` | The literal of a call has a placeholder (`%`, `$` or `#{`), or the call has `.each`. One literal gives many names | Add `case:"<name>"` with one name of the report, or `case:"<text>*"` for all the names that start with the text |

### The rule of a bind

A bind is strong only when each case that it binds is an own case. A strong bind is silent. Each other bind is weak, and SD621 reports it.

- The identity of a test is the test file, the chain of the module, class or group titles around the definition, and the name. A report writes the test file as the `file` of a case, or as its whole `classname`. The row tail of a runner is no part of the identity: parameters, a data set, a subtest or the case of a macro.
- spec-dna builds the identity from the definition under the tag. An own case has this identity in the report, and no other definition of the project builds it.
- A case that names the test is another test only in one of these 2 conditions:
  - a field differs, and the report and the built identity both hold that field in full;
  - spec-dna finds the test of the case in another file by its [locator](#the-identity-of-a-case) ([A case of another file](#a-case-of-another-file)).
- Such a case leaves the set of the tag. No case leaves the set because another case fits better. Beside a weak pass, such a case can still decide ([The proof](#the-proof)).
- Each other case that names the test is a weak link. It stays in the set, and it takes part in [the proof](#the-proof).
- When spec-dna cannot build the identity, or the identity is not unique, the bind is weak.

The aim is that a failed case never proves a requirement, in each profile. Thus, when the runner wrote a case for the test under the tag, and that case failed, the tag does not read passed. A skipped case is no pass. When no run of the test passed, the tag does not read passed. A skipped run beside a passed run of the same own case reads passed, by the rule of [ADR 0024](adr/0024-test-report-as-evidence.md). A case leaves the set of a tag only in these 5 ways:

1. Its name does not name the test ([The cases that spec-dna reads](#the-cases-that-spec-dna-reads)).
2. Its `file` names another file.
3. spec-dna finds its test in another file ([A case of another file](#a-case-of-another-file)).
4. A field of the row differs, for a tag file of the language of the runner of that row.
5. That row holds the full name, and the name of the case is none of the built names.

The ways 2 to 5 trust what the report writes. Thus a weak pass has a second guard. Where the set of a tag gives passed and has no passed own case, a failed or skipped case that names the test decides. This also applies to a case that left the set ([The proof](#the-proof)).

A test that runs again under another name has a third guard. A failed run under such a name fails the tag, also beside a passed own case (limit 5).

[The limits](#the-limits-of-the-bind) give 3 kinds of loss that are still known (limits 5, 10 and 16):

- a tag with a passed own case of the same test, in the same report or another one;
- a case that the second guard does not count;
- a second name that the read does not find.

Thus a report that holds the full fields tells 2 tests of one name apart. A failed case of the other test does not touch the tag, and a passed case of the other test cannot prove it. A report that holds fewer fields puts the 2 cases in one set. SD621 then says so, and a fail or a skip of one of them leaves the requirement unproven.

### The cases that spec-dna reads

spec-dna reads each case whose name can name the test. This list is wide on purpose, and the identity then decides what each case is.

- The forms `def`, `fn`, `func` and method. The name of the test is a whole segment of the name of the case before its parameters. The separators of the segments are ` > `, ` › `, `::`, `/`, `.` and `#`. A space inside a name is no separator. The parameters start right after the name with `(` or `[`, or with the words `with data set`. Thus `test_x_slow` is not `test_x`.
- A Go method of a suite (`func (s *ValveSuite) TestCloses()`, testify) has the case `<Test function>/<method>`, for example `TestValveSuite/TestCloses`. The function is the one whose lines have `suite.Run(t, new(ValveSuite))` or `suite.Run(t, &ValveSuite{...})`, in the `_test.go` files of the same folder. The case of another function, a case with the method name alone, and a type that no function runs bind nothing (`no-case`). A function that runs 2 suites with a method of this name binds neither, because the 2 cases have one name.
- The form call: the literal is a whole segment of the name of the case, or the end of that name after a space. A name that has a segment of ` > ` never matches by its last word. In the 2 rows of jest-junit, the built name of its `ancestorSeparator` ` > ` or ` › ` counts too. That name is the groups joined with it, 1 space and the title, such as `Valves > timeout closes`. A Kotlin test with a name in backticks has its whole text as its name, with its parentheses and brackets. The report can add the parameters of the method.
- A case whose name is the built name of the test, with or without a row tail.
- For the end after a space, spec-dna looks only at the cases whose last word is the last word of the title.
- A word of the line that is not the name of the test never binds. In particular, the word `it` of an import line binds no case.

### The identity of a case

The identity of a case is its locator and its head. The head is the name without the row tail and without the prefix of a Playwright project. The locator says which file or suite holds the case. It is the first line of this table that the case has.

spec-dna reads the attributes `file` and `classname` of the test case itself, and the `classname` is the suite of the case. It does not read the `name` of the `testsuite` element.

| The case has | The locator | Kind |
| --- | --- | --- |
| a `file` | the path of `file` | full |
| a `classname` with a `/` and a `.` in its last segment, or with the extension of a script | the path | full |
| a `classname` with `::` | the binary id of cargo-nextest | full |
| another `classname` with a `/` | a folder path: a Go import path, or a folder of gotestsum `relative` | full |
| a `classname` of 2 or more segments joined by `.`, with no space | a dotted name: a module of pytest, or a class of the JVM or .NET | full |
| a `classname` of one word, or `.` | a word | relative to a root that the report does not give |
| a `classname` with a space, or equal to the name | none: it is a title | none |
| no `classname`, or an empty one: the line format, and a template of jest-junit or Vitest for a test outside a group | the path of a line of the line format, or none | full, or none |

A `classname` that equals a title reading of the test of a call is a title too, whatever its shape. The title readings are:

- the titles of the groups joined with each of the 3 joins (a space, ` > ` and ` › `);
- the first title of the chain;
- the title of the test;
- the full title.

For example, with `describe('format.js')`, the `classname` `format.js` is a title and no path.

### A case of another file

A case can name the test and belong to another file. An example is a test of another language in the same report. spec-dna leaves such a case out of the set in these cases:

- The case has the `file` of another file. This applies to each row.
- A field of its row differs, for a tag file of the language of the runner of the row ([The row of a case](#the-row-of-a-case)).
- spec-dna finds its test in another file. This applies to each row, and also to a pair that no row lists.

spec-dna finds the test of a case with no `file` in another file when each of these facts holds:

- Its `classname` is a full locator that names 1 file of the code tree, and not the tag file. For a folder path, [the table](#a-case-of-another-file) gives the count.
- A test of that file builds the name of the case, in the row of the case for the form of that test.
- spec-dna reads that test: each group around it and its title, each in full. A file with no indent, a group of a template and a title that is no literal make a test unreadable.
- The `classname` is no [title reading](#the-identity-of-a-case) of the test of the tag.

A word, `.` and a title name no file.

| The locator | The files that it names |
| --- | --- |
| a path | each file whose path equals it, or one of the 2 ends the other at a `/` |
| a binary id | each file whose stem is the part after the last `::`, and after its last `/`. Also each file with the stem `main` whose folder has that name. Also each Rust file of a binary that can write the binary id |
| a folder path | the `_test.go` files of each folder that [the Go row](#the-row-of-a-case) can read the path as. The path must name 1 folder, which is a package. Exactly 1 of its test files must build the name. A tag file in that folder keeps the case |
| a dotted name | spec-dna reads `$`, `+` and `\` as `.` here. The files are each file whose dotted path ends with the name or ends it at a `.`. Also each `.py` file whose dotted path does so for a part before one of its `.`, because a class of pytest follows its module. Also each `.java`, `.kt` and `.cs` file that declares its class in its package ([the class index](#the-class-index)) |

In each other situation, the case stays in the set as a weak link. The `classname` then names one of these:

- the tag file;
- more than one file;
- no file of the code tree;
- a file whose test spec-dna cannot read.

spec-dna reads each such file once in a run. `case:` reads the `file` only: a case whose `classname` names another file stays a weak link.

A case that leaves the set in one of these ways can still decide beside a weak pass ([The proof](#the-proof)).

### The chain of groups

spec-dna reads the chain from the indent of the lines. Each line above the definition with less indent must open a group. The group words are `describe`, `context` or `suite` (with `.only`, `.skip` or another suffix that keeps one title). They are also `test.describe`, `RSpec.describe`, `class`, `object`, `mod`, `module` or `namespace`. A line `{` alone and a line that starts with `)` do not count.

The title of a group of a call is one of these:

- a literal with nothing added, with no escape and no interpolation;
- a bare constant of Ruby, such as `describe Valve do`.

The chain is unreadable in these cases:

- a line with less indent is no group, for example an `if`, a function or an `impl`;
- a title is not such a literal or constant: a variable, `Valves::Valve`, a second title or `describe.each`;
- the file has no indent: a group at the indent of the definition stays open above it.

An unreadable chain does not always give a weak bind. For example, a Vitest `describe(TITLE, ...)` with a variable as the title can bind no case (`no-case`). Then `case:"<name>"` binds the case by its whole name.

The kinds of the groups must fit the form. The form `def` takes classes, `fn` takes `mod` blocks, `func` takes no group, and call takes the groups of a call. The form method needs a class, and it also takes namespaces. For the form method, spec-dna reads the line `package` or a file-scoped `namespace` too. The scanner reads lines, not a syntax tree, so it needs no language detection.

### The row of a case

The form of the definition and the shape of the case give the row. The extension of the test file does not choose the row. A path field is equal when the 2 paths are equal, or when one path ends with `/` and then the other path. This is because runners write paths from their own root. spec-dna removes `./` at the start, and it reads `\` as `/`. A case with the `file` of another file is another test in each row.

The path of a script can also be the title of a group, such as `describe('format.js')`. Thus the row of Vitest and Playwright does not exclude a case because its `classname` is the path of another script. The case has the row of jest-junit with its defaults. Only one rule excludes it: [spec-dna finds its test in another file](#a-case-of-another-file).

A field of the row of pytest, cargo-nextest, Go, or JUnit and xUnit decides only for a tag file in the language of the runner. These files are `.py`, `.rs`, `.go`, and `.java`, `.kt` or `.cs`. Examples of another tag file are a `func` of Swift and a `def` of Scala or Ruby. For such a file, the row builds no name and no field differs. Thus the case stays a weak link unless spec-dna finds its test in another file.

| Row | Form and shape of the case | The identity that the case must have | Full fields | Weak when |
| --- | --- | --- | --- | --- |
| pytest, `xunit2` | `def`; a dotted `classname`, no `file` | `classname`: the dotted path of the file and the class chain, where one ends the other at a `.`. Name: the function, then `[...]` | `classname`, name | the chain is unreadable |
| pytest, `xunit1` | `def`; `file` and `classname` | the `file`, and the `classname` and name of `xunit2` | `file`, `classname`, name | the chain is unreadable |
| cargo-nextest, integration test | `fn`; a `classname` with `::` | `classname`: `<package>::<binary>`. The binary is `<name>` for `tests/<name>.rs`, or `<dir>` for `tests/<dir>/main.rs` and its modules. Name: the module path under the binary, the `mod` chain and the function, then `::<row>` | `classname`, name | there is no `Cargo.toml`, and 2 crates have the binary. The scanner cannot build the identity when `tests/<dir>/main.rs` is not in the code tree and is no untracked test file |
| cargo-nextest, unit test | `fn`; a `classname` `<package>` or `<package>::bin/<name>` | `<package>` for the library, and `<package>::bin/<name>` for a binary. A module file of `src/` is in the library when the crate has only `src/lib.rs`, and in the binary `bin/<package>` when it has only `src/main.rs`. With both, a root file tells the target when 2 facts are true. It has the line `mod <name>;` for the first module segment with no indent. The other root file has no such line at any indent. `src/bin/<name>.rs` is `bin/<name>`. Name: the module path of the file, the `mod` chain and the function, then `::<row>` | `classname`, name | there is no `Cargo.toml`. A module file is also weak when no root file is there. It is also weak when the crate has both roots and the lines do not tell the target. This is true when both have the line at some indent, neither has it, or only one has it, with an indent |
| Go | `func`; any `classname` with no `::` | the import path (the `module` line of `go.mod` and the folder below it). Or it is the folder below the module (gotestsum `relative`, with `.` for the root of a module). A word also reads as the last segment of the import path (gotestsum `short`), for the root package too. With no `go.mod`, the folder ends the `classname`. Name: the function, then `/<subtest>`. A testify method: `<function>/<method>` | `classname`, name | a word that more than one folder of the code tree reads as. Also `.` with 2 or more `go.mod` files in the code tree (`not-unique`). With no `go.mod`: the root package, a word that is the last segment of the folder, or 2 folders that end the `classname` |
| JUnit and xUnit | method; a dotted `classname`, no `file` | `classname`: the full class name. This is the package or namespace and the class chain. 2 classes of one name in 2 namespaces are 2 identities. `$` and `+` read as `.`. With no `package` or `namespace` line, the class chain ends the `classname`. The `classname` must then also name the tag file. Name: `M`, `C.M` or `N.C.M` (`MethodFormat`), then `(...)` or `[...]` | `classname`, name | a method with `@DisplayName` or `DisplayName =`. A test of a nested class whose case has the outer class as its `classname`. No `package` or `namespace` line, and a `classname` that does not name the tag file |
| PHPUnit | method; `file` and `classname` | the `file`. The `classname` ends with the class chain. Name: the method, then the words `with data set` and the data set | `file`, `classname`, name | the chain is unreadable |
| RSpec, jest-junit with `addFileAttribute` | call; `file` and `classname` | the `file`. Name: the titles of the groups and the literal, joined with a space. RSpec writes no space between a group of a bare constant and a group below it whose title starts with `#`, `.` or `::`. The joins of Vitest and Playwright count too. So does the name that jest-junit writes with `ancestorSeparator` ` > ` or ` › `. That name is the groups joined with it, then 1 space and the title. With no group, the title after one space counts too: jest-junit joins an empty `classname` and the title | `file`, name | a title is not a plain literal |
| Vitest, Playwright | call; a `classname` that is a path of a script | `classname`: the path. Name: the titles and the literal, joined with ` > ` (Vitest) or ` › ` (Playwright). A `[<project>]` prefix of Playwright goes | `classname`, name | a title is not a plain literal; some such titles bind no case |
| jest-junit, the defaults | call; a `classname` that is no path of a script, or the path of another script | the name is one of 3 forms. The first is the join with a space, ` > ` or ` › `. The second is the groups joined with ` > ` or ` › `, and the title after 1 space. The third, with no group, is the title after one space | name | always: with no `file`, no field names the test file |
| Line format | any form; no `classname` | the name | none | always |
| Another pair | for example `fn` with a dotted `classname` that is no package name | none | none | always |

The package and the import path come from the nearest `Cargo.toml` (`[package] name`) and `go.mod` (the line `module`). For each, the nearest file at or above a Rust or Go test file counts. A bind reads these files from the working tree, each one once. Together with the test file of the tag, a bind reads:

- the `Cargo.toml` and `go.mod` files above;
- `src/lib.rs` and `src/main.rs` of the crate of a module file;
- the `_test.go` files of the folder of a Go test file.

It also reads the list of the paths of the code tree, with the test files that git does not track. A tag in a JVM or .NET file also reads [the class index](#the-class-index).

### A unique identity

The identity is not unique when another definition can build it:

- the same name 2 times in one chain, 2 methods of one name (an overload), or 2 RSpec examples with one full title;
- a call with any modifier of the form table: `test.skip('closes')` beside `test.runIf(true)('closes')` is 2 definitions;
- a template with a literal and no placeholder, such as `it.each(rows)('closes')`, that has the full title of the test;
- a template of the file, in any group, that can give a full title of the test. For this, spec-dna reads each placeholder (`%s`, `$name`, `${...}`, `#{...}`) as any text. The full titles of a template are its titles and its literal, joined with each join of a call. A template whose chain is unreadable counts when its literal can give the title of the test. The literal can follow a table on more than one line;
- a line `include_examples` or `include_context` in a group of the chain. This is because RSpec writes the examples of another file with the title and the `file` of this group;
- a `func` of the same name and receiver in another `_test.go` file of the folder, for example for other build constraints;
- a method of the same name in a class inside the class of the test. This is because a newer Surefire writes the outer class for such a method;
- a `mod` with the name of a Rust test, for a case that its rows share;
- a method whose display name is the name of the case;
- a definition of the same name whose chain is unreadable.

It is also not unique when its file field names more than one file of the code tree with the extension of the tag file. For a word of Go, spec-dna counts each folder that reads as the word, and for `.` each `go.mod` of the code tree. For a word of pytest, it counts each module with that stem. Each file of the code tree counts, also outside `[evidence] tests`, and each test file that git does not track.

For the JVM and .NET, the full class name counts, never the stem of the file. spec-dna counts the files whose dotted path ends with the full class name. It also asks [the class index](#the-class-index).

Examples of an identity that is not unique:

- `tests.test_api` in 2 packages of pytest with no root;
- one binary in 2 crates with no `Cargo.toml`;
- one `spec.ts` path in 2 projects;
- one Java class in 2 modules;
- a `partial` class of C#.

### The class index

For a tag in a `.java`, `.kt` or `.cs` file, one more rule applies. The identity is also not unique when another file of one of these 3 kinds declares the class. The extension counts in any letter case, for the file of the tag and for each other file. The folders and the names of the files do not count. This applies to the test under the tag and to `case:`.

spec-dna builds the index one time in each run, when the first tag needs it. It reads each such file of the code tree, and each such test file that git does not track. It keeps a hash of each class name that a file declares, with the namespace lines of the file, and no text of a file. If 2 names have one hash, a bind can be weak, and no bind becomes silent.

- A declaration is one of these words and the name after it:
  - `class` or `interface`;
  - `object` in a `.java` or `.kt` file;
  - `enum` in a `.java` or `.cs` file;
  - `struct` in a `.cs` file.

  Modifiers, annotations and attributes can stand before the word, on the same line. Thus `data class`, `enum class`, `record class`, `record struct`, `readonly struct`, `ref struct` and `partial class` count.
- In a `.java` or `.cs` file, the word `record` and a name on the same line can also be a declaration. They are one when `(`, `<`, `{`, `:`, `;` or the end of the line comes after the name. Thus `record ValveTest(int id)` counts, and `record.close()`, `Record record)` and `void record()` do not. In a `.kt` file, `record` declares nothing.
- The namespace of a `.java` or `.kt` file is its `package` line. A `.cs` file has the name of each of its `namespace` lines, and each name that some of them give when joined in their order. Thus `namespace A {` and `namespace B {` also give `A.B`.
- For a nested class, the index compares the outermost class. It records no nesting, so each class with that name counts, also a nested one.
- With no `package` or `namespace` line in the tag file, 2 namespaces count. These are the default one, and the part of the `classname` before the class chain.
- For `case:`, the last part of a dotted `classname` is a class. So is each part before it that the tag file declares.
- spec-dna reads lines. It does not read the rest of a line after `//`, or after a `/*` with no `*/` on the line. It does not read a line that starts with `*` before its `*/`, or a `#` line of a `.cs` file. It also does not read a comment or a string that starts and ends on one line.

  Another line of a comment or of a string reads as code. A `package` or `namespace` counts only when the line ends after its name, or goes on with `;` or `{`. A line that reads as code can make a bind weak without a twin. Limit 15 gives the one case where it can hide a twin.

### The proof

The worst of all identities of the set decides: a failed case, then a skipped case, then a passed case. An empty set gives `no-case`. A case that passed after a rerun (`flakyFailure`, `rerunFailure`) counts as a fail. A skipped case is no pass and no fail. Each row of a table and each subtest is a case of its own, so a skipped row leaves the requirement unproven. Each weak link is a case of its own too.

A failed case of [a second name](#the-limits-of-the-bind) of the test (limit 5) makes the tag read failed. This occurs after the set decides, also beside a passed own case. SD624 and SD617 name that case with its `classname`, and its `file` where the report has one, and the set is shared. A skipped or passed case of a second name changes nothing, so a second name never proves a tag. Such a case is no case of the set: `cases`, `fit` and SD621 keep the values of the set. A tag that binds no case keeps its reason, and `case:` has no second name.

A weak pass does not stand beside a failed or skipped case of the name. The set alone can give passed and have no passed own case. In that condition, spec-dna also reads each case of the reports that names the test, in the set or not. A failed one makes the tag read failed. Else a skipped one makes it read skipped.

SD624 (a failed case), SD616 (a skipped case) and SD617 say that the tag has no passed case of its own test. They name that case with its `classname`, and its `file` where the report has one. The set is shared, SD621 keeps its cause, and `cases` and `fit` stay those of the set. A tag with a passed own case keeps its result, and so does a tag with no bound case.

Here a case names the test when 2 conditions are true. Its name has a form of the name of the test ([The cases that spec-dna reads](#the-cases-that-spec-dna-reads)). Also, one of these facts holds:

- its head is a built name of the test in the row of the case;
- the row of the case reads no field, as in the line format, or it holds no full name of the test;
- its `file`, or with no `file` its `classname`, names the tag file;
- for a call, its `classname`, alone or followed by a space and its `name`, is a full title of the test. A template of jest-junit can write it so;
- for a call in 2 or more groups with a literal title, its name has 3 parts. They are the titles joined by 1 separator, a space and the title of the test. The separator has no letter and no digit, and jest-junit writes the name so with that `ancestorSeparator`. The separators ` > ` and ` › ` give built names, so such a case is in the set.

A skipped case of a second name does not count here. With `case:`, each case whose `name` equals the value counts. For a wildcard, each case whose `name` starts with the text before the `*` counts. In both forms, a case with the `file` of another file also counts. Thus a tag with weak links only also reads failed when a test of the same name in another file or language failed. An example is an end-to-end test with the same titles.

A case of another full name, such as `Pump closes` for the test `Valves closes`, does not count when each of these facts is true:

- its row holds a full name;
- neither its `file` nor its `classname` names the tag file;
- its `classname` gives no full title of the test.

The clause of the full title can also count a case of another file or language. Its `classname`, alone or with its name, gives that title. An example is a JUnit case of the class `Valves` with the method `closes`.

An own case that comes more than once is one test that ran again. It passed when a run passed and no run failed. This applies to a case once in each of several reports. In one report, it applies only to the projects of Playwright. These are a title joined with ` › `, or a title with a `[<project>]` prefix, in a `classname` that is a path.

Each other repeat is a case of its own, so a skipped repeat leaves the requirement unproven. This includes each repeat of an identity that is not unique, and each repeat in one report of jest-junit or Vitest. [Limit 14](#the-limits-of-the-bind) tells which test of Playwright is no such run.

A requirement passes when a tag of it is proven and no case of its tags failed. A `verified-by` record is a check by a person: the report does not apply to it.

A bound case that failed gives SD624 with `check --reports`. SD624 is an error in `standard` and `strict`, also when another case of the requirement passed ([Diagnostics](diagnostics.md#test-reports-sd613-to-sd617-and-sd621-to-sd624)). A requirement that a change adds or changes gives SD617 as well. When a tag binds no passed case and no bound case failed, SD616 or SD617 gives one reason. The list is closed:

| Reason | Meaning |
| --- | --- |
| `no-test` | The tag stands above no test |
| `group` | The tag stands above a group |
| `template` | The test under the tag has a template name |
| `no-case` | No case of a fresh report names the test in the file of the tag. For `case:`, no case has the name. For a wildcard, no case of the test file has a name that starts with the text before the `*` |
| `outside-tree` | The test file of the tag is not in the code tree ([The code tree and the stamp](#the-code-tree-and-the-stamp)) |
| `long-name` | No case names the test. A case that can be of the test file holds the name of the test in a long name. That name has more than 256 characters or more than 32 separators. spec-dna does not read each part of such a name: add `case:"<name>"` |
| `no-report` | No report is fresh |

A failed case and a skipped case give their own text, with the name of the case. The text of SD624 also names the place of the tag. It names the `classname` and the `file` of the failed case where the report has them.

A set is shared when more than one identity or repeat of it decided. The message then names the test and the case. Its text is ``the tests of the name `<name>` in <path> share their cases, and the case `<case>` was skipped``.

Where a rule beside the set decided, the message names the case with its `classname`, and its `file` where the report has one. It has one of these texts:

- ``the test `<test>` of the tag at <at> runs again as `<classname>` (a subclass or an import), and that case `<case>` failed``;
- ``the tag at <at> has no passed case of its own test `<test>`, and the case `<case>` of `<classname>` with the name of the test failed`` (or ``was skipped``).

### The name of a case with `case:`

`case:<name>` follows the ids of the tag: `# covers: loans#renew case:test_renew_on_time`. Use `case:"<name>"` when the name has a space or a `#`. The value is the whole `name` of the case as the report writes it, and it equals the name byte for byte. A part of a name binds nothing: `case:closes` does not bind the case `Valves closes`. The message then names the cases of the report that end with the value. A `*` at the end of the value is the exception.

A tag with `case:` needs no test under it. Each of these makes the `case:` not valid:

- no name;
- a space after the colon;
- a quote that is not closed;
- an empty name in quotes;
- a `"` inside the name;
- another `"` in the rest of the line;
- a second `case:` word before the next `covers:` of the line.

A tag with a `case:` that is not valid binds no case. The reason is `no-case`, and the message says that the `case:` is not valid. Such a tag never binds the test under it. One tag takes one `case:`, so write one tag for each case, or one wildcard for the cases of a test. Write the name without a `"`, with no space after the colon.

The value takes the place of the built name, and spec-dna builds no name. A case with the `file` of another file is another test. Each other case of the name is in the set. Such a case is an own case when a full field ties it to the tag file:

- its `file`;
- a `classname` that is the path of the file;
- for a Rust file, the binary id of the file with the package of `Cargo.toml`;
- for a Go file, the import path or the folder;
- a dotted `classname` that names the file. Classes that the tag file declares can follow the file. They can also follow the package or namespace of the file.

A case whose `classname` names another file is weak, never another test. This is because `case:` exists for a layout that spec-dna reads wrong. Thus [the step of another file](#a-case-of-another-file) reads only the `file` for `case:`. A case with no full field is weak, also when it is the one case of the name. 2 own cases of 2 identities are not unique. Thus `case:` ends only the SD621 of the cause `no-identity`.

#### The wildcard

A `case:` value can end with `*`, with 1 or more characters before it. Such a value binds each case of the reports whose name starts with the text before the `*`. Write the start of the name as the report writes it, with the titles of the groups. For example, `case:"Counter daily counts car*"` binds `Counter daily counts car 1` and `Counter daily counts car 2`.

Use it for a parameterised test. In such a test, each row has a name of its own. Examples are `closes[1]` and `closes[2]`, or `Valves closes a` and `Valves closes b`. These rules apply:

- The `*` is no other part of the value, and there is no other wildcard. A value that does not end with `*` equals the name, as before. The value `*` alone has no text before it, so it is a whole name. It binds a case whose name is `*`, and no other case.
- The compare is by the start of the whole name, byte for byte, as for an exact value. It reads the name that the report writes, with its project prefix (`[<project>]`) and its row tail.
- The compare reads each case of the reports. A case with the `file` of another file is another test, and it is no case of the tag.
  - Each other case is in the set, also a case with a `classname` that names another file. A report with no `file` does not say that the case is no case of the tag. A test of another file can also run the test of the tag again (a subclass).
  - Such a case is an own case when a full field ties it to the tag file. Else it is weak (SD621), and a weak case that failed fails the tag.
  - Thus a test of another file whose name starts with the same text can fail the tag. Write a text that only the rows of the test start with. The worst case of the set decides.
- spec-dna judges the identity for each name: the cases of 2 names are 2 cases of the set, and they are no clash. The cases of one name in 2 identities are not unique, so they are weak (`not-unique`, SD621).
- A wildcard that binds no case gives the reason `no-case`. The message says that no case of the test file has a name that starts with the text before the `*`.
- A case of another test of the tag file is weak.
  - An own case is weak (`not-unique`, SD621) when it belongs to another test of the tag file. It belongs to such a test in one of these conditions:
    - Its whole name, without a project prefix, equals the name of another literal test. That name is the name of the definition, or for a call its full title with the titles of its groups (`Valves closes slowly`).
    - It is a row of another test. This means that its name is the name of that test before a row tail (`test_closes_slowly[1]`, `testClosesSlowly(int)`) or before a `/` (`TestOpensSlowly/a`). Or a template of that test makes its title (`Valves closes slowly 1` for `closes slowly %s`).
  - The test under the tag is no other test. A test with a shorter name does not own a row of the test under the tag.
  - A tag that stands above no test has no test under it, so no test of the file is another test.
  - Thus the rows of another test are weak for `case:"closes*"`, and the tag gets SD621. Write the text so that it names the parameterised test only.
- [ADR 0034](adr/0034-the-identity-of-a-test-case.md), the amendment of 2026-11-30, holds the rule.

### The weak bind (SD621)

A bind is weak when a case of its set is weak. SD621 names one cause, the first of this list that a case of the set has:

| Cause | The weak case | The way out |
| --- | --- | --- |
| `no-identity` | spec-dna cannot build the identity from the lines. The reason can be an unreadable chain or a title that is no plain literal. It can also be a layout of a file that the path does not tell, or a display name | Add `case:"<name>"` if the case is the test under the tag |
| `not-unique` | The identity is [not unique](#a-unique-identity) | Rename one of the tests or files, or set the runner so that its report tells them apart. `case:` cannot help, because the names are equal |
| `by-name` | No full field ties the case to the test: the report or the project does not hold the field | Use [the setting that gives a strong bind](#the-settings-that-give-a-strong-bind) where the runner has one. Or keep the `Cargo.toml` or `go.mod` above the test file |

A weak bind still counts. With no case of the test and a passed case of its twin, the result is passed with SD621. In `standard` SD621 is a warning, and in `lite` it is off.

In `strict`, with no rule for SD621 or for the group `reports` (in a root or in `[rules]`), the level depends on the bind:

- SD621 is an error when [a documented setting of the runner](#the-settings-that-give-a-strong-bind) removes each weak link of the tag.
- It is a warning in each other case.

A rule for SD621 or for the group `reports` gives its severity to each line, as for each other code. For a requirement that the change adds or changes, `finish` stops at step 5.4 only on a line that is an error. In the JSON output, the field `severity` of each line gives its level. The fix at the end of a line names the setting, or says that no setting of the runner gives a strong bind.

### The settings that give a strong bind

spec-dna binds the reports of these runners in its tests, at these versions (`tests/fixtures/runners/`). `generate.sh` of that folder writes the reports again.

| Runner (tested version) | Default report | Strong bind with | SD621 in `strict` |
| --- | --- | --- | --- |
| Vitest 5.1.1 | the `classname` is the path of the file: strong | the default. `addFileAttribute: true` adds `file` | error for a `classnameTemplate` that writes a title or a title reading |
| jest 30.5.2 with jest-junit 17.0.0 | the `classname` equals the `name`, and there is no `file`: weak (`by-name`) | `addFileAttribute: "true"`, or `classNameTemplate: "{filepath}"` | error |
| pytest 9.2.0 | `junit_family = xunit2`: the dotted module path: strong | the default. `xunit1` adds `file` relative to the rootdir, which changes the `fit` and no weak bind | warning |
| cargo-nextest 0.9.152 | the binary id and the test path: strong with a `Cargo.toml` above the test file | no setting: cargo-nextest writes no file. A weak bind of cargo-nextest comes from the layout | warning |
| gotestsum 1.13.0 | `--junitfile-testcase-classname=full`, the default: the import path, strong with a `go.mod` | the default. `relative` and `short` write a folder or a word, which 2 packages can share | error for such a word, when the import path names one folder |
| go-junit-report 2.1.0 | the import path: strong with a `go.mod` | the default. It has no setting | warning |

A setting counts for a weak case in 2 cases only, and only when each weak case of the set is one of them:

- A case of the row of jest-junit with its defaults (a call, with no `file`), when each of these facts is true:
  - the cause is `by-name`;
  - the `classname` is a title (it has a space, or it equals the name) or a [title reading](#the-identity-of-a-case);
  - spec-dna builds the identity of the test, and no other definition builds it.

  With `case:`, the tag file is a script, and the `classname` is a title. Each other `classname` in this row, such as a module of pytest, has no setting.
- A word or `.` of Go with a `go.mod`, when 2 facts are true. The cause is `not-unique` only because more than one folder reads as the word. The import path of the package names one folder.

Each other weak case has no such setting. This applies to these:

- the cause `no-identity`;
- a twin, an overload, a template or 2 files of one identity;
- the line format;
- a pair that no row lists;
- cargo-nextest with no `Cargo.toml` or with a module in both root files;
- Go with no `go.mod`;
- pytest.

A setting does not give a strong bind where 2 files have one identity. The bind then stays weak with the cause `not-unique`, and that SD621 is a warning.

[The field `binds`](commands.md#show) has these values:

- `fit` is the full field that tied the own cases (`name` when none did);
- `cases` is the number of bound cases;
- `shared` is true when the worst of more than one identity or repeat decided.

### The report shapes of the runners

The shapes below come from the documentation or the source of each runner. A table test of spec-dna binds each row of this page in memory against neighbors of the same name. Tests with report files run the shapes of 7 runners (pytest, cargo-nextest, Jest, Vitest, go-junit-report, Surefire and PHPUnit).

More tests bind the reports that Vitest, jest with jest-junit, pytest, cargo-nextest, gotestsum and go-junit-report wrote ([The settings that give a strong bind](#the-settings-that-give-a-strong-bind)). A layout that this page does not read gives a weak bind, or the reason `no-case`.

| Runner and producer | `classname` | `name` | `file` |
| --- | --- | --- | --- |
| pytest, `junit_family = xunit2` (the default) | `tests.test_valves`, or `tests.test_valves.TestValves` in a class | `test_closes_on_timeout`, `test_closes[1-2]` | none |
| pytest, `junit_family = xunit1` | the same | the same | `tests/test_valves.py` |
| cargo-nextest, an integration test `tests/valves.rs` | `<package>::valves`, with the `-` of the package | `closes`, or `<module>::closes` | none |
| cargo-nextest, a unit test | `<package>`, or `<package>::bin/<name>` | `<module>::tests::closes` | none |
| Jest, jest-junit, the defaults | `Valves closes on timeout`. For a test outside a group, one space stands before the title | the same as the `classname` | none |
| Jest, jest-junit, `addFileAttribute: "true"` | as above | as above | `tests/valves.test.js` |
| Vitest, `--reporter=junit` | `tests/valves.test.ts` | `Valves > closes on timeout` | none |
| Playwright, the JUnit reporter | the path from its `rootDir`, for example `valves.spec.ts` | `Valves › closes on timeout`, with a `[<project>]` prefix only with `includeProjectInTestName` | none by default |
| Go, go-junit-report | `example.org/app/valves` | `TestTimeout`, `TestTimeout/no_reply` | none |
| Go, gotestsum, the default (`full`) | as go-junit-report | as go-junit-report | none |
| Go, gotestsum, `--junitfile-testcase-classname=relative` or `short` | `relative`: the folder below the module, `.` for its root. `short`: the last segment of the import path. Each one is less identity than `full` | as go-junit-report | none |
| Vitest, `classnameTemplate: '{classname}'` | the titles of the groups, or empty for a test outside a group | `Valves > closes on timeout` | none |
| Java and Kotlin, Maven Surefire with JUnit 5, the phrased names off | `com.example.ValveTest`. For a nested class, Surefire 3.2.5 writes `com.example.ValveTest$Nested`, and a newer Surefire can write the outer class | `flushesFirst`, `flushesFirst(int)[1]` | none |
| PHP, PHPUnit `--log-junit` | `Tests.ValveTest` | `testClosesOnTimeout`, `testClosesOnTimeout with data set #0` | the absolute path |
| Ruby, rspec_junit_formatter | `spec.valve_spec` | `Valve closes on timeout` | `./spec/valve_spec.rb` |
| .NET, JunitXml.TestLogger | `Valves.Tests.ValveTest` | `ClosesOnTimeout`, `ClosesOnTimeout(seconds: 30)` (with `MethodFormat`, the class or the namespace comes first) | none |

No report that a real runner wrote confirms these shapes:

- the base folder of the path of Playwright;
- the default display name of xUnit;
- the `$` of a `@Nested` class of JUnit;
- the rows `name(int)[1]` of Kotlin.

A report of cargo-nextest confirms that the binary id keeps the `-` of a package name.

A nextest report has no skipped test by default, so the tag of a skipped test finds no case (`no-case`). With the phrased names on, Surefire writes the display names. The name of the method is then no part of the name of the case, and the tag needs `case:`. JunitXml.TestLogger takes the name from the method in its current source. Other versions and other runners can write a display name, so a method with a display name gives a weak bind.

### The limits of the bind

A report cannot tell these cases apart, or the scanner cannot read them. Each one is a limit of the bind, not an error. When the scanner sees the clash, the bind is weak (SD621).

1. One `classname` for 2 files in a repository of several projects. These are:
    - 2 `rootdir` folders of pytest;
    - gotestsum `short`;
    - the default package of Java or one full class name in 2 modules;
    - one C# class in 2 projects or a `partial` class;
    - projects of Playwright with one relative path.

    The scanner sees the clash when the paths show it. For the JVM and .NET, [the class index](#the-class-index) also sees each `.java`, `.kt` or `.cs` file of the code tree that declares the class. So for them, a silent bind needs a twin outside the code tree (limit 2), or one of limit 15.
2. A clash with a file outside the code tree: an untracked file outside `[evidence] tests`, or a file that `tree-exclude` matches. The stamp does not cover such a file, so the bind does not read it.
3. jest-junit with no `addFileAttribute`: always weak.
4. A Rust or Go tree with no `Cargo.toml` or `go.mod` above the tag file, and a binary, a module path or a folder that 2 files share.
5. Tests that run again under another name. A test of a class runs again in each subclass, and in Python also in a module that imports it. This applies to a tag above a test in a class, or above a function of pytest. spec-dna then reads the class lines and the `from` imports of some test files. These are the files that `[evidence] tests` matches, of the language of the tag file. spec-dna reads each file once in a run, before the tag reads any case. A failed case of a second name fails the tag ([The proof](#the-proof)). These lines give a second name:
    - a class that names the class of the test as a base, also through more subclasses (pytest; Java, Kotlin and C#; PHPUnit). This does not apply to a class that defines the test itself, because it then runs its own test.
        - No class below it counts through it, and a class with a second base can still count through that base.
        - A definition is a line of the body of the class. In Python it is a `def` or an `async def` of the name, or a statement that binds it. In Java, Kotlin and C# it is a method of the name with the parameter types of the test. In PHP it is a function of the name.
        - In Java, Kotlin and C#, a method of the name with other parameter types is an overload. The class stays a second name, and then a case counts only with the parameters of the tagged method. With no parameters, this is a name with no `(`, or with `()`. Else it is a JUnit tail of its types, or the names that xUnit writes. A tail that spec-dna cannot compare counts;
    - a Python line `from <module> import <names>` of the module of the test, with the test function (a test with no class), such a class or `*`. The line is at the module level (also under `if`, `try`, `with` or a loop).
        - It counts only when no later statement of the top level of the module binds the name again, such as `test_closes = None` or `def test_closes():`. Such a statement starts at the left margin. No `if`, loop, `try`, `with` or other head of a block comes before it on its line.
        - A binding in a block never takes the name away, because the block can fail to run. Such a block is under `if`, `else`, `for`, `while`, `with`, `try`, `except`, `finally` or `match`, or in a function or a class. This also applies on 1 line, such as `if SKIP: test_closes = None`.
        - A default of a parameter of a `lambda` binds nothing.
        - A statement of the top level takes the name away also when it keeps the same test, such as `test_closes = pytest.mark.slow(test_closes)`. A failed run under the imported name then does not count.
        - A later `import *` of another module is no binding. A name with `as` is an alias.
        - An absolute module names the file beside the importing file when there is one. Else it names each file whose dotted path relates to it.

    Each gives a second name. That name is the module or the package of that file with its class chain, and the name of the test. For PHPUnit it is its `file` with the class, and the name of the test. A base names a class by the last part of its name. Thus a class of the same name in another module counts too, and can fail a tag of another test.

    The read skips the lines that hold no code. These are a block string of Python that starts a statement, and a text block of Java and Kotlin. The read also skips a `/* */` comment of Java, Kotlin, C# and PHP. A block with no end skips nothing. Where spec-dna cannot tell, it keeps a second name.

    A line inside another string, such as a C# raw string or a PHP heredoc, reads as code. It can give a class line or an import, and it gives no definition and no later binding. A statement directly after a condition on its line, such as `if x: test_closes = None` in a class body, is no definition. A later part of such a line, as in `if x: pass; test_closes = None` in a class body, still reads as a definition. Thus a failed run under that subclass then does not count.

    The read has bounds:
    - a class header with no end within 64 lines and 16 KiB names each class as a base;
    - a statement of Python that does not end within 200 lines and 64 KiB is not read, so it is no import. After it, spec-dna reads the imports of that file, but no definition and no later binding, so no second name goes;
    - the table of 1 language holds 1,000,000 class lines, and 1,000,000 names of imports, definitions and bindings. At a bound the read stops. Then each failed case with the name of a tagged test under another `classname` counts as a case of a second name.
    - spec-dna reads no class line with more than 16 annotations, attributes or modifier words before `class`. It reads no class inside more than 32 groups, and no `classname` with more than 32 dots. It gives no message. A second name past such a bound is lost, so a failed run under it does not count.

    It does not find these:
    - an alias of a base or of an import (`import TestValve as V`), and an import of a re-exported name;
    - a subclass that binds the name again to the same function in its body, such as `test_closes = TestValve.test_closes`. spec-dna reads that line as a definition of the test. Thus the subclass gives no second name, and spec-dna does not count a failed run there. A tag with `case:test_closes` can be in the file of the subclass. It binds each case of that whole name with no `file` or with the `file` of that file. The failed run then counts, as a weak bind (SD621). A failed case of that name in another module with no `file` then counts too;
    - an override that calls the test of its base. Examples are `def test_closes(self): super().test_closes()` in Python, `super.closes()` in Java and Kotlin, or `base.Closes()` in C#. spec-dna reads the override as a test of the subclass itself. Thus the subclass gives no second name, and spec-dna does not count a failed run there. Put the same `covers:` tag above the override too. It binds the case of the subclass, and a failed case of any tag of a requirement leaves the requirement unproven;
    - a class that the code makes at run time, and a hook, a plugin or a `conftest.py` that collects the test again;
    - a base outside the code tree, or in a file that `[evidence] tests` does not match;
    - an interface, a default method or a trait, and shared examples of RSpec;
    - an import from a module that imported the test itself, and a nested class reached through the outer class of a subclass;
    - Ruby, Go, Rust, JavaScript and TypeScript. In Ruby, a case of a subclass of minitest is already a weak link, because no row decides for a `.rb` file.

    A tag on a base with no run of its own gives a weak bind or `no-case`. A tag in a group with `include_examples` or `include_context` is weak.
6. Generated names: templates, `.each`, `@TestFactory`, a display name that is not a literal, the phrased names of Surefire. A tag above a template has no name to compare. Use `case:`, which stays weak where [The name of a case with `case:`](#the-name-of-a-case-with-case) says. A template that can give the title of a plain test makes that test weak. spec-dna does not see these:
    - the title of a table in a template literal of more than one line;
    - a `.runIf` whose condition takes more than one line.
7. Lines that the scanner cannot read:
    - no indent;
    - a title from a variable or a constant path;
    - a group head with its call word and its `(` on 2 lines;
    - a test on 2 lines before its `(` (`no-test`).

    A call head that ends with `(` with its title on the next code line is read.
8. Custom Rust targets (`[[test]] path`, `harness = false`, `#[path]`, a binary of `[[bin]]` with another name): the mapping is wrong, so the bind is weak or `no-case`.
9. A runner that does not write a skipped test (nextest by default): `no-case`, which is the correct result.
10. This limit is about 3 settings of jest-junit.
    - `ancestorSeparator`: this applies to a value other than a space, ` > ` or ` › `. The name of the case of a test in 2 or more groups then holds none of the built names. Thus the case is not in the set. Beside a weak pass it still decides where the separator has no letter and no digit ([The proof](#the-proof)). With another separator, a weak passed case of the name can prove the tag.
    - `titleTemplate`: a custom one that drops the titles of the groups changes the name of the case. With no other case, the tag gets `no-case`.
        - With a passed case of the full name in another report, the set of the tag gives that pass, with SD621. A failed case under the short name then decides beside the pass in one of these conditions ([The proof](#the-proof)):
            - its `file` or its `classname` names the tag file;
            - its `classname`, alone or followed by a space and the name, is a full title of the test.
        - This covers `titleTemplate: "{title}"` alone, and with `classNameTemplate: "{classname}"`.
        - It does not cover a case with no `file` whose `classname` holds no full title. These are `{suitename}` in a chain of 2 or more groups, `{displayName}`, or a text with no variable. Then the tag reads passed, also when its test failed.
        - With a `titleTemplate` that drops the title of the test, no case names the test. Thus a passed case of another test of the full name gives a weak pass (SD621).
    - `classNameTemplate`: a custom one keeps the case in the set of the tag, as a weak link (SD621).
        - This does not apply when spec-dna finds a test of the same name in the one other file that the text names. Then the case leaves the set, also when it failed. Beside a weak pass it still decides.
        - When the same test also passed as its own case, the tag reads passed with no SD621. This case can be in the same report or another one, such as a second run with another setting. An example is the template `Valves.spec.js` with a file of that name that has the same test.
11. A Scala test with `def` reads as the form `def`. spec-dna reads no package of it, and the row of pytest does not decide for a `.scala` file. Thus its JUnit case is a weak link (`by-name`). spec-dna finds no test in a `.scala` file by a dotted name, because the class index does not read it.
12. A report of 2 languages. A case of another language can have the same name. Such a case leaves the set when spec-dna finds its test in its own file ([A case of another file](#a-case-of-another-file)). It also leaves the set when a field of a row of the language of the tag file differs. A tag with a passed own case then keeps its pass. A tag with no passed own case still reads failed or skipped beside such a case, where [the proof](#the-proof) counts it.

    In these shapes the case does not leave the set. It stays a weak link (SD621), and its fail makes each tag of the name unproven, never proven in silence:
    - its test file is outside the code tree;
    - its `classname` is a word or a title. These are pytest with a rootdir below, gotestsum `relative` and `short`, and a class of minitest. They are also the defaults of jest-junit and the line format with the path `-`;
    - spec-dna cannot read its test: a file with no indent, a group of a template, a title that is no literal;
    - its `classname` names more than one file, or 2 files of a Go package build the test.
13. A name of more than 256 characters or more than 32 separators has not each part as a key. It binds by the built name, also with its row tail, or by `case:` (the reason `long-name`).
14. A Playwright test with no `describe` and no project prefix has the shape of a Vitest test. When it runs in 2 projects, its 2 cases in one report count as 2 cases, not as 2 runs. The worst result of them decides.
15. [The class index](#the-class-index) does not read a Java or C# `record` when the name is not on the line of the word `record`. It does not read a file of Scala or Groovy, or a `.kts` file. A twin class in one of these gives a silent bind when no path shows the clash.

    A tag in a file of Scala or Groovy, or in a `.kts` file, does not ask the index. A line of a comment or a string can read as a `package` or `namespace` line. Such a line also takes the classes below it out of the default namespace. This matters only for a tag in the default namespace.
16. A case of a runner that no row lists stays a weak link, unless spec-dna finds its test in another file. `case:` binds it, as a weak link.

    A second loss of the case of the tagged test is known. A runner of the language of the tag file can write another shape of a field. An example is a converter of `cargo test` that writes `_` for the `-` of a package name. The row of that language then reads the case as another test, also when it failed. Beside a weak pass it still decides, because its name is a built name.

    When the same test also passed as its own case, the tag reads passed with no SD621. This case can be in the same report or another one, such as a run of nextest.
17. Speed: a tag reads the cases with a name that it builds, from its own base name where a `file` gives one. Some cases have no locator, and no built name finds them. spec-dna judges these cases once for all tags of one title.

    [The bench](../bench/tool/README.md#loads-of-the-bind) puts 2,000 tags above tests with one title. It has 600,000 cases of that title in other files, in Vitest, in jest-junit with its defaults and in the line format.
    - At a load average of 19 to 31 on 16 CPUs, a check took 1.2 to 2.8 s of wall time with these tags. It took 1.0 to 1.3 s with the same test files and no `covers:` line. These are medians of 5 rounds.
    - The tags added 0.00 to 0.15 s of CPU time (median), within the target of 1 s. A single round gave from 0.6 s less to 0.8 s more.
    - In the line format, the wall time grew by a median of 1.0 s with no more CPU time, on that loaded machine.
    - The 2,000 test files alone added 1.1 to 1.7 s of CPU time.
    - In 1 run of each load, the binary before this change took 162 s in Vitest and 239 s in jest-junit. It did not end in 600 s in the line format.

    The `classname` of pytest, JUnit, xUnit, Go and cargo-nextest tells 2 tests of one name apart. For these, spec-dna finds the file of the test of each case of a name once in a run. A tag reads the cases of its own file and the cases whose test it finds in no file. A tag of Go also reads the cases of the other test files of its folder.

    A word of gotestsum `short` or `relative`, or of pytest below a rootdir, can name 1 folder of Go or 1 module with the test. Such a word is a case of that place. A tag of Go or pytest reads the words of its own folder or module.

    2 shapes still cost the number of tags times the number of cases of one name:
    - Cases of one name whose test spec-dna finds in no file. Each of these cases is in the set of each tag, or needs the full compare. A test with no group and a title that many files have, in jest-junit with its defaults, is such a shape. These are the cases:
        - a `classname` that is a title, such as jest-junit with its defaults;
        - a word that names more than 1 folder or module, or none;
        - a word of nextest or of a JVM class;
        - the line format with `-`;
        - a test file outside the code tree;
        - a test that spec-dna cannot read;
        - an inherited case, whose file defines no test of the name.
    - A tag whose test has a title in the form of a locator, such as `describe('format.js')`. It reads each case of its name.

    A tag with no passed own case also reads the failed and skipped cases that can count beside its pass ([The proof](#the-proof)). These are:
    - those with a built name of the test;
    - those whose `file` has the base name of the tag file or whose `classname` names it;
    - those whose `classname` gives the full title of the test;
    - those of a row where the name form is enough.

    Thus many skipped cases in files of one base name, such as `index.test.ts`, cost each such tag. The reports of the bench have no failed and no skipped case.

    Since 0.11.0 a tag also keeps the index of each case of its own set that passed, for the proof entry of an acceptance record ([SD944](diagnostics.md#the-drift-of-the-proof-sd944)). That is at least 4 bytes for each case and tag. The tags that read one summary share one list, so the bench loads cost what they cost in 0.10.4: with 2,000 tags in the line format, 214 MB and 0.74 s of user CPU time with 0.10.4, and 215 MB and 0.72 s with 0.11.0. Many tags that each bind the same many cases outside a summary still grow in memory with the number of tags times the number of cases. In 3 series of runs, 500 tags with `case:"W*"` over 100,000 cases of the line format took 61 to 68 MB and about 10.3 s of user CPU time with 0.10.4, and 525 to 729 MB and about 10.3 s with 0.11.0. The memory changes from run to run, and from one build to another.

## The code tree and the stamp

The code tree is one hash of the code as it was when the tests ran. It covers each file that git tracks, with the bytes on the disk. A symbolic link counts with the text that it names, as git stores it. A submodule counts with its entry in the git index (the tree does not look into it).

The tree excludes these paths:

- the files that `tree-exclude` matches (default: each Markdown file);
- the folders of the `intent` layer;
- `.spec-dna/`;
- the files that `init` writes with `spec-dna.toml`;
- the report files with their stamps.

Thus a change of documents never makes a report stale, and a change of code does.

An untracked file does not count. A file that git does not track yet is not in the tree. Thus a `git add` of a new file after the stamp makes the report stale. A test file that git does not track yet is not in the tree hash. But `check`, `finish` and `accept` count its path for [a unique identity](#a-unique-identity) and for [a case of another file](#a-case-of-another-file). spec-dna does not read a test file that git ignores and does not track.

A tag proves a requirement only when its test file is in the code tree. This means that git has the file in its index, and `tree-exclude` does not match it. A tag in another file binds no test case, and SD616 or SD617 names the file with the reason `outside-tree`. Run `git add`, then the tests and `spec-dna evidence stamp`. `check` without `--reports` keeps the rule of 0.7.1: a tag alone is evidence, also in an untracked file.

SD614 reports a report that is stale. The stamp of a report names another code tree, or the bytes of the report changed after the stamp. A change of code makes a report stale. A change of Markdown does not. A report with a scope compares its scope paths only ([A report with a scope](#a-report-with-a-scope)).

### The kinds of a stamp

A stamp has version 2 and a kind. spec-dna reads each stamp of version 1 (0.8.1) as a plain stamp with no `reused` line. Thus a stamp of 0.8.1 stays valid. Version 0.8.1 reads a stamp of version 2 as SD615, so one tree must run one binary.

```text
spec-dna-stamp 2
tree 3f2a9c1b7e0d4a11
report 9c1b7e0d4a113f2a
kind run
exit 0
command cargo test --workspace
```

| Key | Value | Kind |
| --- | --- | --- |
| `tree`, `report` | 16 hexadecimal digits | both |
| `kind` | `run` or `plain` | both |
| `exit` | The exit code of the program, an integer | `run` only |
| `command` | The program and its arguments, with one space between 2 of them. A control character becomes `?`. At most 1,024 bytes | `run` only |
| `reused` | `stamp <16 hexadecimal digits>` or `file <path>` | `plain` only, and only on evidence of reuse |
| `scope` | 16 hexadecimal digits: the id of the scope | both, and only for a report with a scope |

Another key, a key of the other kind or a value of another form makes the stamp unreadable (SD615). The key `scope` is a key of version 2 only.

A run stamp is the stamp of `spec-dna evidence run`. It proves 3 facts:

- spec-dna started the program on one code tree;
- the tree was the same at the end of the run;
- a process wrote the report file during the run.

A plain stamp is the stamp of `spec-dna evidence stamp`. It proves that someone stamped the report on this tree.

`evidence stamp` looks for evidence of reuse before it writes. It has 2 rules, R1 and R2, and R1 comes first.

- R1 applies when the stamp file of the report exists, names another tree and holds the hash of the same bytes. The report must also be no newer than that stamp file. Thus the bytes were on the disk when an earlier stamp bound them to another tree, and nothing wrote the file again. The line is `reused stamp <the tree of that stamp>`. For R1, a report that is not newer than the stamp file counts, also with equal times.
- R2 applies when a file of the code tree has a modification time later than that of the report. Thus the code changed after the write of the report. The line is `reused file <path>`, with the newest such file. For R2, equal times are no evidence.

A plain stamp with a `reused` line gives SD622, a warning in `standard` and `strict`, and off in `lite`. The report still counts as fresh, and its cases bind and prove as before. `evidence stamp` still exits with 0, and it prints one warning on stderr. `finish` prints SD622 as a note with the word warning. It stops at step 5.1 only where a rule makes SD622 an error. A stamp of the kind `run` never has a `reused` line.

R2 compares 2 times of one file system, so the clock of another host does not count. In CI, the checkout writes each tracked file before the tests, so the report is newer than each of them. A report that a cache restores with its old time gives R2, which is correct.

A deterministic report, for example one in the line format, has the same bytes after a new run. A run writes the report after the earlier stamp, so its time is later, and R1 gives no finding. On a file system with a coarse clock, a run can write the report in the same tick as the old stamp. Then the times are equal, R1 counts, and SD622 is false.

### A report with a scope

A table `[[evidence.scope]]` gives the reports of some globs the paths that they depend on ([The table `[[evidence.scope]]`](config.md#the-table-evidencescope)). The stamp of such a report has the line `scope <id>` after the line `report`, and its `tree` is the hash of the scope paths, not of the whole code tree. A report that no table matches has the stamp of the whole tree, with no line `scope`: it is the same stamp as in 0.10.4.

The scope id is the first 8 bytes of SHA-256 over the text `spec-dna-scope 1`, a line feed, and then each scope glob followed by a line feed. The scope globs are the `paths` of each table that matches the report, with no `/` at the ends, in the order of the bytes, with no duplicate. The scoped hash is the first 8 bytes of SHA-256 over this text:

```text
spec-dna-tree-scope 1
scope <scope id>
<mode> <object id><TAB><path>
```

The last line comes once for each path of the code tree that a scope glob matches, in the order of the bytes of the path. It is the line of the whole-tree hash for that path. So an edit of a scope path, a path that is added, removed, renamed or moved into or out of the scope, and a change of the globs make the report stale, and an edit outside the scope does not.

SD614 compares the kind of the stamp first. A stamp with a line `scope` for a report with no scope now is stale, and so is a stamp with no such line for a report with a scope now. After that it compares the scope id, then the scoped hash. A stamp of 0.10.4 for a report that has a scope now is stale: run the tests and `spec-dna evidence stamp` again. With the table in `spec-dna.toml`, the commands of 0.10.4 that read the configuration stop with exit code 3 and `unknown key evidence.scope`. With a scoped stamp alone, 0.10.4 reads the line `scope` as an unknown key, so it reads the stamp as unreadable (SD615).

`evidence stamp` finds evidence of reuse for a scoped report with the scoped hash. R1 needs an old stamp with the same scope id, and R2 looks at the newest scope path only. The warnings of `evidence stamp` and `evidence run` for a scope glob that matches no path are in [The scope of a report](commands.md#the-scope-of-a-report).

## A hook that runs the tests

A pre-commit hook that runs the tests and writes a report writes new bytes at each commit, for example new times. The stamp holds the hash of the bytes, so the report is stale after the commit, and `check --reports` gives SD614. The message says so: the bytes of the report changed after its stamp. For example, a commit hook or a second test run wrote the report again.

The first setup: the hook runs the tests with `spec-dna evidence run`. The command starts the program, so it needs no shell. Then each new report gets a stamp of the kind `run`.

```yaml
  - repo: local
    hooks:
      - id: tests
        name: tests
        entry: spec-dna evidence run -- <the test command that writes the report>
        language: system
        pass_filenames: false
```

The second setup: the hook that runs the tests runs `spec-dna evidence stamp` in the same entry, after the tests. Then each new report gets a plain stamp. This setup gives no SD622, because the tests write the report after the last edit of the code.

```yaml
  - repo: local
    hooks:
      - id: tests
        name: tests
        entry: sh -c '<the test command that writes the report> && spec-dna evidence stamp'
        language: system
        pass_filenames: false
```

These setups work because pre-commit stashes the edits that are not staged before it runs the hooks. The tests and the stamp thus read the tree of the commit. The report and the stamp are ignored files, so pre-commit sees no edit of a tracked file. A code edit that is not staged makes the stamp stale after the commit, which is correct.

`init` and `upgrade` print a note for a hook that runs the tests and has neither `evidence run` nor `evidence stamp`. See [A hook that runs the tests](init.md#a-hook-that-runs-the-tests) in the page of `init`. `sh -c` needs a POSIX shell. On Windows, Git for Windows has one.

## The report formats

spec-dna reads 2 formats:

- `junit` is a subset of JUnit XML. It has these parts:
  - the elements `testsuites`, `testsuite` and `testcase`;
  - the attributes `name`, `classname` and `file`;
  - the children `failure`, `error`, `skipped`, `flakyFailure`, `flakyError`, `rerunFailure` and `rerunError`.

  spec-dna reads UTF-8 only, and it rejects a DTD.
- `lines` is a format for any runner. The first line is `spec-dna-report 1`. Each other line has `pass`, `fail` or `skip`, then a tab. Then it has a path from the repository root or `-`, a tab and the name of the case. A blank line and a line that starts with `#` do not count.

A report is unreadable (SD615) in these cases:

- an empty file (0 bytes, or white space only: the message says `empty`);
- an unknown format;
- a parse error (also a `testcase` inside a `testcase`);
- a `testsuite` whose `tests` count is not its number of `testcase` elements (a cut file);
- a file over 64 MiB;
- a `<!DOCTYPE`;
- a report or a stamp that git tracks.

A report in git can be a hand-written one. Add the reports to `.gitignore`.

## Proof levels and the proof debt

Each requirement of an active document has one proof state. The states go from the best to the worst:

| State | Meaning |
| --- | --- |
| `reliable` | The state `passed-once`, and each bound case that passed has at least `reliable-runs` passes in the reports of the current code tree, with no fail |
| `passed-once` | A bound case passed in a fresh report, and no bound case failed |
| `verified` | A `verified-by` record. A person checked the requirement |
| `tagged` | A full `covers:` tag that no fresh report proves: no `reports` key, no fresh report, or a case that failed, was skipped or was not found |
| `owed` | A proof debt and no evidence |
| `none` | No evidence and no debt |

A tag that a bound case proves is above a `verified-by` record. `status` and `stats` show the states ([status](commands.md#status), [stats](commands.md#stats)). In `lite`, they show no line of the proof and `stats` reads no report, unless a rule turns a code of the group `proof` on.

The level `reliable`. The runner runs the tests `reliable-runs` times, and it writes one report for each run. Each report has its stamp (`spec-dna evidence stamp`). A pass of a case is one report in which it passed. A case that appears twice in one report counts once. spec-dna keeps no ledger and no retry.

With `reliable-for` set, `finish` and `check --reports` stop on a requirement of a covered change that passed fewer times than `reliable-runs` (SD620). A requirement that no bound case proves gives SD617. When SD617 is off, it gives SD620, because 0 passes is fewer than `reliable-runs`. The values of `reliable-for` are:

- `none`: no change needs `reliable`. This is the default.
- `higher-risk`: a change of the class `higher-risk` needs it.
- `all`: each change needs it.

`reliable-for` needs `reports`. A value other than `none` with an empty or absent `reports` is an error of the configuration (exit code 3). The message is ``[evidence] reliable-for needs [evidence] reports: set reports, or set reliable-for = "none"``.

The `lite` profile turns SD620 off. A requirement that has only a `verified-by` record, with no tag, is `verified`, and SD620 does not apply to it. A requirement that has a tag is still below `reliable` when its bound case failed, was skipped or passed fewer times than `reliable-runs`. This is true also when it has a `verified-by` record. The record does not replace the passes of a tag.

The proof debt. A requirement can end with the marker `<!-- proof-owed: <reason> -->`. The reason is one word of a closed list:

| Reason | Use it when |
| --- | --- |
| `manual` | A person must look |
| `environment` | CI has no such device, account or data |
| `external` | A third party must act |
| `pending` | The test is not written yet |

The marker is an act of the author on one requirement, as `verified-by` is. It has no key and no profile switch. In `lite` its codes are off, and in `standard` they are warnings. In `strict` SD618 is a warning and SD619 is an error.

The hash of the requirement does not cover the marker, so a marker gives no SD914 and no SD921. The marker can stand next to `aliases` and `verified-by` markers. A debt never counts as proof:

- An active requirement with a debt and no evidence gives SD618, in place of SD608. SD618 is a state code, so `check --all` shows it.
- A marker with a reason that is not in the list, or a marker on a requirement that has evidence, gives SD619. A requirement with an invalid marker keeps SD608.
- `finish` and `check --reports` stop on a requirement with a debt and no tag with SD916, as they stop on a requirement with no evidence. A debt does not clear SD617 and SD620 either.

A debt has no date and no expiry, because a check reads no clock. `status` and `stats` show the count ([the section `stats`](commands.md#stats) gives the counts). The reason is a claim of the author: a person reads it in the review.

A copy of a report counts as one more pass. A plain stamp binds bytes to a tree, not to a run. A run stamp binds the report to a run that spec-dna started, but not to the tests. So the level `reliable` does not prove that the runs were real.

## What the reports do not prove

- A test can pass and still not check the requirement. The tag is a claim of the author.
- A test that writes no report proves nothing, also when its file has a tag. A file that no report names gives no case to its tags. `check --reports` gives SD626 for such a file, with the ids of its requirements ([SD626](diagnostics.md#test-reports-sd613-to-sd617-and-sd621-to-sd624)). A case names a file by its `file`, or by a full locator of its `classname` ([The identity of a case](#the-identity-of-a-case)). A `classname` names a file also when it is the stem of the file, the base name of the file or the name of its folder. Another title names no file.
- A person or an agent can write a report by hand, because a plain stamp binds bytes to a tree, not to a run. `check --reports` reads files outside git.
- A run stamp proves 3 facts. spec-dna started the program, the code tree was the same at the end, and a process wrote the report during the run. It does not prove that the program ran the tests: a program can copy an old report into place, or touch it. A stamp is a text file with no signature, so a person or an agent can write `kind run` by hand. The guard stops a mistake, not a forger.
- `evidence run` does not see an edit that the run undoes before its end, and it does not see a change of an untracked file.
- SD622 does not see each reuse. A report that is newer than each file of the code tree and that no earlier stamp holds gives no finding. Examples are a copy of an old report with a new time, and a `touch` of the report.

  It can also be false. A command can touch a file of the code tree after the run and keep its bytes. Examples are `git stash` and `git stash pop`, or a formatter that writes the same bytes. On a file system with a coarse clock, a run can write a deterministic report in the same tick as the old stamp. This gives a false R1. SD622 is a warning only.
- A copy of a report, with its stamp, counts as one more pass of the level `reliable`.
- A definition line is not proof that the runner collects the test. A helper function with a name that no case has gives `no-case`, which is the correct result.
- Without `--reports`, `check` keeps the rule of 0.7.1, so the hook `check --staged` needs no report.

## Known limits of 0.8.1

These limits of 0.8.1 stay in 0.8.2, with 3 changes:

- `evidence run` narrows limit 1;
- SD623 narrows limit 3;
- SD649 narrows limit 4.

`check` does not warn about limits 2, 5 and 6. For limit 1, `check --reports` gives SD622 only where it sees evidence of reuse. For limit 3, `check --reports` gives SD623 for each tag above a group, also when its requirement has other proof. It names the reason `group` in SD616 or SD617 where the tag is the only proof. The list holds 5 limits of the test reports (limit 7 is new in 0.8.2) and 2 limits of other commands. Thus one page has all of them.

1. A stamp proves less than a run of the tests.
    - `spec-dna evidence run` guards the stamp. The stamp of the kind `run` proves that spec-dna started the program on one code tree. It also proves that the tree was the same at the end. It proves that a process wrote the report during the run.
    - A plain stamp (`evidence stamp`) proves only that someone stamped the report on this tree. Thus a stamp on an old report makes it read as fresh. SD622 warns where an earlier stamp of another tree held the same bytes. It also warns where a file of the code tree is newer than the report.
    - The limit that remains has 3 parts. Nothing proves that the program ran the tests, and a stamp has no signature. SD622 does not see a report that is newer than each file of the code tree.

    Run the tests with `spec-dna evidence run -- <test command>`. Do not stamp a report in another step or by hand.
2. An untracked source file is outside the tree hash ([The code tree and the stamp](#the-code-tree-and-the-stamp)). A change of such a file does not make a report stale. Run `git add` before the tests and the stamp.
3. With reports on, a `covers:` tag above a group (`describe`, `context`, `suite`, `class` or another word of the reason `group`) binds to no case. The reason is `group` ([The test under the tag](#the-test-under-the-tag)). The rule stays: the tests of the group do not count. SD623 names the tag and the head of the group, so the author sees that the tag binds no test. Put the tag above each test of the group. A test that a loop declares has no name that spec-dna reads, so its tag needs `case:<name>`.
4. A roll-up summary over requirements that are all drafts gets no pins. `check` gives SD649 for it, with the reason. 0.8.1 gave no finding.
5. `outline` reads Rust, Python, Go, JavaScript, TypeScript, Java, shell and YAML only. For another file type it prints the line count and a note ([Files with no outline and limits](commands.md#files-with-no-outline-and-limits)).
6. Two `evidence run` commands at the same time in one project each stamp both reports. This is because each report that changed during its run is a report of the run. So the `command` and the `exit` of a stamp can belong to the other run. Run one `evidence run` at a time in one project.
7. In the diff mode, SD624 finds a failed case by one of these:
    - the file of its tag;
    - the `file` of a failed case that the tag binds;
    - for a failed case of a second name with no `file`, the files that hold a subclass or an import of the test.

    Sometimes no such file is known (a full table, or a weak pass beside a failed case with no `file`). Then any change touches the finding. spec-dna places a failed case of a weak bind (`not-unique`) in the file of the tag. Thus a change to the other file of the same name does not touch the finding. `finish` applies the same rule at step 5, but it compares no configuration. A change of `spec-dna.toml` stands in a pull request of its own (SD503). `check --all` reports each finding.

[Diagnostics](diagnostics.md#test-reports-sd613-to-sd617-and-sd621-to-sd624) lists the codes, and [commands](commands.md) gives `check --reports`, `show --reports` and the field `binds`.

Next: [Agents](agents.md).
