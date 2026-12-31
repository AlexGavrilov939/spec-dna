//! Integration tests of `[[evidence.scope]]` (ADR 0060): the scope of a test
//! report, the scoped stamp, SD614 for a scoped report, and the output of
//! `evidence stamp` and `evidence run`.
//!
//! Each tree has 2 reports, `out/a.xml` and `out/b.xml`, and the folders
//! `src/a`, `src/b` and `src/c`. The reports are in `out/`, which git ignores.

mod common;

use common::*;

const SCOPES: &str = "\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"src/a/**\"]\n\n[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"src/b/**\"]\n";

fn config(scopes: &str) -> String {
    format!(
        "profile = \"standard\"\n\n[evidence]\nreports = [\"out/*.xml\"]\n{scopes}\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n"
    )
}

fn case(name: &str, file: &str) -> String {
    format!(
        "<testsuite tests=\"1\"><testcase classname=\"t.{name}\" name=\"ok\" file=\"{file}\"/></testsuite>"
    )
}

/// A committed tree with the 2 reports written and not yet stamped.
fn tree(scopes: &str) -> Repo {
    let r = Repo::with_config(&config(scopes));
    r.write(
        "docs/readme.md",
        "---\ntype: product\nstatus: active\n---\n# Doc\n",
    );
    r.write("src/a/x.py", "a = 1\n");
    r.write("src/b/y.py", "b = 1\n");
    r.write("src/c/z.py", "c = 1\n");
    r.write(".gitignore", "*.stamp\nout/\n");
    r.commit("base");
    r.write("out/a.xml", &case("a", "src/a/x.py"));
    r.write("out/b.xml", &case("b", "src/b/y.py"));
    r
}

fn stamp(r: &Repo) -> String {
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    out
}

/// The reports that SD614 names, and the whole output.
fn stale(r: &Repo) -> (Vec<String>, String) {
    let (_, out, err) = r.run(&["check", "--reports", "--all"]);
    let text = format!("{out}{err}");
    let paths = text
        .lines()
        .filter(|l| l.contains(" error SD614 "))
        .map(|l| l.split(':').next().unwrap().to_string())
        .collect();
    (paths, text)
}

fn stale_paths(r: &Repo) -> Vec<String> {
    stale(r).0
}

#[test]
fn an_edit_outside_the_scope_leaves_the_report_fresh() {
    let r = tree(SCOPES);
    stamp(&r);
    assert!(stale_paths(&r).is_empty());
    r.write("src/c/z.py", "c = 2\n");
    r.write(
        "docs/readme.md",
        "---\ntype: product\nstatus: active\n---\n# Doc 2\n",
    );
    assert!(stale_paths(&r).is_empty());
    // An edit inside the scope of b makes b stale, and a stays fresh.
    r.write("src/b/y.py", "b = 2\n");
    let (paths, text) = stale(&r);
    assert_eq!(paths, ["out/b.xml"], "{text}");
    assert!(text.contains("names the scoped tree"), "{text}");
    assert!(
        text.contains("1 path matched by [[evidence.scope]] #2"),
        "{text}"
    );
}

#[test]
fn an_added_a_removed_and_a_moved_file_change_the_set() {
    let r = tree(SCOPES);
    stamp(&r);
    // Add a file that the scope of a matches.
    r.write("src/a/n.py", "n = 1\n");
    r.git(&["add", "src/a/n.py"]);
    assert_eq!(stale_paths(&r), ["out/a.xml"]);
    stamp(&r);
    assert!(stale_paths(&r).is_empty());
    // Move it out of the scope: the report is stale, so the move hides nothing.
    r.git(&["mv", "src/a/n.py", "src/c/n.py"]);
    assert_eq!(stale_paths(&r), ["out/a.xml"]);
    stamp(&r);
    // Move it into the scope of b with git: b is stale.
    r.git(&["mv", "src/c/n.py", "src/b/n.py"]);
    assert_eq!(stale_paths(&r), ["out/b.xml"]);
    stamp(&r);
    // A rename inside the scope changes the paths.
    r.git(&["mv", "src/b/n.py", "src/b/m.py"]);
    assert_eq!(stale_paths(&r), ["out/b.xml"]);
    stamp(&r);
    // A removed file.
    r.git(&["rm", "-q", "-f", "src/b/m.py"]);
    assert_eq!(stale_paths(&r), ["out/b.xml"]);
    stamp(&r);
    // A file that git does not track does not count, as in the whole tree.
    r.write("src/a/untracked.py", "u = 1\n");
    assert!(stale_paths(&r).is_empty());
}

#[test]
fn a_change_of_the_scope_makes_the_report_stale() {
    let r = tree(SCOPES);
    stamp(&r);
    // The wider glob matches no new file, and the report is stale all the same.
    let wider = config(&SCOPES.replace("src/a/**", "src/a/**\", \"src/zz/**"));
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{wider}"),
    );
    let (paths, text) = stale(&r);
    assert_eq!(paths, ["out/a.xml"], "{text}");
    assert!(text.contains("the scope of `out/a.xml` changed"), "{text}");
    stamp(&r);
    assert!(stale_paths(&r).is_empty());
}

#[test]
fn the_kind_of_the_stamp_must_match_the_scope() {
    let none = tree("");
    stamp(&none);
    assert!(stale_paths(&none).is_empty());
    // A stamp of the whole tree, and a scope now: stale, in both directions.
    none.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config(SCOPES)),
    );
    let (paths, text) = stale(&none);
    assert_eq!(paths, ["out/a.xml", "out/b.xml"], "{text}");
    assert!(text.contains("is a stamp of the whole code tree"), "{text}");
    let r = tree(SCOPES);
    stamp(&r);
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", config("")),
    );
    let (paths, text) = stale(&r);
    assert_eq!(paths, ["out/a.xml", "out/b.xml"], "{text}");
    assert!(text.contains("no `[[evidence.scope]]` gives"), "{text}");
}

#[test]
fn a_report_that_no_table_matches_keeps_the_stamp_of_the_whole_tree() {
    let plain = tree("");
    let out = stamp(&plain);
    assert!(out.contains("report out/a.xml: whole tree"), "{out}");
    let text = plain.read("out/a.xml.stamp");
    assert!(!text.contains("scope"), "{text}");
    // The stamp has the same tree hash as a tree whose tables match other reports.
    let other = tree("\n[[evidence.scope]]\nreports = [\"out/zzz.xml\"]\npaths = [\"src/a/**\"]\n");
    stamp(&other);
    assert_eq!(plain.read("out/a.xml.stamp"), other.read("out/a.xml.stamp"));
    plain.write("src/c/z.py", "c = 2\n");
    assert_eq!(stale_paths(&plain), ["out/a.xml", "out/b.xml"]);
}

#[test]
fn a_report_with_2_tables_gets_the_union() {
    let two = "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"src/a/**\"]\n\n[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"src/c/**\", \"src/a/**\"]\n";
    let r = tree(two);
    let out = stamp(&r);
    assert!(
        out.contains("report out/a.xml: scope 1 path matched by [[evidence.scope]] #1\n"),
        "{out}"
    );
    assert!(
        out.contains("report out/b.xml: scope 2 paths matched by [[evidence.scope]] #1, #2\n"),
        "{out}"
    );
    r.write("src/c/z.py", "c = 2\n");
    assert_eq!(stale_paths(&r), ["out/b.xml"]);
}

#[test]
fn the_json_of_stamp_has_the_scope_of_each_report() {
    let r = tree(SCOPES);
    let (code, out, _) = r.run(&["evidence", "stamp", "--json"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("\"scope\":{\"tables\":[1],\"paths\":1}"),
        "{out}"
    );
    let plain = tree("");
    let (_, out, _) = plain.run(&["evidence", "stamp", "--json"]);
    assert!(out.contains("\"scope\":null"), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
}

#[test]
fn a_scope_that_matches_no_path_warns_and_still_stamps() {
    let none = "\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"nowhere/**\"]\n\n[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"src/b/**\"]\n";
    let r = tree(none);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("report out/a.xml: scope 0 paths matched by [[evidence.scope]] #1"),
        "{out}"
    );
    assert!(err.contains("matches no path of the code tree"), "{err}");
    assert!(stale_paths(&r).is_empty());
    // The first file that matches makes it stale.
    r.write("nowhere/q.py", "q = 1\n");
    r.git(&["add", "nowhere/q.py"]);
    assert_eq!(stale_paths(&r), ["out/a.xml"]);
}

#[test]
fn a_case_of_a_file_outside_the_scope_warns() {
    let r = tree(SCOPES);
    r.write("out/a.xml", &case("a", "src/c/z.py"));
    let (code, _, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("`src/c/z.py`") && err.contains("does not match"),
        "{err}"
    );
    // A case of a file in the scope gives no such warning.
    let ok = tree(SCOPES);
    let (_, _, err) = ok.run(&["evidence", "stamp"]);
    assert!(!err.contains("does not match"), "{err}");
}

#[test]
fn evidence_run_stamps_with_the_scope() {
    let r = tree(SCOPES);
    let script = "echo '<testsuite tests=\"1\"><testcase classname=\"t.a\" name=\"ok\"/></testsuite>' > out/a.xml; cp out/a.xml out/b.xml";
    let (code, out, err) = r.run(&["evidence", "run", "--", "sh", "-c", script]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("report out/a.xml: scope 1 path matched by [[evidence.scope]] #1"),
        "{out}"
    );
    assert!(
        out.contains("report out/b.xml: scope 1 path matched by [[evidence.scope]] #2"),
        "{out}"
    );
    assert!(r.read("out/a.xml.stamp").contains("\nscope "));
    assert!(stale_paths(&r).is_empty());
    r.write("src/a/x.py", "a = 2\n");
    assert_eq!(stale_paths(&r), ["out/a.xml"]);
}

#[test]
fn a_bad_table_is_a_configuration_error() {
    let bad = |scopes: &str, want: &str| {
        let r = tree(scopes);
        let (code, out, err) = r.run(&["evidence", "stamp"]);
        assert_eq!(code, 3, "{scopes}: {out}{err}");
        assert!(err.contains(want), "{scopes}: {err}");
    };
    bad(
        "\n[[evidence.scope]]\npaths = [\"src/**\"]\n",
        "evidence.scope[1].reports` is required",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\n",
        "evidence.scope[1].paths` is required",
    );
    bad(
        "\n[[evidence.scope]]\nreports = []\npaths = [\"src/**\"]\n",
        "evidence.scope[1].reports` is required",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"../x\"]\n",
        "has the glob `../x`",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"/x\"]\n",
        "absolute",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"\"]\n",
        "it is empty",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"/\"]\n",
        "it is empty",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [\"a\\u0007\"]\n",
        "control character",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"/abs\"]\npaths = [\"src/**\"]\n",
        "absolute",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = \"src/**\"\n",
        "must be an array of strings",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npaths = [1]\n",
        "must hold strings",
    );
    bad(
        "\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\npath = [\"src/**\"]\npaths = [\"x\"]\n",
        "unknown key `evidence.scope[1].path`",
    );
    bad("\nscope = \"x\"\n", "must be an array of tables");
    bad("\nscope = [1]\n", "must be an array of tables");
    // The error names the position of the second table.
    bad(
        &format!("{SCOPES}\n[[evidence.scope]]\nreports = [\"out/*.xml\"]\n"),
        "evidence.scope[3].paths` is required",
    );
}

#[test]
fn init_reconfigure_keeps_the_tables() {
    let r = tree(SCOPES);
    r.commit("with reports");
    let (code, out, err) = r.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = r.read("spec-dna.toml");
    assert!(
        text.contains("[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"src/a/**\"]\n"),
        "{text}"
    );
    assert!(
        text.contains("[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"src/b/**\"]\n"),
        "{text}"
    );
    assert!(text.find("out/a.xml").unwrap() < text.find("out/b.xml").unwrap());
}

#[test]
fn a_glob_that_matches_nothing_warns_also_next_to_a_glob_that_matches() {
    let typo = "\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"src/a/**\", \"tets/a/**\"]\n\n[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"./src/b/**\", \"src/{b,c}/**\", \"src/b/**\"]\n";
    let r = tree(typo);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        err.contains("the glob `tets/a/**` of the scope of `out/a.xml`"),
        "{err}"
    );
    assert!(!err.contains("`src/a/**` of the scope"), "{err}");
    // A glob with `./` never matches, and no folder here has the name `{b,c}`, so
    // each of the 2 globs warns.
    assert!(
        err.contains("the glob `./src/b/**` of the scope of `out/b.xml`"),
        "{err}"
    );
    assert!(
        err.contains("the glob `src/{b,c}/**` of the scope of `out/b.xml`"),
        "{err}"
    );
    assert!(!err.contains("`src/b/**` of the scope"), "{err}");
    assert_eq!(err.matches("matches no path").count(), 3, "{err}");
}

#[test]
fn a_case_file_with_a_leading_dot_slash_warns_as_the_plain_path_does() {
    let r = tree(SCOPES);
    r.write("out/a.xml", &case("a", "./src/c/z.py"));
    let (code, _, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("`src/c/z.py`") && err.contains("does not match"),
        "{err}"
    );
}

#[test]
fn evidence_run_with_a_warning_keeps_the_exit_code_of_the_program() {
    let typo =
        "\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"src/a/**\", \"tets/a/**\"]\n";
    let r = tree(typo);
    let script = "touch out/a.xml out/b.xml; exit 3";
    let (code, out, err) = r.run(&["evidence", "run", "--", "sh", "-c", script]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("the glob `tets/a/**` of the scope"), "{err}");
    assert!(r.read("out/a.xml.stamp").contains("\nscope "));
    let (code, _, err) = r.run(&[
        "evidence",
        "run",
        "--",
        "sh",
        "-c",
        "touch out/a.xml out/b.xml",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("the glob `tets/a/**` of the scope"), "{err}");
}

#[test]
fn braces_are_plain_characters_and_a_glob_of_spaces_matches_nothing() {
    let globs = "\n[[evidence.scope]]\nreports = [\"out/a.xml\"]\npaths = [\"tpl/{{name}}/**\"]\n\n[[evidence.scope]]\nreports = [\"out/b.xml\"]\npaths = [\"src/{a,b}/**\", \"   \"]\n";
    let r = tree(globs);
    r.write("tpl/{{name}}/m.py", "m = 1\n");
    r.git(&["add", "tpl"]);
    let (code, out, err) = r.run(&["evidence", "stamp"]);
    assert_eq!(code, 0, "{out}{err}");
    // The glob with the braces of a template matches the folder of that name.
    assert!(
        out.contains("report out/a.xml: scope 1 path matched"),
        "{out}"
    );
    assert!(!err.contains("`tpl/{{name}}/**`"), "{err}");
    r.write("tpl/{{name}}/m.py", "m = 2\n");
    assert_eq!(stale_paths(&r), ["out/a.xml"]);
    // `{a,b}` does not mean "a or b", and a glob of spaces matches nothing.
    assert!(
        out.contains("report out/b.xml: scope 0 paths matched"),
        "{out}"
    );
    assert!(
        err.contains("the glob `src/{a,b}/**` of the scope of `out/b.xml`"),
        "{err}"
    );
    assert!(
        err.contains("the glob `   ` of the scope of `out/b.xml`"),
        "{err}"
    );
}
