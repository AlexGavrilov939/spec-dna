//! spec-dna keeps engineering specifications small, linked and
//! machine-checked. It gives AI coding agents the minimum sufficient context.
//! See README.md for commands, exit codes and diagnostics.

// These macros replace `print!`, `println!` and `eprintln!` in all
// modules that follow. They ignore a closed pipe (`src/out.rs`).
macro_rules! print {
    ($($arg:tt)*) => { $crate::out::stdout(format_args!($($arg)*)) };
}
macro_rules! println {
    () => { $crate::out::stdout(format_args!("\n")) };
    ($($arg:tt)*) => { $crate::out::stdout(format_args!("{}\n", format_args!($($arg)*))) };
}
macro_rules! eprintln {
    () => { $crate::out::stderr(format_args!("\n")) };
    ($($arg:tt)*) => { $crate::out::stderr(format_args!("{}\n", format_args!($($arg)*))) };
}

mod accept;
mod acceptance;
mod adapters;
mod adopt;
mod approval;
mod approve;
mod approved;
mod change;
mod check;
mod cite;
mod config;
mod config_text;
mod context;
mod detect;
mod diag;
mod drift;
mod eval_ab;
mod eval_pack;
mod eval_pack_fixtures_rest;
mod eval_pack_rest;
mod eval_records;
mod eval_run;
mod evals;
mod evidence;
mod finish;
mod floor;
mod frontmatter;
mod git;
mod glob;
mod harness;
mod harness_text;
mod hash;
mod hook;
mod import;
mod import_config;
mod import_docs;
mod import_openspec;
mod import_proof;
mod import_speckit;
mod index;
mod init;
mod json;
mod layer;
mod lifecycle;
mod lint;
mod model;
mod mv;
mod order;
mod out;
mod outline;
mod owners;
mod parse;
mod prices;
mod rank;
mod record;
mod registry;
mod release;
mod renames;
mod repo;
mod report;
mod rollup;
mod sdlc;
mod skeleton;
mod split;
mod stage;
mod system;
mod system_check;
mod system_context;
mod system_draft;
mod templates;
mod transcript;
mod tree;
mod upgrade;
mod upgrade_config;
mod upgrade_docs;
mod upgrade_old;
mod upgrade_proof;
mod verdict;

use crate::adapters::VERSION;
use crate::diag::Severity;
use crate::json::Obj;
use crate::repo::{Fatal, Repo, Snapshot};
use std::process::ExitCode;

/// The help of each command: the name, the usage lines and the description.
/// `spec-dna <command> --help` prints one entry, so that an agent reads only
/// the help that it asks for.
const COMMANDS: &[(&str, &str, &str)] = &[
    (
        "init",
        "init [--non-interactive | --answers <file>] [--reconfigure] [--dry-run] [--root <dir>] [--approver <e-mail>]",
        "Detects the repository, asks at most 14 questions with the detected
defaults, shows spec-dna.toml and the files to change, and writes them
after a confirmation. Without a terminal, it uses the defaults. If
spec-dna.toml exists, it updates the agent adapters, and the harness
files if the file has a [harness] table, unless --reconfigure is set.
With --reconfigure, it asks the questions again.",
    ),
    (
        "upgrade",
        "upgrade [--dry-run] [--layout [--areas <file>]] [--pin-file <file>]",
        "Moves a project that pins 0.4.0 or later to the version of this binary. It
reads the committed tree (HEAD), builds the whole plan in memory, proves that
each old id, alias, requirement and section still resolves to the same text,
and then writes. It changes the pin and the 0.5 names in spec-dna.toml, the
0.6 skill names in [harness] skills (intent is brainstorm, spec is specify and
clarify, plan is write-plan), the type and the status in the front matter, and
the adapter and harness files. It moves each proposed, accepted or rejected
change to intent/<slug>/intent.md with git mv, and keeps its old id as an alias. With --layout, it also moves
the folders of the other 0.5 namespaces of a mixed root, and it moves a note,
a reference or a change named roadmap, overview, questions, glossary or
architecture (and their usual synonyms) to the top file of its root. With
--layout --areas <file>, each document that the TOML table [areas] of the file
maps (id = \"area\") moves to requirements/<area>/ with its old id as an alias.
The top files and --areas need a project of 0.5; a project of 0.6 gets exit
code 2 for --areas. The file of --areas stays outside the repository. --pin-file gives the
spec-dna-pin.toml of the release, which a project with [spec-dna-sha256]
needs. It refuses a tree that is not clean (also with --dry-run), and it stops
with no write if the proof fails. --dry-run prints the diff of each file and
writes nothing. It never commits and never deletes a document: the report
lists the proposals to delete, and the last line is the git add command. A
second run after the commit changes nothing. Exit codes: 0 done or nothing to
change, 1 a tree that is not clean, a stop of a move or a failed proof, 2 usage,
3 configuration, pin or pin file, 4 git or write error.",
    ),
    (
        "adopt",
        "adopt [--dry-run] [--answers <file>] [--json]\nadopt --system [--write] [--json]",
        "Puts the binding rules of a project into the layers that context serves to
each target, and holds the budget debt. Run it after init, on a tree that is
clean (also with --dry-run).
A candidate is a document that AGENTS.md or CLAUDE.md names, or whose file name
or title has a word such as invariants, principles, rules, glossary or
architecture. You select a type for each one, or no change: in a terminal, or
in an answers file. --dry-run lists the candidates with their signals and
writes nothing. The answers file stays outside the repository, or the tree is
not clean. It is TOML. In [types], a line \"<id or path>\" = \"<type>\" or \"keep\"
gives a document its type. In [split], \"<id or path>\" = \"split\" splits a
document in debt as mv --split does. In [budgets], hold = true writes growth = 0
and amendment-growth to spec-dna.toml. A document that the file does not name
gets no change. adopt changes each type as mv --type does, moves the file with
git mv, gives a top file applies-to [\"**\"], proves the whole plan and then
writes. spec-dna.toml changes in a run with no document change only. If one
change of the answers cannot be made or fails a check, adopt writes nothing
and names the document: set it to \"keep\". It stages the files, never commits
and never deletes a document. At the end it prints stats --order before and
after, and a note if, after the change, context gives the rules and top files of
each target as short entries. --json prints one object in place of the text. Without a terminal, and
with --json, it needs --answers or --dry-run. Exit codes: 0 done or nothing to
change, 1 a tree that is not clean, a change that cannot be made or a path
that adopt does not write, 2 usage, 3 configuration, pin or no project, 4 git
or write error.
adopt --system prints the draft of a LikeC4 source of the system model, with a
container for each directory that has a package manifest or a Dockerfile and for
each service of a compose file. It takes only --write and --json. --write writes
<model>/model.c4 ([system] model, or docs/system) and stops if the folder has a
source or the file exists. Exit codes: 0 done, 1 --write refused, 2 usage,
3 configuration or pin, 4 git or write error.",
    ),
    (
        "import",
        "import speckit|openspec [--dry-run] [--skip-open] [--areas <file>] [--keep none|research] [--json]",
        "Moves a project of Spec Kit 1.4.1 or OpenSpec 2.0.0 into the layout of
spec-dna. It needs a project that init made and a tree that is clean (also with
--dry-run). It reads the committed tree (HEAD), builds the whole plan in
memory, proves it, and then writes. A source that gives one target (the
constitution, a done feature, a domain spec) moves with git mv, and its old id
stays as an alias. An open feature or an open change becomes a draft intent,
spec and plan. Its files stay, and the last line gives the git rm command.
The proof checks that each requirement sentence and each id stayed, counts the
scenarios, and checks that a second run has nothing to change. The import
changes no sentence: a line that the target rejects, such as SC-001 with MUST,
stops the write (exit code 1). If spec-dna.toml needs the legacy key FR-{n}, an
area or a type, the first run writes only that file: commit it, then run the
command again. --skip-open does not read the open features and the open
changes. --areas <file> has a TOML table [areas] that maps the name of a source
folder to an area folder. --keep research moves each Markdown file of an
archived change, and each extra file of a feature, to the research layer as a
research document. Without the layer the command stops with exit code 2 and
names spec-dna layer add research --types research. The command never deletes a
file and never commits: it prints the git add and the git rm commands. A second
run after the commit changes nothing. Exit codes: 0 done or nothing to change,
1 a tree that is not clean, a stop or a failed proof, 2 usage, 3 an unknown
layout, no project or a bad file, 4 git or write error.",
    ),
    (
        "check",
        "check [--base <rev>] [--all] [--lint] [--staged] [--reports]",
        "Reports the diagnostics that are new against the merge base of <rev>
and HEAD (default: HEAD). With --all, it reports every diagnostic. With
--base, it reads tracked files only, as CI does. It prints the errors
first, then the drift warnings, then the other warnings. The prose lint
warnings (SD801-SD805) are one count for each code; --lint lists each of
them. Another warning code with more than 10 diagnostics, for example
SD608 on a mature corpus, is one count too. --lint also runs the prose lint
in a profile that has it off, as a report: its warnings never fail the
gate. Without --all, --lint lists the new findings only. --staged checks the
git index (the tree that the next commit records) in place of the working
tree. Untracked and unstaged files do not count. The hook that `init`
writes uses it. With a [change] policy, the change checks (SD905, SD910,
SD913, SD917, SD921) compare with the merge base of --base (default:
origin/HEAD, then [change] base) and HEAD, and they print a note if there
is none. If --base is older than the merge base of HEAD and origin/HEAD,
the change checks and SD503 use that newer merge base, with a note.
SD923 and SD924 skip a plan that was added when the pin was before 0.7.0,
with a note. With --reports and [evidence] reports, it also reads the test
reports from the disk: a missing report (SD613), a stale report (SD614), an
unreadable report (SD615), a plain stamp that says that the report is older
than the code tree (SD622), a requirement whose tag binds to no passed test
case (SD616 with --all, SD617 for a change), a requirement whose bound test
case failed (SD624, an error in standard and strict), and a tag that binds a
case by its name only (SD621 with --all, and for a change), a tag above a
group (SD623), and a test file that no report names (SD626). It does not combine with --staged. --json lists all diagnostics. With --reports, it also gives the
field binds: the test and the result of each full tag. A report is JUnit XML
or the line format `spec-dna-report 1`
(docs/test-report.md#the-report-formats).",
    ),
    (
        "evidence",
        "evidence run [--json] -- <program> [<arg>...]\nevidence stamp [--json]",
        "evidence run runs the program with no shell, and stamps each report
that [evidence] reports matches and that the run wrote, with the kind run: the
stamp holds the code tree, the exit code and the command. Each argument after
the first -- goes to the program. If the code tree changed during the run, a
signal ended the program, or the run wrote no report, nothing gets a stamp. A
program that exits with a code that is not 0 still gives a stamp for each
report of the run. Exit codes of evidence run: 0 the program exited with 0 and
each report of the run has its stamp, 1 the program exited with another code,
or a refusal, so nothing got a stamp, 2 no -- or no program, 3 configuration,
4 the program cannot start, or a git or file error. With no [evidence] reports,
evidence run runs the program, stamps nothing, warns and exits with the code of
the program (1 for a signal or a code outside 0 to 255).
evidence stamp reads each test report that [evidence] reports matches, and
writes <report>.stamp next to it, with the kind plain. The stamp holds the hash
of the code tree and the hash of the report bytes. Run it after the tests, in
the same job. It prints the count of reports and of passed, failed and skipped
cases. If the report looks older than the code tree, it adds the line reused
and prints a warning, and check --reports gives SD622. Exit codes of evidence
stamp: 0 stamped, 1 a report is unreadable (or git tracks it) or no file
matches, so nothing got a stamp, 3 configuration (no [evidence] reports), 4 git
or file error. A report is JUnit XML or the line format `spec-dna-report 1`
(docs/test-report.md#the-report-formats). A plain stamp does not prove that the
tests ran on this tree: it proves that the report was stamped on this tree. A
run stamp proves that spec-dna started the program on one tree, that the tree
was the same at the end, and that a process wrote the report during the run.",
    ),
    (
        "system",
        "system build [--json] [--check] [--base <rev>]",
        "system build runs the pinned LikeC4 on the model of [system] model (default
docs/system) and writes its JSON export and its stamp. It runs `likec4
validate <model>` and then `likec4 export json --skip-layout -o <file>
<model>`. The program is the first of these: the environment variable
SPEC_DNA_LIKEC4, the key [system] command (1 program, with no shell: a value
with a / is a path from the root of the repository, and a value with no / is a
name on PATH) and `npx --yes likec4@<version>`. Each takes the same arguments.
If `npx` fails with EBADDEVENGINES, the command adds a note that names the key
[system] command. The export (default .spec-dna/system.json) and its
stamp <export>.stamp are written only if both runs succeed and the export is
JSON with an object `elements`; a failed run leaves the old files. The stamp
holds the hash of the sources (the .c4 and .likec4 files and likec4.config.json
under the model that git tracks or does not ignore), the version of
[system] likec4 and the hash of the export bytes. It prints the paths, the
hashes and the count of elements, and it warns if git does not ignore the
export. It never edits .gitignore. With [system] tracked = true it replaces an
export that git tracks, and it warns if git ignores the export. Exit codes: 0
built, 1 a run of LikeC4 failed or the export is not valid, so nothing changed,
2 usage, 3 configuration (also no [system] likec4), 4 a file or git error, or a
command that cannot start.

system build --check changes no file. It reads the export as `check` does, runs
the same 2 steps of LikeC4 into a temporary file, and compares the elements
(all fields) and the relations (source, target, title) of the 2 exports. It
prints one line and exits with 0 if they are equal, and with 1 and the first
difference on the standard error if not (also if the export is stale or
unreadable). The ids of the relations are not compared. With --json it prints
the object ok, export, likec4, elements, relations, difference. It takes no
other option than --json and --base.

system build --check --base <rev> first reads the export and the stamp, as
--check does. Then it compares 5 items with their state at the commit <rev>:
each file below the folder [system] model (any file, also a file that git
ignores, as a path and bytes), the bytes of the export, the bytes of the stamp,
the table [system] of spec-dna.toml, and the bytes and the owner executable bit
of the script that [system] command names (only if the value has a /). The
first item also differs if a symbolic link or a submodule is below the folder,
if a path below it has a backslash, or if the folder has a configuration file
of LikeC4 (a file named likec4.config* or .likec4*) that is not safe. It is
safe only if it is a .json file or .likec4rc, its text is valid JSON, and the
keys of its top level are all in $schema, name, title, contactPerson, exclude
and implicitViews. A script, a file with comments and a file with any other key
(include, extends) run LikeC4, because LikeC4 can then read a file outside the
folder. The export also differs if it has the text file://. If all 5 are equal,
it does not start LikeC4, it writes no file, it prints 1 line and it exits
with 0. This is safe only if <rev> passed `system build --check`. If 1 item
differs, or spec-dna cannot resolve <rev> to a commit, it prints a note on the
standard error that names the item and it runs the whole check. It does not
compare the program that the script starts, the version of Node, SPEC_DNA_LIKEC4,
NODE_OPTIONS or a devEngines key above the model folder. With --json the
object has 2 more keys: skipped and base. --base needs --check.",
    ),
    (
        "context",
        "context <target>... [--path <file>]... [--budget <chars>] [--query <text>] [--group <name>] [--include-inactive]\ncontext --query <text> [--budget <chars>] [--group <name>] [--include-inactive]",
        "Assembles the sections that an agent needs for the targets. With
--query, the sections that match the words of the text come first. With
--query and no target, it lists the rules that apply to each target and the
documents that match, with no section text. A separate part lists up to 3
inactive documents that match (superseded, retired, rejected or closed). With
--group, it serves no document of an area outside the group, and it counts
them in one line; a target that names such a document serves it. With a
target, a superseded, retired or rejected document is only listed, unless
--include-inactive is set or the target names it. The rules and top files of
each request are in full only inside a share of the budget that remains after
the started change. Above it, each one is a short entry: its id and title, the
line `not the text: read it with spec-dna show <id>`, its headings and its
title section. Read the rest with show <id>. With --query, a short entry also
has its sections that match the words, and the best match comes first. No rule
or top file drops out of the output, also with --budget 0. A search shows its
first list in the same way when the full text of the first list is over the
share of the budget of the search. Each item of the first list then has the read
line, and a part after the first list gives the best section of each rule or top
file that matches the words. The lines of the first list and their read lines
are never cut.",
    ),
    (
        "show",
        "show <id>[#<anchor>] [--reports]\nshow --conventions <type>",
        "Prints a document, a section or a requirement, with the evidence of
each requirement. Each full covers: tag shows the test under it, and with
--json the field binds. With --reports and [evidence] reports, it reads the
test reports as check --reports does, and each tag shows the result of its
case. With --conventions, it prints the sections that state the project
conventions for documents of the type (`conventions` in spec-dna.toml). It
does not combine with --reports.",
    ),
    (
        "outline",
        "outline <path>... [--json]",
        "Prints the definitions of each code file with their line ranges: Rust,
Python, Go, JavaScript and TypeScript, Java, shell (functions) and YAML (keys).
Read then only the lines of
the item that you need. A relative path starts at the root of the repository.
For another file type, a binary file or a file above 4 MiB, it prints the
line count and a note. It reads no spec-dna.toml. Exit codes: 2 no path, 3
no git repository, 4 a read error, 5 a path that names no file of the
repository.",
    ),
    (
        "new",
        "new <type> [<id>] [--root <dir>] [--template <name>]",
        "Writes a new document from a template, at the place of its layer. Without
--template, it uses the default template of the type. --template names a file
<name>.md in the folder [templates] dir, or an embedded template of the type.
Examples are prd or rfc for intent, and runbook for procedure. A top file such
as terms takes no id. intent <slug> writes intent/<slug>/intent.md, and spec and
plan need that folder. Where the place gives the type, the file has no type:
line.",
    ),
    (
        "layer",
        "layer add <name> [--types <t,..>] [--paths <glob,..>] [--files <f,..>] [--dir <d>] [--moves-to <l,..>] [--moved-from <l,..>] [--linked-from <l,..>] [--keep <k>] [--context <c>] [--max-docs <n>] [--max-chars <n>] [--max-started <n>] [--stale-days <n>]\nlayer list",
        "`add` writes the table [layers.<name>] at the end of spec-dna.toml. --keep is
forever or until-finished, and --context is always or on-request. With
--moved-from, the new layer joins the moves-to list of each named layer, and
the file keeps every comment. It stops with exit code 2 and does not change
the file for a cycle, a name that exists, a type that another layer has, a
layer that the graph does not have, a types list on many lines that --types
must grow, and a bad value. If the file has no
[layers] table, it writes the default graph first. If the file has a types
list, --types also appends each type that the list lacks, and the output says
so. When the types of the project change and the agent skill has no hand
edit, it also writes the new skill, and the output says so. It ends with up
to 3 lines that start with next: and give one action each: commit
spec-dna.toml (and the skill) as a change of its own, run init when a skill
with a hand edit lists other types, and write the first document with new.
With --json, the fields types_added, skill_updated and next hold the same.
`list` prints each layer: its level, its selection, its edges, its limits and
the number of documents that each rule put in it. With --json, it also lists
the rule of each document.",
    ),
    (
        "mv",
        "mv <from> <to> [--stub]\nmv <doc-id>#<key or section>... <doc-id or path> [--type <type>]\nmv <doc> --type <type>\nmv <doc> --split [--dry-run]",
        "Moves a document; --stub leaves a stub at the old path for tools that
read by path. Or moves requirements and whole sections of a document of
any type to an existing or a new document of any type. Every moved key and
section of HEAD keeps its old id as an alias, and the companion rows of the
moved requirements move with them. Each moved section leaves its heading
with a one-line pointer. A decision keeps its locked text: only its amendment
and history sections move, into a research document. --split moves each
level 2 section of one document into a new document of its own; --dry-run
prints these parts and writes nothing. A preservation
check runs first; if it fails, nothing changes. It does not count SD641 and
SD642: the command writes no pin, and it names the summaries whose frontier
the move changed. With one document and --type, it changes the type: it adds
the headings that the new type requires, and it moves the file when its place
gives the old type. It writes nothing when a new error would follow.",
    ),
    (
        "refresh",
        "refresh <id>... [--holds] [--base <rev>] [--dry-run] [--json]\nrefresh --all [--base <rev>] [--dry-run] [--json]",
        "Writes the pins of roll-up documents: a summary, and a system or product
document with the field rests-on. For each document it writes rests-on as the
frontier (each active requirement of the area, each accepted decision and each
research document of a source layer, or the summary of a sub-area that stands
for it), with the current hashes and the canonical ids, sorted. It changes the
front matter only. The guard: a document that has a stale pin (SD641), a
missing pin (SD642) or a changed note (SD647), and whose text is the text of
the base, is refused (exit code 1) and the command names the stale pins. The base is the
base of the change checks, or HEAD. A document that the base does not have has
no guard. --holds writes the pins of a refused document: the claim that the
text still holds, which the diff and SD645 show. --all takes each roll-up
document that has a finding, with the guard, and it lists each refused
document. --all with --holds is a usage error. --dry-run writes nothing. Exit
codes: 0 done, 1 the guard refused a document, 2 usage (also an id that is not
a roll-up document), 3 configuration or a different version pin, 4 git or
file error, 5 an id names no document.",
    ),
    (
        "history",
        "history <doc-id> [<research doc id or path>]",
        "Moves the history sections of a document (`history-sections`, and the
amendment sections of a decision) into a research document, with a
pointer in place of each section and a backlink.",
    ),
    (
        "index",
        "index <dir or file> [--replace]",
        "Writes a generated index of the documents under a directory (default
file: <dir>/README.md). --replace replaces a hand-kept file. `check`
reports a stale index (SD610).",
    ),
    (
        "finish",
        "finish <slug> [--holds <id>]... [--dry-run] [--base <rev>] [--json]",
        "Finishes the change <slug>: it applies the delta of its spec to the
requirements, checks the evidence of each requirement that it adds or
changes, and deletes the folder of the change. It stops at the first failed
step, and then it changes nothing. A stop is an open task of the plan (not
[x] and with no reason in Skip:; the stop lists them; a task whose text names
`spec-dna finish <slug>` with its own slug is closed by `finish`), a reference to the folder from
another document, a status that is not accepted (intent) or approved (plan,
spec), an open concern or question, a decision that is not accepted, a delta
line that does not match the tree (SD914), a delta that differs from the
approved delta of the base tree or of the approval commit of the branch, an interface that the diff does not change,
a requirement with no evidence (SD916), or a new error. The base is the merge
base of --base (default: origin/HEAD, then [change] base) and HEAD. An intent
with the status closed runs the first two steps and deletes the folder. The
folder must be tracked and clean. --dry-run prints the diff of each file and
`remove <path>` for each deleted file, and writes nothing. Without it, the
command writes the files, deletes the folder, and stages the paths with
`git add`. It makes no commit. It adds the label `Hours:` of each task of the
plan that is not skipped, and the label `Actual:` of each task of the plan.
It prints the line `Hours: <total>` (a number, or a range `<low>-<high>`),
with `, actual <n>` if a task has `Actual:`: put the line in the commit
message, and keep it in the squash message. For a change that needs an
acceptance record, it prints the line `Deviations: <n>` and one line for each
`[[deviation]]` entry of the record, with its verdict (--json: the list
`deviations`); with approval = base, the merge of the pull request acknowledges
them, and with approval = branch, an entry of acknowledged-by does. It is the only command that
deletes documents. The roll-up runs after the evidence and never stops: a
summary (or a system or product document with rests-on) that the delta makes
due and that is stale in the result gets its pins if the change edited its
text, or if --holds <id> names it (one id for each use; the claim that the
text still holds, which check shows as SD645); else finish leaves it and prints
it as stale. Exit codes: 1 a stop, 2 usage (also a --holds id that is no due
roll-up document), 3 pin, base or configuration, 4 write error, 5 no folder.",
    ),
    (
        "approve",
        "approve <slug> intent|spec|plan|acceptance [--base <rev>] [--json]",
        "Sets the status line of one artifact of the change <slug> and commits
that file alone: intent to accepted, spec or plan to approved. It is for a
person: run it in a terminal of your own. The file must be tracked and have
the text of HEAD. The status must be draft. An intent needs a class. A spec
needs an accepted intent. A plan needs an approved spec for a higher-risk
change, and an accepted intent for a routine change. With approval = branch,
the author of the commit (git user.email, or GIT_AUTHOR_EMAIL) must be in
[change] approvers. The commit message is `docs: approve the <artifact> of
<slug>`. The command passes no --no-verify and no --no-gpg-sign. If git
fails to commit, the file gets its old text back. git writes to the screen, so
a prompt of a hook or of the signing shows. A detached HEAD is refused. With
the artifact acceptance and approval = branch, it adds the e-mail of the author
to acknowledged-by in acceptance.toml and commits that file alone; it first
removes in a commit of its own each entry that no longer counts. --base is for
the artifact acceptance. A run that makes no commit says why and what to do,
also when the artifact has the approval already. Exit codes: 0 a commit, 1 a
refusal or a commit that gives no approval, 2 usage, 3 pin or configuration, 4
git or write error, 5 no folder or no file.",
    ),
    (
        "accept",
        "accept <slug> [--role <name>]... [--session <id>] [--base <rev>] [--json]\naccept <slug> --brief [--role <name>]... [--base <rev>] [--json]\naccept <slug> --follow-up [--session <id>] [--base <rev>] [--json]\naccept <slug> --follow-up --brief [--base <rev>] [--json]",
        "Writes the acceptance record of the change <slug>, or prints its brief. The
acceptor is an agent that did not write the code. The first form writes the
skeleton `acceptance.toml` in the folder of the change (format 2): the scope of
the plan, the code paths of the diff that the scope matches, the hash of their
content, one [[proof]] for each requirement that the change adds or changes, one
[[invariant]] for each item of `Invariants` of the spec (with [change]
invariants), one [[deviation]] for each item of `Deviations` of the plan, and one
[[acceptor]] entry with the value pending in each field that the acceptor still
writes. With --session, the entry names that session; without it, or with an
empty value, it names `unknown`. --role can come more than once: the entry
holds the sorted roles, and `acceptor` without --role. A second run adds one
[[acceptor]] entry, with the same roles or others, and prints its number. If the
code that the record lists changed, it refuses: delete the record and accept
again. The record of the pre-release (format 1) is refused too. The second form
writes no file. It prints the brief: one text that is a function of the
committed files of the repository, with the first line
`spec-dna-brief 2 <slug> <roles>` (the roles are those of --role, with `,`
between them, and `acceptor` without --role) and the hash of the text on the
last line. The prompt of the acceptor is one line, which `spec-dna next`
prints: `cd '<root>' && spec-dna accept <slug> --brief`. The acceptor runs it
and reads the output as its brief. Both forms refuse (exit 1) while the
folder of the change, except acceptance.toml, or spec-dna.toml has an edit that
HEAD does not have: commit the work, then accept. The base is the merge base of
--base (default: origin/HEAD, then [change] base) and HEAD. Exit codes: 0
written or printed, 1 a refusal, 2 usage, 3 pin or configuration, 4 git or file
error, 5 no folder for the slug. With --follow-up, the command checks the fix of
a note after the record, with no full run. --follow-up --brief prints the
follow-up brief: the first line `spec-dna-follow-up 2 <slug>`, the delta, the
invariants, the deviations and the proof of the change, the open notes, the 2
trees, the part `=== fix ===`, the diff, and the hash of the text before the
diff on the last line. --follow-up adds a [[follow-up]] entry with the computed
tree and the open notes in `closes`. Both refuse (exit 1), and name a full run,
when the record has no open note or says `rejected`, the diff of the fix is
empty, binary, or changes no path of an open note, or the diff of the chain has
more than 16384 bytes.",
    ),
    (
        "next",
        "next <slug> [--base <rev>]",
        "Prints the checklist to the next gate of the change <slug>. The stage
comes from the files of the folder, their statuses, the diff against the
base and the evidence of the requirements: plan, design, build, test,
deploy or closed. Each line says done ([x]) or open ([ ]). The last line
gives the edit or the command that ends the stage. In the build stage, it
names the next open task of the plan. The build stage stays while a task is
open (not [x] and with no reason in Skip:). A task whose text names
`spec-dna finish <slug>` with the slug of the change is not open: `finish`
closes it. A routine change whose plan has
one Files item that starts with none needs no changed file: the build stage
ends when each task is closed. Each line has the name of the skill for its step: brainstorm, specify, clarify, write-plan, execute, tdd, review,
verify or finish. The names are fixed, and `spec-dna skill show <name>`
prints the text of a skill. The output has at most 12 lines, and the note of the roll-up is one more. The base is the merge base of --base (default:
origin/HEAD, then [change] base) and HEAD. Without a base, the stage stops at
build, and the output has a note. With the policy none, it says that the change process is
off. A pin that differs from this binary stops it with exit code 3 and no output on stdout, as `check` does. Exit codes: 2 usage, 3 pin, base or configuration, 4 git, 5 no folder.",
    ),
    (
        "status",
        "status [--group <name>] [--base <rev>]",
        "Lists each change of the working tree with its class, its stage, the
statuses of its intent, spec and plan, its task progress, its areas, and its
next gate. It marks a started change that is stale (SD911). It prints the
number of started changes and the limit max-started, and the open follow-ups
(`- [ ]` in Follow-ups) of the incidents. With --group, it lists only the
changes that have an area of the group, in the areas of the intent or in the
folder of a delta target; an unknown group is a usage error. The base is the
merge base of --base (default: origin/HEAD, then [change] base) and HEAD,
and a note says when there is none. With the policy none, it says that the change process is off
and lists nothing. A pin that differs from this binary stops it with exit code 3
and no output on stdout, as `check` does. Exit codes: 2 usage or unknown group,
3 pin, base or configuration, 4 git.",
    ),
    (
        "classify",
        "classify [<slug>] [--base <rev>] [--head <rev>] [--json]",
        "Prints the proposal of the class of each change of the diff, with its moment
and its reasons. The proposal is the highest floor of the rows of the class
floor that apply: layer-delta, layer-diff and path (floor higher-risk, as SD917
reads them), watch and size (floor higher-risk, with the keys [change]
watch-paths and large-change), and owner (floor routine, only for a diff with no
change). The rows watch and size apply only to a change of the branch: a change
whose folder the diff touches or that a commit of the branch added, else a
started change that the subject of a commit names, else the only started change
with an open task whose Files match the diff. The moment is code, plan or none.
With <slug>, it reads that change, also when the diff does not touch it. The
paths that no change holds have a block `diff`. A field `implements:` that counts
lifts the rows watch and size only. It reads files and git, writes nothing, and
uses no model and no network. The base is the merge base of --base (default:
origin/HEAD, then [change] base) and HEAD. With --head <rev>, it reads the tree,
the diff and the commits of the branch at the commit <rev>, with the keys of the
working tree: --head needs --base, and the base is the merge base of --base and
<rev>. A merge commit M reads with `--base M^1 --head M`, and a squash commit S
with `--base S^ --head S`. It runs in each profile. With the policy none, it says
that the change process is off. Exit codes: 0 printed, also for a class below its
proposal (the command never exits with 1; `check` is the gate), 2 usage, 3 base,
head or configuration, 4 git, 5 no folder for the slug in the tree: a finished
change has no proposal.",
    ),
    (
        "log",
        "log [--since <rev>]",
        "Lists the finished and the closed changes, the newest first, from the
history of git. It reads each commit that deleted an intent.md. The status of
the intent in the parent of that commit gives the result: accepted is
finished, and any other status is closed. For each change it prints the date,
the result, the slug, the class, the counts of the delta lines (add, change,
remove) of its spec, the hours, the actual hours (`actual <n>`, or `actual -`),
the commit and the title. The hours are the
last line `Hours: <number>`, `Hours: <a>-<b>` or `Hours: actual <n>`, with `, actual <n>` after the number or the range, of the commit message that
deleted the intent (a dash if there is none). A change that one pull request
held with its approval and its code, and that a squash merge brought to the
default branch, has no entry. A move of intent.md out of the intent folder
does not end a change if 3 conditions are true. Git finds the rename. The
new file is the same text, or it has the old id in its aliases
(spec-dna mv writes it). The same commit removes no other file of the
change folder. Thus a plain git mv of intent.md is a move, and a git mv of
the whole folder, or a finish that removes the spec and the plan, ends the
change. 2 cases stay as they were in 0.6.1 and read as a move: a folder
that holds only intent.md, moved with git mv, and a finish that adds a near
copy with the old id in its aliases to such a folder. --since limits the walk
to the commits after <rev>. In a
shallow clone, a note says that older changes can be missing, and --json has
shallow: true. With the policy none, it says that the change process is off
and lists nothing. Exit codes: 2 usage, 3 configuration or a revision that is
not a commit, 4 git.",
    ),
    (
        "stats",
        "stats --sdlc [--group <name>]\nstats --order [--list] [--json]",
        "With --sdlc, prints the leading and the lagging indicators of the playbook under the
playbook names. It reads git and the committed files only: the plan and
design times, the survival rate of the intents, the spec commits after the
first plan commit, the time from plan approval to the merged pull request,
how often the merged diff stays inside the plan (SD913), and the share of
requirements that have a partial covers: tag and no full evidence (it reads
the tree of HEAD, and no group filter changes it). A move of
intent.md out of the intent folder does not end a life if git finds the
rename, the new file is the same text or has the old id in its aliases, and
the same commit removes no other file of the folder (see log): stats drops
that change. An indicator
that git cannot give prints n/a with the reason, and --json has value null
and a reason. With --group, it counts only the changes that have an area of
the group. An unknown group is a usage error.
With the policy none, it says that the change process is off and gives no
indicator.

With --order, prints how ordered the corpus of the working tree is: the budget
debt (the documents and the characters over the hard budget, by type), the
documents that no debt reaches, because their type has no budget or they have
no valid type (their count, their characters and the 3 largest), the
documents that `context` serves to each target (count and characters, and the
characters that each request gives them, in full or as short entries), the
share of active requirements that a summary pins, and the number of
unread requirement lines, which `check` does not read (SD806). --list names
each item. It has no threshold, and its exit code is no gate.

stats needs --sdlc or --order, not both. Exit codes: 0 printed, 2 usage or
unknown group, 3 configuration, 4 git.",
    ),
    (
        "eval",
        "eval run [<id>...] [--runs <n>] [--min-pass-rate <r>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate] [--harness <arm>]\neval run --ab <skill|all|agents-line|accept> [--harness <arm>] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate | --no-isolate] [--resume <result file>] [--json]\neval run --arms <arm>[,<arm>[,<arm>]] [<id>...] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--resume <result file>] [--json]\neval pack\neval verdict [--release] [--json]\neval verdict --compare <treatment>,<control> <result file>... [--json]\neval records <result file>",
        "Runs the evals of [evals] dir (<id>.json) with headless Claude Code. For
each run, it copies the fixture and the harness files into a temporary git
repository, starts `claude -p` in it, and runs the checks of the eval. It
sources <dir>/check.sh of the project, never the copy. An eval passes when at
least pass-at of its runs pass. The suite passes when the share of evals that
pass is at least min-pass-rate. It refuses to start when runs x
max-budget-usd is above max-total-usd, and it stops when the spend is above
it (`eval run --ab` starts and stops before a run that could pass the cap). --runs, --min-pass-rate and --max-total-usd replace the values of the
files and of the table. --out writes the result to <dir>/eval-<time>.json
(counts, costs and check names only). --dry-run starts no process. --isolate
adds --setting-sources project --strict-mcp-config. spec-dna makes no network call, but `claude`
does. Before each run (each attempt), `eval run`, --ab and --arms read the free
space of the temporary folder and of the folder of the result with `df -Pk`.
Below [evals] min-free-mib (default 2048 MiB, 0 turns it off) they start no
run, keep the complete pairs and waves, set `stopped` to disk-space and exit
with 3. Exit codes: 0 pass, 1 the pass rate is lower, 2 usage, 3 configuration,
a stop by the cap or by the floor of free space, or no `claude`, 4 git or file
error.

`eval run --ab <target>` runs the evals of <dir>/pack/ in 2 arms, with the
skill and without it, in pairs of the same eval and run number. The target is
a skill, `all` (each skill that the pack has) or `agents-line` (the line of
AGENTS.md, with 5 evals). In the arm `without`, the copy has no skill folder,
no discipline of the skill in the line and in the adapter skill, and the
command denies `Bash(spec-dna skill:*)`. It writes
<dir>/results/skills-<time>.json (or the folder of --out) with the pass
rates, the costs, the difference and the cost ratio with a 90 percent
interval, and a verdict (on, off or inconclusive). An attempt that the API
refuses (401, 403, 429, a 5xx status or a page of Cloudflare) is retried after
60, 120, 240, 480, 960 and 1,920 seconds, and no result counts it. After the
last wait the command stops: exit code 3 and `stopped` api-error.
SPEC_DNA_EVAL_BACKOFF (0 to 3600) sets the first wait in seconds.
--min-pass-rate is a usage error with --ab. --ab isolates the runs by default
(--no-isolate switches it off). An account limit, a credit or a login problem
waits up to 6 hours. A run that takes more than 25 minutes (a check, 5 minutes)
is killed and counts as failed. The result is written after each arm of a pair.
SIGHUP, SIGINT and SIGTERM write it and exit with 129, 130 and 143, and
--resume <result file> goes on in it, and with a higher --runs it adds runs to
each eval. An estimate above the cap prints a note, and the run starts and stops
at the cap. --dry-run prints the estimate also above the cap. Exit codes of --ab: 0 complete, 2 usage, 3 configuration, an invalid
pack file, a stop by the cap, by api-error or by disk-space, 4 git or file
error, 129, 130 and 143 a signal.

A harness arm is `none`, `lean`, `lean-no-advisor`, `full` or `project`. `--harness
<arm>` gives the copy of each run that arm, in place of the harness files of the
project (`project` keeps them, as before). The runner passes `--model` and
`--effort` of the orchestrator of `lean` to each arm, also `project`, and it
isolates the runs, so --no-isolate with --harness or --arms is a usage error. `eval run --arms
<arm>[,<arm>[,<arm>]]` runs the plain evals in 1 to 3 arms, in waves: wave r runs
each eval once in each arm, and the order of the arms rotates. With 1 arm, wave r
runs each eval once in that arm, so the arms of one eval can run as separate
commands at the same time. It writes
<dir>/results/arms-<time>.json, with one side for each arm of each run, and it
gives no pass rate, so it never exits with 1. A stop by the cap keeps the
complete waves. --resume goes on with the same arms and the evals of its file;
an id must be in the file. Each run has `turns` (the sum over its segments),
`segments` and `seconds`. An eval file can have the key `change`: a folder whose files the
runner commits on the branch of `branch`, so the copy has a diff against main.
Exit codes of --arms and --harness: 2 usage, an unknown arm, no arm or more than
3, --arms with --ab, --no-isolate with them.

`eval pack` writes the pack of 62 evals and their fixtures to <dir>/pack/. It
keeps each file that exists. Exit codes: 0, 3 no [evals] table, 4 write error.

`eval verdict --release` prints the table of the release, one line for each name
that has a row. `eval records <result file>` prints the records of the runs of a
result file of --ab or --arms as JSON Lines (9 keys, and harness, turns and seconds
for a result of 0.8.0; no path, no text), and it computes each item again from
them. A verdict needs 5 evals and 15 complete pairs: below that it is
inconclusive, with below_floor true. `eval verdict --compare <treatment>,<control>
<result file>...` gives the verdict of 2 arms of one or more results of --arms, on
the complete waves. It joins the files by the eval and the number of the run, so
files of one arm each give the verdict of one file of 2 arms. Exit code 2 for
names that are not 2 arms of the files, 3 for another file or for a run of one
eval in one arm that 2 files hold. Files of 2 versions of Claude Code give a
note on the standard error. `eval verdict` prints one line for each of the 11 skills and for agents-line:
the name, the verdict (on, off, inconclusive or unmeasured) and the source
(project <file>, release or -). It reads the newest result file of --ab that
holds the name, then the table of the release. It starts no agent.",
    ),
    (
        "skill",
        "skill list [--json]\nskill show <name> [--json]",
        "Prints the skills of the workflow pack. It reads no document and writes
nothing. `skill list` prints one line for each of the 11 skills, in the order
of the design: the name, the kind (stage or event), the stage (or -), the
state in the project and the default. The state is on or off, as `[harness]
skills` of spec-dna.toml has it, or - if the project has no spec-dna.toml.
`skill show <name>` prints the body of the skill, with no front matter and no
marker. It works for a skill that is off. The body follows the key profile of the
project: the profile lite has the text of 0.7.1, and a folder with no
spec-dna.toml has the text of standard. The adapter skill spec-dna and a
name of 0.6 (intent, spec, plan) are no name of the pack. With --json, `list`
prints {\"skills\":[{\"name\",\"kind\",\"stage\",\"state\",\"default\"}]}, with null for
no stage or no state, and `show` prints {\"name\",\"kind\",\"stage\",\"body\"}.
Exit codes: 2 usage or an unknown name, 3 configuration.",
    ),
    (
        "transcript",
        "transcript <file or dir>... [--expect <id>]... [--format claude-code]\ntranscript <file or dir>... --cost [--change <slug>] [--prices <file>] [--format claude-code]",
        "Reports token usage, tool calls and document reads per session and
episode of agent transcripts. It prints counts and ids only. With --cost, it
prints the list price of the transcripts in USD by change, model and role, in
place of that report. A session that no rule ties to a change is unassigned.
The rules are --change, the change that the session names, its branch, the
paths that it edits against the Files of the started changes, the change of the
episode before, and the record of the change. It also
reports the advisor calls by the class of the change. --change <slug> puts
each session on that change. --prices <file> reads a TOML file with rows that replace rows of the price
table of the release. The cost is not an invoice.
Exit codes: 2 usage, also --change or --prices with no --cost, --expect with
--cost or a prices file that is not valid, 5 a --change that names no
change.",
    ),
    (
        "hook",
        "hook context-meter [--levels <a,b>] [--subagent <n>]\nhook fanout-cap [--cap <n>]\nhook protect-tests [--mode <fix-branches|always>] [--test <glob>]...\nhook subagent-card [--state <line>]... [--agent <name>]...\nhook return-state [--state <line>]... [--agent <name>]...\nhook fix-limit [--limit <n>] [--intent <dir>]... [--blocked <line>]",
        "Runs a hook of a coding agent. It reads one JSON object from stdin,
prints JSON only when the agent must see a message, and exits with 0.
It reads no configuration.",
    ),
];

const OPTIONS: &str = "Options:
    --json        Prints machine-readable output
    --no-cache    Does not read or write the index
    -h, --help    Prints this help; `spec-dna <command> --help` prints the help of one command
    -V, --version Prints the version

Exit codes: 0 ok, 1 check found new errors or an eval run failed, 2 usage,
3 configuration, 4 git or I/O, 5 not found.";

fn indent(text: &str, by: &str) -> String {
    text.lines()
        .map(|l| format!("{by}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The help of all commands.
fn usage() -> String {
    let mut out = String::from("usage: spec-dna <command> [options]\n\nCommands:\n");
    for (_, synopsis, text) in COMMANDS {
        out.push_str(&format!(
            "{}\n{}\n",
            indent(synopsis, "    "),
            indent(text, "        ")
        ));
    }
    out.push('\n');
    out.push_str(OPTIONS);
    out
}

/// The help of one command, or `None` for an unknown command.
fn command_usage(name: &str) -> Option<String> {
    let (_, synopsis, text) = COMMANDS.iter().find(|c| c.0 == name)?;
    let lines: Vec<String> = synopsis
        .lines()
        .enumerate()
        .map(|(i, l)| format!("{} spec-dna {l}", if i == 0 { "usage:" } else { "      " }))
        .collect();
    Some(format!(
        "{}\n\n{text}\n\nAll commands accept --json and --no-cache.",
        lines.join("\n")
    ))
}

struct Args {
    command: String,
    help: bool,
    positional: Vec<String>,
    base: Option<String>,
    /// `--head <rev>` of `classify` (ADR 0040, amendment of 2026-12-07).
    head: Option<String>,
    all: bool,
    json: bool,
    /// `--check` of `system build` (ADR 0064).
    check: bool,
    system: bool,
    write: bool,
    /// The options of the command line, as written (without a value).
    flags: Vec<String>,
    no_cache: bool,
    paths: Vec<String>,
    budget: Option<u32>,
    root: Option<String>,
    query: Option<String>,
    include_inactive: bool,
    expect: Vec<String>,
    format: Option<String>,
    lint: bool,
    staged: bool,
    non_interactive: bool,
    answers: Option<String>,
    approvers: Vec<String>,
    reconfigure: bool,
    dry_run: bool,
    layout: bool,
    skip_open: bool,
    pin_file: Option<String>,
    areas: Option<String>,
    ty: Option<String>,
    stub: bool,
    replace: bool,
    conventions: Option<String>,
    template: Option<String>,
    layer: LayerFlags,
    group: Option<String>,
    since: Option<String>,
    sdlc: bool,
    /// `--order` and `--list` of `stats`.
    order: bool,
    list: bool,
    runs: Option<u32>,
    min_pass_rate: Option<f64>,
    max_total_usd: Option<f64>,
    out: Option<String>,
    isolate: bool,
    ab: bool,
    no_isolate: bool,
    resume: Option<String>,
    release: bool,
    /// `--arms <arm>[,<arm>[,<arm>]]` of `eval run` (D57, D100).
    arms: Option<String>,
    /// `--harness <arm>` of `eval run` (D57).
    harness: Option<String>,
    /// `--compare <treatment>,<control>` of `eval verdict` (D59).
    compare: Option<String>,
    reports: bool,
    /// `--split` of `mv` (ADR 0047).
    split: bool,
    /// `--brief` of `accept` (D3).
    brief: bool,
    /// `--follow-up` of `accept` (D73).
    follow_up: bool,
    /// `--role <name>` of `accept` (D3). It can come more than once (D72).
    roles: Vec<String>,
    /// `--session <id>` of `accept` (D3).
    session: Option<String>,
    /// `--holds` of `refresh` (D53). It takes no value there.
    holds: bool,
    /// `--holds <id>` of `finish` (D54). It can come more than once.
    hold_ids: Vec<String>,
    /// `--cost` of `transcript`.
    cost: bool,
    /// `--prices <file>` of `transcript --cost`.
    prices: Option<String>,
    /// `--change <slug>` of `transcript --cost`.
    change: Option<String>,
    /// The program and its arguments after the first `--` of `evidence run`
    /// (design 0.8.2, D102). No other command takes a `--`.
    program: Option<Vec<String>>,
}

/// The options of `layer add`.
#[derive(Default)]
struct LayerFlags {
    /// True if the command line has at least one of these options.
    given: bool,
    types: Vec<String>,
    paths: Vec<String>,
    files: Vec<String>,
    moves_to: Vec<String>,
    moved_from: Vec<String>,
    linked_from: Vec<String>,
    keep: Option<String>,
    context: Option<String>,
    dir: Option<String>,
    max_docs: Option<u32>,
    max_chars: Option<u32>,
    max_started: Option<u32>,
    stale_days: Option<u32>,
}

/// Splits the value of a list option at the commas. An empty entry is an
/// error.
fn list_value(name: &str, v: &str) -> Result<Vec<String>, Fatal> {
    let items: Vec<String> = v.split(',').map(|s| s.trim().to_string()).collect();
    if items.iter().any(String::is_empty) {
        return Err(Fatal::Usage(format!(
            "{name}: `{v}` has an empty entry; write a comma-separated list"
        )));
    }
    Ok(items)
}

fn number_value(name: &str, v: &str) -> Result<u32, Fatal> {
    v.parse()
        .map_err(|_| Fatal::Usage(format!("{name}: `{v}` is not a number")))
}

fn parse_args(raw: Vec<String>) -> Result<Args, Fatal> {
    let mut a = Args {
        command: String::new(),
        help: false,
        positional: Vec::new(),
        base: None,
        head: None,
        all: false,
        json: false,
        check: false,
        system: false,
        write: false,
        flags: Vec::new(),
        no_cache: false,
        paths: Vec::new(),
        budget: None,
        root: None,
        query: None,
        include_inactive: false,
        expect: Vec::new(),
        format: None,
        lint: false,
        staged: false,
        non_interactive: false,
        answers: None,
        approvers: Vec::new(),
        reconfigure: false,
        dry_run: false,
        layout: false,
        skip_open: false,
        pin_file: None,
        areas: None,
        ty: None,
        stub: false,
        split: false,
        replace: false,
        conventions: None,
        template: None,
        layer: LayerFlags::default(),
        group: None,
        since: None,
        sdlc: false,
        order: false,
        list: false,
        runs: None,
        min_pass_rate: None,
        max_total_usd: None,
        out: None,
        isolate: false,
        ab: false,
        no_isolate: false,
        resume: None,
        release: false,
        arms: None,
        harness: None,
        compare: None,
        reports: false,
        brief: false,
        follow_up: false,
        roles: Vec::new(),
        session: None,
        holds: false,
        hold_ids: Vec::new(),
        cost: false,
        prices: None,
        change: None,
        program: None,
    };
    let mut it = raw.into_iter();
    while let Some(arg) = it.next() {
        // The first `--` of `evidence run` ends the options: each argument after
        // it belongs to the program, also a flag of spec-dna such as `--json`.
        if arg == "--" {
            if a.command == "evidence" && a.positional == ["run"] {
                a.program = Some(it.by_ref().collect());
                break;
            }
            return Err(Fatal::Usage("unknown option `--`".into()));
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let mut value = |name: &str| -> Result<String, Fatal> {
            inline
                .clone()
                .or_else(|| it.next())
                .ok_or_else(|| Fatal::Usage(format!("{name} needs a value")))
        };
        if flag.starts_with('-') && flag.len() > 1 {
            a.flags.push(flag.clone());
        }
        match flag.as_str() {
            "-h" | "--help" => a.help = true,
            "-V" | "--version" => a.command = "version".into(),
            "--json" => a.json = true,
            "--check" => a.check = true,
            "--system" => a.system = true,
            "--write" => a.write = true,
            "--all" => a.all = true,
            "--lint" => a.lint = true,
            "--staged" => a.staged = true,
            "--reports" => a.reports = true,
            "--brief" => a.brief = true,
            "--follow-up" => a.follow_up = true,
            "--cost" => a.cost = true,
            "--prices" => a.prices = Some(value("--prices")?),
            "--change" => a.change = Some(value("--change")?),
            // `refresh` takes the flag, and `finish` takes one id for each use.
            "--holds" if a.command == "finish" => {
                let v = value("--holds")?;
                a.hold_ids.push(v);
            }
            "--holds" => a.holds = true,
            "--role" => {
                let v = value("--role")?;
                a.roles.push(v);
            }
            "--session" => a.session = Some(value("--session")?),
            "--no-cache" => a.no_cache = true,
            "--include-inactive" => a.include_inactive = true,
            "--non-interactive" => a.non_interactive = true,
            "--reconfigure" => a.reconfigure = true,
            "--dry-run" => a.dry_run = true,
            "--layout" => a.layout = true,
            "--skip-open" => a.skip_open = true,
            "--pin-file" => a.pin_file = Some(value("--pin-file")?),
            "--areas" => a.areas = Some(value("--areas")?),
            "--stub" => a.stub = true,
            "--split" => a.split = true,
            "--replace" => a.replace = true,
            "--type" => a.ty = Some(value("--type")?),
            "--conventions" => a.conventions = Some(value("--conventions")?),
            "--template" => a.template = Some(value("--template")?),
            "--answers" => a.answers = Some(value("--answers")?),
            "--approver" => a.approvers.push(value("--approver")?),
            "--base" => a.base = Some(value("--base")?),
            "--head" => a.head = Some(value("--head")?),
            "--group" => a.group = Some(value("--group")?),
            "--since" => a.since = Some(value("--since")?),
            "--sdlc" => a.sdlc = true,
            "--order" => a.order = true,
            "--list" => a.list = true,
            "--isolate" => a.isolate = true,
            "--ab" => a.ab = true,
            "--no-isolate" => a.no_isolate = true,
            "--resume" => a.resume = Some(value("--resume")?),
            "--release" => a.release = true,
            "--arms" => a.arms = Some(value("--arms")?),
            "--harness" => a.harness = Some(value("--harness")?),
            "--compare" => a.compare = Some(value("--compare")?),
            "--out" => a.out = Some(value("--out")?),
            "--runs" => {
                let v = value("--runs")?;
                a.runs = Some(
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| (1..=100).contains(n))
                        .ok_or_else(|| {
                            Fatal::Usage(format!("--runs: `{v}` is not an integer from 1 to 100"))
                        })?,
                );
            }
            "--min-pass-rate" => {
                let v = value("--min-pass-rate")?;
                a.min_pass_rate = Some(
                    v.parse::<f64>()
                        .ok()
                        .filter(|n| (0.0..=1.0).contains(n))
                        .ok_or_else(|| {
                            Fatal::Usage(format!(
                                "--min-pass-rate: `{v}` is not a number from 0 to 1"
                            ))
                        })?,
                );
            }
            "--max-total-usd" => {
                let v = value("--max-total-usd")?;
                a.max_total_usd = Some(
                    v.parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && *n > 0.0)
                        .ok_or_else(|| {
                            Fatal::Usage(format!("--max-total-usd: `{v}` is not a number above 0"))
                        })?,
                );
            }
            "--path" => a.paths.push(value("--path")?),
            "--root" => a.root = Some(value("--root")?),
            "--query" => a.query = Some(value("--query")?),
            "--expect" => a.expect.push(value("--expect")?),
            "--format" => a.format = Some(value("--format")?),
            "--types" | "--paths" | "--files" | "--moves-to" | "--moved-from" | "--linked-from" => {
                let v = list_value(&flag, &value(&flag)?)?;
                let l = &mut a.layer;
                l.given = true;
                match flag.as_str() {
                    "--types" => l.types.extend(v),
                    "--paths" => l.paths.extend(v),
                    "--files" => l.files.extend(v),
                    "--moves-to" => l.moves_to.extend(v),
                    "--moved-from" => l.moved_from.extend(v),
                    _ => l.linked_from.extend(v),
                }
            }
            "--keep" | "--context" | "--dir" => {
                let v = value(&flag)?;
                let l = &mut a.layer;
                l.given = true;
                match flag.as_str() {
                    "--keep" => l.keep = Some(v),
                    "--context" => l.context = Some(v),
                    _ => l.dir = Some(v),
                }
            }
            "--max-docs" | "--max-chars" | "--max-started" | "--stale-days" => {
                let n = Some(number_value(&flag, &value(&flag)?)?);
                let l = &mut a.layer;
                l.given = true;
                match flag.as_str() {
                    "--max-docs" => l.max_docs = n,
                    "--max-chars" => l.max_chars = n,
                    "--max-started" => l.max_started = n,
                    _ => l.stale_days = n,
                }
            }
            "--budget" => {
                let v = value("--budget")?;
                a.budget = Some(
                    v.parse()
                        .map_err(|_| Fatal::Usage(format!("--budget: `{v}` is not a number")))?,
                );
            }
            s if s.starts_with('-') && s.len() > 1 => {
                return Err(Fatal::Usage(format!("unknown option `{s}`")));
            }
            _ if a.command.is_empty() => a.command = arg,
            _ => a.positional.push(arg),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // A hook has its own flags and always exits with 0.
    if argv.first().map(String::as_str) == Some("hook") {
        // Without a hook name, or with a help flag, print the help.
        if matches!(
            argv.get(1).map(String::as_str),
            None | Some("--help" | "-h")
        ) {
            println!("{}", command_usage("hook").unwrap_or_default());
            return ExitCode::SUCCESS;
        }
        hook::run(&argv[1..]);
        return ExitCode::SUCCESS;
    }
    // Each error of `approve` says that no approval was made. A parse error
    // has no command yet, so the first argument that names a command decides.
    let named = argv
        .iter()
        .find(|w| command_usage(w).is_some())
        .is_some_and(|w| w == "approve");
    let args = match parse_args(argv) {
        Ok(a) => a,
        Err(e) if named => return fail(&approve::no_commit(e)),
        Err(e) => return fail(&e),
    };
    let approving = args.command == "approve";
    match run(args) {
        Ok(code) => ExitCode::from(code),
        Err(e) if approving => fail(&approve::no_commit(e)),
        Err(e) => fail(&e),
    }
}

fn fail(e: &Fatal) -> ExitCode {
    eprintln!("spec-dna: {}", e.message());
    if matches!(e, Fatal::Usage(_)) {
        eprintln!("Run `spec-dna --help` for usage.");
    }
    ExitCode::from(e.exit_code() as u8)
}

fn run(a: Args) -> Result<u8, Fatal> {
    let cwd = std::env::current_dir().map_err(|e| Fatal::Io(e.to_string()))?;
    if a.help || a.command == "help" {
        let name = if a.command == "help" {
            a.positional.first().map(String::as_str).unwrap_or("")
        } else {
            a.command.as_str()
        };
        if name.is_empty() || name == "version" || name == "help" {
            println!("{}", usage());
            return Ok(0);
        }
        return match command_usage(name) {
            Some(text) => {
                println!("{text}");
                Ok(0)
            }
            None => Err(Fatal::Usage(format!("unknown command `{name}`"))),
        };
    }
    if a.check && a.command != "system" {
        return Err(Fatal::Usage(
            "--check is an option of `system build`".into(),
        ));
    }
    let allowed = ["--system", "--write", "--json", "--no-cache"];
    if (a.system || a.write)
        && (a.command != "adopt"
            || !a.system
            || !a.flags.iter().all(|f| allowed.contains(&f.as_str())))
    {
        return Err(Fatal::Usage(
            "--system and --write are options of `adopt --system`, which takes only --write and --json".into(),
        ));
    }
    if a.since.is_some() && a.command != "log" {
        return Err(Fatal::Usage("--since is an option of `log`".into()));
    }
    if a.head.is_some() && a.command != "classify" {
        return Err(Fatal::Usage("unknown option `--head`".into()));
    }
    if a.command != "upgrade" {
        for (given, name) in [
            (a.layout, "--layout"),
            (a.pin_file.is_some(), "--pin-file"),
            (a.areas.is_some() && a.command != "import", "--areas"),
        ] {
            if given {
                return Err(Fatal::Usage(format!("{name} is an option of `upgrade`")));
            }
        }
    }
    if a.reports && !matches!(a.command.as_str(), "check" | "show") {
        return Err(Fatal::Usage(
            "--reports is an option of `check` and `show`".into(),
        ));
    }
    if a.split && a.command != "mv" {
        return Err(Fatal::Usage("--split is an option of `mv`".into()));
    }
    if a.command != "accept" {
        for (given, name) in [
            (a.brief, "--brief"),
            (a.follow_up, "--follow-up"),
            (!a.roles.is_empty(), "--role"),
            (a.session.is_some(), "--session"),
        ] {
            if given {
                return Err(Fatal::Usage(format!("{name} is an option of `accept`")));
            }
        }
    }
    if a.holds && a.command != "refresh" {
        return Err(Fatal::Usage(
            "--holds is an option of `refresh` and `finish`".into(),
        ));
    }
    if a.skip_open && a.command != "import" {
        return Err(Fatal::Usage("--skip-open is an option of `import`".into()));
    }
    if a.sdlc && !matches!(a.command.as_str(), "stats" | "log") {
        return Err(Fatal::Usage("--sdlc is an option of `stats`".into()));
    }
    for (given, name) in [(a.order, "--order"), (a.list, "--list")] {
        if given && a.command != "stats" {
            return Err(Fatal::Usage(format!("{name} is an option of `stats`")));
        }
    }
    if a.command != "eval" && a.release {
        return Err(Fatal::Usage(
            "--release is an option of `eval verdict`".into(),
        ));
    }
    if a.command != "eval" {
        for (given, name) in [
            (a.runs.is_some(), "--runs"),
            (a.min_pass_rate.is_some(), "--min-pass-rate"),
            (a.max_total_usd.is_some(), "--max-total-usd"),
            (a.out.is_some(), "--out"),
            (a.isolate, "--isolate"),
            (a.ab, "--ab"),
            (a.no_isolate, "--no-isolate"),
            (a.resume.is_some(), "--resume"),
            (a.arms.is_some(), "--arms"),
            (a.harness.is_some(), "--harness"),
        ] {
            if given {
                return Err(Fatal::Usage(format!("{name} is an option of `eval run`")));
            }
        }
    }
    if a.command != "eval" && a.compare.is_some() {
        return Err(Fatal::Usage(
            "--compare is an option of `eval verdict`".into(),
        ));
    }
    if let Some(code) = dispatch_to_pin(&a, &cwd)? {
        return Ok(code);
    }
    match a.command.as_str() {
        "" => {
            println!("{}", usage());
            Ok(0)
        }
        "version" => {
            println!("spec-dna {VERSION}");
            Ok(0)
        }
        "init" => init(&Repo::discover(&cwd)?, &a),
        "upgrade" => upgrade(&Repo::discover(&cwd)?, &a),
        "import" => import(&cwd, &a),
        "adopt" => adopt_cmd(&Repo::discover(&cwd)?, &a),
        "check" => check(&Repo::discover(&cwd)?, &a),
        "evidence" => evidence_cmd(&Repo::discover(&cwd)?, &a),
        "system" => system_cmd(&Repo::discover(&cwd)?, &a),
        "context" => context(&Repo::discover(&cwd)?, &a),
        "show" => show(&Repo::discover(&cwd)?, &a),
        "outline" => outline_cmd(&cwd, &a),
        "new" => new_doc(&Repo::discover(&cwd)?, &a),
        "layer" => layer_cmd(&Repo::discover(&cwd)?, &a),
        "mv" => mv(&Repo::discover(&cwd)?, &a),
        "refresh" => refresh(&Repo::discover(&cwd)?, &a),
        "history" => history(&Repo::discover(&cwd)?, &a),
        "index" => index(&Repo::discover(&cwd)?, &a),
        "finish" => finish(&Repo::discover(&cwd)?, &a),
        "approve" => approve(&Repo::discover(&cwd)?, &a),
        "accept" => accept(&Repo::discover(&cwd)?, &a),
        "next" => next(&Repo::discover(&cwd)?, &a),
        "status" => status(&Repo::discover(&cwd)?, &a),
        "classify" => classify(&Repo::discover(&cwd)?, &a),
        "log" => log(&Repo::discover(&cwd)?, &a),
        "stats" => stats(&Repo::discover(&cwd)?, &a),
        "eval" => eval(&cwd, &a),
        "transcript" => transcript(&cwd, &a),
        "skill" => skill(&cwd, &a),
        other => Err(Fatal::Usage(format!("unknown command `{other}`"))),
    }
}

fn expect_args(a: &Args, min: usize, max: usize) -> Result<(), Fatal> {
    let n = a.positional.len();
    if n < min || n > max {
        return Err(Fatal::Usage(format!(
            "`{}` takes {min}{} arguments, got {n}",
            a.command,
            if max > min { "+" } else { "" }
        )));
    }
    Ok(())
}

/// The warning of a read command whose pin differs from this binary (D134).
/// The tree binary is a fact of the repository, so the repository is an input.
fn warn_pin(repo: &Repo, cfg: &config::Config) {
    if cfg.pin != VERSION {
        eprint!(
            "{}",
            config::pin_warning(
                &cfg.pin,
                VERSION,
                repo.is_tree_binary(),
                config::versions_dir().as_deref()
            )
        );
    }
}

/// The error for a binary whose version differs from the pin (ADR 0003).
fn pin_mismatch(cfg: &config::Config) -> Fatal {
    Fatal::Config(config::pin_mismatch_message(
        &cfg.pin,
        &cfg.install_source,
        cfg.sha256.as_deref(),
    ))
}

/// True if the command reads the pin of `spec-dna.toml` and is not `upgrade`
/// (D104). `hook` and `outline` read no pin. `eval records` and `eval verdict
/// --release` read no configuration, and `skill show` reads none.
fn command_reads_pin(a: &Args) -> bool {
    let sub = a.positional.first().map(String::as_str);
    match a.command.as_str() {
        "init" | "import" | "adopt" | "check" | "evidence" | "system" | "context" | "show"
        | "new" | "layer" | "mv" | "refresh" | "history" | "index" | "finish" | "approve"
        | "accept" | "next" | "status" | "classify" | "log" | "stats" | "transcript" => true,
        "skill" => sub == Some("list"),
        "eval" => matches!(sub, Some("run" | "pack" | "verdict")) && !a.release,
        _ => false,
    }
}

/// The dispatch to the binary of the pin (D104). If the pin of `spec-dna.toml`
/// is 0.8.0 or later and older than this binary (`config::dispatch_pin`), and
/// the binary of that pin is installed, it runs that binary with the same
/// arguments and returns its exit code. On Unix it replaces this process, so it
/// returns only on an error. `Ok(None)`: no dispatch, and the command goes on as in 0.8.1.
fn dispatch_to_pin(a: &Args, cwd: &std::path::Path) -> Result<Option<u8>, Fatal> {
    if !command_reads_pin(a) {
        return Ok(None);
    }
    let Ok(repo) = Repo::discover(cwd) else {
        return Ok(None);
    };
    let staged = a.staged && a.command == "check";
    // Only the key `spec-dna` is read: the text can have keys of another
    // version, and a command must not print the warnings of the parser twice.
    // A text that is not TOML gets the line scan (rule 8).
    let Some(pin) = repo
        .config_text(staged)
        .and_then(|t| config::read_pin(&t))
        .filter(|p| config::dispatch_pin(p, VERSION))
    else {
        return Ok(None);
    };
    // A tree binary runs no other binary, so the gap between the commit of the
    // version and the commit of the pin still stops `check` (ADR 0013). It
    // reads no file of the folder of the versions, so a file there that is no
    // program gives exit code 3 for a gate (rule 9).
    let head = if staged { repo.staged() } else { repo };
    if head.is_tree_binary() {
        return Ok(None);
    }
    // The variable stops a loop: it holds the canonical path of the binary that
    // started this one. A binary that sees its own path runs no other binary.
    let Some(own) = std::env::current_exe().and_then(|p| p.canonicalize()).ok() else {
        return Ok(None);
    };
    if std::env::var_os("SPEC_DNA_DISPATCHED").is_some_and(|v| std::path::Path::new(&v) == own) {
        return Ok(None);
    }
    let Some(dir) = config::versions_dir() else {
        return Ok(None);
    };
    let target = dir.join(&pin).join("bin").join(config::program_name());
    let Some(canonical) = target
        .is_file()
        .then(|| target.canonicalize().ok())
        .flatten()
    else {
        return Ok(None);
    };
    // An empty file or a file of text would start `/bin/sh` and could pass in
    // silence, so the file must start as a program.
    let mut head = [0u8; 4];
    let read = std::fs::File::open(&target)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .map_err(|e| Fatal::Io(format!("cannot read {}: {e}", repo::shown(&target))))?;
    if !config::looks_like_program(&head[..read]) {
        return Err(Fatal::Io(format!(
            "cannot run {}: the file is not a program (it is empty, or it has no script line or program header)",
            repo::shown(&target)
        )));
    }
    eprintln!(
        "spec-dna: spec-dna.toml pins {pin}, and this binary is {VERSION}; it runs {}",
        repo::shown(&target)
    );
    let mut child = std::process::Command::new(&target);
    child
        .args(std::env::args_os().skip(1))
        .env("SPEC_DNA_DISPATCHED", &canonical);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // `exec` returns only if it fails.
        let e = child.exec();
        Err(Fatal::Io(format!(
            "cannot run {}: {e}",
            repo::shown(&target)
        )))
    }
    #[cfg(not(unix))]
    {
        let status = child
            .status()
            .map_err(|e| Fatal::Io(format!("cannot run {}: {e}", repo::shown(&target))))?;
        // The exit code of Windows has 32 bits: `u8` would cut it.
        std::process::exit(status.code().unwrap_or(1))
    }
}

fn init(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    if a.non_interactive && a.answers.is_some() {
        return Err(Fatal::Usage(
            "use --non-interactive or --answers, not both".into(),
        ));
    }
    init::run(
        repo,
        &init::Opts {
            root: a.root.clone(),
            non_interactive: a.non_interactive,
            answers: a.answers.clone(),
            reconfigure: a.reconfigure,
            dry_run: a.dry_run,
            json: a.json,
            approvers: a.approvers.clone(),
        },
    )
}

/// `adopt [--dry-run] [--answers <file>] [--json]` (ADR 0045).
fn adopt_cmd(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    if a.json && !a.dry_run && a.answers.is_none() && !a.system {
        return Err(Fatal::Usage(
            "`adopt --json` asks no question, so it needs --answers <file> or --dry-run".into(),
        ));
    }
    for (given, name) in [
        (a.non_interactive, "--non-interactive"),
        (a.root.is_some(), "--root"),
        (a.base.is_some(), "--base"),
    ] {
        if given {
            return Err(Fatal::Usage(format!("`adopt` has no {name} option")));
        }
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    if a.system {
        return system_draft::run(repo, &cfg, a.write, a.json);
    }
    adopt::run(
        repo,
        &cfg,
        &adopt::Opts {
            dry_run: a.dry_run,
            answers: a.answers.clone(),
            json: a.json,
        },
    )
}

/// `import speckit|openspec`: the arguments are checked before the repository.
fn import(cwd: &std::path::Path, a: &Args) -> Result<u8, Fatal> {
    let Some(name) = a.positional.first() else {
        return Err(Fatal::Usage(
            "import needs a source: speckit or openspec".into(),
        ));
    };
    expect_args(a, 1, 1)?;
    let source = match name.as_str() {
        "speckit" => import::Source::Speckit,
        "openspec" => import::Source::Openspec,
        other => {
            return Err(Fatal::Usage(format!(
                "unknown source `{other}`; use speckit or openspec"
            )));
        }
    };
    let l = &a.layer;
    for (given, flag) in [
        (!l.types.is_empty(), "--types"),
        (!l.paths.is_empty(), "--paths"),
        (!l.files.is_empty(), "--files"),
        (!l.moves_to.is_empty(), "--moves-to"),
        (!l.moved_from.is_empty(), "--moved-from"),
        (!l.linked_from.is_empty(), "--linked-from"),
        (l.context.is_some(), "--context"),
        (l.dir.is_some(), "--dir"),
        (l.max_docs.is_some(), "--max-docs"),
        (l.max_chars.is_some(), "--max-chars"),
        (l.max_started.is_some(), "--max-started"),
        (l.stale_days.is_some(), "--stale-days"),
    ] {
        if given {
            return Err(Fatal::Usage(format!("{flag} is an option of `layer add`")));
        }
    }
    let keep_research = match l.keep.as_deref() {
        None | Some("none") => false,
        Some("research") => true,
        Some(other) => {
            return Err(Fatal::Usage(format!(
                "--keep: `{other}` is not none or research"
            )));
        }
    };
    import::run(
        &Repo::discover(cwd)?,
        &import::RunOpts {
            source,
            dry_run: a.dry_run,
            skip_open: a.skip_open,
            areas: a.areas.clone(),
            keep_research,
            json: a.json,
        },
    )
}

fn upgrade(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    if a.areas.is_some() && !a.layout {
        return Err(Fatal::Usage("--areas needs --layout".into()));
    }
    upgrade::run(
        repo,
        &upgrade::RunOpts {
            dry_run: a.dry_run,
            json: a.json,
            layout: a.layout,
            pin_file: a.pin_file.clone(),
            areas: a.areas.clone(),
        },
    )
}

fn adapter_texts(repo: &Repo, snap: &Snapshot) -> Result<Vec<(&'static str, String)>, Fatal> {
    let mut out = Vec::new();
    if snap.worktree {
        for p in adapters::PATHS {
            if snap.blob_of(p).is_some()
                && let Ok(t) = std::fs::read_to_string(repo.root.join(p))
            {
                out.push((p, t));
            }
        }
    } else {
        let paths: Vec<String> = adapters::PATHS.iter().map(|p| p.to_string()).collect();
        let got = snap.read(repo, &paths)?;
        for p in adapters::PATHS {
            if let Some(bytes) = got.get(p) {
                out.push((p, String::from_utf8_lossy(bytes).into_owned()));
            }
        }
    }
    Ok(out)
}

/// Reads the harness files of a snapshot: (path, text). The working tree reads
/// the files from disk, because the snapshot lists untracked files in the
/// document roots only. A gate against `--base` reads tracked files only. The
/// git index (`--staged`) and a commit read the blobs of the snapshot, so an
/// edit that is not staged does not count.
fn harness_texts(
    repo: &Repo,
    snap: &Snapshot,
    untracked: bool,
) -> Result<Vec<(String, String)>, Fatal> {
    let mut paths: Vec<String> = snap
        .files
        .iter()
        .filter(|e| harness::wanted(&e.path))
        .map(|e| e.path.clone())
        .collect();
    let mut out = Vec::new();
    if snap.worktree {
        if untracked {
            let st = repo
                .git
                .status(
                    &[
                        format!(":(literal){}", harness::CLAUDE),
                        format!(":(literal){}", harness::REVIEW),
                        ":(literal).claude".to_string(),
                        ":(literal).agents".to_string(),
                    ],
                    true,
                )
                .map_err(Fatal::Io)?;
            paths.extend(st.untracked.into_iter().filter(|p| harness::wanted(p)));
            paths.sort();
            paths.dedup();
        }
        for p in paths {
            // The base is read as lossy text. A copy in `.agents/skills/` is read so
            // too, so a copy that is not UTF-8 is no absent file and no new finding.
            // Each other file keeps the read of 0.8.2 (rule 21).
            let text = if harness::is_copy_path(&p) {
                std::fs::read(repo.root.join(&p))
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
            } else {
                std::fs::read_to_string(repo.root.join(&p)).ok()
            };
            if let Some(t) = text {
                out.push((p, t));
            }
        }
        return Ok(out);
    }
    let got = snap.read(repo, &paths)?;
    for p in paths {
        if let Some(bytes) = got.get(&p) {
            out.push((p, String::from_utf8_lossy(bytes).into_owned()));
        }
    }
    Ok(out)
}

/// SD501 and SD502 of the adapter copy in `.agents/skills/`: with
/// `agents-skills = true`, it has the checks of `.claude/skills/spec-dna/SKILL.md`
/// (rule 15). An absent copy is SD504 of `harness::check`. With any other key,
/// the stray copy is a finding of `harness::check`.
fn copy_adapter_diags(
    cfg: &config::Config,
    h: &harness::Harness,
    files: &[(String, String)],
) -> Vec<diag::Diag> {
    if !h.copies_on() {
        return Vec::new();
    }
    let Some((_, text)) = files.iter().find(|(p, _)| p == adapters::SKILL_COPY) else {
        return Vec::new();
    };
    check::apply_severity(
        cfg,
        adapters::check_for(
            &[(adapters::SKILL_COPY, text.clone())],
            &adapters::project_types(&cfg.layers, &cfg.types),
            cfg.profile,
            adapters::system_model(cfg),
        ),
    )
}

/// Reads the configuration of the base snapshot. Returns `None` if the base
/// has no `spec-dna.toml`, or a configuration that does not parse.
fn base_config(repo: &Repo, snap: &Snapshot) -> Result<Option<config::Config>, Fatal> {
    let got = snap.read(repo, &[config::FILE_NAME.to_string()])?;
    Ok(got
        .get(config::FILE_NAME)
        .and_then(|b| config::Config::parse(&String::from_utf8_lossy(b)).ok()))
}

/// Reads the `[harness]` configuration of the base snapshot. Returns `None`
/// if the base has no `spec-dna.toml`, no `[harness]` table, or a
/// configuration that does not parse.
fn base_harness(repo: &Repo, snap: &Snapshot) -> Result<Option<harness::Harness>, Fatal> {
    Ok(base_config(repo, snap)?.and_then(|c| c.harness))
}

/// The files of a tree under `[evals] dir`, for SD506. In the working tree,
/// the paths are the tracked files and, with `untracked`, the untracked files
/// that git does not ignore (the folder is outside the document roots, so the
/// snapshot does not list its untracked files). A path that is absent on disk
/// is no file. The bytes of each `*.json` file directly in the folder are read
/// from the disk, or from the tree.
fn eval_tree(
    repo: &Repo,
    snap: &Snapshot,
    dir: &str,
    untracked: bool,
) -> Result<check::EvalTree, Fatal> {
    use std::io::Read;
    let prefix = format!("{dir}/");
    let mut paths: Vec<String> = snap
        .files
        .iter()
        .filter(|e| e.path.starts_with(&prefix))
        .map(|e| e.path.clone())
        .collect();
    if snap.worktree {
        if untracked {
            let st = repo
                .git
                .status(&[format!(":(literal){dir}")], true)
                .map_err(Fatal::Io)?;
            paths.extend(st.untracked.into_iter().filter(|p| p.starts_with(&prefix)));
        }
        paths.retain(|p| std::fs::symlink_metadata(repo.root.join(p)).is_ok());
    }
    paths.sort();
    paths.dedup();
    let direct =
        |p: &&String| p[prefix.len()..].ends_with(".json") && !p[prefix.len()..].contains('/');
    let mut json = Vec::new();
    if snap.worktree {
        for p in paths.iter().filter(direct) {
            let mut bytes = Vec::new();
            let read = std::fs::File::open(repo.root.join(p))
                .and_then(|f| f.take(evals::MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
            if read.is_ok() {
                json.push((p.clone(), bytes));
            }
        }
    } else {
        let want: Vec<String> = paths.iter().filter(direct).cloned().collect();
        let mut got = snap.read(repo, &want)?;
        for p in want {
            if let Some(bytes) = got.remove(&p) {
                json.push((p, bytes));
            }
        }
    }
    // The result files of `--ab` (SD507). A file that cannot be read is absent.
    let results_prefix = format!("{prefix}{}/", evals::RESULTS);
    let is_result = |p: &&String| {
        p.strip_prefix(&results_prefix)
            .is_some_and(|n| !n.contains('/') && verdict::is_result_name(n))
    };
    let mut results = Vec::new();
    if snap.worktree {
        for p in paths.iter().filter(is_result) {
            let mut bytes = Vec::new();
            let read = std::fs::File::open(repo.root.join(p))
                .and_then(|f| f.take(MAX_RESULT_BYTES).read_to_end(&mut bytes));
            if read.is_ok() {
                results.push((p.clone(), bytes));
            }
        }
    } else {
        let want: Vec<String> = paths.iter().filter(is_result).cloned().collect();
        let mut got = snap.read(repo, &want)?;
        for p in want {
            if let Some(bytes) = got.remove(&p) {
                results.push((p, bytes));
            }
        }
    }
    Ok(check::EvalTree {
        paths,
        json,
        results,
    })
}

/// The most bytes of a result file of `--ab` that a reader takes.
const MAX_RESULT_BYTES: u64 = 8 * 1024 * 1024;

/// SD507 for one tree: the skills of `[harness]` that need a verdict. The
/// result files are the files of `<[evals] dir>/results` of the tree, if the
/// configuration has `[evals]`.
fn skill_unproven_of(
    repo: &Repo,
    cfg: &config::Config,
    h: &harness::Harness,
    snap: &Snapshot,
    untracked: bool,
    line: u32,
) -> Result<Vec<diag::Diag>, Fatal> {
    let results = match &cfg.evals {
        Some(ev) => eval_tree(repo, snap, &ev.dir, untracked)?.results,
        None => Vec::new(),
    };
    Ok(check::apply_severity(
        cfg,
        check::skill_unproven(h, &results, line),
    ))
}

/// The line of the key `skills` in the text of `spec-dna.toml`, or 1.
fn skills_line(repo: &Repo) -> u32 {
    std::fs::read_to_string(repo.config_path())
        .ok()
        .and_then(|t| {
            t.lines()
                .position(|l| l.trim_start().starts_with("skills") && l.contains('='))
        })
        .map_or(1, |i| i as u32 + 1)
}

/// The line of the entry `advisor` of `[harness.roles]` in the text of
/// `spec-dna.toml`: its key under `[harness.roles]`, or its table header. It
/// is 1 for a dotted key of `[harness]`, an inline `roles` table and a missing
/// file.
fn advisor_line(repo: &Repo) -> u32 {
    std::fs::read_to_string(repo.config_path()).map_or(1, |t| advisor_line_of(&t))
}

/// The line of the entry `advisor` in a text of `spec-dna.toml`, or 1.
fn advisor_line_of(text: &str) -> u32 {
    let unquote = |s: &str| s.replace(['"', '\''], "").replace(char::is_whitespace, "");
    let mut table = String::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("[[") {
            table.clear();
        } else if let Some(h) = t.strip_prefix('[') {
            table = unquote(h.split(']').next().unwrap_or(""));
            if table == "harness.roles.advisor" {
                return i as u32 + 1;
            }
        } else if table == "harness.roles" && t.contains('=') {
            let key = unquote(t.split('=').next().unwrap_or(""));
            if key == "advisor" || key.starts_with("advisor.") {
                return i as u32 + 1;
            }
        }
    }
    1
}

/// The objects of the field `binds` of `check --reports --json`: one for each
/// full tag that names a requirement, in the order of the tags. The field
/// `requirement` is first (design 0.8.1, D82, "Formats").
fn bind_objects(head: &model::Corpus) -> Vec<String> {
    let mut out = Vec::new();
    for cv in head.covers.iter().filter(|cv| !cv.partial) {
        let (Some(bind), proof) = (&cv.bind, &cv.proof) else {
            continue;
        };
        let model::Res::Found(d, Some(key), true) = head.resolve(&cv.target) else {
            continue;
        };
        let doc = &head.docs[d as usize];
        if doc.req(&key).is_none() {
            continue;
        }
        let lead = Obj::new().str("requirement", &format!("{}#{key}", doc.id));
        let at = format!("{}:{}", cv.path, cv.line);
        out.push(evidence::bind_object(lead, &at, bind, proof.as_ref()));
    }
    out
}

/// True if 2 lists of globs hold the same globs, in any order.
fn same_globs(a: &[String], b: &[String]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

/// True if `check` reads the test reports (design 0.8.0, D1): the option
/// `--reports` (`reports`), a key `[evidence] reports` that is not empty, and a
/// report code that is on.
fn reports_wanted(cfg: &config::Config, reports: bool) -> bool {
    reports && accept::reports_on(cfg)
}

/// True if a code that reads the `covers:` tags is on.
fn evidence_codes_on(cfg: &config::Config) -> bool {
    !(cfg.is_off(diag::Code::CoversUnresolved)
        && cfg.is_off(diag::Code::RequirementUnverified)
        && cfg.is_off(diag::Code::DeltaEvidenceMissing)
        && diag::Code::PROOF_CODES.iter().all(|c| cfg.is_off(*c)))
}

/// The base of the gate, read with its own configuration.
enum OwnBase {
    /// The configuration of the base, and the corpus that it builds.
    Read(Box<config::Config>, Box<model::Corpus>),
    /// The configuration of the base does not parse.
    Unreadable,
}

/// The pins are the values of the key `spec-dna` as TOML reads it. A pin that
/// cannot be read from either text counts as the same pin: the base keeps its
/// own configuration, the stricter reading.
fn same_pin(old: &str, new: &str) -> bool {
    match (config::read_pin(old), config::read_pin(new)) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

/// The base of the gate with its own configuration, or `None` to read it with
/// the configuration of the head. The base has its own configuration when
/// `spec-dna.toml` differs from its text in `commit` and the pin is the same
/// in both. Then a finding that only the head configuration causes has no
/// fingerprint in the base, so it is new. When the pins differ, the head
/// configuration reads the base: a finding that an upgrade makes is not new
/// (ADR 0009). A base with no `spec-dna.toml` has no own configuration. A base
/// whose configuration does not parse gives `Unreadable`: the head configuration
/// reads the documents, with a note. A commit that repairs the file passes the
/// gate for the documents, and the checks beside them have no base.
fn own_base(
    repo: &Repo,
    commit: &str,
    snap: &Snapshot,
    a: &Args,
) -> Result<Option<OwnBase>, Fatal> {
    let Some((old, new)) = config_texts(repo, commit)? else {
        return Ok(None);
    };
    if old == new || !same_pin(&old, &new) {
        return Ok(None);
    }
    let Ok(mut bc) = config::Config::parse(&old) else {
        return Ok(Some(OwnBase::Unreadable));
    };
    // `--lint` runs the lint on the base as on the head, so a lint warning of
    // the base is no new warning.
    bc.force_lint = a.lint;
    let mut loaded = repo::load(repo, &bc, &[snap], !a.no_cache, false)?;
    let mut corpus = loaded.corpora.remove(0);
    if reports_wanted(&bc, a.reports) || evidence_codes_on(&bc) {
        corpus.covers = evidence::load(repo, &bc, Some(commit), false)?;
    }
    Ok(Some(OwnBase::Read(Box::new(bc), Box::new(corpus))))
}

fn check(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    if a.reports && a.staged {
        return Err(Fatal::Usage(
            "--reports reads report files from the disk, so it does not combine with --staged"
                .into(),
        ));
    }
    // With `--staged`, the head tree is the git index. Each read of the head
    // tree then goes to the index, and no read lists untracked files.
    let staged_repo;
    let repo = if a.staged {
        staged_repo = repo.staged();
        &staged_repo
    } else {
        repo
    };
    let untracked = a.base.is_none() && !a.staged;
    let mut cfg = if a.staged {
        repo.load_staged_config()?
    } else {
        repo.load_config()?
    };
    // `--lint` runs the prose lint in every profile. The lint gives warnings,
    // so it never fails the gate.
    cfg.force_lint = a.lint;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    // The base is the merge base of --base and HEAD, or HEAD. If there is no
    // commit, the base is None. `--all` uses the same base: it changes only
    // which diagnostics `check` prints and which errors fail it.
    let mut t = std::time::Instant::now();
    let base_commit = match &a.base {
        Some(rev) => {
            let c = repo.git.commit(rev).ok_or_else(|| {
                Fatal::Config(format!(
                    "base `{rev}` is not a commit here; fetch it first (a depth-1 fetch of the base commit is enough)"
                ))
            })?;
            Some(match repo.head_commit() {
                Some(h) => repo.git.merge_base(&c, &h).unwrap_or(c),
                None => c,
            })
        }
        None => repo.head_commit(),
    };
    // The pin of the base of the gate (D154). A base before 0.6.0 has 0.5
    // documents, which 0.6 rejects. Then `check` plans the base with the code
    // of `upgrade`, in memory, and compares the head with the result.
    let base_label = a.base.as_deref().unwrap_or("HEAD");
    let gate_pin = match &base_commit {
        Some(c) => base_pin(repo, c)?,
        None => None,
    };
    let plan_base = match &gate_pin {
        Some(pin) => match config::pin_class(pin, VERSION) {
            config::PinClass::BeforeOldest => {
                return Err(Fatal::Config(format!(
                    "the base `{base_label}` pins `{pin}`; move it to {} first, with the {} binary and `spec-dna init`, in a pull request of its own",
                    config::PIN_FIRST_STEP,
                    config::PIN_FIRST_STEP
                )));
            }
            class => class == config::PinClass::Model05,
        },
        None => false,
    };
    // The lifecycle base for the change checks. With the policy `none` it
    // reads nothing. A git diff cannot read a planned tree, so a lifecycle base
    // before 0.6.0 counts as no lifecycle base (D154).
    let mut change_base =
        lifecycle::change_base(&cfg, &repo.git, a.base.as_deref()).map_err(Fatal::Config)?;
    // A shallow clone in branch mode, with a known base and no merge base: the
    // tip of the base is the lifecycle base, and the rule gives no approval.
    let mut tip_base = false;
    if change_base.is_none()
        && let Some(tip) = lifecycle::shallow_tip(&cfg, &repo.git, a.base.as_deref())
    {
        change_base = Some(tip);
        tip_base = true;
    }
    // An older `--base` and a later merge base with `origin/HEAD` (design
    // 0.7.1, B10): the change checks and SD503 start at the later one. The
    // change checks of a project with the policy `none` do not run, but SD503
    // does.
    let raised = a.base.is_some() && change_base.is_some() && change_base != base_commit;
    let sd503_base: Option<String> = if raised {
        change_base.clone()
    } else if a.base.is_some() && cfg.change_policy == config::ChangePolicy::None {
        base_commit
            .as_deref()
            .and_then(|c| lifecycle::newer_merge_base(&repo.git, c))
    } else {
        None
    };
    let mut life_note: Option<String> = None;
    if let Some(c) = &change_base {
        let pin = if Some(c) == base_commit.as_ref() {
            gate_pin.clone()
        } else {
            base_pin(repo, c)?
        };
        if let Some(pin) = pin
            && matches!(
                config::pin_class(&pin, VERSION),
                config::PinClass::BeforeOldest | config::PinClass::Model05
            )
        {
            let which = if Some(c) == base_commit.as_ref() {
                format!("the base `{base_label}`")
            } else {
                format!("the merge base `{}`", &c[..c.len().min(12)])
            };
            life_note = Some(format!(
                "{which} pins `{pin}`, before 0.6.0, so the change checks have no lifecycle base"
            ));
            change_base = None;
        }
    }
    let raised_note = match (&change_base, &a.base) {
        (Some(c), Some(rev)) if raised => Some(lifecycle::raised_base_note(rev, c)),
        _ => None,
    };
    repo::trace("resolve base", &mut t);
    // List the working tree and the base tree in parallel.
    let roots = repo::root_paths(&cfg);
    // The lifecycle tree is a third tree only if the lifecycle base is not the
    // base of the gate.
    let extra_commit = change_base
        .as_ref()
        .filter(|c| Some(*c) != base_commit.as_ref());
    let (head_snap, base_snap, extra_snap) = std::thread::scope(|s| {
        let base = s.spawn(|| match &base_commit {
            Some(c) => Snapshot::at(repo, c),
            None => Ok(Snapshot::empty()),
        });
        let extra = s.spawn(|| extra_commit.map(|c| Snapshot::at(repo, c)).transpose());
        // A gate against `--base` reads tracked files only, as CI does
        // (ADR 0001, amendments).
        let head = if a.staged {
            Snapshot::index(repo)
        } else {
            Snapshot::worktree(repo, &roots, untracked)
        };
        (
            head,
            base.join()
                .unwrap_or_else(|_| Err(Fatal::Io("listing the base tree failed".into()))),
            extra
                .join()
                .unwrap_or_else(|_| Err(Fatal::Io("listing the lifecycle tree failed".into()))),
        )
    });
    let (head_snap, base_snap, extra_snap) = (head_snap?, base_snap?, extra_snap?);
    let base_snap = match (&base_commit, plan_base) {
        (Some(c), true) => {
            let plan = upgrade::plan_base(&repo.git, c, base_label, &cfg)?;
            base_snap.overlaid(&plan.overlay())
        }
        _ => base_snap,
    };
    let use_base = base_commit.is_some();
    let mut snaps: Vec<&Snapshot> = if use_base {
        vec![&head_snap, &base_snap]
    } else {
        vec![&head_snap]
    };
    if let Some(x) = &extra_snap {
        snaps.push(x);
    }
    repo::trace("git base tree", &mut t);
    let mut loaded = repo::load(repo, &cfg, &snaps, !a.no_cache, true)?;
    // The test reports (design 0.8.0, D1): only with `--reports`, a key that is
    // not empty, and a report code that is on.
    let want_reports = reports_wanted(&cfg, a.reports);
    // With `--reports` and no key, no report checks anything, and `check` still
    // counts the covered requirements of draft documents (rule 7 of the change
    // `wrapper-and-notes`).
    let drafts_without_key =
        a.reports && cfg.evidence_reports.is_empty() && evidence::draft_count_on(&cfg);
    // The `covers:` tags of the test files, for the evidence checks.
    if want_reports || drafts_without_key || evidence_codes_on(&cfg) {
        // The working tree and the base, in parallel. The snapshots do not
        // tell whether a test file outside the document roots changed, so the
        // command reads both trees.
        let (head_covers, base_covers) = std::thread::scope(|s| {
            let base = s.spawn(|| match &base_commit {
                Some(c) => evidence::load(repo, &cfg, Some(c), false).map(Some),
                None => Ok(None),
            });
            let head = evidence::load(repo, &cfg, None, untracked);
            (
                head,
                base.join()
                    .unwrap_or_else(|_| Err(Fatal::Io("reading the base tests failed".into()))),
            )
        });
        loaded.corpora[0].covers = head_covers?;
        if let (Some(b), Some(covers)) = (loaded.corpora.get_mut(1), base_covers?) {
            b.covers = covers;
        }
        repo::trace("evidence", &mut t);
    }
    let reads = if want_reports {
        let r = report::read(repo, &cfg)?;
        evidence::bind_covers(&repo.root, &mut loaded.corpora[0].covers, &r);
        repo::trace("reports", &mut t);
        Some(r)
    } else {
        None
    };
    t = std::time::Instant::now();
    let head = &loaded.corpora[0];
    let base = loaded.corpora.get(1);
    // The lifecycle tree: the base of the gate, or the third tree.
    let (life, life_snap): (Option<&model::Corpus>, &Snapshot) =
        match (&change_base, extra_snap.as_ref()) {
            (Some(_), Some(x)) => (loaded.corpora.get(2), x),
            (Some(_), None) => (base, &base_snap),
            _ => (None, &base_snap),
        };
    // The diff against the lifecycle base, read once.
    let diff = match &change_base {
        Some(b) => Some(lifecycle::Diff::read(&repo.git, b, untracked).map_err(Fatal::Io)?),
        None => None,
    };
    // A change of `spec-dna.toml` with the same pin: the base is read with the
    // configuration of the base (ADR 0001, the amendment of 2026-11-30).
    let own_base = match &base_commit {
        Some(c) if !plan_base => own_base(repo, c, &base_snap, a)?,
        _ => None,
    };
    let base_read = match &own_base {
        Some(OwnBase::Read(bc, corpus)) => check::BaseRead::Own(bc.as_ref(), corpus.as_ref()),
        // The configuration of the base does not parse, so the head
        // configuration reads the base, as in 0.8.1, and a note says what was
        // read. A commit that repairs the file passes the gate for the documents.
        Some(OwnBase::Unreadable) | None => check::BaseRead::Head,
    };
    let base_note = matches!(own_base, Some(OwnBase::Unreadable)).then_some(
        "the configuration of the base does not parse, so the configuration of the head read the base",
    );
    // The configuration of the base, where the base is read with its own.
    let own_cfg: Option<&config::Config> = match &own_base {
        Some(OwnBase::Read(bc, _)) => Some(bc.as_ref()),
        _ => None,
    };
    // A change of `spec-dna.toml` that turns the reports on, or that changes
    // the files of the reports or of the tests that it reads: the base config
    // did not read the same files, so a finding of a report code is the change's
    // (ADR 0001, the amendment of 2026-11-30).
    let evidence_read_changed = own_cfg.is_some_and(|o| {
        reports_wanted(&cfg, true)
            && (!reports_wanted(o, true)
                || !same_globs(&o.evidence_reports, &cfg.evidence_reports)
                || o.evidence_scopes != cfg.evidence_scopes
                || !same_globs(&o.evidence_tests, &cfg.evidence_tests))
    });
    let made_by_config = |d: &diag::Diag| {
        check::raised_by_config(own_cfg, d)
            || (evidence_read_changed && diag::Code::REPORT_CODES.contains(&d.code))
    };
    // The checks that stand outside `gate_read` (the adapters, the harness, the
    // approvers, the evals and the skills) diagnose the base too. Their base
    // findings take the on or off state and the severity from the configuration
    // of the base where the base is read with its own (ADR 0001, the amendment of
    // 2026-11-30). With the head configuration, a severity does not move. With
    // its own configuration, a head error is new when the base holds the finding
    // only below an error.
    let base_cfg: &config::Config = own_cfg.unwrap_or(&cfg);
    let base_has = |base: &[diag::Diag], d: &diag::Diag| {
        base.iter().any(|b| {
            b.fingerprint() == d.fingerprint()
                && (own_cfg.is_none()
                    || d.severity != diag::Severity::Error
                    || b.severity == diag::Severity::Error)
        })
    };
    // The approval commits of the branch can approve the way of a requirement
    // (rule 5 of SD205). The walk of the commits runs only if a document ends.
    // The approvers are those of the base: a change cannot add one and use the
    // approval in one step.
    let ways = [&cfg, base_cfg]
        .iter()
        .all(|c| c.change_approval == config::Approval::Branch)
        .then(|| match (&change_base, life) {
            (Some(rev), Some(life)) if !tip_base => {
                lifecycle::BranchWays::new(base_cfg, &repo.git, rev, life, head)
            }
            _ => lifecycle::BranchWays::unavailable(base_cfg, &repo.git),
        });
    // A link of the working tree reads as its target, so a change that puts a
    // link in place of a document would look like no change. The index and a
    // commit hold the text of the link, and it parses as no document in force.
    // A link that the base has already is as it was.
    let on_disk = !repo.git.is_staged() && !repo.git.head_is_commit();
    let linked = |base_path: &str, head_path: &str| {
        on_disk
            && std::fs::symlink_metadata(repo.root.join(head_path))
                .is_ok_and(|m| m.file_type().is_symlink())
            && base_commit
                .as_ref()
                .is_some_and(|c| !repo.git.at_commit(c).head_is_symlink(base_path))
    };
    // The texts of the documents that change their type (ADR 0048).
    let base_texts = |paths: &[String]| renames::texts(repo, &base_snap, paths);
    let head_texts = |paths: &[String]| renames::texts(repo, &head_snap, paths);
    let files = check::HeadFiles {
        linked: &linked,
        trees: Some(check::Trees {
            base: &base_snap,
            head: &head_snap,
            base_texts: &base_texts,
            head_texts: &head_texts,
        }),
    };
    let mut outcome = check::gate_read(&cfg, base, life, head, &base_read, ways.as_ref(), &files);
    // SD914 and SD937 are errors only for a spec that the diff touches (design,
    // K3 and 0.8.0 D6). With no lifecycle base, no spec is touched.
    {
        let touched: Vec<&str> = diff
            .iter()
            .flat_map(|d| d.files.iter().map(|(p, _)| p.as_str()))
            .collect();
        lifecycle::lower_untouched(&mut outcome.head, &lifecycle::TOUCHED_CODES, &|p| {
            touched.contains(&p)
        });
    }
    // SD912 is new when the head has more started changes than the lifecycle
    // base has (K5).
    if let Some(life) = life {
        let (now, before) = (
            lifecycle::started_count(head),
            lifecycle::started_count(life),
        );
        for (d, new) in outcome.head.iter().zip(outcome.new.iter_mut()) {
            if d.code == diag::Code::StartedLimit {
                *new = now > before;
            }
        }
    }
    repo::trace("diagnose", &mut t);
    if let Some(base) = base {
        let drift = drift::check(
            repo,
            &cfg,
            (base, &base_snap),
            (head, &head_snap),
            untracked,
        )?;
        outcome.new.extend(std::iter::repeat_n(true, drift.len()));
        outcome.head.extend(drift);
        repo::trace("drift", &mut t);
    }
    // The checks of the diff against the lifecycle base: SD905 (a change with
    // no delta), SD910, SD913, SD915, SD916, SD917, SD918, SD920 (a decision
    // that is not `accepted`) and SD921. With `--base` and no merge base,
    // SD921 compares with the base of the gate.
    let mut report = lifecycle::BaseReport::default();
    if let (Some(life), Some(diff), Some(rev)) = (life, &diff, &change_base) {
        report =
            lifecycle::base_checks(&cfg, &repo.git, head, life, rev, diff).map_err(Fatal::Io)?;
    }
    // A change of spec-dna.toml does not hide the deletion of a folder that comes
    // with it. The policy `none` of the head gives no lifecycle base, so it is
    // found here.
    let rev = match &change_base {
        Some(r) => Some(r.clone()),
        // Only where the gate sees the change of spec-dna.toml, so a project of
        // the policy `none` pays no git program for another diff.
        None if cfg.change_policy == config::ChangePolicy::None && own_cfg.is_some() => {
            lifecycle::merge_base_of(&repo.git, a.base.as_deref(), cfg.change_base.as_deref())
                .map_err(Fatal::Config)?
        }
        None => None,
    };
    if let Some(rev) = &rev {
        let read;
        let diff = match &diff {
            Some(d) => d,
            None => {
                read = lifecycle::Diff::read(&repo.git, rev, untracked).map_err(Fatal::Io)?;
                &read
            }
        };
        // Else the 2 configurations are one.
        let has = |end: &str| diff.files.iter().any(|(p, _)| p.ends_with(end));
        if has(config::FILE_NAME) && has(".md") && lifecycle::may_end(diff, life, head) {
            // Where the gate base is this commit, `own_base` has read the base
            // with its own configuration already, or has found no second one:
            // the 2 are equal, or the pin moves.
            let read_here = base_commit.as_deref() == Some(rev.as_str());
            let loaded_base;
            let other = match &own_base {
                Some(OwnBase::Read(bc, corpus)) if read_here => {
                    Some((bc.as_ref(), corpus.as_ref()))
                }
                _ if read_here => None,
                _ => match config_texts(repo, rev)? {
                    Some((old, new)) if same_pin(&old, &new) => match config::Config::parse(&old) {
                        Ok(bc) => {
                            let snap = Snapshot::at(repo, rev)?;
                            let loaded = repo::load(repo, &bc, &[&snap], !a.no_cache, false)?;
                            loaded_base = (bc, loaded);
                            Some((&loaded_base.0, &loaded_base.1.corpora[0]))
                        }
                        Err(_) => None,
                    },
                    _ => None,
                },
            };
            if let Some((base_config, base_tree)) = other {
                lifecycle::stricter_finish(
                    base_config,
                    &repo.git,
                    head,
                    base_tree,
                    rev,
                    diff,
                    &mut report.diags,
                )
                .map_err(Fatal::Io)?;
            }
        }
    }
    // A change of spec-dna.toml alone can hide a started change from the next
    // pull request.
    if let Some(OwnBase::Read(bc, corpus)) = &own_base {
        lifecycle::hidden_by_config(&cfg, bc, head, corpus, &mut report.diags);
    }
    outcome
        .new
        .extend(std::iter::repeat_n(true, report.diags.len()));
    outcome.head.append(&mut report.diags);
    // SD944 reads the binds of the reports, so it runs only with `--reports`. A
    // record in the diff is new, so each finding is new. `apply_severity` reads
    // the severity of the root of the record.
    if reads.is_some()
        && !cfg.is_off(diag::Code::ProofDrifted)
        && let Some(diff) = &diff
    {
        let cases = reads.as_ref().map_or(&[][..], |r| &r.cases[..]);
        let found = accept::proof_drift_diags(repo, &cfg, head, life, diff, cases)?;
        let found = check::apply_severity(&cfg, found);
        outcome.new.extend(std::iter::repeat_n(true, found.len()));
        outcome.head.extend(found);
    }
    if let (Some(life), Some(rev)) = (life, &change_base) {
        // SD645 does not report a roll-up document whose text a change that this
        // diff finished edited: the new pins are the work of `finish` (D52).
        if outcome
            .head
            .iter()
            .any(|d| d.code == diag::Code::SummaryRepinned)
        {
            let edited = finish::finished_edits(repo, &cfg, head, life, rev, !a.no_cache)?;
            let keep: Vec<bool> = outcome
                .head
                .iter()
                .map(|d| !(d.code == diag::Code::SummaryRepinned && edited.contains(&d.doc)))
                .collect();
            let mut at = keep.iter();
            outcome.head.retain(|_| *at.next().unwrap_or(&true));
            let mut at = keep.iter();
            outcome.new.retain(|_| *at.next().unwrap_or(&true));
        }
    }
    // SD911 is a state code: it reports the tree, so it is never new. It needs
    // a real merge base, and it is silent with the tip fallback.
    if let Some(rev) = change_base.as_ref().filter(|_| !tip_base) {
        let stale = lifecycle::stale_changes(&cfg, &repo.git, head, rev).map_err(Fatal::Io)?;
        let diags = lifecycle::stale_diags(&cfg, head, &stale);
        outcome.new.extend(std::iter::repeat_n(true, diags.len()));
        outcome.head.extend(diags);
    }
    let truth_base = match (life, base) {
        (Some(l), _) => Some((l, life_snap)),
        (None, Some(b)) if a.base.is_some() => Some((b, &base_snap)),
        _ => None,
    };
    if let Some(tb) = truth_base
        && !report.born
    {
        let truth = check::truth_changed(&cfg, tb, (head, &head_snap), &report.exempt);
        outcome.new.extend(std::iter::repeat_n(true, truth.len()));
        outcome.head.extend(truth);
    }
    repo::trace("lifecycle", &mut t);
    let head_ad = check::apply_severity(
        &cfg,
        adapters::check_for(
            &adapter_texts(repo, &head_snap)?,
            &adapters::project_types(&cfg.layers, &cfg.types),
            cfg.profile,
            adapters::system_model(&cfg),
        ),
    );
    let base_ad: Vec<_> = if use_base {
        check::apply_severity(
            base_cfg,
            adapters::check_for(
                &adapter_texts(repo, &base_snap)?,
                &adapters::project_types(&base_cfg.layers, &base_cfg.types),
                base_cfg.profile,
                adapters::system_model(base_cfg),
            ),
        )
    } else {
        Vec::new()
    };
    for d in head_ad {
        let is_new = !base_has(&base_ad, &d);
        outcome.head.push(d);
        outcome.new.push(is_new);
    }
    // The key `agents-skills` also gives the check at the level `none`: the
    // copies are the only files there (rules 14 and 15).
    if let Some(h) = cfg
        .harness
        .as_ref()
        .filter(|h| h.level != harness::Level::None || h.agents_skills.is_some())
    {
        let head_files = harness_texts(repo, &head_snap, untracked)?;
        let mut head_hd = check::apply_severity(&cfg, harness::check(h, &head_files));
        head_hd.extend(copy_adapter_diags(&cfg, h, &head_files));
        // A copy reached through a symbolic link is no real file (rule 2): the
        // finding for the link replaces each other finding of the path.
        if head_snap.worktree {
            let links = check::apply_severity(&cfg, harness::link_diags(&repo.root, h));
            let covered: Vec<String> = harness::copy_links(&repo.root)
                .into_iter()
                .map(|(p, _)| p)
                .collect();
            head_hd.retain(|d| !covered.contains(&d.path));
            head_hd.extend(links);
        }
        // A base without any harness file has nothing to compare: the harness
        // is new in this change, so each finding of the head is new.
        let base_hd: Vec<_> = if use_base {
            let base_files = harness_texts(repo, &base_snap, false)?;
            // The base findings use the configuration of the base, so a
            // change of `[harness]` makes new drift. A base with no
            // `[harness]`, or with a configuration that does not parse, has
            // no findings. A base with the key reads its copies, also when it
            // has no other harness file.
            match base_harness(repo, &base_snap)? {
                Some(bh) if harness::is_installed(&base_files) || bh.agents_skills.is_some() => {
                    let installed = harness::is_installed(&base_files);
                    let mut found =
                        check::apply_severity(base_cfg, harness::check(&bh, &base_files));
                    found.extend(copy_adapter_diags(base_cfg, &bh, &base_files));
                    // With no installed file, only the copies have a base.
                    found.retain(|d| installed || harness::is_copy_path(&d.path));
                    found
                }
                _ => Vec::new(),
            }
        } else {
            Vec::new()
        };
        for d in head_hd {
            let is_new = !base_has(&base_hd, &d);
            outcome.head.push(d);
            outcome.new.push(is_new);
        }
    }
    // SD926: an agent or bot address in `[change] approvers`. The base
    // findings use the configuration of the base, so an item that the base
    // lists already is not new. A base with no configuration has no findings.
    let head_aa = check::apply_severity(&cfg, check::approver_agents(&cfg));
    if !head_aa.is_empty() {
        let base_aa: Vec<_> = match base_config(repo, &base_snap)? {
            Some(bc) if use_base => check::apply_severity(base_cfg, check::approver_agents(&bc)),
            _ => Vec::new(),
        };
        for d in head_aa {
            let is_new = !base_has(&base_aa, &d);
            outcome.head.push(d);
            outcome.new.push(is_new);
        }
    }
    // SD506: the eval files, only for a project with `[evals]`. The base
    // findings use the `[evals]` table of the base, so only a new finding
    // fails the gate. A base with no table has no findings.
    if let Some(ev) = cfg
        .evals
        .as_ref()
        .filter(|_| !cfg.is_off(diag::Code::EvalsInvalid))
    {
        let tree = eval_tree(repo, &head_snap, &ev.dir, untracked)?;
        let head_ev = check::apply_severity(&cfg, check::evals_invalid(ev, &tree));
        let base_ev: Vec<_> = match base_config(repo, &base_snap)?.and_then(|c| c.evals) {
            Some(bev) if use_base => {
                let tree = eval_tree(repo, &base_snap, &bev.dir, false)?;
                check::apply_severity(base_cfg, check::evals_invalid(&bev, &tree))
            }
            _ => Vec::new(),
        };
        for d in head_ev {
            let is_new = !base_has(&base_ev, &d);
            outcome.head.push(d);
            outcome.new.push(is_new);
        }
    }
    // SD507: a skill of `[harness] skills` that has no verdict `on`. It reads
    // the result files of the tree, so the base findings use the base files.
    if let Some(h) = cfg
        .harness
        .as_ref()
        .filter(|h| h.level != harness::Level::None)
        .filter(|_| !cfg.is_off(diag::Code::SkillUnproven))
    {
        let line = skills_line(repo);
        let head_su = skill_unproven_of(repo, &cfg, h, &head_snap, untracked, line)?;
        let base_su: Vec<_> = match base_harness(repo, &base_snap)? {
            Some(bh) if use_base => {
                skill_unproven_of(repo, base_cfg, &bh, &base_snap, false, line)?
            }
            _ => Vec::new(),
        };
        for d in head_su {
            let is_new = !base_has(&base_su, &d);
            outcome.head.push(d);
            outcome.new.push(is_new);
        }
    }
    // SD508: the entry `advisor` of `[harness.roles]` names a model (ADR 0062).
    // It reads the configuration only, so the base findings use the base one.
    if let Some(h) = cfg
        .harness
        .as_ref()
        .filter(|_| !cfg.is_off(diag::Code::AdvisorConfigured))
    {
        let line = advisor_line(repo);
        let head_ad = check::apply_severity(&cfg, check::advisor_configured(h, line));
        let base_ad: Vec<_> = match base_harness(repo, &base_snap)? {
            Some(bh) if use_base => {
                check::apply_severity(base_cfg, check::advisor_configured(&bh, line))
            }
            _ => Vec::new(),
        };
        for d in head_ad {
            let is_new = !base_has(&base_ad, &d);
            outcome.head.push(d);
            outcome.new.push(is_new);
        }
    }
    // A base before 0.6.0 and the head hold the configuration and the
    // documents of one upgrade, so SD503 does not apply (D156).
    if let Some(c) = &base_commit
        && !plan_base
        && let Some(d) = config_not_alone(
            repo,
            &cfg,
            sd503_base.as_deref().unwrap_or(c.as_str()),
            untracked,
        )?
    {
        outcome.head.push(d);
        outcome.new.push(true);
    }

    // SD613 to SD615 and SD622: the state of the report files on the disk. The base has
    // no report, so each finding is new.
    if let Some(r) = &reads {
        // SD622 comes after the others: it never stops `finish`, so it is no
        // part of `Reads::diags`.
        for d in r.diags(&cfg).into_iter().chain(r.reuse_diags(&cfg)) {
            outcome.head.push(d);
            outcome.new.push(true);
        }
    }
    // SD651 to SD655: the export of the system model on the disk. The base has no
    // export, so each finding is new.
    for d in system_check::diags(repo, &cfg)? {
        outcome.head.push(d);
        outcome.new.push(true);
    }
    // SD624 is no state code, and the base has no report, so the gate calls each
    // finding new. In the diff mode it is new only where the diff touches the
    // requirement, its test or its tag. The diff is the diff of the base of the
    // gate: it needs no change policy. With no base, each finding is new.
    // The base that the touch compares with is the base as the gate read it:
    // with its own configuration, a document that no root of the base held is not
    // in it, so its requirements are added.
    let touch_base: Option<&model::Corpus> = match &own_base {
        Some(OwnBase::Read(_, corpus)) => Some(corpus.as_ref()),
        _ => base,
    };
    // SD626 (0.10.4) is new in the same way, where the diff touches its test file.
    // Both codes read the paths of the diff, which a run reads once.
    let gated = |d: &diag::Diag| {
        matches!(
            d.code,
            diag::Code::RequirementFailed | diag::Code::TagFileWithoutReport
        )
    };
    if let Some(c) = &base_commit
        && outcome.head.iter().any(gated)
        && let Ok(paths) = repo.git.diff_paths(c, untracked)
    {
        let touched: Vec<&str> = paths.iter().map(|(t, _)| t.as_str()).collect();
        for (d, new) in outcome.head.iter().zip(outcome.new.iter_mut()) {
            if d.code == diag::Code::TagFileWithoutReport {
                *new = touched.contains(&d.path.as_str()) || made_by_config(d);
            }
        }
        if let Some(base) = touch_base
            && outcome
                .head
                .iter()
                .any(|d| d.code == diag::Code::RequirementFailed)
        {
            let tree: &[String] = reads.as_ref().map_or(&[], |r| r.paths.as_slice());
            let changed = check::changed_requirements(base, head);
            let (ev, _) = evidence::Evidence::build(head);
            for (d, new) in outcome.head.iter().zip(outcome.new.iter_mut()) {
                if d.code == diag::Code::RequirementFailed {
                    *new = check::failed_is_touched(head, &ev, d, &touched, tree, &changed)
                        || made_by_config(d);
                }
            }
        }
    }
    // A state code is never new, whichever check made it. The exception is an
    // error that a change of `spec-dna.toml` raised: the base has the code only
    // below an error (ADR 0001, the amendment of 2026-11-30).
    for (d, new) in outcome.head.iter().zip(outcome.new.iter_mut()) {
        if d.is_state() && !made_by_config(d) {
            *new = false;
        }
    }
    // SD923 and SD924 skip a plan that was added under a pin before 0.7.0
    // (design 0.7.1, B5). It runs before the counts.
    let early_notes =
        lifecycle::skip_early_plans(&repo.git, &mut outcome.head, &mut outcome.new, a.all)
            .map_err(Fatal::Io)?;
    // SD936, SD937, SD939 and SD940 skip a spec or a plan that a commit added
    // under a pin before 0.8.0 (design 0.8.0, D6 and D7).
    lifecycle::skip_early_sections(
        &repo.git,
        change_base.as_deref(),
        &mut outcome.head,
        &mut outcome.new,
    )
    .map_err(Fatal::Io)?;

    let count = |sev: Severity, only_new: bool| {
        outcome
            .head
            .iter()
            .zip(&outcome.new)
            .filter(|(d, n)| d.severity == sev && (!only_new || **n))
            .count()
    };
    let (errors, warnings) = (
        count(Severity::Error, false),
        count(Severity::Warning, false),
    );
    let (new_errors, new_warnings) = (count(Severity::Error, true), count(Severity::Warning, true));
    let failed = if a.all { errors > 0 } else { new_errors > 0 };
    // Not diagnostics: no code, no severity, no effect on the exit code.
    // The pointer of a link into a finished change needs the history. The
    // list is only for the info lines of `--all` and for `--json`.
    let locked = if a.all || a.json {
        // One `git log` for each folder of the `intent` layer that holds a
        // folder that a dead link names, and only for those folders.
        let ended = |folders: &[String]| {
            let mut out = std::collections::HashMap::new();
            if repo.head_commit().is_none() {
                return out;
            }
            let mut dirs: Vec<&str> = folders
                .iter()
                .filter_map(|f| f.rsplit_once('/').map(|(d, _)| d))
                .collect();
            dirs.sort();
            dirs.dedup();
            for dir in dirs {
                let here: Vec<String> = folders
                    .iter()
                    .filter(|f| f.rsplit_once('/').is_some_and(|(d, _)| d == dir))
                    .cloned()
                    .collect();
                for e in sdlc::ended_changes(&repo.git, dir, &here).unwrap_or_default() {
                    // The list is the newest first: keep the first of a folder.
                    out.entry(e.folder.clone()).or_insert(e);
                }
            }
            out
        };
        check::locked_links(&cfg, head, &ended)
    } else {
        Vec::new()
    };
    // The requirements of draft documents that a full tag names: the reports
    // do not check them (design 0.9.0, D129).
    let tags = evidence::Evidence::build(head).0;
    let draft_covered = if reads.is_some() || drafts_without_key {
        tags.draft_covered(head)
    } else {
        0
    };
    // The tags that SD105 skips for an `ADD` line of an accepted change, where
    // SD105 is on (design 0.9.0, D130).
    let add_notes = if cfg.is_off(diag::Code::CoversUnresolved) {
        Vec::new()
    } else {
        tags.skipped_notes()
    };
    let mut order: Vec<usize> = (0..outcome.head.len()).collect();
    order.sort_by(|&x, &y| outcome.head[x].cmp(&outcome.head[y]));
    if a.json {
        let diags = order
            .iter()
            .filter(|&&i| a.all || outcome.new[i])
            .map(|&i| outcome.head[i].json(outcome.new[i]));
        let summary = Obj::new()
            .num("documents", head.docs.len())
            .num("errors", errors)
            .num("warnings", warnings)
            .num("new_errors", new_errors)
            .num("new_warnings", new_warnings)
            .num(
                "requirements",
                head.docs.iter().map(|d| d.reqs.len()).sum::<usize>(),
            )
            .num("parsed", loaded.parsed)
            .num("cached", loaded.cached)
            .end();
        let docs = head.docs.iter().map(|d| {
            Obj::new()
                .str("id", &d.id)
                .str("path", &d.path)
                .str("type", d.ty.name())
                .opt_str("status", d.status.as_deref())
                .num("chars", d.parsed.body_chars)
                .num("requirements", d.reqs.len())
                .end()
        });
        let locked_json = locked.iter().map(|l| {
            Obj::new()
                .str("path", &l.path)
                .num("line", l.line)
                .str("target", &l.target)
                .str("pointer", &l.pointer)
                .opt_str("commit", l.commit.as_deref())
                .end()
        });
        let approvals_json = report.approvals.iter().map(|x| {
            Obj::new()
                .str("commit", &x.commit)
                .str("path", &x.path)
                .str("author", &x.author)
                .end()
        });
        // The bind of each full tag, only where the reports were read (design
        // 0.8.1, D82, "Formats").
        let binds_json = reads.as_ref().map(|_| bind_objects(head));
        let mut obj = Obj::new()
            .str("version", VERSION)
            .str("mode", if a.all { "all" } else { "base" })
            .opt_str("base", base_commit.as_deref());
        // The lifecycle base: a SHA, or null if git cannot name it. The field
        // is absent when the policy is `none`.
        if cfg.change_policy != config::ChangePolicy::None {
            obj = obj.opt_str("change_base", change_base.as_deref());
        }
        obj = obj
            .bool("ok", !failed)
            .raw("summary", &summary)
            .raw("diagnostics", &json::array(diags))
            .raw("locked_links", &json::array(locked_json))
            .raw("approvals", &json::array(approvals_json));
        if let Some(binds) = binds_json {
            obj = obj.raw("binds", &json::array(binds));
        }
        if draft_covered > 0 {
            obj = obj.num("draft_covered", draft_covered);
        }
        if !add_notes.is_empty() {
            let notes = add_notes.iter().map(|(slug, count, text)| {
                Obj::new()
                    .str("code", "SD105")
                    .str("slug", slug)
                    .num("count", *count)
                    .str("text", text)
                    .end()
            });
            obj = obj.raw("notes", &json::array(notes));
        }
        println!("{}", obj.raw("documents", &json::array(docs)).end());
    } else {
        let shown: Vec<&diag::Diag> = order
            .iter()
            .filter(|&&i| a.all || outcome.new[i])
            .map(|&i| &outcome.head[i])
            .collect();
        for line in human_lines(&shown, a.lint) {
            println!("{line}");
        }
        if a.all {
            for l in &locked {
                println!("{}", l.line_text());
            }
        }
        let n = |count: usize, what: &str| {
            format!("{count} {what}{}", if count == 1 { "" } else { "s" })
        };
        let total = format!("{} and {}", n(errors, "error"), n(warnings, "warning"));
        let counts = match (&base_commit, a.all) {
            (_, true) => total,
            (Some(c), false) => format!(
                "{} and {} against {} ({total} in total)",
                n(new_errors, "new error"),
                n(new_warnings, "new warning"),
                &c[..c.len().min(12)]
            ),
            (None, false) => format!("{total} (no base commit, so all are new)"),
        };
        println!("spec-dna check: {} documents; {counts}", head.docs.len());
        if cfg.change_policy != config::ChangePolicy::None
            && change_base.is_none()
            && life_note.is_none()
        {
            eprintln!(
                "note: {}",
                lifecycle::no_base_note(&cfg, &repo.git, a.base.as_deref())
            );
        }
    }
    if let Some(n) = &life_note {
        eprintln!("note: {n}");
    }
    if let Some(n) = &raised_note {
        eprintln!("note: {n}");
    }
    if let Some(n) = base_note {
        eprintln!("note: {n}");
    }
    for n in &early_notes {
        eprintln!("note: {n}");
    }
    if draft_covered > 0 {
        eprintln!(
            "note: {draft_covered} covered requirement(s) are in draft documents; the reports do not check them"
        );
    }
    for (_, _, text) in &add_notes {
        eprintln!("note: {text}");
    }
    // The local tip of the base can make an archive record stale in the test
    // merge (change `finish-merged-work`, rule 8). The note changes no result.
    if let Some(rev) = change_base.as_deref() {
        for text in lifecycle::tip_notes(&cfg, &repo.git, a.base.as_deref(), rev, &report.records)
            .map_err(Fatal::Io)?
        {
            eprintln!("note: {text}");
        }
    }
    if let Some(base) = change_base.as_deref().or(base_commit.as_deref())
        && let Some(text) = acceptance::no_folder_note(
            outcome
                .head
                .iter()
                .enumerate()
                .filter(|(i, _)| a.all || outcome.new[*i])
                .map(|(_, d)| d),
            base,
        )
    {
        eprintln!("note: {text}");
    }
    Ok(if failed { 1 } else { 0 })
}

/// `spec-dna evidence stamp` (design 0.8.0, D1) and `spec-dna evidence run`
/// (design 0.8.2, D102).
fn evidence_cmd(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    match a.positional.first().map(String::as_str) {
        Some("stamp") => evidence_stamp(repo, a),
        Some("run") => evidence_run(repo, a),
        _ => Err(Fatal::Usage(
            "`evidence` needs a subcommand: `evidence stamp` or `evidence run`".into(),
        )),
    }
}

fn system_cmd(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    if a.positional.first().map(String::as_str) != Some("build") {
        return Err(Fatal::Usage(
            "`system` needs a subcommand: `system build`".into(),
        ));
    }
    expect_args(a, 1, 1)?;
    if a.base.is_some() && !a.check {
        return Err(Fatal::Usage(
            "--base is an option of `system build --check`".into(),
        ));
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    if a.check {
        return system_check_cmd(repo, a, &cfg);
    }
    let b = system::build(repo, &cfg)?;
    if a.json {
        println!(
            "{}",
            Obj::new()
                .str("export", &b.export)
                .str("stamp", &b.stamp)
                .str("likec4", &b.likec4)
                .str("sources", &b.sources)
                .str("export_hash", &b.export_hash)
                .num("elements", b.elements)
                .end()
        );
    } else {
        println!(
            "wrote {} ({} elements) and {}: likec4 {}, sources {}, export {}",
            b.export, b.elements, b.stamp, b.likec4, b.sources, b.export_hash
        );
    }
    Ok(0)
}

/// `system build --check` (ADR 0064): 0 if the export on the disk is the export
/// of LikeC4, else 1 with the first difference on the standard error.
fn system_check_cmd(repo: &Repo, a: &Args, cfg: &config::Config) -> Result<u8, Fatal> {
    if let Some(f) = a
        .flags
        .iter()
        .find(|f| !matches!(f.as_str(), "--check" | "--json" | "--no-cache" | "--base"))
    {
        return Err(Fatal::Usage(format!(
            "`system build --check` takes no option `{f}`; it takes `--json` and `--base <rev>`"
        )));
    }
    let c = system::check(repo, cfg, a.base.as_deref())?;
    let count = |n: Option<usize>| n.map_or("null".to_string(), |n| n.to_string());
    if a.json {
        let o = Obj::new()
            .bool("ok", c.difference.is_none())
            .str("export", &c.export)
            .str("likec4", &c.likec4)
            .raw("elements", &count(c.elements))
            .raw("relations", &count(c.relations))
            .opt_str("difference", c.difference.as_deref());
        let o = match &c.base {
            Some(rev) => o.bool("skipped", c.skipped).str("base", rev),
            None => o,
        };
        println!("{}", o.end());
    }
    if let Some(d) = c.difference {
        return Err(Fatal::Refused(format!("system build --check: {d}")));
    }
    if a.json {
        return Ok(0);
    }
    match &c.base {
        Some(rev) if c.skipped => println!(
            "{}: skipped LikeC4 {}: the files of the model, the export, the stamp, the table [system] and the script of `[system] command` (if it names one) are equal to those of `{rev}`; this is safe only if `{rev}` passed `system build --check`",
            c.export, c.likec4
        ),
        _ => println!(
            "{} is true: LikeC4 {} gives the same {} elements and {} relations",
            c.export,
            c.likec4,
            count(c.elements),
            count(c.relations)
        ),
    }
    Ok(0)
}

/// The JSON of one stamped report. `reused` is the field of `evidence stamp`.
fn stamped_json(r: &report::StampedReport, with_reused: bool) -> String {
    let scope = r.scope.as_ref().map_or_else(
        || "null".to_string(),
        |s| {
            let tables = s.tables.iter().map(ToString::to_string);
            Obj::new()
                .raw("tables", &json::array(tables))
                .num("paths", s.paths)
                .end()
        },
    );
    let o = Obj::new()
        .str("path", &r.path)
        .str("format", r.format.name())
        .num("pass", r.counts.pass)
        .num("fail", r.counts.fail)
        .num("skip", r.counts.skip)
        .raw("scope", &scope);
    if with_reused {
        o.opt_str("reused", r.reused.as_deref()).end()
    } else {
        o.end()
    }
}

/// The line of each stamped report that says which scope it got (ADR 0060), and
/// the warnings of the scopes on stderr.
fn print_scopes(reports: &[report::StampedReport], lines: bool) {
    for r in reports {
        match (&r.scope, lines) {
            (_, false) => {}
            (None, true) => println!("report {}: whole tree", r.path),
            (Some(s), true) => println!(
                "report {}: scope {} matched by {}",
                r.path,
                report::paths_text(s.paths),
                report::tables_text(&s.tables)
            ),
        }
        for w in &r.warnings {
            eprintln!("spec-dna: warning: {w}");
        }
    }
}

/// The counts of passed, failed and skipped cases of the reports.
fn stamped_counts(reports: &[report::StampedReport]) -> (usize, usize, usize) {
    reports.iter().fold((0, 0, 0), |(p, f, s), r| {
        (p + r.counts.pass, f + r.counts.fail, s + r.counts.skip)
    })
}

fn evidence_stamp(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    let done = report::stamp(repo, &cfg)?;
    let (pass, fail, skip) = stamped_counts(&done.reports);
    for r in done.reports.iter().filter(|r| r.reused.is_some()) {
        eprintln!(
            "spec-dna: warning: the stamp of `{}` says that the report is older than the code tree (reused {}); run the tests and the stamp in one step: `spec-dna evidence run -- <test command>`",
            r.path,
            r.reused.as_deref().unwrap_or_default()
        );
    }
    if a.json {
        let reports = done.reports.iter().map(|r| stamped_json(r, true));
        println!(
            "{}",
            Obj::new()
                .num("stamped", done.reports.len())
                .str("tree", &done.tree)
                .num("pass", pass)
                .num("fail", fail)
                .num("skip", skip)
                .raw("reports", &json::array(reports))
                .end()
        );
    } else {
        println!(
            "stamped {} report(s) at tree {}: {pass} pass, {fail} fail, {skip} skip",
            done.reports.len(),
            done.tree
        );
    }
    print_scopes(&done.reports, !a.json);
    Ok(0)
}

fn evidence_run(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    let program = match &a.program {
        Some(p) if !p.is_empty() => p,
        _ => {
            return Err(Fatal::Usage(
                "`evidence run` needs `--` and a program: `spec-dna evidence run -- <program> [<arg>...]`"
                    .into(),
            ));
        }
    };
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    if cfg.evidence_reports.is_empty() {
        return evidence_run_unstamped(a, program);
    }
    let done = report::run(repo, &cfg, program)?;
    let (pass, fail, skip) = stamped_counts(&done.reports);
    if a.json {
        print_scopes(&done.reports, false);
        let reports = done.reports.iter().map(|r| stamped_json(r, false));
        // The program shares the standard output, and it may end no line. An
        // empty line is no harm: the JSON is the last line.
        println!();
        println!(
            "{}",
            Obj::new()
                .num("stamped", done.reports.len())
                .str("tree", &done.tree)
                .num("exit", done.exit)
                .num("pass", pass)
                .num("fail", fail)
                .num("skip", skip)
                .raw("reports", &json::array(reports))
                .strs("kept", &done.kept)
                .end()
        );
    } else {
        println!(
            "ran `{}` (exit {}) at tree {}; stamped {} report(s): {pass} pass, {fail} fail, {skip} skip",
            program[0],
            done.exit,
            done.tree,
            done.reports.len()
        );
        print_scopes(&done.reports, true);
        for k in &done.kept {
            println!("kept {k}: the run did not write it");
        }
    }
    if done.exit != 0 {
        eprintln!(
            "spec-dna: the program ended with exit code {}; each report of the run got its stamp",
            done.exit
        );
        return Ok(1);
    }
    Ok(0)
}

/// `evidence run` with an absent or empty `[evidence] reports` (rule 1 of the
/// change `wrapper-and-notes`). Without `--json`, stdout holds only the output of
/// the program. A signal gives no exit code, so it gives no object.
fn evidence_run_unstamped(a: &Args, program: &[String]) -> Result<u8, Fatal> {
    let exit = report::run_unstamped(program)?;
    eprintln!(
        "spec-dna: warning: `evidence run` stamped nothing: `[evidence] reports` in spec-dna.toml is absent or empty; set it to the globs of the report files (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)"
    );
    if let (true, Some(exit)) = (a.json, exit) {
        // As with the key: the JSON is the last line.
        println!();
        println!(
            "{}",
            Obj::new()
                .num("stamped", 0)
                .opt_str("tree", None)
                .num("exit", exit)
                .num("pass", 0)
                .num("fail", 0)
                .num("skip", 0)
                .raw("reports", "[]")
                .raw("kept", "[]")
                .end()
        );
    }
    Ok(exit.and_then(|c| u8::try_from(c).ok()).unwrap_or(1))
}

/// The pin of `spec-dna.toml` in a commit. `None` if the commit has no
/// `spec-dna.toml` (the adoption), or the file has no pin that `scan_pin` reads.
fn base_pin(repo: &Repo, commit: &str) -> Result<Option<String>, Fatal> {
    let got = repo
        .git
        .read_at(&[(commit.to_string(), config::FILE_NAME.to_string())])
        .map_err(Fatal::Io)?;
    Ok(got
        .into_iter()
        .next()
        .flatten()
        .and_then(|b| config::scan_pin(&String::from_utf8_lossy(&b))))
}

/// The text of `spec-dna.toml` in `base` and in the head: the working tree, or
/// the git index for `--staged`. `None` if the file is absent in one of them.
fn config_texts(repo: &Repo, base: &str) -> Result<Option<(String, String)>, Fatal> {
    let old = repo
        .git
        .read_at(&[(base.to_string(), config::FILE_NAME.to_string())])
        .map_err(Fatal::Io)?
        .into_iter()
        .next()
        .flatten();
    let new = repo.git.head_file(config::FILE_NAME).map_err(Fatal::Io)?;
    Ok(match (old, new) {
        (Some(old), Some(new)) => Some((
            String::from_utf8_lossy(&old).into_owned(),
            String::from_utf8_lossy(&new).into_owned(),
        )),
        _ => None,
    })
}

/// True if `spec-dna.toml` differs from its text in `base` in the pin line
/// and in no other line. The head text is the working tree, or the git index
/// for `--staged`.
fn pin_line_only_change(repo: &Repo, base: &str) -> Result<bool, Fatal> {
    Ok(
        config_texts(repo, base)?
            .is_some_and(|(old, new)| config::pin_line_only_change(&old, &new)),
    )
}

/// True if `spec-dna.toml` is the edit of `spec-dna upgrade` for a release
/// that needs no other edit: it differs from its text in `base` only in the
/// pin line and in `[spec-dna-sha256]`, and the base pins an earlier version.
fn pin_upgrade_only_change(repo: &Repo, base: &str) -> Result<bool, Fatal> {
    Ok(config_texts(repo, base)?
        .is_some_and(|(old, new)| config::pin_upgrade_only_change(&old, &new)))
}

/// SD503: a change that edits `spec-dna.toml` together with documents or
/// code. A configuration change must be a change of its own. The files that
/// `init` writes with it (`init::is_tool_file`) do not count,
/// and a new `spec-dna.toml` (the adoption) is not checked. In a tree binary,
/// a change of the pin line alone is not a change of `spec-dna.toml`. In each
/// binary, a pin that moves to a later version, with `[spec-dna-sha256]`, is
/// not one either.
fn config_not_alone(
    repo: &Repo,
    cfg: &config::Config,
    base: &str,
    untracked: bool,
) -> Result<Option<diag::Diag>, Fatal> {
    let changed = repo.git.changed_since(base, untracked).map_err(Fatal::Io)?;
    let Some((_, added)) = changed.iter().find(|(p, _)| p == config::FILE_NAME) else {
        return Ok(None);
    };
    if *added {
        return Ok(None);
    }
    // In a tree binary, a change of the pin line alone is not a change of
    // `spec-dna.toml` (ADR 0013, D19).
    if repo.is_tree_binary() && pin_line_only_change(repo, base)? {
        return Ok(None);
    }
    // In each binary, the edit of `upgrade` for a release (a pin that moves to
    // a later version, with `[spec-dna-sha256]`) is not a change either
    // (ADR 0019).
    if pin_upgrade_only_change(repo, base)? {
        return Ok(None);
    }
    // The copies in `.agents/skills/` are files of the tool when the head or the
    // base sets `agents-skills = true`: the commit that sets `false` and
    // removes them is no work of its own (rule 19).
    let base_copies = config_texts(repo, base)?
        .and_then(|(old, _)| config::Config::parse(&old).ok())
        .and_then(|c| c.harness)
        .is_some_and(|h| h.copies_on());
    let others: Vec<&str> = changed
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| {
            *p != config::FILE_NAME
                && !init::is_tool_file(cfg, p)
                && !(base_copies && harness::is_copy_path(p))
        })
        .collect();
    let Some(first) = others.first() else {
        return Ok(None);
    };
    let d = diag::Diag {
        path: config::FILE_NAME.to_string(),
        line: 1,
        code: diag::Code::ConfigNotAlone,
        doc: String::new(),
        target: String::new(),
        message: format!(
            "the change edits spec-dna.toml and {} other {} (first: `{first}`); a configuration change must be a change of its own",
            others.len(),
            if others.len() == 1 { "file" } else { "files" }
        ),
        severity: diag::Code::ConfigNotAlone.severity(),
    };
    Ok(check::apply_severity(cfg, vec![d]).pop())
}

/// The lines of the human output of `check`: the errors, the drift
/// warnings (SD606, SD607), the other warnings, and then the prose lint
/// warnings. Without `lint`, the prose lint warnings are one line for each
/// code, with the count and the documents.
/// A warning code (not drift, not prose lint) with more diagnostics than this
/// prints as one count. A mature corpus can have hundreds of warnings of one
/// code, for example SD608 before the project links tests.
const MANY_WARNINGS: usize = 10;

fn human_lines(diags: &[&diag::Diag], lint: bool) -> Vec<String> {
    use diag::{Code, Severity};
    let rank = |d: &diag::Diag| match (d.severity, d.code) {
        (Severity::Error, _) => 0,
        (_, Code::CitedPathRemoved | Code::CitedSymbolRemoved) => 1,
        (_, c) if c.is_prose_lint() => 3,
        _ => 2,
    };
    let mut per_code: Vec<(Code, usize)> = Vec::new();
    for d in diags.iter().filter(|d| rank(d) == 2) {
        match per_code.iter_mut().find(|c| c.0 == d.code) {
            Some(c) => c.1 += 1,
            None => per_code.push((d.code, 1)),
        }
    }
    let many: Vec<Code> = per_code
        .into_iter()
        .filter(|c| c.1 > MANY_WARNINGS)
        .map(|c| c.0)
        .collect();
    let mut sorted: Vec<&diag::Diag> = diags.to_vec();
    sorted.sort_by_key(|d| rank(d));
    let mut out = Vec::new();
    let mut counts: Vec<(Code, usize, Vec<&str>)> = Vec::new();
    for d in sorted {
        let counted = match rank(d) {
            3 => !lint,
            2 => many.contains(&d.code),
            _ => false,
        };
        if !counted {
            out.push(d.text());
            continue;
        }
        match counts.iter_mut().find(|c| c.0 == d.code) {
            Some(c) => {
                c.1 += 1;
                if !c.2.contains(&d.path.as_str()) {
                    c.2.push(&d.path);
                }
            }
            None => counts.push((d.code, 1, vec![&d.path])),
        }
    }
    counts.sort_by_key(|c| c.0);
    for (code, n, paths) in counts {
        let place = match paths.as_slice() {
            [one] => one.to_string(),
            many => format!("{} documents", many.len()),
        };
        out.push(format!(
            "warning {} {}: {n} in {place} (`check {}` lists them)",
            code.code(),
            code.name(),
            if code.is_prose_lint() {
                "--lint"
            } else {
                "--json"
            }
        ));
    }
    // The fix of each listed code, once, so that an agent needs no lookup.
    let mut fixes: Vec<(Code, &'static str)> = Vec::new();
    for d in diags {
        let fix = (d.code, d.fix());
        if (lint || !d.code.is_prose_lint()) && !fixes.contains(&fix) {
            fixes.push(fix);
        }
    }
    fixes.sort();
    for (code, fix) in fixes {
        out.push(format!("{} fix: {fix}", code.code()));
    }
    out
}

fn load_head(repo: &Repo, a: &Args) -> Result<(config::Config, model::Corpus), Fatal> {
    let cfg = repo.load_config()?;
    warn_pin(repo, &cfg);
    let snap = Snapshot::worktree(repo, &repo::root_paths(&cfg), true)?;
    let mut loaded = repo::load(repo, &cfg, &[&snap], !a.no_cache, false)?;
    Ok((cfg, loaded.corpora.remove(0)))
}

/// The corpus of the HEAD commit, or `None` if there is no commit.
fn load_base(repo: &Repo, cfg: &config::Config, a: &Args) -> Result<Option<model::Corpus>, Fatal> {
    let Some(commit) = repo.head_commit() else {
        return Ok(None);
    };
    let snap = Snapshot::at(repo, &commit)?;
    let mut loaded = repo::load(repo, cfg, &[&snap], !a.no_cache, false)?;
    Ok(Some(loaded.corpora.remove(0)))
}

/// The layer data of each document for `context`, with the group of `--group`.
fn context_places(
    c: &model::Corpus,
    cfg: &config::Config,
    a: &Args,
) -> Result<context::Places, Fatal> {
    let places = context::Places::new(c, cfg);
    Ok(match a.group.as_deref() {
        Some(g) => places.with_group(c, cfg, g, group_areas(cfg, g)?),
        None => places,
    })
}

fn context(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    let no_target = a.positional.is_empty() && a.paths.is_empty();
    if no_target && a.query.is_none() {
        return Err(Fatal::Usage(
            "`context` needs a target id, path, or --path; `--query \"<words>\"` searches with no target"
                .into(),
        ));
    }
    let (cfg, mut c) = load_head(repo, a)?;
    let query = a.query.as_deref().map(|q| {
        let (terms, ignored) = rank::limited_terms(q);
        context::Query {
            root: &repo.root,
            terms,
            ignored,
            exact: context::exact_matches(&c, q),
        }
    });
    let budget = a.budget.unwrap_or(cfg.context_budget);
    // With no target and no `--path`, `--query` is a search (ADR 0046).
    if let Some(query) = query.as_ref().filter(|_| no_target) {
        let places = context_places(&c, &cfg, a)?;
        print!(
            "{}",
            context::search(&c, &places, query, budget, a.include_inactive, a.json)
        );
        return Ok(0);
    }
    let mut targets = Vec::new();
    let mut paths = a.paths.clone();
    for t in &a.positional {
        match context::resolve_target(&c, t) {
            Some(r) => targets.push(r),
            // A tracked file, or a file of the working tree that git does not
            // track yet. An agent asks for context before it adds a file.
            None if c.files.contains(t.trim_start_matches("./"))
                || (!t.starts_with('/')
                    && !t.split('/').any(|s| s == "..")
                    && repo.root.join(t).is_file()) =>
            {
                paths.push(t.trim_start_matches("./").to_string())
            }
            // A file that does not exist yet: a code path, as with `--path`.
            None => match context::new_code_path(&c, t) {
                Some(path) => paths.push(path),
                None => {
                    return Err(Fatal::NotFound(format!(
                        "`{t}` names no document, section or tracked file"
                    )));
                }
            },
        }
    }
    let paths: Vec<String> = paths
        .iter()
        .map(|p| p.trim_start_matches("./").to_string())
        .collect();
    let places = context_places(&c, &cfg, a)?;
    // The summary tier of a request with a code path, no document target and no
    // `--query` reads the `covers:` tags of the test files (rule 2 of ADR 0035,
    // amendment of 2026-11-29). Another request, and a tree with no roll-up
    // document, read none.
    if targets.is_empty() && !paths.is_empty() && query.is_none() && places.has_rollup() {
        c.covers = evidence::load(repo, &cfg, None, true)?;
        context::add_untracked_manifests(&mut c, &repo.root, &paths);
    }
    let cited = if paths.is_empty() {
        Vec::new()
    } else {
        cite::citing(
            &c,
            &cite::Citations::build(&c),
            &repo.root,
            &paths,
            places.ranks(),
        )
    };
    let mut asm = context::assemble(
        &c,
        &targets,
        &paths,
        &cited,
        budget,
        query.as_ref(),
        a.include_inactive,
        &cfg.conventions,
        &places,
        &context::reader(&c, &repo.root),
    );
    asm.system = system_context::entries(repo, &cfg, &paths);
    print!("{}", context::render(&c, &repo.root, &asm, a.json));
    Ok(0)
}

fn show(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    if let Some(name) = &a.conventions {
        if a.reports {
            return Err(Fatal::Usage(
                "--reports gives the result of a test under a tag, so it does not combine with --conventions"
                    .into(),
            ));
        }
        return show_conventions(repo, a, name);
    }
    expect_args(a, 1, 1)?;
    let (cfg, mut c) = load_head(repo, a)?;
    c.covers = evidence::load(repo, &cfg, None, true)?;
    // With `--reports` and a key that is not empty, `show` reads the reports as
    // `check --reports` does (design 0.8.1, D82): each full tag gets its result.
    if a.reports && !cfg.evidence_reports.is_empty() {
        let reads = report::read(repo, &cfg)?;
        evidence::bind_covers(&repo.root, &mut c.covers, &reads);
    }
    let t = &a.positional[0];
    if let Some((d, frag)) = context::resolve_target(&c, t) {
        print!(
            "{}",
            context::show(&c, &repo.root, d, frag.as_deref(), a.json)
        );
        return Ok(0);
    }
    // A convention file outside the documents: `context` lists its sections
    // by path.
    let (f, frag) = context::resolve_file(&c, t).ok_or_else(|| {
        Fatal::NotFound(format!("`{t}` names no document, section or requirement"))
    })?;
    print!(
        "{}",
        context::show_file(&c, &repo.root, &f, frag.as_deref(), a.json)
    );
    Ok(0)
}

/// Prints the outline of each path. It reads no `spec-dna.toml`. A bad path
/// stops the command before the first line of output.
fn outline_cmd(cwd: &std::path::Path, a: &Args) -> Result<u8, Fatal> {
    if a.positional.is_empty() {
        return Err(Fatal::Usage("`outline` needs a path".into()));
    }
    let repo = Repo::discover(cwd)?;
    let mut files = Vec::new();
    for t in &a.positional {
        let path = outline_path(&repo.root, t)
            .ok_or_else(|| Fatal::NotFound(format!("`{t}` names no file of the repository")))?;
        files.push(
            outline::file(&repo.root.join(&path), &path)
                .map_err(|e| Fatal::Io(format!("{path}: {e}")))?,
        );
    }
    let render = if a.json {
        outline::render_json
    } else {
        outline::render_text
    };
    print!("{}", render(&files));
    Ok(0)
}

/// The path of a file of the working tree, from the root, by the path rule of
/// `context`: no `..`. An absolute path below the root counts as its relative
/// path. `None` if the path names no such file, also for a link whose target is
/// outside the repository.
fn outline_path(root: &std::path::Path, arg: &str) -> Option<String> {
    use std::path::{Component, Path};
    let given = Path::new(arg);
    if given.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let relative = if !given.is_absolute() {
        given.to_path_buf()
    } else if let Ok(rest) = given.strip_prefix(root) {
        rest.to_path_buf()
    } else {
        // The root has no link in it. The given path can have one.
        let folder = given.parent()?.canonicalize().ok()?;
        folder
            .join(given.file_name()?)
            .strip_prefix(root)
            .ok()?
            .to_path_buf()
    };
    let parts: Vec<&str> = relative
        .components()
        .filter(|c| *c != Component::CurDir)
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    let path = parts.join("/");
    // A link of the path can leave the repository, so the check follows it.
    let target = root.join(&path).canonicalize().ok()?;
    (target.is_file() && target.starts_with(root.canonicalize().ok()?)).then_some(path)
}

/// Prints the sections that state the project conventions for documents of a
/// type (`conventions` in spec-dna.toml).
fn show_conventions(repo: &Repo, a: &Args, name: &str) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    let ty = model::DocType::from_name(name).ok_or_else(|| {
        Fatal::Usage(format!(
            "--conventions: unknown type `{name}`; {}",
            model::DocType::unknown_hint(name)
        ))
    })?;
    let (cfg, mut c) = load_head(repo, a)?;
    c.covers = evidence::load(repo, &cfg, None, true)?;
    let ptrs = &cfg.conventions[ty as usize];
    let mut parts = Vec::new();
    let mut missing = Vec::new();
    for p in ptrs {
        match context::resolve_pointer(&c, p) {
            Some(context::Pointer::Doc(d, frag)) => {
                parts.push(context::show(&c, &repo.root, d, frag.as_deref(), a.json))
            }
            Some(context::Pointer::File(f, frag)) => parts.push(context::show_file(
                &c,
                &repo.root,
                &f,
                frag.as_deref(),
                a.json,
            )),
            None => missing.push(p.clone()),
        }
    }
    if a.json {
        println!(
            "{}",
            Obj::new()
                .str("type", ty.name())
                .strs("pointers", ptrs)
                .strs("unresolved", &missing)
                .raw(
                    "sections",
                    &json::array(parts.iter().map(|p| p.trim_end().to_string()))
                )
                .end()
        );
        return Ok(0);
    }
    if ptrs.is_empty() {
        println!(
            "No conventions for `{}`: spec-dna.toml has no `conventions.{}`.",
            ty.name(),
            ty.name()
        );
        section_names(&cfg, ty);
        return Ok(0);
    }
    println!("<!-- conventions of {}: {} -->", ty.name(), ptrs.join(", "));
    section_names(&cfg, ty);
    for p in &missing {
        println!("<!-- `{p}` names no document, file or section (SD106) -->");
    }
    for p in parts {
        print!("{p}");
    }
    Ok(0)
}

/// Prints the amendment and live section names of a type, over all roots,
/// if the type has any.
fn section_names(cfg: &config::Config, ty: model::DocType) {
    let names = |f: fn(&config::Root) -> &[Vec<String>; model::DocType::COUNT]| {
        let mut v: Vec<String> = Vec::new();
        for r in &cfg.roots {
            for n in &f(r)[ty as usize] {
                if !v.contains(n) {
                    v.push(n.clone());
                }
            }
        }
        v
    };
    let amend = names(|r| &r.amendment_sections);
    let live = names(|r| &r.live_sections);
    if !amend.is_empty() || !live.is_empty() {
        println!(
            "<!-- {}: amendment sections: {}; live sections: {} -->",
            ty.name(),
            if amend.is_empty() {
                "none".into()
            } else {
                amend.join(", ")
            },
            if live.is_empty() {
                "none".into()
            } else {
                live.join(", ")
            }
        );
    }
}

/// Writes a new document from the template of its type. The root is
/// `--root`, or the first root of that single type, or the first mixed root.
/// The place follows the layer of the type (docs/types.md): a top file such as
/// `terms.md` takes no id, `intent` writes `<dir>/<slug>/intent.md`, `spec`
/// and `plan` need that folder, and another type writes `<dir>/<id>.md`. In a
/// root of one type, the file is `<id>.md`. The file has no `type:` line where
/// its place gives the type.
fn new_doc(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    use model::DocType;
    expect_args(a, 1, 2)?;
    let cfg = repo.load_config()?;
    warn_pin(repo, &cfg);
    let name = &a.positional[0];
    let ty = DocType::from_name(name).ok_or_else(|| match DocType::from_old_name(name) {
        Some(t) => Fatal::Usage(format!("unknown type `{name}`; use `new {}`", t.name())),
        None => Fatal::Usage(format!(
            "unknown type `{name}`; {}",
            DocType::unknown_hint(name)
        )),
    })?;
    if !cfg.allows(ty) {
        return Err(Fatal::Usage(format!(
            "type `{name}` is not a type of this project (`types` in spec-dna.toml)"
        )));
    }
    let (template_name, template_text) =
        templates::resolve(&repo.root, &cfg.templates_dir, ty, a.template.as_deref())
            .map_err(Fatal::Usage)?;
    // The message names the type for a default template.
    let template_name = if a.template.is_some() {
        template_name
    } else {
        ty.name().to_string()
    };
    let id = match a.positional.get(1) {
        None => None,
        Some(id) => {
            let id = id.trim_matches('/');
            let id = id.strip_suffix(".md").unwrap_or(id);
            if id.is_empty() || id.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
                return Err(Fatal::Usage(format!(
                    "`{id}` is not a document id (`<slug>`, or `<area>/<slug>`)"
                )));
            }
            Some(id)
        }
    };
    let root_i = match &a.root {
        Some(r) => {
            let r = r.trim_matches('/');
            let r = if r == "." { "" } else { r };
            cfg.roots
                .iter()
                .position(|x| x.path == r)
                .ok_or_else(|| Fatal::Usage(format!("`{r}` is not a root of spec-dna.toml")))?
        }
        None => cfg
            .roots
            .iter()
            .position(|r| r.single_type == Some(ty))
            .or_else(|| cfg.roots.iter().position(|r| r.single_type.is_none()))
            .ok_or_else(|| {
                Fatal::Usage(format!(
                    "no root takes a `{}`; add a root to spec-dna.toml or use --root",
                    ty.name()
                ))
            })?,
    };
    let root = &cfg.roots[root_i];
    if let Some(t) = root.single_type.filter(|&t| t != ty) {
        return Err(Fatal::Usage(format!(
            "root `{}` holds only `{}` documents",
            root.path,
            t.name()
        )));
    }
    let need_id = || {
        id.ok_or_else(|| {
            Fatal::Usage(format!(
                "`new {}` needs an id: `new {} <id>`",
                ty.name(),
                ty.name()
            ))
        })
    };
    // `rel` is the path inside the root, `title` is the H1 of the document.
    let (rel, title) = if root.single_type.is_some() {
        let id = need_id()?;
        (format!("{id}.md"), templates::title_of(id))
    } else {
        let layer = cfg
            .layers
            .layer_of_type(ty)
            .map(|i| &cfg.layers.layers()[i])
            .ok_or_else(|| {
                // The layer of the summaries has a command with no options.
                let add = if ty == DocType::Summary {
                    "layer add summaries".to_string()
                } else {
                    format!("layer add <name> --types {}", ty.name())
                };
                // The first summary of a project needs the layer in a pull
                // request of its own: the guide gives the steps (#156).
                let guide = if ty == DocType::Summary {
                    format!("; see {}", rollup::FIRST_SUMMARY_GUIDE)
                } else {
                    String::new()
                };
                Fatal::Usage(format!(
                    "no layer of spec-dna.toml has type `{}`; run `spec-dna {add}` to add one{guide}",
                    ty.name()
                ))
            })?;
        match layer.dir() {
            // A layer with top files: the type is a file of the root.
            None => {
                if let Some(id) = id {
                    return Err(Fatal::Usage(format!(
                        "`new {0}` takes no id: it writes the top file `{0}.md`; got `{id}`",
                        ty.name()
                    )));
                }
                let file = format!("{}.md", ty.name());
                if !layer
                    .files
                    .iter()
                    .any(|f| f.trim_start_matches("./") == file)
                {
                    return Err(Fatal::Usage(format!(
                        "layer `{}` has no top file `{file}` in `files`; add it, or use another layer",
                        layer.name
                    )));
                }
                (file, templates::title_of(ty.name()))
            }
            Some(dir) if ty.is_intent_type() => {
                let slug = need_id()?;
                if slug.contains('/') {
                    return Err(Fatal::Usage(format!(
                        "`{slug}` is not a slug: the folder of a change has one name"
                    )));
                }
                if slug == transcript::UNASSIGNED {
                    return Err(Fatal::Usage(format!(
                        "`{slug}` is reserved: `transcript --cost` uses it for a session that no rule ties to a change"
                    )));
                }
                let folder = repo.root.join(&root.path).join(dir).join(slug);
                if ty != DocType::Intent && !folder.is_dir() {
                    return Err(Fatal::NotFound(format!(
                        "the folder `{}` does not exist; run `spec-dna new intent {slug}` first",
                        folder
                            .strip_prefix(&repo.root)
                            .unwrap_or(&folder)
                            .to_string_lossy()
                    )));
                }
                (
                    format!("{dir}/{slug}/{}.md", ty.name()),
                    templates::CHANGE_TITLE.to_string(),
                )
            }
            Some(dir) => {
                let id = need_id()?;
                (format!("{dir}/{id}.md"), templates::title_of(id))
            }
        }
    };
    let path = if root.path.is_empty() {
        rel.clone()
    } else {
        format!("{}/{rel}", root.path)
    };
    if cfg.root_of(&path) != Some(root_i) || cfg.is_excluded(root_i, &path) {
        return Err(Fatal::Usage(format!(
            "`{path}` is in another root or excluded; use --root"
        )));
    }
    if let Some((area, name)) = cfg.area_case_clash(&path) {
        return Err(Fatal::Usage(format!(
            "the area `{area}` of `{path}` differs from the area `{name}` of `areas` only in case; use `{name}`"
        )));
    }
    let file = repo.root.join(&path);
    if file.exists() {
        return Err(Fatal::Usage(format!("`{path}` exists")));
    }
    // A summary has the pins of its area (design 0.8.0, D50). The area must
    // be a folder of a source layer of the roll-up, so the check comes before
    // any write.
    let pins = if ty == DocType::Summary {
        let area = rollup::parse_area(need_id()?).map_err(Fatal::Usage)?;
        let (_, c) = load_head(repo, a)?;
        Some(rollup::new_summary_pins(&cfg, &c, &area).map_err(Fatal::Usage)?)
    } else {
        None
    };
    // A link in the path of the new document is a refusal. The check comes
    // before the first change.
    mv::refuse_links(repo, "new", [path.as_str()])?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(e.to_string()))?;
    }
    let place_gives_type = root.single_type == Some(ty) || cfg.layers.place_type(&rel) == Some(ty);
    // With `[change] invariants`, a new spec has the section `Invariants`.
    let template_text = if ty == DocType::Spec && cfg.change_invariants {
        templates::with_invariants(&template_text)
    } else {
        template_text
    };
    let text = templates::instantiate(&template_text, ty, &title, !place_gives_type);
    let text = match &pins {
        Some(pins) => rollup::set_rests_on(&text, pins),
        None => text,
    };
    mv::write(&file, &text)?;
    if a.json {
        println!(
            "{}",
            Obj::new()
                .str("path", &path)
                .str("type", ty.name())
                .str("id", &model::root_doc_id(root, &path))
                .end()
        );
    } else {
        println!("wrote {path} ({template_name} template); replace each {{{{...}}}} placeholder");
    }
    Ok(0)
}

fn layer_cmd(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    match a.positional.first().map(String::as_str) {
        Some("add") => layer_add(repo, a),
        Some("list") => layer_list(repo, a),
        Some(other) => Err(Fatal::Usage(format!(
            "unknown `layer` command `{other}`; use `layer add <name>` or `layer list`"
        ))),
        None => Err(Fatal::Usage(
            "`layer` needs a command: `layer add <name>` or `layer list`".into(),
        )),
    }
}

fn layer_add(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    use layer::{ContextMode, Keep, Layer};
    use model::DocType;
    expect_args(a, 2, 2)?;
    let f = &a.layer;
    let name = &a.positional[1];
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(Fatal::Usage(format!(
            "`{name}` is not a layer name: use only letters, digits, `-` and `_`"
        )));
    }
    let mut new = Layer::new(name);
    // `layer add summaries` with no content option adds the layer of the type
    // `summary` (design 0.8.0, D50).
    if name == "summaries" && f.types.is_empty() && f.files.is_empty() && f.paths.is_empty() {
        new.types.push(DocType::Summary);
    }
    for t in &f.types {
        let ty = DocType::from_name(t)
            .ok_or_else(|| Fatal::Usage(config::unknown_type("`--types`", t)))?;
        if !new.types.contains(&ty) {
            new.types.push(ty);
        }
    }
    if let Some(d) = &f.dir {
        new.dir_key =
            Some(layer::check_dir(d).map_err(|e| Fatal::Usage(format!("--dir: `{d}` {e}")))?);
    }
    for file in &f.files {
        layer::check_file(file).map_err(|e| Fatal::Usage(format!("--files {e}")))?;
    }
    new.files = f.files.clone();
    new.paths = f.paths.clone();
    let dedup = |v: &[String]| {
        let mut out: Vec<String> = Vec::new();
        for s in v {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        out
    };
    new.moves_to = dedup(&f.moves_to);
    new.linked_from = dedup(&f.linked_from);
    if let Some(k) = &f.keep {
        new.keep = Keep::from_name(k).ok_or_else(|| {
            Fatal::Usage(format!(
                "--keep: `{k}` is not `forever` or `until-finished`"
            ))
        })?;
    }
    if let Some(c) = &f.context {
        new.context = ContextMode::from_name(c).ok_or_else(|| {
            Fatal::Usage(format!("--context: `{c}` is not `always` or `on-request`"))
        })?;
    }
    new.max_docs = f.max_docs;
    new.max_chars = f.max_chars;
    new.max_started = f.max_started;
    new.stale_days = f.stale_days;
    let moved_from = dedup(&f.moved_from);

    let path = repo.config_path();
    let text = std::fs::read_to_string(&path).map_err(|_| {
        Fatal::Config(format!(
            "no {} at {}; run `spec-dna init`",
            config::FILE_NAME,
            repo::shown(&repo.root)
        ))
    })?;
    let cfg = Repo::parse_config(&text)?;
    warn_pin(repo, &cfg);
    let out = layer::add_layer(
        &text,
        &cfg.layers,
        cfg.layers_declared,
        new.clone(),
        &moved_from,
    )
    .map_err(Fatal::Usage)?;
    // A `types` list that the file has limits the types of the project, so
    // the types of the new layer join it. A file with no list allows each
    // type already. The edit keeps each comment.
    let (out, types_added) =
        add_types_to_list(out, &cfg.types, &new.types).map_err(Fatal::Usage)?;
    // `add_layer` read the new text: this cannot fail.
    let read = Repo::parse_config(&out)?;
    let level = read.layers.index(name).map_or(0, |i| read.layers.level(i));
    // The adapter skill lists the types of the project (D90). A skill with no
    // hand edit gets the new list in the same write as the configuration. A
    // skill with a hand edit stays, and `init` updates it.
    let new_types = adapters::project_types(&read.layers, &read.types);
    let skill_path = repo.root.join(adapters::SKILL);
    let mut skill_updated = false;
    let mut skill_stays = false;
    // The old text and the new text of the skill that the command writes.
    let mut skill_write: Option<(String, String)> = None;
    if adapters::project_types(&cfg.layers, &cfg.types) != new_types && skill_path.is_file() {
        let generated = std::fs::read_to_string(&skill_path).ok().filter(|t| {
            t.contains("<!-- spec-dna:begin skill ")
                && !adapters::check_for(
                    &[(adapters::SKILL, t.clone())],
                    &new_types,
                    read.profile,
                    adapters::system_model(&read),
                )
                .iter()
                .any(|d| d.code == diag::Code::AdapterModified)
        });
        if let Some(old) = generated {
            skill_write = Some((
                old,
                adapters::skill_file_for(&new_types, read.profile, adapters::system_model(&read)),
            ));
            skill_updated = true;
        } else {
            skill_stays = true;
        }
    }
    // With `--dry-run` the command writes nothing and prints what it would do.
    // Else the skill comes first: if its folder cannot be written, the command
    // exits with code 4 and leaves `spec-dna.toml` as it was, so a second run does
    // not refuse with "layer exists". If the file of the configuration cannot be
    // written after the skill, the old skill comes back.
    if !a.dry_run {
        // A link in the path of the configuration, or of the skill, is a refusal.
        // The check comes before the first write.
        let mut files = vec![config::FILE_NAME];
        if skill_write.is_some() {
            files.push(adapters::SKILL);
        }
        mv::refuse_links(repo, "layer add", files)?;
        if let Some((old, new_text)) = &skill_write {
            mv::write(&skill_path, new_text)?;
            if let Err(e) = mv::write(&path, &out) {
                let _ = mv::write(&skill_path, old);
                return Err(e);
            }
        } else {
            mv::write(&path, &out)?;
        }
    }
    let (added, updated) = if a.dry_run {
        ("would add", "would update")
    } else {
        ("added", "updated")
    };
    let mut next = Vec::new();
    if skill_updated {
        next.push(format!(
            "commit {} and {} in a pull request of their own, and merge it (SD503)",
            config::FILE_NAME,
            adapters::SKILL
        ));
    } else if skill_stays {
        next.push(
            "run spec-dna init to update the agent skill, which lists the types of the project"
                .to_string(),
        );
        next.push(format!(
            "commit {} and the files that init writes in a pull request of their own, and merge it (SD503)",
            config::FILE_NAME
        ));
    } else {
        next.push(format!(
            "commit {} as a change of its own (SD503)",
            config::FILE_NAME
        ));
    }
    if let Some(first) = new.types.first() {
        // A layer with top files holds types that take no id.
        let id = if new.dir().is_some() { " <id>" } else { "" };
        let after = if skill_updated {
            "after the merge, "
        } else {
            ""
        };
        next.push(format!(
            "{after}run spec-dna new {}{id} to write the first document of the layer",
            first.name()
        ));
    }
    if a.json {
        let mut o = Obj::new()
            .str("layer", name)
            .num("level", level)
            .str("path", config::FILE_NAME)
            .bool("wrote_implied_graph", !cfg.layers_declared)
            .strs("moved_from", &moved_from)
            .strs("types_added", &types_added)
            .bool("skill_updated", skill_updated)
            .strs("next", &next);
        // The key is there only with `--dry-run`, so the shape of 0.8.0 stays.
        if a.dry_run {
            o = o.bool("dry_run", true);
        }
        println!("{}", o.end());
    } else {
        println!(
            "{added} layer `{name}` (level {level}) to {}",
            config::FILE_NAME
        );
        if !cfg.layers_declared {
            println!(
                "{} had no [layers] table: it {} the tables of the default graph, then `{name}`",
                config::FILE_NAME,
                if a.dry_run { "would have" } else { "now has" }
            );
        }
        for from in &moved_from {
            println!(
                "`{from}` {} to `{name}`",
                if a.dry_run { "would move" } else { "now moves" }
            );
        }
        if !types_added.is_empty() {
            println!("{added} the types {} to `types`", ticked(&types_added));
        }
        if skill_updated {
            println!(
                "{updated} {}: it lists the types of the project",
                adapters::SKILL
            );
        }
        if a.dry_run {
            println!("spec-dna layer add: dry run; nothing written");
        } else {
            for line in &next {
                println!("next: {line}");
            }
        }
    }
    Ok(0)
}

/// Appends the types of `new` that `list` lacks to the top-level key `types`
/// of the configuration text. It gives the new text and the names that it
/// added. An empty `list` means that the file has no `types` key or an empty
/// one: each type is valid, so the text stays. A list that the edit cannot
/// grow in place, such as a list on many lines, is a refusal: the caller
/// writes nothing.
fn add_types_to_list(
    text: String,
    list: &[model::DocType],
    new: &[model::DocType],
) -> Result<(String, Vec<String>), String> {
    let missing: Vec<String> = new
        .iter()
        .filter(|t| !list.contains(t))
        .map(|t| t.name().to_string())
        .collect();
    if list.is_empty() || missing.is_empty() {
        return Ok((text, Vec::new()));
    }
    let all: Vec<toml::Value> = list
        .iter()
        .map(|t| t.name().to_string())
        .chain(missing.iter().cloned())
        .map(toml::Value::String)
        .collect();
    match config_text::set_value(&text, &[config_text::k("types")], &toml::Value::Array(all)) {
        Ok(t) => Ok((t, missing)),
        Err(_) => Err(format!(
            "`types` in {} is a list that the command cannot grow in place (a list on many lines, for example); add {} to it by hand, then run `layer add` again",
            config::FILE_NAME,
            ticked(&missing)
        )),
    }
}

/// The names in backticks, separated by commas.
fn ticked(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn layer_list(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    if a.layer.given {
        return Err(Fatal::Usage(
            "`layer list` takes no layer option; the options are for `layer add`".into(),
        ));
    }
    let (cfg, c) = load_head(repo, a)?;
    let g = &cfg.layers;
    let rules = [layer::Rule::Type, layer::Rule::Paths, layer::Rule::Files];
    let mut counts = vec![[0usize; 3]; g.layers().len()];
    let mut unplaced = 0usize;
    let mut placed = Vec::new();
    for d in &c.docs {
        let rel = cfg.roots[d.root].rel(&d.path);
        let p = if d.has_layer() {
            g.placement(rel, d.ty)
        } else {
            None
        };
        match p {
            Some((i, r)) => counts[i][rules.iter().position(|&x| x == r).unwrap_or(0)] += 1,
            None => unplaced += 1,
        }
        placed.push((d, p));
    }
    if a.json {
        let layers = g.layers().iter().enumerate().map(|(i, l)| {
            let types: Vec<String> = l.types.iter().map(|t| t.name().to_string()).collect();
            let mut o = Obj::new()
                .str("name", &l.name)
                .num("level", g.level(i))
                .strs("types", &types)
                .opt_str("dir", l.dir())
                .strs("files", &l.files)
                .strs("paths", &l.paths)
                .strs("moves_to", &l.moves_to)
                .strs("linked_from", &l.linked_from)
                .str("keep", l.keep.name())
                .str("context", l.context.name());
            for (key, n) in [
                ("max_docs", l.max_docs),
                ("max_chars", l.max_chars),
                ("max_started", l.max_started),
                ("stale_days", l.stale_days),
            ] {
                o = match n {
                    Some(n) => o.num(key, n),
                    None => o.raw(key, "null"),
                };
            }
            let mut by = Obj::new();
            for (k, r) in rules.iter().enumerate() {
                by = by.num(r.name(), counts[i][k]);
            }
            o.num("documents", counts[i].iter().sum::<usize>())
                .raw("by_rule", &by.end())
                .end()
        });
        let docs = placed.iter().map(|(d, p)| {
            Obj::new()
                .str("path", &d.path)
                .str("id", &d.id)
                .str("type", d.ty.name())
                .opt_str("layer", p.map(|(i, _)| g.layers()[i].name.as_str()))
                .opt_str("rule", p.map(|(_, r)| r.name()))
                .end()
        });
        println!(
            "{}",
            Obj::new()
                .bool("declared", cfg.layers_declared)
                .raw("layers", &json::array(layers))
                .raw("documents", &json::array(docs))
                .num("unplaced", unplaced)
                .end()
        );
        return Ok(0);
    }
    if !cfg.layers_declared {
        println!(
            "{} has no [layers] table: these layers are the default graph (`layer add` writes it)",
            config::FILE_NAME
        );
    }
    for (i, l) in g.layers().iter().enumerate() {
        let mut parts = vec![l.name.clone(), format!("level {}", g.level(i))];
        let types: Vec<&str> = l.types.iter().map(|t| t.name()).collect();
        for (key, list) in [
            ("types", types),
            ("files", l.files.iter().map(String::as_str).collect()),
            ("paths", l.paths.iter().map(String::as_str).collect()),
            ("moves-to", l.moves_to.iter().map(String::as_str).collect()),
            (
                "linked-from",
                l.linked_from.iter().map(String::as_str).collect(),
            ),
        ] {
            if !list.is_empty() {
                parts.push(format!("{key} {}", list.join(",")));
            }
        }
        if l.dir_key.is_some()
            && let Some(d) = l.dir()
        {
            parts.push(format!("dir {d}"));
        }
        parts.push(format!("keep {}", l.keep.name()));
        parts.push(format!("context {}", l.context.name()));
        for (key, n) in [
            ("max-docs", l.max_docs),
            ("max-chars", l.max_chars),
            ("max-started", l.max_started),
            ("stale-days", l.stale_days),
        ] {
            if let Some(n) = n {
                parts.push(format!("{key} {n}"));
            }
        }
        let total: usize = counts[i].iter().sum();
        let by: Vec<String> = rules
            .iter()
            .enumerate()
            .filter(|(k, _)| counts[i][*k] > 0)
            .map(|(k, r)| format!("{} {}", r.name(), counts[i][k]))
            .collect();
        parts.push(if by.is_empty() {
            format!("docs {total}")
        } else {
            format!("docs {total} ({})", by.join(", "))
        });
        println!("{}", parts.join("  "));
    }
    if unplaced > 0 {
        let (noun, verb) = if unplaced == 1 {
            ("document has", "its")
        } else {
            ("documents have", "their")
        };
        println!("{unplaced} {noun} no layer (no layer has {verb} type)");
    }
    Ok(0)
}

fn split_opts(a: &Args) -> Result<split::Opts, Fatal> {
    let ty = match &a.ty {
        None => None,
        Some(name) => Some(model::DocType::from_name(name).ok_or_else(|| {
            Fatal::Usage(format!(
                "unknown type `{name}`; {}",
                model::DocType::unknown_hint(name)
            ))
        })?),
    };
    Ok(split::Opts { ty, command: None })
}

fn mv(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    if a.split {
        return mv_split(repo, a);
    }
    // The other forms have no preview, so they must not move by mistake.
    if a.dry_run {
        return Err(Fatal::Usage(
            "--dry-run is an option of `mv <doc> --split`".into(),
        ));
    }
    // `mv <doc> --type <type>` changes the type of one document (ADR 0048).
    // With 2 or more arguments, `--type` is the type of a new destination.
    if let ([doc], Some(ty)) = (a.positional.as_slice(), split_opts(a)?.ty)
        && !doc.contains('#')
    {
        if a.stub {
            return Err(Fatal::Usage(
                "--stub is for `mv <from> <to>`, not for a change of type".into(),
            ));
        }
        let (cfg, c) = load_head(repo, a)?;
        report_move(&mv::set_type(repo, &cfg, &c, doc, ty)?, a.json);
        return Ok(0);
    }
    expect_args(a, 2, usize::MAX)?;
    let (cfg, c) = load_head(repo, a)?;
    // A move of requirements records an alias only for an id of the base
    // tree (HEAD).
    let base = if a.positional.iter().any(|p| p.contains('#')) {
        load_base(repo, &cfg, a)?
    } else {
        None
    };
    let m = mv::run(
        repo,
        &cfg,
        &c,
        base.as_ref(),
        &a.positional,
        &split_opts(a)?,
        a.stub,
    )?;
    report_move(&m, a.json);
    Ok(0)
}

/// `mv <doc> --split` (ADR 0047): prints the parts and moves them. With
/// `--dry-run`, it prints them and writes nothing.
fn mv_split(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    let one = matches!(a.positional.as_slice(), [doc] if !doc.contains('#'));
    if !one || a.ty.is_some() || a.stub || a.json {
        return Err(Fatal::Usage(
            "`mv <doc> --split` takes one document, no destination and no `#`, --type, --stub or --json"
                .into(),
        ));
    }
    let (cfg, c) = load_head(repo, a)?;
    let base = load_base(repo, &cfg, a)?;
    let plan = split::run_sections(repo, &cfg, &c, base.as_ref(), &a.positional[0], a.dry_run)?;
    report_split(&plan, a.dry_run);
    Ok(0)
}

fn report_split(s: &split::Sections, dry_run: bool) {
    let over = |chars: u32, hard: u32| {
        if hard > 0 && chars > hard {
            format!(", over the hard budget of {hard}")
        } else {
            String::new()
        }
    };
    for p in &s.parts {
        let headings = p
            .headings
            .iter()
            .map(|h| format!(", {h}"))
            .collect::<String>();
        println!(
            "{} -> {} ({}, {}, {} characters{}{headings})",
            p.from,
            p.to,
            p.to_path,
            p.to_type.name(),
            p.chars,
            over(p.chars, p.hard)
        );
    }
    let (before, after) = s.chars;
    println!(
        "{}: {before} -> {after} characters{}",
        s.doc,
        over(after, s.hard)
    );
    let (hashes, ids, decisions) = s.preserved;
    println!(
        "preservation check: {hashes} requirement hashes unchanged, {ids} ids resolve, {decisions} accepted decisions unchanged"
    );
    if s.companion_rows > 0 {
        println!("companion rows with the requirements: {}", s.companion_rows);
    }
    if !s.supersede_candidates.is_empty() {
        println!(
            "candidates for a superseding decision (the moved amendments state a requirement, a BCP 14 keyword or a status word; spec-dna writes no decision): {}",
            s.supersede_candidates.join(", ")
        );
    }
    if dry_run {
        println!(
            "dry run: nothing is written; run the command without --dry-run to move the sections"
        );
    } else {
        let n = s.parts.len();
        println!(
            "moved {n} section{} of {} to new documents, with a one-line pointer for each; the old section ids stay as aliases",
            if n == 1 { "" } else { "s" },
            s.doc
        );
        println!("new files are not yet added to git");
    }
    if !s.summaries.is_empty() {
        println!(
            "roll-up: the move changes the frontier of {}; the move writes no pin. Read each one, edit its text if its meaning changes, then run `spec-dna refresh <id>` (or `spec-dna refresh <id> --holds` if the text still holds); `spec-dna check` shows what each one needs",
            s.summaries.join(", ")
        );
    }
}

/// The tree of the guard of `refresh` (design 0.8.0, D53): the base of the
/// change checks, which is the merge base of the policy, or the merge base of
/// `--base` and HEAD, or HEAD. `None` if the repository has no commit.
fn refresh_base(
    repo: &Repo,
    cfg: &config::Config,
    a: &Args,
) -> Result<Option<model::Corpus>, Fatal> {
    let Some(head) = repo.head_commit() else {
        return Ok(None);
    };
    let tip = match &a.base {
        Some(rev) => {
            let c = repo.git.commit(rev).ok_or_else(|| {
                Fatal::Config(format!(
                    "base `{rev}` is not a commit here; fetch it first (a depth-1 fetch of the base commit is enough)"
                ))
            })?;
            repo.git.merge_base(&c, &head).unwrap_or(c)
        }
        None => head,
    };
    let change =
        lifecycle::change_base(cfg, &repo.git, a.base.as_deref()).map_err(Fatal::Config)?;
    let snap = Snapshot::at(repo, &change.unwrap_or(tip))?;
    let mut loaded = repo::load(repo, cfg, &[&snap], !a.no_cache, false)?;
    Ok(Some(loaded.corpora.remove(0)))
}

/// `refresh`: writes the pins of roll-up documents, with the guard (design
/// 0.8.0, D53). It checks each id before it writes a file.
fn refresh(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    use rollup::{SelectError, Verdict};
    if a.all {
        if a.holds {
            return Err(Fatal::Usage(
                "`refresh --all` takes no --holds: a claim names each document, so run `refresh <id> --holds`"
                    .into(),
            ));
        }
        if !a.positional.is_empty() {
            return Err(Fatal::Usage("`refresh --all` takes no id".into()));
        }
    } else if a.positional.is_empty() {
        return Err(Fatal::Usage(
            "`refresh` needs an id of a roll-up document, or --all".into(),
        ));
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    let snap = Snapshot::worktree(repo, &repo::root_paths(&cfg), true)?;
    let mut loaded = repo::load(repo, &cfg, &[&snap], !a.no_cache, false)?;
    let c = loaded.corpora.remove(0);
    let roll = rollup::Rollup::full(&cfg, &c);
    let docs = if a.all {
        rollup::select_all(&roll)
    } else {
        rollup::select(&cfg, &c, &a.positional).map_err(|e| match e {
            SelectError::NotFound(m) => Fatal::NotFound(m),
            SelectError::Usage(m) => Fatal::Usage(m),
        })?
    };
    let base = refresh_base(repo, &cfg, a)?;
    // Read each file and plan each document before the first write.
    let mut plans = Vec::new();
    for &d in &docs {
        let path = &c.docs[d as usize].path;
        let text = std::fs::read_to_string(repo.root.join(path)).map_err(|e| {
            // A file that is not valid UTF-8: the stop names it and each other
            // document that the command reads and that is not valid UTF-8.
            // This runs on the error path only, before the first write.
            if e.kind() == std::io::ErrorKind::InvalidData {
                let bad = mv::non_utf8_paths(
                    repo,
                    docs.iter().map(|&o| c.docs[o as usize].path.as_str()),
                );
                if !bad.is_empty() {
                    return mv::not_utf8_all(&bad);
                }
            }
            Fatal::Io(format!("{path}: {e}"))
        })?;
        // The tool does not read the front matter of a file with a byte order
        // mark, so it cannot write the field there.
        if text.starts_with('\u{feff}') {
            return Err(Fatal::Io(format!(
                "{path}: the file starts with a byte order mark, so its front matter is not read; remove the mark, then run `spec-dna refresh` again"
            )));
        }
        let planned = rollup::plan(&roll, base.as_ref(), d, a.holds, &text);
        let changed = planned.text != text;
        plans.push((planned, changed));
    }
    // With `--dry-run`, the lines say what the command would do.
    let verb = |done: &'static str, plan: &'static str| if a.dry_run { plan } else { done };
    // A link in the path of a document that the command changes is a refusal.
    // The check comes before the first write.
    if !a.dry_run {
        mv::refuse_links(
            repo,
            "refresh",
            plans
                .iter()
                .filter(|(_, changed)| *changed)
                .map(|(p, _)| p.path.as_str()),
        )?;
    }
    let (mut refreshed, mut held, mut refused) = (Vec::new(), Vec::new(), Vec::new());
    for (p, changed) in &plans {
        if *changed && !a.dry_run {
            mv::write(&repo.root.join(&p.path), &p.text)?;
        }
        match p.verdict {
            Verdict::Refreshed => {
                if !a.json {
                    println!(
                        "{} {}: {} pins ({} added, {} changed, {} removed)",
                        verb("refreshed", "would refresh"),
                        p.id,
                        p.pins,
                        p.added,
                        p.changed,
                        p.removed
                    );
                }
                refreshed.push(p.id.clone());
            }
            Verdict::Held => {
                if !a.json {
                    println!(
                        "{} {}: the text did not change (SD645 shows it)",
                        verb("held", "would hold"),
                        p.id
                    );
                }
                held.push(p.id.clone());
            }
            Verdict::Refused => {
                if !a.json {
                    let pins: Vec<String> = p.stale.iter().map(|t| format!("`{t}`")).collect();
                    println!(
                        "refused {0}: its text is the text of the base, and these pins are stale: {1}; read them and edit the text so that it states the new meaning, then run `spec-dna refresh {0}`; if the text still holds, run `spec-dna refresh {0} --holds`",
                        p.id,
                        pins.join(", ")
                    );
                }
                refused.push((p.id.clone(), p.stale.clone()));
            }
        }
    }
    if a.json {
        println!(
            "{}",
            Obj::new()
                .raw(
                    "refreshed",
                    &json::array(refreshed.iter().map(|id| {
                        let mut s = String::new();
                        json::string(&mut s, id);
                        s
                    }))
                )
                .raw(
                    "held",
                    &json::array(held.iter().map(|id| {
                        let mut s = String::new();
                        json::string(&mut s, id);
                        s
                    }))
                )
                .raw(
                    "refused",
                    &json::array(
                        refused
                            .iter()
                            .map(|(id, pins)| Obj::new().str("id", id).strs("pins", pins).end())
                    )
                )
                .end()
        );
    }
    Ok(u8::from(!refused.is_empty()))
}

/// Moves the history sections of a document into a research document.
fn history(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 2)?;
    let (cfg, c) = load_head(repo, a)?;
    let t = &a.positional[0];
    let (di, frag) = context::resolve_target(&c, t)
        .ok_or_else(|| Fatal::NotFound(format!("`{t}` names no document")))?;
    if frag.is_some() {
        return Err(Fatal::Usage(
            "`history` takes a document id, without `#`".into(),
        ));
    }
    let d = &c.docs[di as usize];
    let mut set: Vec<usize> = d.history.clone();
    if d.ty == model::DocType::Decision {
        set.extend(&d.amendments);
    }
    // The top sections: a history section inside another one moves with it.
    let mut tops: Vec<String> = Vec::new();
    let mut open: Option<u8> = None;
    for (i, ch) in d.parsed.chunks.iter().enumerate() {
        if open.is_some_and(|l| ch.level <= l) {
            open = None;
        }
        if open.is_none() && set.contains(&i) {
            open = Some(ch.level);
            tops.push(format!("{}#{}", d.id, ch.anchor));
        }
    }
    if tops.is_empty() {
        return Err(Fatal::NotFound(format!(
            "`{}` has no history sections; name them in `history-sections` of its root in spec-dna.toml",
            d.id
        )));
    }
    let dest = match a.positional.get(1) {
        Some(x) => x.clone(),
        None => {
            let root = &cfg.roots[d.root];
            if root
                .single_type
                .is_some_and(|t| t != model::DocType::Research)
            {
                return Err(Fatal::Usage(format!(
                    "root `{}` holds only `{}` documents; give the path of the research document under another root, such as `<dir>/{}-history.md`",
                    root.path,
                    d.ty.name(),
                    d.id.rsplit('/').next().unwrap_or(&d.id)
                )));
            }
            let (dir, file) = d.path.rsplit_once('/').unwrap_or(("", &d.path));
            let stem = file.rsplit_once('.').map_or(file, |x| x.0);
            let name = if stem.eq_ignore_ascii_case("readme") || stem.eq_ignore_ascii_case("index")
            {
                "history.md".to_string()
            } else {
                format!("{stem}-history.md")
            };
            if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            }
        }
    };
    let base = load_base(repo, &cfg, a)?;
    let mut args = tops;
    args.push(dest);
    let opts = split::Opts {
        ty: Some(model::DocType::Research),
        command: Some("history"),
    };
    let m = mv::run(repo, &cfg, &c, base.as_ref(), &args, &opts, false)?;
    report_move(&m, a.json);
    Ok(0)
}

/// Writes a generated index of the documents under a directory.
fn index(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    let (cfg, c) = load_head(repo, a)?;
    let t = a.positional[0]
        .trim_start_matches("./")
        .trim_end_matches('/');
    let path = if model::is_doc_path(t) {
        t.to_string()
    } else if t.is_empty() || t == "." {
        "README.md".to_string()
    } else {
        ["README.md", "index.md"]
            .iter()
            .map(|n| format!("{t}/{n}"))
            .find(|p| c.by_path.contains_key(p))
            .unwrap_or_else(|| format!("{t}/README.md"))
    };
    let root = cfg
        .root_of(&path)
        .filter(|r| !cfg.is_excluded(*r, &path))
        .ok_or_else(|| {
            Fatal::Usage(format!(
                "`{path}` is not under a document root of spec-dna.toml"
            ))
        })?;
    let old = c.by_path.get(&path).map(|&i| &c.docs[i as usize]);
    if let Some(o) = old {
        if o.generated.is_none() && !a.replace {
            return Err(Fatal::Usage(format!(
                "`{path}` is a hand-kept file; pass --replace to replace it with a generated index (its text is lost)"
            )));
        }
        if !o.reqs.is_empty() {
            return Err(Fatal::Refused(format!(
                "`{path}` holds {} requirements; move them first (`spec-dna mv`)",
                o.reqs.len()
            )));
        }
    } else if !a.replace
        && std::fs::symlink_metadata(repo.root.join(&path)).is_ok_and(|m| m.is_file())
    {
        // The corpus holds no such file, so git ignores it. It is no generated
        // index, and its text is in no commit.
        return Err(Fatal::Usage(format!(
            "`{path}` is a file that the corpus does not list (git ignores it, or a tracked file has a name that differs only in case); pass --replace to replace it with a generated index (its text is lost)"
        )));
    }
    let id = model::root_doc_id(&cfg.roots[root], &path);
    let entries = registry::entries_for(&c, &path, &id);
    // The documents with a link to a section of the old file are read too, and
    // their links go to the entries.
    let linking: Vec<&model::Doc> = match old {
        Some(_) => c
            .docs
            .iter()
            .filter(|o| o.path != path)
            .filter(|o| {
                o.parsed.refs.iter().any(|r| {
                    matches!(c.resolve_link(&o.path, &r.target), model::LinkRes::File(ref p, _, Some(_)) if *p == path)
                })
            })
            .collect(),
        None => Vec::new(),
    };
    // The title of an entry comes from the text of its file. A byte that is no
    // UTF-8 would be U+FFFD in the new index. The stop names each file that
    // the command reads and that is no UTF-8, before the first read as text.
    // The old file and the entries stop here. A document with a link stops
    // where the command reads it, so the other checks keep their place.
    let bad = mv::non_utf8_paths(
        repo,
        old.iter()
            .map(|o| o.path.as_str())
            .chain(entries.iter().map(|e| e.path.as_str()))
            .chain(linking.iter().map(|o| o.path.as_str())),
    );
    let reads_now =
        |p: &String| old.is_some_and(|o| o.path == *p) || entries.iter().any(|e| e.path == *p);
    if bad.iter().any(reads_now) {
        return Err(mv::not_utf8_all(&bad));
    }
    let existing = old.map(|o| mv::read(repo, &o.path)).transpose()?;
    if entries.is_empty() {
        return Err(Fatal::NotFound(format!(
            "no documents under `{}` for the index",
            mv::parent(&path)
        )));
    }
    let title = old
        .map(|o| o.parsed.title.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| templates::title_of(mv::parent(&path)));
    let status = registry::index_status(&cfg, &path, existing.as_deref()).map_err(|_| {
        let dir = mv::parent(&path);
        let base = cfg.roots[root].path.as_str();
        let rel = dir
            .strip_prefix(base)
            .map_or(dir, |r| r.trim_start_matches('/'));
        let layer = cfg
            .layers
            .layers()
            .iter()
            .find(|l| l.types.len() > 1 && l.dir() == Some(rel));
        Fatal::Usage(match layer {
            Some(l) => {
                let names: Vec<&str> = l.types.iter().map(|t| t.name()).collect();
                format!(
                    "the folder `{dir}` is the folder of the layer `{}`, which holds more than one type ({}), so the place gives no type; index a folder under another layer, or set `default-type` of the root",
                    l.name,
                    names.join(", ")
                )
            }
            None => format!(
                "the place `{}` gives no type; index a folder of a layer, or set `default-type` of the root",
                if dir.is_empty() { "." } else { dir }
            ),
        })
    })?;
    let text = registry::render(&path, &entries, existing.as_deref(), &title, status);
    let mut changed = std::collections::HashMap::from([(path.clone(), text)]);
    // Links to a section of the old file that names an entry go to the entry.
    // In the locked text of an accepted decision, the new destination is no
    // rename, so the link stays and a note names it (ADR 0048).
    let mut rewritten = 0;
    let mut kept = Vec::new();
    if old.is_some() {
        if !bad.is_empty() {
            return Err(mv::not_utf8_all(&bad));
        }
        for o in linking.iter().copied() {
            let t = mv::read(repo, &o.path)?;
            let entry = |dest: &str| registry::entry_link(&c, &o.path, dest, &path, &entries);
            let nt = if o.ty == model::DocType::Decision
                && o.status_str() == "accepted"
                && o.generated.is_none()
            {
                renames::map_open_links(&cfg, o, &t, &entry, &mut kept)
            } else {
                split::map_links(&t, &entry)
            };
            if nt != t {
                rewritten += 1;
                changed.insert(o.path.clone(), nt);
            }
        }
    }
    let created = if old.is_none() {
        vec![path.clone()]
    } else {
        Vec::new()
    };
    let on_disk = |p: &str| mv::read(repo, p).ok();
    let lost = split::check_no_new_errors(&cfg, &c, &changed, &created, &on_disk).map_err(|e| {
        Fatal::Refused(format!(
            "the index would break references, so nothing changed: {e}"
        ))
    })?;
    mv::refuse_links(repo, "index", changed.keys().map(String::as_str))?;
    for (p, t) in &changed {
        let f = repo.root.join(p);
        if let Some(dir) = f.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(e.to_string()))?;
        }
        mv::write(&f, t)?;
    }
    if a.json {
        println!(
            "{}",
            Obj::new()
                .str("path", &path)
                .num("entries", entries.len())
                .bool("replaced", old.is_some_and(|o| o.generated.is_none()))
                .num("links_rewritten", rewritten)
                .num("anchor_warnings", lost)
                .end()
        );
        for k in &kept {
            eprintln!("note: {}", k.note());
        }
    } else {
        println!(
            "wrote {path}: a generated index of {} entries{}",
            entries.len(),
            if rewritten > 0 {
                format!(
                    "; links to its old sections now go to the entries in {rewritten} documents"
                )
            } else {
                String::new()
            }
        );
        if lost > 0 {
            println!("{lost} links name a section that the index no longer has (SD602 warnings)");
        }
        for k in &kept {
            println!("note: {}", k.note());
        }
    }
    Ok(0)
}

/// A stop of `finish`, printed as text or as one JSON object. The exit code is
/// 1.
fn report_stop(slug: &str, a: &Args, stop: &finish::Stop) -> u8 {
    if a.json {
        println!(
            "{}",
            Obj::new()
                .str("slug", slug)
                .bool("ok", false)
                .bool("dry_run", a.dry_run)
                .num("step", stop.step)
                .str("reason", &stop.reason)
                .raw(
                    "diagnostics",
                    &json::array(stop.diags.iter().map(|d| d.json(true)))
                )
                .raw("files", "[]")
                .end()
        );
    } else {
        let shown: Vec<&diag::Diag> = stop.diags.iter().collect();
        for line in human_lines(&shown, false) {
            println!("{line}");
        }
        eprintln!(
            "spec-dna: finish `{slug}` stopped at step {}: {}; nothing changed",
            stop.step, stop.reason
        );
    }
    1
}

/// `next <slug>`: the checklist to the next gate (`stage.rs`).
fn next(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    let slug = a.positional[0].as_str();
    if !finish::valid_slug(slug) {
        return Err(Fatal::Usage(format!(
            "`{slug}` is not the name of a change; give the folder name of the change, with no `/`"
        )));
    }
    if a.group.is_some() {
        return Err(Fatal::Usage(
            "`next` has no --group option; `status --group <name>` lists the changes of a group"
                .into(),
        ));
    }
    let cfg = repo.load_config()?;
    // A pin that is not this version stops the command, as in `check` (rule 3 of
    // the change `dispatch-any-pin`): the stage of another version can differ.
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    stage::next(repo, &cfg, slug, a.base.as_deref(), a.json, !a.no_cache)
}

/// `approve <slug> intent|spec|plan|acceptance`: the status commit of a person
/// (`approve.rs`).
fn approve(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 2, 2)?;
    approve::run(
        repo,
        &a.positional[0],
        &a.positional[1],
        a.base.as_deref(),
        a.json,
    )
}

/// `accept <slug> [--role <name>] [--session <id>]` and `accept <slug> --brief
/// [--role <name>]`: the acceptance record and its brief (`accept.rs`).
fn accept(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    if a.brief && a.session.is_some() {
        return Err(Fatal::Usage(
            "--session is an option of the form that writes the record; `accept <slug> --brief` takes --role only".into(),
        ));
    }
    if a.follow_up && !a.roles.is_empty() {
        return Err(Fatal::Usage(
            "--role is an option of the full record; `accept <slug> --follow-up` takes --session and --brief only".into(),
        ));
    }
    accept::run(
        repo,
        &a.positional[0],
        &accept::Opts {
            brief: a.brief,
            follow_up: a.follow_up,
            roles: &a.roles,
            session: a.session.as_deref(),
            base: a.base.as_deref(),
            json: a.json,
            use_cache: !a.no_cache,
        },
    )
}

/// The areas of the group `name` of `spec-dna.toml`. An unknown group is a
/// usage error.
fn group_areas<'a>(cfg: &'a config::Config, name: &str) -> Result<&'a [String], Fatal> {
    match cfg.groups.iter().find(|(n, _)| n == name) {
        Some((_, areas)) => Ok(areas.as_slice()),
        None => {
            let names: Vec<&str> = cfg.groups.iter().map(|(n, _)| n.as_str()).collect();
            Err(Fatal::Usage(if names.is_empty() {
                format!("`--group {name}`: spec-dna.toml has no [groups] table")
            } else {
                format!(
                    "`--group {name}` is not a group of spec-dna.toml; the groups are: {}",
                    names.join(", ")
                )
            }))
        }
    }
}

/// `status [--group <name>]`: each change and its stage (`stage.rs`).
fn status(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    let cfg = repo.load_config()?;
    // A pin that is not this version stops the command, as in `check` (rule 3 of
    // the change `dispatch-any-pin`): the stage of another version can differ.
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    let areas = a
        .group
        .as_deref()
        .map(|g| group_areas(&cfg, g))
        .transpose()?;
    stage::status(repo, &cfg, areas, a.base.as_deref(), a.json, !a.no_cache)
}

/// `classify [<slug>]`: the proposal of the class of each change of the diff
/// (`stage.rs`, ADR 0040).
fn classify(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 1)?;
    let slug = a.positional.first().map(String::as_str);
    if let Some(slug) = slug
        && !finish::valid_slug(slug)
    {
        return Err(Fatal::Usage(format!(
            "`{slug}` is not the name of a change; give the folder name of the change, with no `/`"
        )));
    }
    if a.group.is_some() {
        return Err(Fatal::Usage("`classify` has no --group option".into()));
    }
    if a.head.is_some() && a.base.is_none() {
        return Err(Fatal::Usage(
            "--head needs --base; for a merged pull request, pass the first parent of the commit, such as `--base <rev>^1`".into(),
        ));
    }
    let cfg = repo.load_config()?;
    // A read command that refuses a pin that is not this version, as `check`
    // does (D104): the proposal of another version can differ.
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    let at = stage::At {
        base: a.base.as_deref(),
        head: a.head.as_deref(),
    };
    stage::classify(repo, &cfg, slug, at, a.json, !a.no_cache)
}

/// `log [--since <rev>]`: the finished and the closed changes (`sdlc.rs`).
fn log(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    for (given, name) in [
        (a.group.is_some(), "--group"),
        (a.base.is_some(), "--base"),
        (a.sdlc, "--sdlc"),
    ] {
        if given {
            return Err(Fatal::Usage(format!("`log` has no {name} option")));
        }
    }
    let cfg = repo.load_config()?;
    warn_pin(repo, &cfg);
    sdlc::log(repo, &cfg, a.since.as_deref(), a.json)
}

/// `skill list` and `skill show <name>` (ADR 0011, D4 and D10). The text of a
/// skill is a constant of the binary, so `show` reads no file. `list` reads
/// `spec-dna.toml`, if the project has one, for the state of each skill.
fn skill(cwd: &std::path::Path, a: &Args) -> Result<u8, Fatal> {
    match a.positional.first().map(String::as_str) {
        Some("list") => {
            if a.positional.len() > 1 {
                return Err(Fatal::Usage("`skill list` takes no argument".into()));
            }
            // A directory outside a git working tree has no configuration.
            let on: Option<Vec<harness::Skill>> = match Repo::discover(cwd) {
                Ok(repo) if repo.config_path().is_file() => {
                    let cfg = repo.load_config()?;
                    warn_pin(&repo, &cfg);
                    Some(cfg.harness.map(|h| h.skills).unwrap_or_default())
                }
                _ => None,
            };
            skill_list(on.as_deref(), a.json);
            Ok(0)
        }
        Some("show") => {
            expect_args(a, 2, 2)?;
            let name = a.positional[1].as_str();
            let Some(sk) = harness::Skill::from_key(name) else {
                return Err(Fatal::Usage(format!(
                    "`{name}` is no skill of the workflow pack; use {}",
                    harness::skill_keys()
                )));
            };
            // A directory outside a project reads no configuration, so it gets the
            // default profile (design 0.8.0, D76 item 1).
            // The return states of `[harness]` change step 3 of `execute` (design
            // 0.8.2, D105), so the text is the text that `init` writes.
            let (profile, states) = match Repo::discover(cwd) {
                Ok(repo) if repo.config_path().is_file() => {
                    let cfg = repo.load_config()?;
                    let states = cfg.harness.as_ref().map(|h| h.states());
                    (cfg.profile, states.unwrap_or_default())
                }
                _ => (config::Profile::Standard, harness_text::States::Default),
            };
            let body = harness_text::body_with(sk, profile, &states);
            let body = body.trim_matches('\n');
            if a.json {
                println!(
                    "{}",
                    Obj::new()
                        .str("name", sk.key())
                        .str("kind", sk.kind().name())
                        .opt_str("stage", sk.stage().map(|s| s.name()))
                        .str("body", body)
                        .end()
                );
            } else {
                println!("{body}");
            }
            Ok(0)
        }
        _ => Err(Fatal::Usage(
            "`skill` needs a subcommand: `spec-dna skill list` or `spec-dna skill show <name>`"
                .into(),
        )),
    }
}

/// Prints the table of the 11 skills. `on` is the list of `[harness] skills`,
/// or `None` for a project with no configuration.
fn skill_list(on: Option<&[harness::Skill]>, json: bool) {
    let state = |s: harness::Skill| on.map(|l| if l.contains(&s) { "on" } else { "off" });
    let default = |s: harness::Skill| if s.default_on() { "on" } else { "off" };
    if json {
        let items = harness::Skill::ALL.iter().map(|&s| {
            Obj::new()
                .str("name", s.key())
                .str("kind", s.kind().name())
                .opt_str("stage", s.stage().map(|s| s.name()))
                .opt_str("state", state(s))
                .str("default", default(s))
                .end()
        });
        println!("{}", Obj::new().raw("skills", &json::array(items)).end());
        return;
    }
    for &s in &harness::Skill::ALL {
        println!(
            "{:<11} {:<5} {:<6} {:<3} {}",
            s.key(),
            s.kind().name(),
            s.stage().map_or("-", |s| s.name()),
            state(s).unwrap_or("-"),
            default(s)
        );
    }
}

/// `eval run [<id>...]`: the runner of the evals (`eval_run.rs`). `eval run`
/// spends money and runs the checks of the project, so a pin mismatch stops
/// it, as it stops `check` and `finish`.
fn eval(cwd: &std::path::Path, a: &Args) -> Result<u8, Fatal> {
    let sub = a.positional.first().map(String::as_str);
    if !matches!(sub, Some("run" | "pack" | "verdict" | "records")) {
        return Err(Fatal::Usage(
            "`eval` needs a subcommand: `spec-dna eval run [<id>...]`, `spec-dna eval run --ab <target>`, `spec-dna eval pack`, `spec-dna eval verdict` or `spec-dna eval records <result file>`"
                .into(),
        ));
    }
    if a.release && sub != Some("verdict") {
        return Err(Fatal::Usage(
            "--release is an option of `eval verdict`".into(),
        ));
    }
    if a.compare.is_some() && sub != Some("verdict") {
        return Err(Fatal::Usage(
            "--compare is an option of `eval verdict`".into(),
        ));
    }
    if sub == Some("records") {
        // `records` reads one file that can be outside the repository. It takes
        // no option, and it needs no configuration.
        let option = [
            a.json,
            a.runs.is_some(),
            a.min_pass_rate.is_some(),
            a.max_total_usd.is_some(),
            a.out.is_some(),
            a.isolate,
            a.ab,
            a.no_isolate,
            a.resume.is_some(),
            a.dry_run,
            a.release,
            a.arms.is_some(),
            a.harness.is_some(),
            a.compare.is_some(),
        ]
        .contains(&true);
        if a.positional.len() != 2 || option {
            return Err(Fatal::Usage(
                "`eval records` takes one result file and no option: `spec-dna eval records <result file>`"
                    .into(),
            ));
        }
        return eval_records::run(&a.positional[1]);
    }
    if sub != Some("run") {
        // `pack` and `verdict` take no option of `run`, and no argument.
        for (given, name) in [
            (a.runs.is_some(), "--runs"),
            (a.min_pass_rate.is_some(), "--min-pass-rate"),
            (a.max_total_usd.is_some(), "--max-total-usd"),
            (a.out.is_some(), "--out"),
            (a.isolate, "--isolate"),
            (a.ab, "--ab"),
            (a.no_isolate, "--no-isolate"),
            (a.resume.is_some(), "--resume"),
            (a.dry_run, "--dry-run"),
            (a.arms.is_some(), "--arms"),
            (a.harness.is_some(), "--harness"),
        ] {
            if given {
                return Err(Fatal::Usage(format!("{name} is an option of `eval run`")));
            }
        }
        if let Some(pair) = &a.compare {
            // `eval verdict --compare <treatment>,<control> <result file>...`
            // reads the files (D100), as `eval records` does, and needs no
            // project.
            if a.release || a.positional.len() < 2 {
                return Err(Fatal::Usage(
                    "`eval verdict --compare <treatment>,<control>` takes one or more result files of `eval run --arms` and no --release".into(),
                ));
            }
            return eval_compare_cmd(pair, &a.positional[1..], a.json);
        }
        if a.positional.len() > 1 {
            return Err(Fatal::Usage(format!(
                "`eval {}` takes no argument",
                a.positional[0]
            )));
        }
    }
    if a.release {
        // The table of the release is in the binary. It needs no project.
        return Ok(eval_release_cmd(a.json));
    }
    let repo = Repo::discover(cwd)?;
    let cfg = repo.load_config()?;
    match sub {
        Some("pack") => return eval_pack_cmd(&repo, &cfg, a.json),
        Some("verdict") => {
            warn_pin(&repo, &cfg);
            return eval_verdict_cmd(&repo, &cfg, a.json);
        }
        _ => {}
    }
    if !a.ab && a.arms.is_none() {
        if a.resume.is_some() {
            return Err(Fatal::Usage(
                "--resume is an option of `eval run --ab` and `eval run --arms`".into(),
            ));
        }
        if a.no_isolate && a.harness.is_none() {
            return Err(Fatal::Usage(
                "--no-isolate is an option of `eval run --ab`".into(),
            ));
        }
    }
    // The harness arms (D57) isolate the runs, so `--no-isolate` is a usage
    // error with them. The arm names are checked before the pin.
    let harness = match &a.harness {
        Some(name) => eval_run::HarnessArm::parse(name)?,
        None => eval_run::HarnessArm::Project,
    };
    if a.arms.is_some() {
        if a.ab {
            return Err(Fatal::Usage(
                "--arms and --ab exclude each other: --arms compares harness arms, and --ab compares a skill".into(),
            ));
        }
        if a.harness.is_some() {
            return Err(Fatal::Usage(
                "--arms and --harness exclude each other: --arms names its own arms".into(),
            ));
        }
        if a.min_pass_rate.is_some() {
            return Err(Fatal::Usage(
                "--min-pass-rate is not an option of `eval run --arms`; a run of --arms gives no pass rate".into(),
            ));
        }
    }
    if a.no_isolate && (a.arms.is_some() || a.harness.is_some()) {
        return Err(Fatal::Usage(
            "--no-isolate is not an option with --arms or --harness: they isolate the runs, so the settings of a person cannot reach an arm".into(),
        ));
    }
    if let Some(list) = &a.arms {
        let arms = eval_ab::parse_arms(list)?;
        if cfg.pin != VERSION {
            return Err(pin_mismatch(&cfg));
        }
        let mut ids = a.positional[1..].to_vec();
        ids.dedup();
        return eval_ab::run_arms(
            &repo,
            &cfg,
            &eval_ab::ArmsOpts {
                arms,
                ids,
                runs: a.runs,
                max_total_usd: a.max_total_usd,
                out: a.out.clone(),
                dry_run: a.dry_run,
                json: a.json,
                resume: a.resume.clone(),
            },
        );
    }
    if a.ab {
        if a.isolate && a.no_isolate {
            return Err(Fatal::Usage(
                "--isolate and --no-isolate exclude each other".into(),
            ));
        }
        let target = match a.positional.len() {
            2 => a.positional[1].clone(),
            n => {
                return Err(Fatal::Usage(format!(
                    "`eval run --ab` takes one target (a skill, `all`, `agents-line` or `accept`), got {}",
                    n - 1
                )));
            }
        };
        if a.min_pass_rate.is_some() {
            return Err(Fatal::Usage(
                "--min-pass-rate is not an option of `eval run --ab`; the verdict has its own rules".into(),
            ));
        }
        // The target and `SPEC_DNA_EVAL_BACKOFF` are checked before the pin.
        eval_ab::check_harness(&eval_ab::Target::parse(&target)?, harness)?;
        if cfg.pin != VERSION {
            return Err(pin_mismatch(&cfg));
        }
        return eval_ab::run(
            &repo,
            &cfg,
            &eval_ab::Opts {
                target,
                runs: a.runs,
                max_total_usd: a.max_total_usd,
                out: a.out.clone(),
                dry_run: a.dry_run,
                // `--ab` isolates the runs by default, so no setting, hook, MCP
                // server or `CLAUDE.md` of the person reaches a run.
                isolate: !a.no_isolate,
                json: a.json,
                resume: a.resume.clone(),
                harness,
                named: a.harness.is_some(),
            },
        );
    }
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    let mut ids = a.positional[1..].to_vec();
    ids.dedup();
    eval_run::run(
        &repo,
        &cfg,
        &eval_run::Opts {
            ids,
            runs: a.runs,
            min_pass_rate: a.min_pass_rate,
            max_total_usd: a.max_total_usd,
            out: a.out.clone(),
            dry_run: a.dry_run,
            // A harness arm isolates the runs (D57).
            isolate: a.isolate || a.harness.is_some(),
            json: a.json,
            harness,
            named: a.harness.is_some(),
        },
    )
}

/// `eval pack`: writes the evals of the pack and their fixtures
/// (`eval_pack.rs`).
fn eval_pack_cmd(repo: &Repo, cfg: &config::Config, json: bool) -> Result<u8, Fatal> {
    let table = cfg.evals.as_ref().ok_or_else(|| {
        Fatal::Config(
            "spec-dna.toml has no [evals] table, and `eval pack` needs it; add the table (docs/config.md)"
                .into(),
        )
    })?;
    warn_pin(repo, cfg);
    let w = eval_pack::write(repo, &table.dir, &eval_pack::all())?;
    if json {
        let list = |v: &[String]| {
            json::array(v.iter().map(|p| {
                let mut s = String::new();
                json::string(&mut s, p);
                s
            }))
        };
        println!(
            "{}",
            Obj::new()
                .raw("written", &list(&w.written))
                .raw("kept", &list(&w.kept))
                .end()
        );
        return Ok(0);
    }
    for p in &w.written {
        println!("wrote {p}");
    }
    for p in &w.kept {
        println!("kept {p}");
    }
    println!(
        "eval pack: {} files written, {} kept, in {}/pack",
        w.written.len(),
        w.kept.len(),
        table.dir
    );
    Ok(0)
}

/// `eval verdict --release`: the table of the release (`verdict::RELEASE`),
/// one line for each name that has a row. It reads no file and starts no agent.
fn eval_release_cmd(json: bool) -> u8 {
    if json {
        println!("{}", verdict::release_json(verdict::RELEASE));
    } else {
        for row in verdict::RELEASE {
            println!("{}", verdict::release_line(row));
        }
    }
    0
}

/// `eval verdict --compare <treatment>,<control> <result file>...` (D59,
/// D100): the verdict of 2 arms of one or more results of `eval run --arms`.
/// It reads the files, joins them by the eval and the number of the run, and
/// starts no agent. A name that is not 2 arms of the files is a usage error
/// (exit code 2). A file that is no result of `--arms`, and a run of one eval
/// in one arm that 2 files hold, are configuration errors (exit code 3). Files
/// of different versions of Claude Code give a note on the standard error.
fn eval_compare_cmd(pair: &str, paths: &[String], json: bool) -> Result<u8, Fatal> {
    let (treatment, control) = match pair.split_once(',') {
        Some((t, c)) if !t.is_empty() && !c.is_empty() && !c.contains(',') => (t, c),
        _ => {
            return Err(Fatal::Usage(format!(
                "--compare: `{pair}` is not 2 arm names; use `<treatment>,<control>`"
            )));
        }
    };
    // The same name twice is a usage error, so it comes before the file.
    if treatment == control {
        return Err(Fatal::Usage(format!(
            "--compare: `{treatment}` is named twice; give 2 different arms"
        )));
    }
    let mut files = Vec::new();
    for file in paths {
        let bytes = std::fs::read(file).map_err(|e| {
            Fatal::Config(format!("eval verdict: cannot read `{file}` ({})", e.kind()))
        })?;
        files.push((file.clone(), bytes));
    }
    let c = verdict::compare(&files, treatment, control).map_err(|e| match e {
        verdict::CompareError::Usage(m) => Fatal::Usage(m),
        verdict::CompareError::NotArms(file) => Fatal::Config(format!(
            "eval verdict: `{file}` is no result of `eval run --arms`"
        )),
        verdict::CompareError::Joined(m) => Fatal::Config(m),
    })?;
    for note in &c.notes {
        eprintln!("spec-dna: note: {note}");
    }
    if json {
        println!("{}", verdict::comparison_json(&c));
    } else {
        for line in verdict::comparison_text(&c) {
            println!("{line}");
        }
    }
    Ok(0)
}

/// `eval verdict`: the verdict of each skill and of `agents-line`. It reads
/// the result files of the working tree and the table of the release
/// (`verdict.rs`), and it starts no agent.
fn eval_verdict_cmd(repo: &Repo, cfg: &config::Config, json: bool) -> Result<u8, Fatal> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(ev) = &cfg.evals {
        let folder = format!("{}/{}", ev.dir, evals::RESULTS);
        if let Ok(read) = std::fs::read_dir(repo.root.join(&folder)) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !verdict::is_result_name(&name) || !entry.path().is_file() {
                    continue;
                }
                if let Ok(bytes) = std::fs::read(entry.path()) {
                    files.push((format!("{folder}/{name}"), bytes));
                }
            }
        }
    }
    let rows: Vec<(&str, verdict::Resolved)> = verdict::names()
        .into_iter()
        .map(|n| (n, verdict::resolve(n, &files)))
        .collect();
    let word = |r: &verdict::Resolved| r.verdict.map_or("unmeasured", verdict::Verdict::name);
    if json {
        let items = rows.iter().map(|(n, r)| {
            let (source, file) = match &r.source {
                verdict::Source::Project(f) => (Some("project"), Some(f.as_str())),
                verdict::Source::Release => (Some("release"), None),
                verdict::Source::None => (None, None),
            };
            Obj::new()
                .str("name", n)
                .str("verdict", word(r))
                .opt_str("source", source)
                .opt_str("file", file)
                .bool("below_floor", r.below_floor)
                .end()
        });
        println!("{}", Obj::new().raw("verdicts", &json::array(items)).end());
        return Ok(0);
    }
    for (n, r) in &rows {
        let source = match &r.source {
            verdict::Source::Project(f) => format!("project {f}"),
            verdict::Source::Release => "release".to_string(),
            verdict::Source::None => "-".to_string(),
        };
        let floor = if r.below_floor {
            " (below the floor)"
        } else {
            ""
        };
        println!("{n} {} {source}{floor}", word(r));
    }
    Ok(0)
}

/// `stats --sdlc [--group <name>]`: the indicators of the playbook
/// (`sdlc.rs`). `stats --order [--list]`: the order of the corpus
/// (`order.rs`).
fn stats(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 0, 0)?;
    if a.sdlc == a.order {
        return Err(Fatal::Usage(
            "`stats` needs --sdlc or --order, not both: `spec-dna stats --sdlc [--group <name>]` prints the indicators of the playbook, and `spec-dna stats --order [--list]` prints how ordered the corpus is"
                .into(),
        ));
    }
    if a.list && !a.order {
        return Err(Fatal::Usage(
            "--list is an option of `stats --order`".into(),
        ));
    }
    if a.group.is_some() && a.order {
        return Err(Fatal::Usage("`stats --order` has no --group option".into()));
    }
    for (given, name) in [(a.since.is_some(), "--since"), (a.base.is_some(), "--base")] {
        if given {
            return Err(Fatal::Usage(format!("`stats` has no {name} option")));
        }
    }
    if a.order {
        let (cfg, c) = load_head(repo, a)?;
        let order = order::measure(&cfg, &c, &context::reader(&c, &repo.root));
        print!(
            "{}",
            if a.json {
                order.json(a.list)
            } else {
                order.text(a.list)
            }
        );
        return Ok(0);
    }
    let cfg = repo.load_config()?;
    warn_pin(repo, &cfg);
    let group = a
        .group
        .as_deref()
        .map(|g| group_areas(&cfg, g).map(|areas| (g, areas)))
        .transpose()?;
    sdlc::stats(repo, &cfg, group, a.json)
}

/// Finishes a change: the plan, then the write (`finish.rs`).
fn finish(repo: &Repo, a: &Args) -> Result<u8, Fatal> {
    expect_args(a, 1, 1)?;
    let slug = a.positional[0].as_str();
    if !finish::valid_slug(slug) {
        return Err(Fatal::Usage(format!(
            "`{slug}` is not the name of a change; give the folder name of the change, with no `/`"
        )));
    }
    let cfg = repo.load_config()?;
    if cfg.pin != VERSION {
        return Err(pin_mismatch(&cfg));
    }
    // The base needs no policy: `finish` stops whatever the policy is.
    let base_rev =
        lifecycle::merge_base_of(&repo.git, a.base.as_deref(), cfg.change_base.as_deref())
            .map_err(Fatal::Config)?;
    let folder = lifecycle::intent_dirs(&cfg)
        .iter()
        .map(|d| format!("{d}/{slug}"))
        .find(|f| repo.root.join(f).is_dir())
        .ok_or_else(|| {
            Fatal::NotFound(format!(
                "no folder `<intent folder>/{slug}` for the change `{slug}`"
            ))
        })?;
    // The folder must be tracked and equal to HEAD: `finish` deletes it, and
    // git must keep what it deletes.
    let precondition = |reason: String| {
        report_stop(
            slug,
            a,
            &finish::Stop {
                step: 0,
                reason,
                diags: Vec::new(),
            },
        )
    };
    let prefix = format!("{folder}/");
    if repo.head_commit().is_none() {
        return Ok(precondition("the repository has no commit".to_string()));
    }
    let tracked: Vec<String> = repo
        .git
        .ls_files()
        .map_err(Fatal::Io)?
        .into_iter()
        .map(|e| e.0)
        .filter(|p| p.starts_with(&prefix))
        .collect();
    if tracked.is_empty() {
        return Ok(precondition(format!(
            "git tracks no file of the folder `{folder}`; commit the change first"
        )));
    }
    // Each path that differs from HEAD, tracked or not.
    let differs: Vec<String> = repo
        .git
        .diff_paths("HEAD", true)
        .map_err(Fatal::Io)?
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    let dirty: Vec<&String> = differs.iter().filter(|p| p.starts_with(&prefix)).collect();
    if !dirty.is_empty() {
        return Ok(precondition(format!(
            "the folder `{folder}` differs from HEAD (an edit that is not committed, or a file that git does not track): {}; commit or remove them first",
            dirty
                .iter()
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    // The trees: the working tree, and the lifecycle base if git names it.
    let head_snap = Snapshot::worktree(repo, &repo::root_paths(&cfg), true)?;
    let base_snap = base_rev
        .as_deref()
        .map(|r| Snapshot::at(repo, r))
        .transpose()?;
    let mut snaps: Vec<&Snapshot> = vec![&head_snap];
    snaps.extend(base_snap.as_ref());
    let mut loaded = repo::load(repo, &cfg, &snaps, !a.no_cache, false)?;
    let base = if base_snap.is_some() {
        Some(loaded.corpora.remove(1))
    } else {
        None
    };
    let mut head = loaded.corpora.remove(0);
    head.covers = evidence::load(repo, &cfg, None, true)?;
    // Step 5.1: the test reports, when `[evidence] reports` is set and a report
    // code is on.
    let reads = if accept::reports_on(&cfg) {
        let r = report::read(repo, &cfg)?;
        evidence::bind_covers(&repo.root, &mut head.covers, &r);
        Some(r)
    } else {
        None
    };
    let diff = base_rev
        .as_deref()
        .map(|r| lifecycle::Diff::read(&repo.git, r, true))
        .transpose()
        .map_err(Fatal::Io)?;
    // A file that is not valid UTF-8 gives its lossy text to the plan, and its
    // path goes to `bad_utf8`. The plan only builds the list of writes, so it
    // changes no file. The stop below names each such file that the plan read,
    // and not only the first one. A run with valid files adds no read.
    let bad_utf8: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
    let read = |p: &str| match mv::read(repo, p) {
        Ok(text) => Ok(text),
        Err(e) => match std::fs::read(repo.root.join(p)) {
            Ok(bytes) if std::str::from_utf8(&bytes).is_err() => {
                bad_utf8.borrow_mut().push(p.to_string());
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            }
            _ => Err(e.message().to_string()),
        },
    };
    let exists = |p: &str| repo.root.join(p).exists();
    let path_problem = |p: &str| finish::path_problem(&repo.root, p);
    // Steps 5.2 and 5.5: the facts of the acceptance record, read with git.
    let facts = match change::collect(&head).iter().find(|c| c.dir == folder) {
        Some(ch) => acceptance::finish_facts(
            repo,
            &cfg,
            ch,
            &head,
            base.as_ref(),
            base_rev.as_deref(),
            diff.as_ref(),
        )?,
        None => None,
    };
    // The note of the local tip of the base (change `finish-merged-work`, rule 8).
    // It stops nothing, so it comes before each result of the plan.
    if let (Some(f), Some(rev)) = (&facts, base_rev.as_deref())
        && let Some(ch) = change::collect(&head).iter().find(|c| c.dir == folder)
        && let Some(note) =
            acceptance::finish_tip_note(repo, &cfg, f, ch, &head, (a.base.as_deref(), rev))
                .map_err(Fatal::Io)?
    {
        eprintln!("note: {note}");
    }
    // The note of the drift of the proof (SD944). It stops nothing. The binds of
    // the reports are in `head`, so the note needs the reports. It is off only
    // where SD944 is off for the project and for each root.
    if reads.is_some()
        && !cfg.is_off(diag::Code::ProofDrifted)
        && let Some(f) = &facts
        && let acceptance::RecordFile::Text(text) = &f.record
        && let Ok(rec) = record::Record::parse(text)
        && let changes = change::collect(&head)
        && let Some(ch) = changes.iter().find(|c| c.dir == folder)
    {
        let cases = reads.as_ref().map_or(&[][..], |r| &r.cases[..]);
        let now = accept::proof_entries(
            &cfg,
            ch,
            &head,
            base.as_ref(),
            diff.as_ref(),
            &changes,
            cases,
        );
        let at = format!("{folder}/{}", record::FILE_NAME);
        for (_, m) in accept::proof_drift(&rec, &now, &at) {
            eprintln!("note: {m}");
        }
    }
    let accept_on = acceptance::need_on(&cfg, &repo.git, base_rev.as_deref()).map_err(Fatal::Io)?;
    // The roll-up compares with the tree before the commit that added the plan
    // (design 0.8.0, D54). A project with no roll-up document reads no such tree.
    let pre_plan = if head.docs.iter().any(rollup::is_rollup) {
        let plan = change::collect(&head)
            .into_iter()
            .find(|c| c.dir == folder)
            .and_then(|c| c.plan);
        let rev = plan.and_then(|p| {
            let path = &head.docs[p.doc as usize].path;
            let in_base = base.as_ref().is_some_and(|b| b.by_path.contains_key(path));
            finish::pre_plan_rev(&repo.git, path, base_rev.as_deref(), in_base)
        });
        match rev {
            Some(rev) => {
                let snap = Snapshot::at(repo, &rev)?;
                let mut loaded = repo::load(repo, &cfg, &[&snap], !a.no_cache, false)?;
                Some(loaded.corpora.remove(0))
            }
            None => None,
        }
    } else {
        None
    };
    // The delta at the newest approval commit of the spec in the history (ADR 0057).
    let approved_spec = base_rev.as_deref().and_then(|rev| {
        let spec = change::collect(&head)
            .into_iter()
            .find(|c| c.dir == folder)?
            .spec?;
        approval::text_at_last_approval(&repo.git, rev, &head.docs[spec.doc as usize].path)
    });
    // The approved plan of step 0: a task that the branch deleted stays open.
    let approved = match base.as_ref() {
        Some(base) => {
            let newest = change::collect(&head)
                .into_iter()
                .find(|c| c.dir == folder)
                .map(|c| c.tasks(&head))
                .unwrap_or_default();
            let branch = (cfg.change_approval == config::Approval::Branch)
                .then_some(base_rev.as_deref())
                .flatten()
                .filter(|rev| {
                    lifecycle::may_lose_a_task(&cfg, &repo.git, rev, base, &newest, &folder)
                })
                .map(|rev| approval::Branch::read(&cfg, &repo.git, rev, base, &head));
            lifecycle::approved_tasks(&cfg, &repo.git, base, branch.as_ref(), &folder)
        }
        None => Vec::new(),
    };
    let cx = finish::Ctx {
        approved: &approved,
        config: &cfg,
        head: &head,
        base: base.as_ref(),
        diff: diff.as_ref(),
        folder: &folder,
        folder_files: &tracked,
        read: &read,
        exists: &exists,
        path_problem: &path_problem,
        reports: reads.as_ref(),
        acceptance: facts.as_ref(),
        accept_on,
        holds: &a.hold_ids,
        pre_plan: pre_plan.as_ref(),
        approved_spec: approved_spec.as_ref(),
    };
    let planned = finish::plan(&cx);
    let mut bad = bad_utf8.take();
    if !bad.is_empty() {
        bad.sort();
        bad.dedup();
        return Err(mv::not_utf8_all(&bad));
    }
    let plan = match planned {
        Ok(p) => p,
        Err(finish::Failure::Stop(s)) => return Ok(report_stop(slug, a, &s)),
        Err(finish::Failure::NoBase) => {
            return Err(Fatal::Config(format!(
                "the change `{slug}` is `accepted`, and `finish` compares its delta with the base tree; {}",
                lifecycle::no_base_note(&cfg, &repo.git, a.base.as_deref())
            )));
        }
        Err(finish::Failure::Io(m)) => return Err(Fatal::Io(m)),
        Err(finish::Failure::Usage(m)) => return Err(Fatal::Usage(m)),
    };
    // `finish` stages each file that it writes. An edit of the author in such a
    // file, not committed, would go into the same stage.
    let edited: Vec<&str> = plan
        .writes
        .iter()
        .filter(|w| w.old.is_some() && differs.contains(&w.path))
        .map(|w| w.path.as_str())
        .collect();
    if !edited.is_empty() {
        return Ok(precondition(format!(
            "`finish` would write {}, and the file has an edit that is not committed; `finish` stages the file, so commit or stash the edit first",
            edited
                .iter()
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    // Before any write: the folder is still there for the person to read.
    let names = finish::folder_names(&repo.git, &head, &folder, true).map_err(Fatal::Io)?;
    if !names.is_empty() {
        eprintln!(
            "warning: {} line(s) in files that are no documents name the folder `{folder}`, which `finish` deletes (`check` reports a line of a tracked file as SD906, where that code is on); edit each one:",
            names.len()
        );
        for (path, line) in &names {
            eprintln!("  {path}:{line}");
        }
    }
    if !a.dry_run {
        finish::write_plan(&repo.root, &repo.git, &plan).map_err(|e| Fatal::Io(e.message))?;
    }
    let lessons = finish::lessons_note(cfg.profile);
    let carried = facts.as_ref().map_or(Vec::new(), |f| f.ack.carried.clone());
    report_finish(slug, &folder, a, &plan, &cfg.pin, lessons, &carried);
    Ok(0)
}

/// The report of a plan that no step stopped, written or not (`--dry-run`).
fn report_finish(
    slug: &str,
    folder: &str,
    a: &Args,
    plan: &finish::Plan,
    pin: &str,
    lessons: Option<&str>,
    carried: &[(usize, Vec<String>)],
) {
    let diff_of = |w: &finish::Write| init::unified_diff(&w.path, w.old.as_deref(), &w.new, false);
    if a.json {
        let writes = plan.writes.iter().map(|w| {
            Obj::new()
                .str("path", &w.path)
                .str("action", "write")
                .str("diff", &diff_of(w))
                .end()
        });
        let removes = plan.removes.iter().map(|p| {
            Obj::new()
                .str("path", p)
                .str("action", "remove")
                .str("diff", "")
                .end()
        });
        let mut o = Obj::new()
            .str("slug", slug)
            .bool("ok", true)
            .bool("dry_run", a.dry_run)
            .num("step", 6)
            .raw("diagnostics", "[]")
            .raw("files", &json::array(writes.chain(removes)));
        // A project of 0.7.1 with no deviation sees the output of 0.7.1.
        if finish::emits_deviations(pin, plan.deviations.len()) {
            o = o.raw(
                "deviations",
                &json::array(plan.deviations.iter().map(|d| {
                    let mut o = Obj::new()
                        .str("id", &d.id)
                        .str("kind", &d.kind)
                        .str("text", &d.text)
                        .str("verdict", &d.verdict);
                    // Only when the record did not read: no verdict is an answer.
                    if d.unread {
                        o = o.str("record", "unread");
                    }
                    o.end()
                })),
            );
        }
        if let Some((n, r)) = plan.runs {
            o = o.raw(
                "acceptance_runs",
                &Obj::new().num("runs", n).num("rejected", r).end(),
            );
        }
        // A project with no roll-up document sees no new key.
        if let Some(rl) = &plan.rollup {
            let ids = |v: &[String]| {
                json::array(v.iter().map(|id| {
                    let mut s = String::new();
                    json::string(&mut s, id);
                    s
                }))
            };
            o = o.raw(
                "rollup",
                &Obj::new()
                    .raw("repinned", &ids(&rl.repinned))
                    .raw("held", &ids(&rl.held))
                    .raw(
                        "stale",
                        &json::array(
                            rl.stale
                                .iter()
                                .map(|s| Obj::new().str("id", &s.id).strs("pins", &s.pins).end()),
                        ),
                    )
                    .end(),
            );
        }
        println!(
            "{}",
            o.raw("hours", &plan.hours.json())
                .raw("actual", &plan.hours.actual_json())
                .end()
        );
        return;
    }
    let (add, change, remove) = plan.applied;
    for w in &plan.writes {
        if a.dry_run {
            print!("{}", diff_of(w));
        } else {
            println!("wrote {}", w.path);
        }
    }
    for p in &plan.removes {
        println!("{} {p}", if a.dry_run { "remove" } else { "removed" });
    }
    let lines = format!("{add} ADD, {change} CHANGE and {remove} REMOVE delta lines");
    if a.dry_run {
        println!(
            "spec-dna finish `{slug}` (dry run): it would apply {lines}, write {} files and delete the folder `{folder}` ({} files); nothing changed",
            plan.writes.len(),
            plan.removes.len()
        );
    } else {
        println!(
            "spec-dna finish `{slug}`: applied {lines}, wrote {} files and deleted the folder `{folder}` ({} files). `finish` staged the paths with `git add`. Read the diff, then commit it in the pull request of the code or in a pull request of its own",
            plan.writes.len(),
            plan.removes.len()
        );
    }
    for note in &plan.notes {
        eprintln!("note: {note}");
    }
    // Only after a write, so the note comes once for each change.
    if let (false, Some(note)) = (a.dry_run, lessons) {
        eprintln!("note: {note}");
    }
    // The roll-up (design 0.8.0, D54): the documents that the delta made due.
    if let Some(rl) = &plan.rollup {
        let (re, held) = if a.dry_run {
            ("would re-pin", "would hold")
        } else {
            ("re-pinned", "held")
        };
        for id in &rl.repinned {
            println!("roll-up: {re} {id} (the change edited its text)");
        }
        for id in &rl.held {
            println!("roll-up: {held} {id} (--holds)");
        }
        for s in &rl.stale {
            println!(
                "roll-up: stale {0} ({1}); edit it and run spec-dna refresh {0}, or run spec-dna refresh {0} --holds",
                s.id, s.detail
            );
        }
    }
    // `finish` makes no commit, so the person or the agent that commits writes
    // the line in the message.
    for (id, value) in &plan.hours.invalid {
        println!(
            "note: the task `{id}` has the value \"{value}\" in `Hours:`, which is no number of hours and no range; no total"
        );
    }
    for (id, value) in &plan.hours.actual_invalid {
        println!(
            "note: the task `{id}` has the value \"{value}\" in `Actual:`, which is no number of hours; no actual total"
        );
    }
    match plan.hours.actual_missing.as_slice() {
        [] => {}
        [id] => {
            println!("note: the done task `{id}` has no `Actual:`; the actual total leaves it out")
        }
        ids => {
            let list: Vec<String> = ids.iter().map(|i| format!("`{i}`")).collect();
            println!(
                "note: the done tasks {} have no `Actual:`; the actual total leaves them out",
                list.join(", ")
            );
        }
    }
    match plan.hours.missing.as_slice() {
        [] => {}
        [id] => println!("note: the task `{id}` has no `Hours:`; the total leaves it out"),
        ids => {
            let list: Vec<String> = ids.iter().map(|i| format!("`{i}`")).collect();
            println!(
                "note: the tasks {} have no `Hours:`; the total leaves them out",
                list.join(", ")
            );
        }
    }
    if let Some(line) = plan.hours.line() {
        println!("{line}");
        println!(
            "add this line to the commit message of the change; keep it in the squash message"
        );
    }
    // The records of the branch (design 0.8.0, D74 item 7): the merge acknowledges
    // the runs, as it acknowledges a deviation.
    if let Some((n, r)) = plan.runs {
        println!("Acceptance runs: {n}, {r} rejected");
        println!(
            "add this line to the commit message of the change; the merge of the pull request acknowledges the runs"
        );
    }
    // Step 5.3: the `[[deviation]]` entries of the record, with their verdicts.
    // In 0.8.0 the merge of the pull request acknowledges them.
    if !plan.deviations.is_empty() {
        println!("Deviations: {}", plan.deviations.len());
        if plan.deviations.iter().any(|d| d.unread) {
            println!("the record did not read, so the items of the plan have no verdict");
        }
        for d in &plan.deviations {
            // A text of the record can have more than one line.
            let text = d.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if d.unread {
                println!("- {} ({}): {}", d.id, d.kind, text);
            } else {
                println!("- {} ({}), {}: {}", d.id, d.kind, d.verdict, text);
            }
        }
        if plan.ack_branch {
            println!(
                "an approver acknowledged the deviations in `acknowledged-by` (`spec-dna approve {slug} acceptance`)"
            );
            // D139: a base follow-up carried the acknowledgement. The walk of the
            // commits found each carry, and a later change of the record that took
            // an entry away took it from the carry too.
            for (n, list) in carried.iter().filter(|(_, l)| !l.is_empty()) {
                println!(
                    "follow-up {n} (base) carried the acknowledgement of {}",
                    list.join(", ")
                );
            }
        } else {
            println!("the merge of the pull request acknowledges the deviations");
        }
    }
}

fn report_move(m: &mv::Moved, json: bool) {
    if json {
        let mut o = Obj::new()
            .str("kind", m.kind)
            .str("from", &m.from)
            .str("to", &m.to)
            .str("alias", &m.alias)
            .strs("files", &m.files);
        if let Some(st) = &m.stub {
            o = o.str("stub", st);
        }
        if m.kind == "document" || m.kind == "type" {
            o = o.opt_str("alias_dropped", m.alias_dropped.as_deref());
        }
        if let Some(t) = &m.new_type {
            o = o.str("type", t).strs("lines", &m.changes);
        }
        // A project with no summary, or a move that changes no pin, adds no key.
        if !m.summaries.is_empty() {
            o = o.strs("summaries", &m.summaries);
        }
        if let Some(s) = &m.split {
            let (hashes, ids, decisions) = s.preserved;
            o = o
                .str("path", &s.to_path)
                .str("type", s.to_type.name())
                .bool("created", s.created)
                .num("requirements", s.moved.len())
                .num("sections", s.sections)
                .strs("section_aliases", &s.section_aliases)
                .num("companion_rows", s.companion_rows)
                .num("pointers", s.pointers)
                .strs("supersede_candidates", &s.supersede_candidates)
                .raw(
                    "preserved",
                    &Obj::new()
                        .num("hashes", hashes)
                        .num("ids", ids)
                        .num("decisions", decisions)
                        .end(),
                );
        }
        println!("{}", o.end());
        return;
    }
    match &m.split {
        _ if m.kind == "type" => {
            if m.from == m.to {
                println!("changed the type of {}", m.from);
            } else {
                println!(
                    "changed the type and moved {} -> {} (alias kept: {})",
                    m.from, m.to, m.alias
                );
            }
        }
        Some(s) if m.kind == "split" && s.moved.is_empty() => {
            let (hashes, ids, decisions) = s.preserved;
            println!(
                "moved {} section{} to {} ({}, {}{})",
                s.sections,
                if s.sections == 1 { "" } else { "s" },
                m.to,
                s.to_path,
                s.to_type.name(),
                if s.created { ", new document" } else { "" }
            );
            println!(
                "preservation check: {hashes} requirement hashes unchanged, {ids} ids resolve, {decisions} accepted decisions unchanged"
            );
        }
        Some(s) if m.kind == "split" => {
            let (hashes, ids, decisions) = s.preserved;
            let fresh = s.moved.len() - s.aliases.len();
            println!(
                "moved {} requirements{} to {} ({}{}); {}",
                s.moved.len(),
                if s.sections > 0 {
                    format!(" in {} sections", s.sections)
                } else {
                    String::new()
                },
                m.to,
                s.to_path,
                if s.created { ", new document" } else { "" },
                match fresh {
                    0 => "every old id stays as an alias".to_string(),
                    _ if fresh == s.moved.len() => {
                        "no alias, because the keys are new in this change".to_string()
                    }
                    _ => format!(
                        "{} old ids stay as aliases; {fresh} keys are new in this change and get no alias",
                        s.aliases.len()
                    ),
                }
            );
            println!(
                "preservation check: {hashes} requirement hashes unchanged, {ids} ids resolve, {decisions} accepted decisions unchanged"
            );
        }
        _ if m.alias.is_empty() => println!(
            "moved {} {} -> {} (no alias: the key is new in this change)",
            m.kind, m.from, m.to
        ),
        _ => {
            let dropped = m
                .alias_dropped
                .as_ref()
                .map_or(String::new(), |a| format!(" (alias dropped: {a})"));
            println!(
                "moved {} {} -> {} (alias kept: {}){dropped}",
                m.kind, m.from, m.to, m.alias
            );
        }
    }
    for line in &m.changes {
        println!("{line}");
    }
    if let Some(s) = &m.split {
        if !s.section_aliases.is_empty() {
            println!(
                "{} section ids stay as aliases in {}",
                s.section_aliases.len(),
                s.to_path
            );
        }
        if s.companion_rows > 0 {
            println!(
                "moved {} companion rows with the requirements",
                s.companion_rows
            );
        }
        if s.pointers > 0 {
            println!(
                "left a one-line pointer in place of each of the {} moved sections",
                s.pointers
            );
        }
        if !s.supersede_candidates.is_empty() {
            println!(
                "candidates for a superseding decision (the moved amendments state a requirement, a BCP 14 keyword or a status word; spec-dna writes no decision): {}",
                s.supersede_candidates.join(", ")
            );
        }
        if s.created {
            println!("new file: {} (not yet added to git)", s.to_path);
        }
    }
    if let Some(st) = &m.stub {
        println!(
            "left a stub at {st} (`moved-to: {}`) for tools that read the old path; it has no id and no budget",
            m.to
        );
    }
    // The roll-up (design 0.8.0, D54): the move wrote no pin.
    if !m.summaries.is_empty() {
        println!(
            "roll-up: the move changes the frontier of {}; the move wrote no pin. Read each one, edit its text if its meaning changes, then run `spec-dna refresh <id>` (or `spec-dna refresh <id> --holds` if the text still holds); `spec-dna check` shows what each one needs",
            m.summaries.join(", ")
        );
    }
}

fn transcript(cwd: &std::path::Path, a: &Args) -> Result<u8, Fatal> {
    if a.positional.is_empty() {
        return Err(Fatal::Usage(
            "`transcript` needs a transcript file or directory".into(),
        ));
    }
    if !a.cost && (a.change.is_some() || a.prices.is_some()) {
        return Err(Fatal::Usage(
            "`--change` and `--prices` need `--cost`".into(),
        ));
    }
    if a.cost && !a.expect.is_empty() {
        return Err(Fatal::Usage(
            "`--expect` does not combine with `--cost`".into(),
        ));
    }
    let bad = |s: &&str| !transcript::is_change_name(s);
    if let Some(slug) = a.change.as_deref().filter(bad) {
        let why = if slug == transcript::UNASSIGNED {
            "it is the value of a session that no rule ties"
        } else {
            "one folder name, with no space and no leading `.`"
        };
        return Err(Fatal::Usage(format!(
            "--change: `{slug}` is not a name of a change: {why}"
        )));
    }
    let files = transcript::collect_files(&a.positional).map_err(Fatal::Usage)?;
    if a.cost {
        return transcript_cost(cwd, a, &files);
    }
    // Without a configured repository, the report has no document ids.
    let loaded = match Repo::discover(cwd) {
        Ok(repo) => match load_head(&repo, a) {
            Ok((_, c)) => Some((repo.root, c)),
            Err(Fatal::Config(_)) => None,
            Err(e) => return Err(e),
        },
        Err(Fatal::Config(_)) => None,
        Err(e) => return Err(e),
    };
    let expect: Vec<String> = a
        .expect
        .iter()
        .map(|x| match &loaded {
            Some((_, c)) => match c.resolve(x) {
                model::Res::Found(d, _, _) => c.docs[d as usize].id.clone(),
                _ => x.clone(),
            },
            None => x.clone(),
        })
        .collect();
    let mut analysis = transcript::Analysis::new(
        loaded.as_ref().map(|l| &l.1),
        loaded.as_ref().map(|l| l.0.as_path()),
    );
    transcript::read_files(&files, a.format.as_deref(), &mut analysis).map_err(Fatal::Usage)?;
    print!("{}", analysis.report(&expect, a.json));
    Ok(0)
}

/// `transcript --cost`: the list price of the transcripts in USD.
fn transcript_cost(
    cwd: &std::path::Path,
    a: &Args,
    files: &[(std::path::PathBuf, bool)],
) -> Result<u8, Fatal> {
    let prices = match &a.prices {
        Some(path) => {
            let bad = |e: String| Fatal::Usage(format!("--prices {path}: {e}"));
            let text = std::fs::read_to_string(cwd.join(path)).map_err(|e| bad(e.to_string()))?;
            prices::Prices::read(&text).map_err(bad)?
        }
        None => prices::Prices::built_in(),
    };
    // Without a configured repository, no advisor model gives a lower limit.
    let configured =
        match Repo::discover(cwd).and_then(|repo| repo.load_config().map(|cfg| (repo, cfg))) {
            Ok(found) => Some(found),
            Err(Fatal::Config(_)) => None,
            Err(e) => return Err(e),
        };
    if let Some((repo, cfg)) = &configured {
        warn_pin(repo, cfg);
    }
    let advisor = configured.as_ref().and_then(|(_, cfg)| advisor_model(cfg));
    let root = configured.as_ref().map(|(repo, _)| repo.root.as_path());
    let mut analysis = transcript::Analysis::new(None, root);
    if let Some((_, cfg)) = &configured {
        analysis.set_intent_dirs(lifecycle::intent_dirs(cfg));
    }
    transcript::read_files(files, a.format.as_deref(), &mut analysis).map_err(Fatal::Usage)?;
    // Without a configured repository, no session has a change.
    let ties = match &configured {
        Some((repo, cfg)) => {
            let mut candidates = analysis.slug_candidates();
            candidates.extend(a.change.clone());
            let mut ties = change_ties(repo, cfg, &candidates)?;
            ties.forced = a.change.clone().filter(|c| ties.known.contains(c));
            change_facts(repo, cfg, a, &mut ties)?;
            ties
        }
        None => transcript::Ties::default(),
    };
    if let (Some(slug), None) = (&a.change, &ties.forced) {
        return Err(Fatal::NotFound(format!(
            "--change: `{slug}` names no change of the repository"
        )));
    }
    let report = analysis.cost(
        &transcript::CostInput {
            prices: &prices,
            ties: &ties,
            advisor: advisor.as_deref(),
        },
        a.json,
    );
    print!("{}", report.out);
    if let Some(note) = report.note {
        eprintln!("{note}");
    }
    Ok(0)
}

/// The changes of the repository that `transcript --cost` can name: the
/// change folders of the head tree, the archive files, and each of
/// `candidates` that `log` lists. A change folder is a folder of the `intent`
/// layer with `intent.md`, `spec.md` or `plan.md`. A record is read as `check`
/// reads it: at most `acceptance::READ_LIMIT` bytes, and through no link. A
/// session that is the acceptor, or the follow-up, of 2 changes gets the first one, in the order
/// of the folders and then of the archive files.
fn change_ties(
    repo: &Repo,
    cfg: &config::Config,
    candidates: &std::collections::BTreeSet<String>,
) -> Result<transcript::Ties, Fatal> {
    // The names in a folder, sorted.
    let names = |dir: &str| {
        let mut names: Vec<String> = std::fs::read_dir(repo.root.join(dir))
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    };
    let read = |path: &str| -> Result<Option<String>, Fatal> {
        let got = repo.git.head_file_checked(path, acceptance::READ_LIMIT);
        Ok(match got.map_err(Fatal::Io)? {
            git::Limited::Bytes(b) => Some(String::from_utf8_lossy(&b).into_owned()),
            _ => None,
        })
    };
    // True if the entry is no link and has the type that `is` tests.
    let entry = |path: &str, is: fn(&std::fs::Metadata) -> bool| {
        std::fs::symlink_metadata(repo.root.join(path)).is_ok_and(|m| is(&m))
    };
    let mut ties = transcript::Ties::default();
    // A name of a change is the only text of a record that can reach the report.
    let mut add = |slug: &str, record: Option<String>| {
        if !transcript::is_change_name(slug) {
            return;
        }
        ties.known.insert(slug.to_string());
        let record = record.and_then(|t| record::Record::parse(&t).ok());
        // An acceptor entry and a follow-up entry tie their session alike.
        // `agent` is `unknown` in each follow-up entry, so only the session ties.
        let acceptors = record.iter().flat_map(|r| &r.acceptors).map(|a| &a.session);
        let follow_ups = record
            .iter()
            .flat_map(|r| &r.follow_ups)
            .map(|u| &u.session);
        for session in acceptors.chain(follow_ups) {
            ties.sessions
                .entry(session.clone())
                .or_insert_with(|| slug.to_string());
        }
    };
    let dirs = lifecycle::intent_dirs(cfg);
    for dir in &dirs {
        for slug in names(dir) {
            let folder = format!("{dir}/{slug}");
            let artifacts = ["intent.md", "spec.md", "plan.md"];
            if entry(&folder, std::fs::Metadata::is_dir)
                && artifacts
                    .iter()
                    .any(|a| entry(&format!("{folder}/{a}"), std::fs::Metadata::is_file))
            {
                add(&slug, read(&format!("{folder}/{}", record::FILE_NAME))?);
            }
        }
    }
    for name in names(acceptance::ARCHIVE_DIR) {
        let path = format!("{}/{name}", acceptance::ARCHIVE_DIR);
        if name.ends_with(".toml")
            && let Some(text) = read(&path)?
        {
            add(&acceptance::archive_owner(&path, &text), Some(text));
        }
    }
    // The candidates are words of the transcripts. `ended_changes` compares
    // them with the paths that git gives, and puts none of them in a command.
    let missing: Vec<&String> = candidates
        .iter()
        .filter(|c| transcript::is_change_name(c) && !ties.known.contains(*c))
        .collect();
    if !missing.is_empty() && repo.head_commit().is_some() {
        for dir in &dirs {
            let folders: Vec<String> = missing.iter().map(|c| format!("{dir}/{c}")).collect();
            for change in sdlc::ended_changes(&repo.git, dir, &folders).map_err(Fatal::Io)? {
                if let Some((_, slug)) = change.folder.rsplit_once('/') {
                    ties.known.insert(slug.to_string());
                }
            }
        }
    }
    Ok(ties)
}

/// The facts of the changes that have a folder: their class, and the `Files`
/// patterns of each started change that has a plan. The plans are read as they
/// are in the working tree. A tree that cannot load gives no fact.
fn change_facts(
    repo: &Repo,
    cfg: &config::Config,
    a: &Args,
    ties: &mut transcript::Ties,
) -> Result<(), Fatal> {
    // The caller has the configuration and has warned about its pin, so this
    // loads the working tree only (`load_head` would warn a second time).
    let snap = Snapshot::worktree(repo, &repo::root_paths(cfg), true)?;
    let corpus = match repo::load(repo, cfg, &[&snap], !a.no_cache, false) {
        Ok(mut loaded) => loaded.corpora.remove(0),
        Err(Fatal::Config(_)) => return Ok(()),
        Err(e) => return Err(e),
    };
    for ch in change::collect(&corpus) {
        if !ties.known.contains(&ch.slug) {
            continue;
        }
        // A change with no intent has no class: its class is `unknown`.
        if ch.intent.is_some()
            && let Some(class) = ch.class_shown()
        {
            ties.classes.insert(ch.slug.clone(), class);
        }
        if ch.intent_status() == "accepted" && ch.plan.is_some() {
            ties.scopes
                .push((ch.slug.clone(), ch.scope_patterns(&corpus)));
        }
    }
    Ok(())
}

/// The model id that prices the advisor calls of a past session (ADR 0062). It
/// is the model that 0.10.4 used: the entry `advisor`, or `fable` when the file
/// has no entry. The level `none`, and the entry `none` or `inherit`, give
/// none.
fn advisor_model(cfg: &config::Config) -> Option<String> {
    let h = cfg.harness.as_ref()?;
    harness::model_id(h.written_advisor_model()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_of_the_advisor_entry_follows_its_form() {
        let at = |text: &str| advisor_line_of(text);
        // A key under `[harness.roles]`, bare or quoted, or a dotted key.
        assert_eq!(
            at("[harness.roles]\nverifier = {}\nadvisor = { x = 1 }\n"),
            3
        );
        assert_eq!(at("[harness.roles]\n\"advisor\" = { x = 1 }\n"), 2);
        assert_eq!(at("[harness.roles]\nadvisor.claude-code = \"opus\"\n"), 2);
        // The table form, bare or quoted.
        assert_eq!(
            at("[harness]\nlevel = \"lean\"\n\n[harness.roles.advisor]\nclaude-code = \"opus\"\n"),
            4
        );
        assert_eq!(
            at(
                "[harness]\nlevel = \"lean\"\n[harness.roles.\"advisor\"]\nclaude-code = \"opus\"\n"
            ),
            3
        );
        assert_eq!(
            at("\n[ harness.roles.'advisor' ]\nclaude-code = \"opus\"\n"),
            2
        );
        // The key `advisor` of the entry `acceptor` is another thing.
        assert_eq!(at("[harness.roles.acceptor]\nadvisor = true\n"), 1);
        // A dotted key of `[harness]` and an inline `roles` table: line 1.
        assert_eq!(
            at("[harness]\nroles.advisor = { claude-code = \"opus\" }\n"),
            1
        );
        assert_eq!(
            at("[harness]\nroles = { advisor = { claude-code = \"opus\" } }\n"),
            1
        );
    }

    /// The part of `docs/diagnostics.md` under the heading "Files that SD503
    /// counts", up to the next heading.
    fn sd503_section() -> &'static str {
        let doc = include_str!("../docs/diagnostics.md");
        let start = doc
            .find("### Files that SD503 counts")
            .expect("the section `Files that SD503 counts` is in docs/diagnostics.md");
        let rest = &doc[start + 4..];
        let end = rest.find("\n#").unwrap_or(rest.len());
        &rest[..end]
    }

    #[test]
    fn the_sd503_section_names_each_path_that_does_not_count() {
        let section = sd503_section();
        let mut paths: Vec<String> = vec![config::FILE_NAME.to_string()];
        paths.extend(adapters::PATHS.iter().map(|p| p.to_string()));
        paths.extend(init::HOOK_FILES.iter().map(|p| p.to_string()));
        paths.extend(harness::OLD_AGENT_PATHS.iter().map(|p| p.to_string()));
        paths.extend([
            harness::SETTINGS.to_string(),
            harness::TEAM_PAGE.to_string(),
            harness::REVIEW.to_string(),
        ]);
        // The agent files and the stage skills, with every role and skill on.
        let h = harness::Harness::new(harness::Level::Full);
        paths.extend(harness::generated_files(&h).into_iter().map(|g| g.path));
        paths.extend(harness::Skill::ALL.iter().map(|s| s.path()));
        paths.extend(harness::OLD_SKILL_PATHS.iter().map(|p| p.to_string()));
        // The starter files of the evals, with the folder `<dir>` of `[evals]`.
        paths.extend(evals::skeleton_paths("<dir>"));
        for p in &paths {
            assert!(
                harness::is_output_path(p)
                    || adapters::PATHS.contains(&p.as_str())
                    || init::HOOK_FILES.contains(&p.as_str())
                    || p == config::FILE_NAME
                    || p.starts_with("<dir>")
                    || p.ends_with("agent-evals.yml"),
                "`{p}` does not skip SD503 in the code"
            );
            assert!(
                section.contains(&format!("`{p}`")),
                "the section lacks `{p}`"
            );
        }
        // The 5 agent files of 0.6 are in the list, so a new one fails here.
        assert!(
            paths
                .iter()
                .filter(|p| p.starts_with(harness::AGENTS_DIR))
                .count()
                >= 8,
            "{paths:?}"
        );
    }
}
