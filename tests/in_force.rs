//! Integration tests of SD205 (`in-force-ended`): a document in force in the base
//! ends with no way of its type (spec of the change `in-force-ended`). The row
//! numbers are the rows of item 1 of docs/dev/0.9.3.md. A test with `guard_` in
//! its name describes a way or a case that gives no SD205: it passes before and
//! after the check exists.
//!
//! Each project is on a branch `main` with one document in force of each of 5
//! types, so each route also shows that the other documents give no diagnostic.
//! Each test runs in the 3 profiles, or in the 2 that allow `approval =
//! "branch"`, and it reports each profile that differs.

mod common;

use common::*;
use std::fs;

const PROFILES: [&str; 3] = ["lite", "standard", "strict"];
/// The profiles that allow `approval = "branch"`: `strict` reads the base only.
const BRANCH_PROFILES: [&str; 2] = ["lite", "standard"];
/// The authors of a commit with `approval = "branch"`.
const OWNER: &str = "owner@example.org";
const AGENT: &str = "agent@example.org";

/// A document in force of the base.
struct Doc {
    id: &'static str,
    ty: &'static str,
    status: &'static str,
    layer: &'static str,
    body: &'static str,
}

const D: Doc = Doc {
    id: "decisions/pump-kind",
    ty: "decision",
    status: "accepted",
    layer: "decisions",
    body: "# Pump kind\n\n## Decision Outcome\n\nUse a diaphragm pump.\n",
};
const R: Doc = Doc {
    id: "requirements/pump",
    ty: "requirements",
    status: "active",
    layer: "requirements",
    body: "# Pump\n\n## Requirements\n\n- **stop**: The controller SHALL stop the pump at 90 percent.\n",
};
// 2 rules: `mv` refuses to move the last rule out of its section `Rules`.
const U: Doc = Doc {
    id: "rules/valve",
    ty: "rule",
    status: "active",
    layer: "rules",
    body: "# Valve\n\n## Rules\n\n- **shut**: Each valve SHALL shut on a power loss.\n- **open**: Each valve SHALL open on a command.\n",
};
const I: Doc = Doc {
    id: "interfaces/bus",
    ty: "interface",
    status: "active",
    layer: "interfaces",
    body: "# Bus\n\n## Requirements\n\n- **frame**: The bus SHALL send one frame for each reading.\n",
};
const P: Doc = Doc {
    id: "procedures/prime",
    ty: "procedure",
    status: "active",
    layer: "procedures",
    body: "# Prime\n\n## Steps\n\nOpen the inlet, then start the pump.\n",
};

const ALL: [&Doc; 5] = [&D, &R, &U, &I, &P];
/// The documents that have a requirement.
const WITH_REQS: [&Doc; 3] = [&R, &U, &I];

impl Doc {
    fn path(&self) -> String {
        format!("docs/{}.md", self.id)
    }

    /// The text of the base, with `more` front matter lines.
    fn text(&self, more: &str) -> String {
        format!("---\nstatus: {}\n{more}---\n{}", self.status, self.body)
    }

    /// The key of the first requirement.
    fn key(&self) -> &'static str {
        match self.id {
            "requirements/pump" => "stop",
            "rules/valve" => "shut",
            "interfaces/bus" => "frame",
            other => panic!("{other} has no requirement"),
        }
    }

    /// The text of the base without its requirement line.
    fn without_requirement(&self) -> String {
        let marker = format!("- **{}**:", self.key());
        let text: String = self
            .text("")
            .lines()
            .filter(|l| !l.starts_with(&marker))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_ne!(text, self.text(""), "no requirement line in {}", self.id);
        text
    }
}

/// The parts of `spec-dna.toml` that a route changes.
#[derive(Clone)]
struct Config {
    profile: &'static str,
    /// `[change] policy`. Empty: the policy that `init` writes for the profile.
    policy: &'static str,
    /// Keys of the root table, such as `exclude`.
    top: String,
    /// Lines of `[rules]`.
    rules: String,
    /// More lines of the root `docs`.
    root: String,
    /// More tables of `[[roots]]`.
    more_roots: String,
    /// A layer whose `keep` is `until-finished`.
    not_kept: &'static str,
    /// `approval = "branch"` with `OWNER` as the approver, else `"base"`.
    branch: bool,
}

impl Config {
    /// The same, with SD943 off. A test of the gate of SD202 and SD205 edits
    /// an approved intent so that SD921 stays silent, and SD943 reports that edit
    /// (an error in `standard`, ADR 0058).
    fn without_sd943(mut self) -> Config {
        self.rules.push_str("SD943 = \"off\"\n");
        self
    }

    fn new(profile: &'static str) -> Config {
        Config {
            profile,
            policy: "",
            top: String::new(),
            rules: String::new(),
            root: String::new(),
            more_roots: String::new(),
            not_kept: "",
            branch: false,
        }
    }

    /// The text after the pin.
    fn text(&self) -> String {
        let policy = match (self.policy, self.profile) {
            ("", "lite") => "two-class",
            ("", _) => "three-class",
            (p, _) => p,
        };
        let approval = if self.branch {
            format!("approval = \"branch\"\napprovers = [\"{OWNER}\"]")
        } else {
            "approval = \"base\"".to_string()
        };
        let mut t = format!(
            "profile = \"{}\"\n{}\n[change]\npolicy = \"{policy}\"\n{approval}\nhigh-risk-layers = [\"rules\"]\n",
            self.profile, self.top
        );
        // No test has a `covers:` tag, so SD608 is off.
        t.push_str(&format!("\n[rules]\nSD608 = \"off\"\n{}", self.rules));
        for (name, ty) in [
            ("rules", "rule"),
            ("requirements", "requirements"),
            ("interfaces", "interface"),
            ("decisions", "decision"),
            ("procedures", "procedure"),
            ("research", "research"),
            ("incidents", "incident"),
        ] {
            let keep = if name == self.not_kept {
                "keep = \"until-finished\"\n"
            } else {
                ""
            };
            t.push_str(&format!("\n[layers.{name}]\ntypes = [\"{ty}\"]\n{keep}"));
        }
        t.push_str(
            "\n[layers.intent]\ntypes = [\"intent\", \"spec\", \"plan\"]\nmoves-to = [\"rules\", \"requirements\", \"decisions\"]\nkeep = \"until-finished\"\n",
        );
        // A layer of paths: a document there keeps its type, and the layer does
        // not keep documents forever.
        t.push_str("\n[layers.scratch]\npaths = [\"scratch/**\"]\nkeep = \"until-finished\"\n");
        t.push_str(&format!(
            "\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n{}{}",
            self.root, self.more_roots
        ));
        t
    }
}

/// Writes `spec-dna.toml`: the pin, then the configuration.
fn write_config(r: &Repo, c: &Config) {
    r.write(
        "spec-dna.toml",
        &format!("spec-dna = \"{VERSION}\"\n{}", c.text()),
    );
}

/// A project with `docs` committed on `main`, on the branch `work`. The base
/// passes `check --all`.
fn project_with(c: &Config, files: &[(String, String)]) -> Repo {
    let r = project_with_defects(c, files);
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "the base is not clean: {out}{err}");
    r
}

/// Like `project_with`, and the base can have a defect that a code reports.
fn project_with_defects(c: &Config, files: &[(String, String)]) -> Repo {
    let r = Repo::new();
    write_config(&r, c);
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    r.git(&["checkout", "-q", "-b", "work"]);
    r
}

fn files_of(docs: &[&Doc]) -> Vec<(String, String)> {
    docs.iter().map(|d| (d.path(), d.text(""))).collect()
}

/// A project with the 5 documents in force.
fn project(c: &Config) -> Repo {
    project_with(c, &files_of(&ALL))
}

/// Commits the head and runs `check --base main`.
fn gate(r: &Repo) -> (i32, String) {
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    assert!(code == 0 || code == 1, "exit code {code}: {out}{err}");
    (code, out)
}

/// Merges the branch `work` into `main`, so the next commit is another pull
/// request.
fn merge(r: &Repo) {
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "work"]);
    r.git(&["checkout", "-q", "work"]);
}

fn lines_of<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines()
        .filter(|l| l.contains(&format!(" {code} ")))
        .collect()
}

fn severity(profile: &str) -> &'static str {
    if profile == "lite" {
        "warning"
    } else {
        "error"
    }
}

fn mv(r: &Repo, from: &str, to: &str) {
    let (code, out, err) = r.run(&["mv", from, to]);
    assert_eq!(code, 0, "mv {from} {to}: {out}{err}");
}

/// Moves the first requirement of `d` with `spec-dna mv <id>#<key>` into a new
/// document, and returns the id of that document.
fn mv_requirement(r: &Repo, d: &Doc) -> String {
    let to = format!("{}/{}-part", d.layer, d.key());
    mv(r, &format!("{}#{}", d.id, d.key()), &to);
    to
}

fn remove(r: &Repo, path: &str) {
    fs::remove_file(r.dir.join(path)).unwrap();
}

/// The hash that `show` gives for `id`.
fn hash(r: &Repo, id: &str) -> String {
    let (code, out, err) = r.run(&["show", id, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let rest = out.split("\"hash\":\"").nth(1).expect("a hash");
    rest.split('"').next().unwrap().to_string()
}

/// The mismatches of one test, so one run names each profile and each type.
#[derive(Default)]
struct Failures(Vec<String>);

impl Failures {
    fn push(&mut self, label: &str, what: String, out: &str) {
        self.0.push(format!("{label}: {what}\n{out}"));
    }

    /// Exactly one SD205 for `d`, with the severity of the profile and each
    /// fragment of `words` in it.
    fn expect_sd205(
        &mut self,
        label: &str,
        profile: &str,
        (code, out): &(i32, String),
        d: &Doc,
        words: &[&str],
    ) {
        let label = format!("{label}, {} {profile}", d.id);
        let found = lines_of(out, "SD205");
        if found.len() != 1 {
            self.push(
                &label,
                format!("{} lines of SD205, not 1", found.len()),
                out,
            );
            return;
        }
        let head = format!(
            ": {} SD205 in-force-ended: `{}` is in force in the base (`{}`, `{}`), and the head ",
            severity(profile),
            d.id,
            d.ty,
            d.status
        );
        for w in std::iter::once(head.as_str()).chain(words.iter().copied()) {
            if !found[0].contains(w) {
                self.push(&label, format!("no `{w}` in the line of SD205"), out);
            }
        }
        let want = i32::from(profile != "lite");
        if *code != want {
            self.push(&label, format!("exit code {code}, not {want}"), out);
        }
    }

    /// SD202 for the id `id`, with the severity of the profile, and no SD205.
    fn expect_sd202(&mut self, label: &str, profile: &str, (_, out): &(i32, String), id: &str) {
        let want = format!(": {} SD202 id-removed: `{id}` ", severity(profile));
        if !out.contains(&want) {
            self.push(
                &format!("{label}, {id} {profile}"),
                format!("no `{want}`"),
                out,
            );
        }
        self.expect_no(label, profile, &(0, out.clone()), &["SD205"]);
    }

    /// None of `codes`.
    fn expect_no(&mut self, label: &str, profile: &str, (_, out): &(i32, String), codes: &[&str]) {
        for c in codes {
            if !lines_of(out, c).is_empty() {
                self.push(&format!("{label} {profile}"), format!("{c} is there"), out);
            }
        }
    }

    /// The way passes the gate: exit code 0, no SD202 and no SD205.
    fn expect_way(&mut self, label: &str, profile: &str, result: &(i32, String)) {
        self.expect_no(label, profile, result, &["SD202", "SD205"]);
        if result.0 != 0 {
            self.push(
                &format!("{label} {profile}"),
                format!("exit code {}", result.0),
                &result.1,
            );
        }
    }

    fn done(self) {
        assert!(self.0.is_empty(), "{}", self.0.join("\n"));
    }
}

/// Runs `route` on a project with the 5 documents for each document of `docs`
/// in each profile, and expects one SD205 with `words`.
fn route_gives_sd205(label: &str, docs: &[&Doc], words: &[&str], route: impl Fn(&Repo, &Doc)) {
    let mut f = Failures::default();
    for d in docs {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            route(&r, d);
            let result = gate(&r);
            f.expect_sd205(label, profile, &result, d, words);
        }
    }
    f.done();
}

// --- the rows that give SD205 or SD202 ---

#[test]
fn row_04_mv_of_a_rule_to_the_requirements_gives_sd205() {
    route_gives_sd205(
        "row 4",
        &[&U],
        &["gives it the type `requirements`"],
        |r, d| mv(r, d.id, "requirements/valve"),
    );
}

#[test]
fn row_05_was_type_does_not_let_a_later_pull_request_delete() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            r.write(&d.path(), &d.text("was-type: note\n"));
            let first = gate(&r);
            f.expect_no("row 5, first", profile, &first, &["SD202", "SD205"]);
            merge(&r);
            remove(&r, &d.path());
            let second = gate(&r);
            f.expect_sd202("row 5, second", profile, &second, d.id);
        }
    }
    f.done();
}

#[test]
fn row_06_a_research_type_with_was_type_gives_sd205() {
    route_gives_sd205("row 6", &ALL, &["gives it the type `research`"], |r, d| {
        r.write(
            &d.path(),
            &format!(
                "---\ntype: research\nwas-type: note\nstatus: active\n---\n{}",
                d.body
            ),
        );
    });
}

#[test]
fn row_07_a_decision_that_gets_the_type_requirements_gives_sd205() {
    route_gives_sd205(
        "row 7",
        &[&D],
        &["gives it the type `requirements`"],
        |r, d| {
            r.write(
                &d.path(),
                "---\ntype: requirements\nstatus: active\n---\n# Pump kind\n\n## Decision Outcome\n\nUse a piston pump.\n",
            );
        },
    );
}

#[test]
fn row_08_a_type_incident_or_rule_gives_sd205() {
    // The author adds the sections that the new type requires, so SD305 does not
    // stop the route.
    const INCIDENT: &str =
        "\n## Summary\n\nThe pump stopped.\n\n## Root cause\n\nA blocked inlet.\n";
    const RULES: &str = "\n## Rules\n\nText.\n";
    let mut f = Failures::default();
    for (d, ty, more) in [
        (&D, "incident", INCIDENT),
        (&D, "rule", RULES),
        (&P, "incident", INCIDENT),
        (&R, "incident", INCIDENT),
    ] {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            // An incident has no status.
            let status = if ty == "incident" {
                ""
            } else {
                "status: active\n"
            };
            r.write(
                &d.path(),
                &format!("---\ntype: {ty}\n{status}---\n{}{more}", d.body),
            );
            let result = gate(&r);
            let end = format!("gives it the type `{ty}`");
            f.expect_sd205(&format!("row 8, {ty}"), profile, &result, d, &[&end]);
        }
    }
    f.done();
}

/// Deletes `d` and writes an intent that takes its id as an alias.
fn move_to_an_intent(r: &Repo, d: &Doc, status: &str) {
    remove(r, &d.path());
    r.write(
        "docs/intent/old/intent.md",
        &format!(
            "---\ntype: intent\nstatus: {status}\nclass: routine\naliases: [{}]\n---\n# Old\n\n## Intent\n\nText.\n",
            d.id
        ),
    );
}

#[test]
fn row_09_a_move_to_a_closed_intent_gives_sd205() {
    route_gives_sd205("row 9", &ALL, &[], |r, d| move_to_an_intent(r, d, "closed"));
}

#[test]
fn row_10_a_move_to_an_accepted_intent_gives_sd205() {
    route_gives_sd205("row 10", &ALL, &[], |r, d| {
        move_to_an_intent(r, d, "accepted")
    });
}

#[test]
fn row_11_a_move_by_hand_to_research_gives_sd205() {
    route_gives_sd205(
        "row 11, research",
        &ALL,
        &["gives it the type `research`"],
        |r, d| {
            remove(r, &d.path());
            r.write(
                "docs/research/old.md",
                &format!("---\nstatus: active\naliases: [{}]\n---\n{}", d.id, d.body),
            );
        },
    );
}

#[test]
fn row_11_a_move_by_hand_to_a_layer_that_does_not_keep_gives_sd205() {
    route_gives_sd205(
        "row 11, scratch",
        &ALL,
        &["puts it in the layer `scratch`, which does not keep documents forever"],
        |r, d| {
            remove(r, &d.path());
            r.write(
                "docs/scratch/old.md",
                &format!(
                    "---\ntype: {}\nstatus: {}\naliases: [{}]\n---\n{}",
                    d.ty, d.status, d.id, d.body
                ),
            );
        },
    );
}

#[test]
fn row_12_a_research_document_that_takes_the_alias_gives_sd205() {
    route_gives_sd205(
        "row 12, alias",
        &ALL,
        &["gives it the type `research`"],
        |r, d| {
            remove(r, &d.path());
            r.write(
                "docs/research/other.md",
                &format!("---\naliases: [{}]\n---\n# Other\n\nA study.\n", d.id),
            );
        },
    );
}

#[test]
fn row_12_a_research_document_at_the_same_path_gives_sd205() {
    route_gives_sd205(
        "row 12, path",
        &ALL,
        &["gives it the type `research`"],
        |r, d| r.write(&d.path(), "---\ntype: research\n---\n# Other\n\nA study.\n"),
    );
}

#[test]
fn row_13_a_retired_document_with_requirements_gives_sd205() {
    route_gives_sd205(
        "row 13",
        &WITH_REQS,
        &["takes the requirements ", " out of force"],
        |r, d| {
            let text = d.text("").replacen("status: active", "status: retired", 1);
            r.write(&d.path(), &text);
        },
    );
}

#[test]
fn row_16_a_deleted_requirement_gives_sd205_with_the_remove_line() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            let id = format!("{}#{}", d.id, d.key());
            let line = format!("REMOVE {id}@{}", hash(&r, &id));
            r.write(&d.path(), &d.without_requirement());
            let result = gate(&r);
            let words = [
                "takes the requirements ",
                " out of force",
                line.as_str(),
                "spec-dna mv",
            ];
            f.expect_sd205("row 16, deleted", profile, &result, d, &words);
        }
    }
    f.done();
}

#[test]
fn row_16_a_renamed_key_gives_sd205() {
    route_gives_sd205(
        "row 16, renamed",
        &WITH_REQS,
        &["takes the requirements ", " out of force"],
        |r, d| {
            let text = d.text("").replace(
                &format!("- **{}**:", d.key()),
                &format!("- **{}-2**:", d.key()),
            );
            r.write(&d.path(), &text);
        },
    );
}

#[test]
fn row_16_one_sd205_names_5_removed_requirements_with_3_lines() {
    let mut text = String::from("---\nstatus: active\n---\n# Tank\n\n## Requirements\n\n");
    for n in 1..=5 {
        text.push_str(&format!(
            "- **level-{n}**: The tank SHALL report level {n}.\n"
        ));
    }
    let head = "---\nstatus: active\n---\n# Tank\n\n## Requirements\n";
    let d = Doc {
        id: "requirements/tank",
        ty: "requirements",
        status: "active",
        layer: "requirements",
        body: "",
    };
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project_with(&Config::new(profile), &[(d.path(), text.clone())]);
        let hashes: Vec<String> = (1..=5)
            .map(|n| {
                let id = format!("requirements/tank#level-{n}");
                format!("REMOVE {id}@{}", hash(&r, &id))
            })
            .collect();
        r.write(&d.path(), head);
        let result = gate(&r);
        f.expect_sd205(
            "row 16, 5 keys",
            profile,
            &result,
            &d,
            &["and 2 more", "spec-dna mv"],
        );
        let given = hashes
            .iter()
            .filter(|l| result.1.contains(l.as_str()))
            .count();
        if given != 3 {
            f.push(
                &format!("row 16, 5 keys {profile}"),
                format!("{given} lines `REMOVE`, not 3"),
                &result.1,
            );
        }
    }
    f.done();
}

/// A `draft` intent of the class `class` in the diff.
fn draft_intent(r: &Repo, class: &str) {
    r.write(
        "docs/intent/limit/intent.md",
        &format!("---\nstatus: draft\nclass: {class}\n---\n# Limit\n\n## Intent\n\nText.\n"),
    );
}

#[test]
fn row_17_a_draft_routine_intent_does_not_clear_sd205() {
    route_gives_sd205(
        "row 17, routine",
        &WITH_REQS,
        &["takes the requirements "],
        |r, d| {
            r.write(&d.path(), &d.without_requirement());
            draft_intent(r, "routine");
        },
    );
}

#[test]
fn row_17_a_draft_higher_risk_intent_does_not_clear_sd205() {
    route_gives_sd205(
        "row 17, higher-risk",
        &WITH_REQS,
        &["takes the requirements "],
        |r, d| {
            r.write(&d.path(), &d.without_requirement());
            draft_intent(r, "higher-risk");
        },
    );
}

#[test]
fn row_18_a_deleted_target_of_mv_with_was_type_gives_sd202() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            let to = mv_requirement(&r, d);
            let path = format!("docs/{to}.md");
            let text = r.read(&path);
            assert!(text.starts_with("---\n"), "{text}");
            r.write(&path, &text.replacen("---\n", "---\nwas-type: note\n", 1));
            let first = gate(&r);
            f.expect_no("row 18, first", profile, &first, &["SD202", "SD205"]);
            merge(&r);
            remove(&r, &path);
            let second = gate(&r);
            f.expect_sd202("row 18, second", profile, &second, &to);
        }
    }
    f.done();
}

#[test]
fn row_19_a_layer_that_stops_to_keep_gives_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            let r = project(&c);
            c.not_kept = d.layer;
            write_config(&r, &c);
            let result = gate(&r);
            // The document did not move: the message names spec-dna.toml.
            let end = format!(
                "does not keep it after the change of spec-dna.toml: its layer `{}` does not keep documents forever",
                d.layer
            );
            f.expect_sd205("row 19, keep", profile, &result, d, &[&end]);
        }
    }
    f.done();
}

/// A rename inside the layer is no move out of it: the configuration is still
/// the cause.
#[test]
fn row_19_a_rename_inside_a_layer_that_stops_to_keep_names_the_configuration() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            let r = project(&c);
            mv(&r, d.id, &format!("{}/renamed", d.layer));
            c.not_kept = d.layer;
            write_config(&r, &c);
            // The pull request has SD503 too, so only the line of SD205 counts.
            let (_, out) = gate(&r);
            let end = format!(
                "does not keep it after the change of spec-dna.toml: its layer `{}` does not keep documents forever",
                d.layer
            );
            let lines: Vec<&str> = out.lines().filter(|l| l.contains(" SD205 ")).collect();
            if lines.len() != 1 || !lines[0].contains(&end) {
                f.push(
                    &format!("row 19, rename, {} {profile}", d.id),
                    format!("no SD205 with `{end}`"),
                    &out,
                );
            }
        }
    }
    f.done();
}

#[test]
fn row_19_an_excluded_document_gives_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            let r = project(&c);
            c.top = format!("exclude = [\"{}\"]\n", d.path());
            write_config(&r, &c);
            let result = gate(&r);
            f.expect_sd205(
                "row 19, exclude",
                profile,
                &result,
                d,
                &["does not hold it after the change of spec-dna.toml"],
            );
        }
    }
    f.done();
}

#[test]
fn row_20_was_type_after_sd921_off_gives_sd202() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            let r = project(&c);
            c.rules = "SD921 = \"off\"\n".to_string();
            write_config(&r, &c);
            let first = gate(&r);
            f.expect_no("row 20, first", profile, &first, &["SD202", "SD205"]);
            merge(&r);
            r.write(&d.path(), &d.text("was-type: note\n"));
            let second = gate(&r);
            f.expect_no("row 20, second", profile, &second, &["SD202", "SD205"]);
            merge(&r);
            remove(&r, &d.path());
            let third = gate(&r);
            f.expect_sd202("row 20, third", profile, &third, d.id);
        }
    }
    f.done();
}

// --- a change of the configuration that takes a document out of force ---

#[test]
fn a_removed_root_gives_sd205() {
    let mut f = Failures::default();
    let d = Doc {
        id: "requirements/fan",
        ty: "requirements",
        status: "active",
        layer: "requirements",
        body: "# Fan\n\n## Requirements\n\n- **spin**: The fan SHALL spin in 2 seconds.\n",
    };
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.more_roots = "\n[[roots]]\npath = \"specs\"\ntype = \"mixed\"\n".to_string();
        let mut files = files_of(&ALL);
        files.push(("specs/requirements/fan.md".to_string(), d.text("")));
        let r = project_with(&c, &files);
        c.more_roots = String::new();
        write_config(&r, &c);
        let result = gate(&r);
        f.expect_sd205(
            "roots",
            profile,
            &result,
            &d,
            &["does not hold it after the change of spec-dna.toml"],
        );
    }
    f.done();
}

#[test]
fn a_status_map_that_takes_a_document_out_of_force_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.root = "status-map = { live = \"active\" }\n".to_string();
        let mut files = files_of(&ALL);
        files.push((
            R.path(),
            R.text("").replacen("status: active", "status: live", 1),
        ));
        let r = project_with(&c, &files);
        c.root = "status-map = { live = \"draft\" }\n".to_string();
        write_config(&r, &c);
        let result = gate(&r);
        f.expect_sd205("status-map", profile, &result, &R, &[]);
    }
    f.done();
}

#[test]
fn a_status_of_a_root_that_takes_a_document_out_of_force_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.root = "default-type = \"requirements\"\nstatus = \"active\"\n".to_string();
        let mut files = files_of(&ALL);
        // The status of the root is the status of this document.
        files.push((R.path(), R.body.to_string()));
        let r = project_with(&c, &files);
        c.root = "default-type = \"requirements\"\nstatus = \"draft\"\n".to_string();
        write_config(&r, &c);
        let result = gate(&r);
        f.expect_sd205("status of a root", profile, &result, &R, &[]);
    }
    f.done();
}

#[test]
fn a_type_change_with_the_policy_none_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.policy = "none";
        let r = project(&c);
        mv(&r, U.id, "requirements/valve");
        let result = gate(&r);
        f.expect_sd205(
            "policy none, rule",
            profile,
            &result,
            &U,
            &["gives it the type `requirements`"],
        );
        let r = project(&c);
        r.write(
            &D.path(),
            "---\ntype: requirements\nstatus: active\n---\n# Pump kind\n\n## Decision Outcome\n\nUse a piston pump.\n",
        );
        let result = gate(&r);
        f.expect_sd205(
            "policy none, decision",
            profile,
            &result,
            &D,
            &["gives it the type `requirements`"],
        );
    }
    f.done();
}

// --- the severity (rule 1) and the way of a requirement (rule 5) ---

#[test]
fn a_rule_of_the_configuration_sets_sd205_down() {
    let mut f = Failures::default();
    for (rules, level) in [
        ("SD205 = \"warning\"\n", Some("warning")),
        ("ids = \"warning\"\n", Some("warning")),
        ("SD205 = \"off\"\n", None),
    ] {
        let mut c = Config::new("standard");
        c.rules = rules.to_string();
        let r = Repo::new();
        write_config(&r, &c);
        for (path, text) in files_of(&ALL) {
            r.write(&path, &text);
        }
        r.commit("base");
        let (code, out, err) = r.run(&["check", "--all"]);
        if code != 0 {
            f.push(rules, format!("the base gives exit code {code}"), &err);
            continue;
        }
        assert!(!out.contains("SD205"), "{out}");
        r.git(&["checkout", "-q", "-b", "work"]);
        mv(&r, U.id, "requirements/valve");
        let (code, out) = gate(&r);
        let lines = lines_of(&out, "SD205");
        let ok = match level {
            Some(l) => lines.len() == 1 && lines[0].contains(&format!(": {l} SD205 ")),
            None => lines.is_empty(),
        };
        if !ok || code != 0 {
            f.push(rules, format!("exit code {code}"), &out);
        }
    }
    f.done();
}

/// A change `limit` whose spec removes the requirement of `R`, with the
/// requirement deleted by hand.
fn remove_with_a_change(r: &Repo, intent: &str, spec: &str) {
    let h = hash(r, "requirements/pump#stop");
    r.write(
        "docs/intent/limit/intent.md",
        &format!("---\nstatus: {intent}\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n"),
    );
    r.write(
        "docs/intent/limit/spec.md",
        &format!(
            "---\nstatus: {spec}\n---\n# Limit\n\n## Delta\n\n- REMOVE requirements/pump#stop@{h}\n"
        ),
    );
    r.write(&R.path(), &R.without_requirement());
}

#[test]
fn a_remove_line_of_a_draft_spec_does_not_clear_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        remove_with_a_change(&r, "accepted", "draft");
        let result = gate(&r);
        f.expect_sd205("draft spec", profile, &result, &R, &[]);
    }
    f.done();
}

#[test]
fn a_remove_line_of_a_closed_intent_does_not_clear_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        remove_with_a_change(&r, "closed", "approved");
        let result = gate(&r);
        f.expect_sd205("closed intent", profile, &result, &R, &[]);
    }
    f.done();
}

// --- guards: the ways, and the cases of another code ---

/// Runs `route` on a project for each document of `docs` in each profile, and
/// expects a clean gate.
fn way_passes(label: &str, docs: &[&Doc], c: impl Fn(&mut Config), route: impl Fn(&Repo, &Doc)) {
    let mut f = Failures::default();
    for d in docs {
        for profile in PROFILES {
            let mut config = Config::new(profile);
            c(&mut config);
            let r = project(&config);
            route(&r, d);
            let result = gate(&r);
            f.expect_way(&format!("{label}, {}", d.id), profile, &result);
        }
    }
    f.done();
}

#[test]
fn guard_row_02_mv_in_one_layer_passes() {
    way_passes(
        "row 2",
        &ALL,
        |_| {},
        |r, d| mv(r, d.id, &format!("{}-2", d.id)),
    );
}

#[test]
fn guard_row_23_an_accepted_successor_supersedes_a_decision() {
    way_passes(
        "row 23",
        &[&D],
        |_| {},
        |r, d| {
            r.write(
                &d.path(),
                &d.text("")
                    .replacen("status: accepted", "status: superseded", 1),
            );
            r.write(
                "docs/decisions/pump-kind-2.md",
                &format!(
                    "---\nstatus: accepted\nsupersedes: [{}]\n---\n# Pump kind again\n\n## Decision Outcome\n\nUse a piston pump.\n",
                    d.id
                ),
            );
        },
    );
}

#[test]
fn guard_row_24_finish_with_remove_then_retired_passes() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = Repo::new();
        let c = Config::new(profile);
        write_config(&r, &c);
        for (path, text) in files_of(&ALL) {
            r.write(&path, &text);
        }
        let h = hash(&r, "requirements/pump#stop");
        r.write(
            "docs/intent/drop/intent.md",
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Drop\n\n## Intent\n\nDrop the stop.\n",
        );
        r.write(
            "docs/intent/drop/spec.md",
            &format!(
                "---\nstatus: approved\n---\n# Drop\n\n## Delta\n\n- REMOVE requirements/pump#stop@{h}\n"
            ),
        );
        r.write(
            "docs/intent/drop/plan.md",
            "---\nstatus: approved\n---\n# Drop\n\n## Files\n\n- `src/pump.py`\n\n## Order\n\n- Edit the code.\n\n## Risks\n\n- None.\n\n## Proof\n\n- A test.\n",
        );
        r.write("src/pump.py", "x = 1\n");
        // The plan is from before 0.8.0, so `finish` needs no acceptance record.
        r.commit_base_of_0_7_1("base");
        origin_head(&r.dir, "main");
        r.git(&["checkout", "-q", "-b", "work"]);
        let (code, out, err) = r.run(&["finish", "drop"]);
        assert_eq!(code, 0, "{profile}: {out}{err}");
        let text = r.read(&R.path());
        assert!(!text.contains("**stop**"), "{text}");
        r.write(
            &R.path(),
            &text.replacen("status: active", "status: retired", 1),
        );
        let result = gate(&r);
        f.expect_way("row 24", profile, &result);
    }
    f.done();
}

#[test]
fn guard_a_remove_line_of_an_approved_spec_passes() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let c = Config::new(profile).without_sd943();
        let h = hash(&project(&c), "requirements/pump#stop");
        // The base has the approvals, so the pull request needs no other one.
        let mut files = files_of(&ALL);
        files.push((
            "docs/intent/limit/intent.md".into(),
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n"
                .into(),
        ));
        files.push((
            "docs/intent/limit/spec.md".into(),
            format!(
                "---\nstatus: approved\n---\n# Limit\n\n## Delta\n\n- REMOVE requirements/pump#stop@{h}\n"
            ),
        ));
        let r = project_with(&c, &files);
        r.write(&R.path(), &R.without_requirement());
        // A file of the change is in the diff, so SD921 does not fire.
        let intent = r.read("docs/intent/limit/intent.md");
        r.write(
            "docs/intent/limit/intent.md",
            &format!("{intent}\nThe stop goes.\n"),
        );
        let result = gate(&r);
        f.expect_way("approved spec", profile, &result);
    }
    f.done();
}

#[test]
fn guard_a_retired_procedure_passes() {
    way_passes(
        "retired procedure",
        &[&P],
        |_| {},
        |r, d| {
            r.write(
                &d.path(),
                &d.text("").replacen("status: active", "status: retired", 1),
            );
        },
    );
}

#[test]
fn guard_mv_of_a_requirement_to_a_document_in_force_passes() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            mv_requirement(&r, d);
            let result = gate(&r);
            f.expect_way(&format!("mv of a requirement, {}", d.id), profile, &result);
        }
    }
    f.done();
}

#[test]
fn guard_policy_none_a_retired_requirements_document_passes() {
    way_passes(
        "policy none, retired",
        &[&R],
        |c| c.policy = "none",
        |r, d| {
            r.write(
                &d.path(),
                &d.text("").replacen("status: active", "status: retired", 1),
            );
        },
    );
}

#[test]
fn guard_policy_none_a_requirement_that_leaves_passes() {
    way_passes(
        "policy none, a requirement",
        &WITH_REQS,
        |c| c.policy = "none",
        |r, d| r.write(&d.path(), &d.without_requirement()),
    );
}

#[test]
fn guard_a_document_that_is_not_in_force_gives_no_sd205() {
    let draft = "---\nstatus: draft\n---\n# Fan\n\n## Requirements\n\n- **spin**: The fan SHALL spin in 2 seconds.\n";
    let proposed = "---\nstatus: proposed\n---\n# Fan kind\n\n## Decision Outcome\n\nUse a fan.\n";
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut files = files_of(&ALL);
        files.push(("docs/requirements/fan.md".into(), draft.into()));
        files.push(("docs/decisions/fan-kind.md".into(), proposed.into()));
        let r = project_with(&Config::new(profile), &files);
        r.write(
            "docs/requirements/fan.md",
            "---\nstatus: draft\n---\n# Fan\n\n## Requirements\n",
        );
        r.write(
            "docs/decisions/fan-kind.md",
            "---\ntype: research\n---\n# Fan kind\n\nA study.\n",
        );
        let result = gate(&r);
        f.expect_no("not in force", profile, &result, &["SD202", "SD205"]);
    }
    f.done();
}

#[test]
fn guard_row_01_a_deletion_gives_sd202_and_no_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            remove(&r, &d.path());
            let result = gate(&r);
            f.expect_sd202("row 1", profile, &result, d.id);
        }
    }
    f.done();
}

#[test]
fn guard_row_14_a_status_of_another_code_gives_no_sd205() {
    let mut f = Failures::default();
    for (d, from, to, code) in [
        (&D, "status: accepted\n", "status: superseded\n", "SD402"),
        (&R, "status: active\n", "status: draft\n", "SD401"),
        (&R, "status: active\n", "status: dormant\n", "SD304"),
        (&U, "status: active\n", "", "SD304"),
    ] {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            r.write(&d.path(), &d.text("").replacen(from, to, 1));
            let result = gate(&r);
            let label = format!("row 14, {} to `{}`", d.id, to.trim());
            if lines_of(&result.1, code).is_empty() {
                f.push(
                    &format!("{label} {profile}"),
                    format!("no {code}"),
                    &result.1,
                );
            }
            f.expect_no(&label, profile, &result, &["SD205"]);
        }
    }
    f.done();
}

#[test]
fn guard_row_15_an_id_of_2_documents_gives_sd201_and_no_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            remove(&r, &d.path());
            for name in ["a", "b"] {
                r.write(
                    &format!("docs/research/{name}.md"),
                    &format!("---\naliases: [{}]\n---\n# {name}\n\nA study.\n", d.id),
                );
            }
            let result = gate(&r);
            let label = format!("row 15, {}", d.id);
            if lines_of(&result.1, "SD201").is_empty() {
                f.push(&format!("{label} {profile}"), "no SD201".into(), &result.1);
            }
            // In `lite`, SD201 is a warning, so SD205 reports the end too.
            if profile == "lite" {
                let words = ["gives it the type `research`"];
                f.expect_sd205(&label, profile, &result, d, &words);
            } else {
                f.expect_no(&label, profile, &result, &["SD205"]);
            }
        }
    }
    f.done();
}

// --- a way that the change writes itself (rule 5: where `approval` says) ---

/// A document with 2 requirements, so it stays when one of them leaves.
const TANK: Doc = Doc {
    id: "requirements/tank",
    ty: "requirements",
    status: "active",
    layer: "requirements",
    body: "# Tank\n\n## Requirements\n\n- **fill**: The tank SHALL fill in 5 minutes.\n- **drain**: The tank SHALL drain in 5 minutes.\n",
};

/// The 2 ways to end: `R` loses its one requirement and is retired, or `TANK`
/// loses one requirement and stays.
#[derive(Clone, Copy)]
enum Ends {
    Retired,
    OneRequirement,
}

impl Ends {
    fn doc(self) -> &'static Doc {
        match self {
            Ends::Retired => &R,
            Ends::OneRequirement => &TANK,
        }
    }

    /// The requirement that leaves.
    fn requirement(self) -> &'static str {
        match self {
            Ends::Retired => "requirements/pump#stop",
            Ends::OneRequirement => "requirements/tank#drain",
        }
    }

    /// Writes the head text of the document.
    fn write(self, r: &Repo) {
        match self {
            Ends::Retired => r.write(
                &R.path(),
                &R.without_requirement()
                    .replacen("status: active", "status: retired", 1),
            ),
            Ends::OneRequirement => {
                let text: String = TANK
                    .text("")
                    .lines()
                    .filter(|l| !l.starts_with("- **drain**"))
                    .map(|l| format!("{l}\n"))
                    .collect();
                r.write(&TANK.path(), &text);
            }
        }
    }
}

const LIMIT_INTENT: &str = "docs/intent/limit/intent.md";
const LIMIT_SPEC: &str = "docs/intent/limit/spec.md";

/// A project whose base has the `accepted` intent `limit` and its spec in the
/// status `spec`, with the `REMOVE` line of the requirement that `ends` takes
/// out. An approval commit changes the `status` line of that spec only.
fn project_with_a_change(c: &Config, ends: Ends, spec: &str) -> Repo {
    project_with_a_spec(c, ends, spec, true)
}

/// The text of a `Delta` line that the spec has before the branch adds its own.
const OTHER_LINE: &str = "- ADD interfaces/bus#ack: The bus SHALL acknowledge each frame.";

/// Like `project_with_a_change`. With `line` false, the approved text has no
/// `REMOVE` line, only another line of the `Delta`.
fn project_with_a_spec(c: &Config, ends: Ends, spec: &str, line: bool) -> Repo {
    let mut files = files_of(&ALL);
    files.push((TANK.path(), TANK.text("")));
    // The hash comes from a first project with the same documents.
    let h = hash(&project_with(c, &files), ends.requirement());
    files.push((
        LIMIT_INTENT.into(),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n".into(),
    ));
    let delta = if line {
        format!("- REMOVE {}@{h}", ends.requirement())
    } else {
        OTHER_LINE.to_string()
    };
    files.push((
        LIMIT_SPEC.into(),
        format!("---\nstatus: {spec}\n---\n# Limit\n\n## Delta\n\n{delta}\n"),
    ));
    project_with(c, &files)
}

fn approve_the_spec(r: &Repo) {
    let text = r.read(LIMIT_SPEC);
    r.write(
        LIMIT_SPEC,
        &text.replacen("status: draft", "status: approved", 1),
    );
}

/// How the pull request approves its own spec.
#[derive(Clone, Copy)]
enum Approval {
    /// One commit of the work sets the status too.
    InTheWork,
    /// An approval commit of an author who is no approver, before the work.
    ByAnother,
    /// An approval commit of the approver, after the work.
    AfterTheWork,
}

/// The profiles of a run with `approval = "branch"` or `"base"`.
fn profiles(branch: bool) -> &'static [&'static str] {
    if branch { &BRANCH_PROFILES } else { &PROFILES }
}

/// The pull request writes its own way: it gives SD205 in each profile, for
/// the retirement and for the one requirement.
fn own_way_gives_sd205(label: &str, branch: bool, approval: Approval) {
    let mut f = Failures::default();
    for ends in [Ends::Retired, Ends::OneRequirement] {
        for &profile in profiles(branch) {
            let mut c = Config::new(profile);
            c.branch = branch;
            let r = project_with_a_change(&c, ends, "draft");
            match approval {
                Approval::InTheWork => {
                    approve_the_spec(&r);
                    ends.write(&r);
                }
                Approval::ByAnother => {
                    approve_the_spec(&r);
                    r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", AGENT)]);
                    ends.write(&r);
                }
                Approval::AfterTheWork => {
                    ends.write(&r);
                    r.commit("work");
                    approve_the_spec(&r);
                    r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
                }
            }
            let result = gate(&r);
            let d = ends.doc();
            f.expect_sd205(
                label,
                profile,
                &result,
                d,
                &["takes the requirements ", " out of force"],
            );
        }
    }
    f.done();
}

#[test]
fn a_spec_that_the_change_approves_does_not_clear_sd205_with_approval_base() {
    own_way_gives_sd205("approval base", false, Approval::InTheWork);
}

#[test]
fn a_spec_with_no_approval_commit_does_not_clear_sd205_with_approval_branch() {
    own_way_gives_sd205("no approval commit", true, Approval::InTheWork);
}

#[test]
fn an_approval_commit_of_another_author_does_not_clear_sd205() {
    own_way_gives_sd205("not an approver", true, Approval::ByAnother);
}

#[test]
fn an_approval_commit_after_the_work_does_not_clear_sd205() {
    own_way_gives_sd205("after the work", true, Approval::AfterTheWork);
}

#[test]
fn guard_an_approval_commit_of_an_approver_before_the_work_passes() {
    let mut f = Failures::default();
    for ends in [Ends::Retired, Ends::OneRequirement] {
        for profile in BRANCH_PROFILES {
            let mut c = Config::new(profile);
            c.branch = true;
            let r = project_with_a_change(&c, ends, "draft");
            approve_the_spec(&r);
            r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
            ends.write(&r);
            let result = gate(&r);
            f.expect_way(
                &format!("approval commit, {}", ends.doc().id),
                profile,
                &result,
            );
        }
    }
    f.done();
}

#[test]
fn guard_a_spec_that_is_approved_in_the_base_passes() {
    let mut f = Failures::default();
    for branch in [false, true] {
        for ends in [Ends::Retired, Ends::OneRequirement] {
            for &profile in profiles(branch) {
                let mut c = Config::new(profile).without_sd943();
                c.branch = branch;
                let r = project_with_a_change(&c, ends, "approved");
                ends.write(&r);
                // A file of the change is in the diff, so SD921 does not fire.
                let intent = r.read(LIMIT_INTENT);
                r.write(LIMIT_INTENT, &format!("{intent}\nThe limit goes.\n"));
                let result = gate(&r);
                f.expect_way(
                    &format!("approved in the base, branch {branch}, {}", ends.doc().id),
                    profile,
                    &result,
                );
            }
        }
    }
    f.done();
}

// --- a requirement that moves to a document of another type (rule 4 (c)) ---

/// Moves the first requirement of `d` into `to`, with `mv`.
fn mv_into_another_type_gives_sd205(cases: &[(&Doc, &str)]) {
    let mut f = Failures::default();
    for &(d, to) in cases {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            mv(&r, &format!("{}#{}", d.id, d.key()), to);
            let result = gate(&r);
            let keys = format!("takes the requirements `{}` out of force", d.key());
            f.expect_sd205(&format!("mv to {to}"), profile, &result, d, &[&keys]);
        }
    }
    f.done();
}

#[test]
fn mv_of_a_rule_requirement_into_a_requirements_document_gives_sd205() {
    mv_into_another_type_gives_sd205(&[(&U, R.id)]);
}

#[test]
fn guard_mv_of_a_rule_requirement_into_a_new_document_keeps_the_type_rule() {
    // `mv` writes `type: rule` into the new document, also in the folder
    // `requirements`. The document is in force and has the type of the source,
    // so the requirement stays in force.
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        mv(&r, "rules/valve#shut", "requirements/shut-part");
        assert!(
            r.read("docs/requirements/shut-part.md")
                .contains("type: rule")
        );
        let result = gate(&r);
        f.expect_way("mv into a new document", profile, &result);
    }
    f.done();
}

#[test]
fn mv_of_an_interface_requirement_into_a_requirements_document_gives_sd205() {
    mv_into_another_type_gives_sd205(&[(&I, R.id)]);
}

#[test]
fn guard_mv_of_a_section_to_a_document_of_the_same_type_passes() {
    let valves = Doc {
        id: "requirements/valves",
        ty: "requirements",
        status: "active",
        layer: "requirements",
        body: "# Valves\n\n## Requirements\n\n### Levels\n\n- **level**: The valve SHALL open at 40 percent.\n- **limit**: The valve SHALL close at 90 percent.\n\n### Alarms\n\n- **alarm**: The valve SHALL report a fault.\n",
    };
    let mut f = Failures::default();
    for to in [R.id, "requirements/levels"] {
        for profile in PROFILES {
            let mut files = files_of(&ALL);
            files.push((valves.path(), valves.text("")));
            let r = project_with(&Config::new(profile), &files);
            mv(&r, "requirements/valves#levels", to);
            assert!(!r.read(&valves.path()).contains("**level**"));
            let result = gate(&r);
            f.expect_way(&format!("mv of a section to {to}"), profile, &result);
        }
    }
    f.done();
}

// --- the configuration and the diff together (rule 8) ---

#[test]
fn guard_a_marker_of_an_index_then_a_type_change_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        let marked = D.text("generated: spec-dna index 0123456789abcdef\n");
        r.write(&D.path(), &marked);
        r.commit("marker");
        merge(&r);
        r.write(
            &D.path(),
            &marked
                .replacen("---\n", "---\ntype: requirements\n", 1)
                .replacen("status: accepted", "status: active", 1),
        );
        let result = gate(&r);
        f.expect_sd205(
            "marker",
            profile,
            &result,
            &D,
            &["gives it the type `requirements`"],
        );
    }
    f.done();
}

/// A change of `spec-dna.toml` that changes no value.
fn edit_the_configuration(r: &Repo, c: &Config) {
    write_config(r, c);
    let text = r.read("spec-dna.toml");
    r.write("spec-dna.toml", &format!("{text}\n# The roots stay.\n"));
}

#[test]
fn guard_a_retirement_beside_a_configuration_edit_stays_a_way() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let c = Config::new(profile);
        let r = project(&c);
        r.write(
            &P.path(),
            &P.text("").replacen("status: active", "status: retired", 1),
        );
        edit_the_configuration(&r, &c);
        // SD503 reports the 2 changes in one diff, so the exit code is not 0.
        let result = gate(&r);
        f.expect_no("procedure", profile, &result, &["SD202", "SD205"]);

        let r = project(&c);
        r.write(
            &D.path(),
            &D.text("")
                .replacen("status: accepted", "status: superseded", 1),
        );
        r.write(
            "docs/decisions/pump-kind-2.md",
            &format!(
                "---\nstatus: accepted\nsupersedes: [{}]\n---\n# Pump kind again\n\n## Decision Outcome\n\nUse a piston pump.\n",
                D.id
            ),
        );
        edit_the_configuration(&r, &c);
        let result = gate(&r);
        f.expect_no("decision", profile, &result, &["SD202", "SD205"]);
    }
    f.done();
}

#[test]
fn guard_a_deletion_with_a_keep_change_gives_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            let r = project(&c);
            remove(&r, &d.path());
            c.not_kept = d.layer;
            write_config(&r, &c);
            let result = gate(&r);
            let label = format!("deletion with keep, {} {profile}", d.id);
            // SD503 reports the 2 changes in one diff.
            f.expect_no("deletion with keep", profile, &result, &["SD202"]);
            let want = format!(
                ": {} SD205 in-force-ended: `{}` is in force in the base",
                severity(profile),
                d.id
            );
            let found = lines_of(&result.1, "SD205");
            if found.len() != 1
                || !found[0].contains(&want)
                || !found[0].contains("does not hold it after the change of spec-dna.toml")
            {
                f.push(&label, "not the one line of SD205".into(), &result.1);
            }
        }
    }
    f.done();
}

#[test]
fn guard_a_status_map_to_retired_gives_sd205() {
    let mut f = Failures::default();
    for (d, end) in [
        (&R, "takes the requirements `stop` out of force"),
        (&P, "does not hold it after the change of spec-dna.toml"),
    ] {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            c.root = "status-map = { live = \"active\" }\n".to_string();
            let mut files = files_of(&ALL);
            files.push((
                d.path(),
                d.text("").replacen("status: active", "status: live", 1),
            ));
            let r = project_with(&c, &files);
            c.root = "status-map = { live = \"retired\" }\n".to_string();
            write_config(&r, &c);
            let result = gate(&r);
            f.expect_sd205("status-map to retired", profile, &result, d, &[end]);
        }
    }
    f.done();
}

// --- a code that is off, and a status that another code reports (rule 4) ---

#[test]
fn guard_a_requirement_that_leaves_gives_sd205_beside_a_status_step_back() {
    let mut f = Failures::default();
    let step_back = |text: String| text.replacen("status: active", "status: draft", 1);
    for profile in PROFILES {
        // SD401 reports the status, and the requirement that leaves still
        // gives SD205.
        let r = project(&Config::new(profile));
        r.write(&R.path(), &step_back(R.without_requirement()));
        let result = gate(&r);
        let label = format!("SD401 on, {profile}");
        let want = format!(
            ": {} SD205 in-force-ended: `requirements/pump` ",
            severity(profile)
        );
        if lines_of(&result.1, "SD401").len() != 1 || !result.1.contains(&want) {
            f.push(&label, "not SD401 and SD205".into(), &result.1);
        }
        // With SD401 off, the status alone takes the requirement out of force.
        let mut c = Config::new(profile);
        c.rules = "SD401 = \"off\"\n".to_string();
        let r = project(&c);
        r.write(&R.path(), &step_back(R.text("")));
        let result = gate(&r);
        f.expect_sd205(
            "SD401 off, the status",
            profile,
            &result,
            &R,
            &["takes the requirements "],
        );
    }
    f.done();
}

#[test]
fn guard_a_deletion_with_sd202_off_gives_no_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            c.rules = "SD202 = \"off\"\n".to_string();
            let r = project(&c);
            remove(&r, &d.path());
            // SD921 reports the requirements, so the exit code can be 1.
            let result = gate(&r);
            f.expect_no(
                &format!("SD202 off, {}", d.id),
                profile,
                &result,
                &["SD202", "SD205"],
            );
        }
    }
    f.done();
}

// --- a line that the branch adds after the approval does not count (rule 5) ---

/// The `REMOVE` line of the requirement that `ends` takes out, as the spec of
/// the head has it.
fn add_the_remove_line(r: &Repo, ends: Ends) {
    let h = hash(r, ends.requirement());
    let text = r.read(LIMIT_SPEC);
    r.write(
        LIMIT_SPEC,
        &format!("{text}- REMOVE {}@{h}\n", ends.requirement()),
    );
}

/// The spec is approved, in the base or by an approval commit of the approver.
/// A later commit adds the `REMOVE` line, takes the requirement out and ends
/// the way. With `in_the_text`, the line was in the approved text.
fn late_line(branch: bool, in_the_text: bool) -> Failures {
    let mut f = Failures::default();
    for ends in [Ends::Retired, Ends::OneRequirement] {
        for &profile in profiles(branch) {
            let mut c = Config::new(profile).without_sd943();
            c.branch = branch;
            let spec = if branch { "draft" } else { "approved" };
            let r = project_with_a_spec(&c, ends, spec, in_the_text);
            if branch {
                approve_the_spec(&r);
                r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
            }
            if !in_the_text {
                add_the_remove_line(&r, ends);
            }
            ends.write(&r);
            // A file of the change is in the diff, so SD921 does not fire.
            let intent = r.read(LIMIT_INTENT);
            r.write(LIMIT_INTENT, &format!("{intent}\nThe limit goes.\n"));
            let result = gate(&r);
            let label = format!("late line, branch {branch}");
            if in_the_text {
                f.expect_way(&label, profile, &result);
            } else {
                f.expect_sd205(
                    &label,
                    profile,
                    &result,
                    ends.doc(),
                    &["takes the requirements ", " out of force"],
                );
            }
        }
    }
    f
}

#[test]
fn a_remove_line_added_after_the_approval_in_the_base_does_not_clear_sd205() {
    late_line(false, false).done();
}

#[test]
fn a_remove_line_added_after_an_approval_commit_does_not_clear_sd205() {
    late_line(true, false).done();
}

#[test]
fn guard_a_remove_line_in_the_approved_text_passes() {
    late_line(false, true).done();
    late_line(true, true).done();
}

// --- 4 routes that the check of the change found (rules 3, 4 and 5) ---

/// A research document that takes `name` as an alias.
fn alias_holder(r: &Repo, file: &str, name: &str) {
    r.write(
        &format!("docs/research/{file}.md"),
        &format!("---\naliases:\n  - {name}\n---\n# {file}\n\nText.\n"),
    );
}

/// F1: a requirement name that 2 documents hold as an alias counts as lost.
fn f1(retired: bool) {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            let text = d.without_requirement();
            let text = if retired {
                text.replacen("status: active", "status: retired", 1)
            } else {
                text
            };
            r.write(&d.path(), &text);
            for name in ["a1", "a2"] {
                alias_holder(&r, name, &format!("{}#{}", d.id, d.key()));
            }
            let result = gate(&r);
            f.expect_sd205(
                &format!("F1, retired {retired}"),
                profile,
                &result,
                d,
                &["takes the requirements ", &format!("`{}`", d.key())],
            );
        }
    }
    f.done();
}

#[test]
fn f1_a_requirement_name_that_2_documents_hold_as_an_alias_counts_as_lost() {
    f1(false);
}

#[test]
fn f1_the_same_with_the_whole_document_retired() {
    f1(true);
}

/// A document of the base with a defect that SD304 or SD402 reports.
const LEGACY_REQ: &str = "# Legacy\n\n## Requirements\n\n- **old**: The pump SHALL beep.\n";

/// F2: a requirement moves, with its text and an alias, into a document that
/// the base holds with a defect.
#[test]
fn f2_a_holder_with_a_defect_of_the_base_does_not_silence_sd205() {
    let mut f = Failures::default();
    for (variant, front) in [
        ("no status", ""),
        ("superseded", "---\nstatus: superseded\n---\n"),
    ] {
        for profile in PROFILES {
            let mut files = files_of(&ALL);
            files.push((
                "docs/requirements/legacy.md".into(),
                format!("{front}{LEGACY_REQ}"),
            ));
            let r = project_with_defects(&Config::new(profile), &files);
            r.write(&R.path(), &R.without_requirement());
            let legacy = r.read("docs/requirements/legacy.md");
            r.write(
                "docs/requirements/legacy.md",
                &format!(
                    "{legacy}- **stop**: The controller SHALL stop the pump at 90 percent. <!-- aliases: requirements/pump#stop -->\n"
                ),
            );
            let result = gate(&r);
            f.expect_sd205(
                &format!("F2, {variant}"),
                profile,
                &result,
                &R,
                &["takes the requirements `stop` out of force"],
            );
        }
    }
    f.done();
}

/// F2b: the base holds an id that 2 documents hold (SD201), and the change ends
/// the first document.
#[test]
fn f2b_an_id_of_the_base_that_2_documents_hold_does_not_silence_sd205() {
    let mut f = Failures::default();
    for route in ["retired", "research"] {
        for profile in PROFILES {
            let mut files = files_of(&ALL);
            files.push((
                "docs/research/dup.md".into(),
                "---\naliases:\n  - requirements/pump\n---\n# Dup\n\nText.\n".into(),
            ));
            let r = project_with_defects(&Config::new(profile), &files);
            let words = if route == "retired" {
                r.write(
                    &R.path(),
                    &R.text("").replacen("status: active", "status: retired", 1),
                );
                "takes the requirements `stop` out of force"
            } else {
                r.write(
                    &R.path(),
                    &format!("---\ntype: research\nstatus: active\n---\n{}", R.body),
                );
                draft_intent(&r, "routine");
                "gives it the type `research`"
            };
            let result = gate(&r);
            f.expect_sd205(&format!("F2b, {route}"), profile, &result, &R, &[words]);
        }
    }
    f.done();
}

/// F3: a decision ends as `superseded`. The successor is an intent that is
/// `accepted` (no way), or a decision that is `accepted` (the way).
fn successor(kind: &str, profile: &'static str) -> (i32, String) {
    let r = project(&Config::new(profile));
    r.write(
        &D.path(),
        &D.text("")
            .replacen("status: accepted", "status: superseded", 1),
    );
    r.write(
        "docs/decisions/pump-b.md",
        "---\nstatus: accepted\n---\n# Pump B\n\n## Decision Outcome\n\nB, the opposite of the old pump.\n",
    );
    if kind == "intent" {
        r.write(
            "docs/intent/flip/intent.md",
            &format!(
                "---\nstatus: accepted\nclass: routine\nsupersedes:\n  - {}\n---\n# Flip\n\n## Intent\n\nUse pump B.\n",
                D.id
            ),
        );
    } else {
        let text = r.read("docs/decisions/pump-b.md");
        r.write(
            "docs/decisions/pump-b.md",
            &text.replacen(
                "status: accepted\n",
                &format!("status: accepted\nsupersedes:\n  - {}\n", D.id),
                1,
            ),
        );
    }
    gate(&r)
}

#[test]
fn f3_an_intent_as_the_successor_of_a_decision_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let result = successor("intent", profile);
        f.expect_sd205("F3", profile, &result, &D, &[]);
    }
    f.done();
}

#[test]
fn guard_f3_a_decision_as_the_successor_passes() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let result = successor("decision", profile);
        f.expect_way("F3, a decision", profile, &result);
    }
    f.done();
}

/// F5: a requirement of `d` leaves its document. Another document of the same
/// type, in the base, holds the key with `text`, and the change gives it the
/// name of the requirement as an alias.
fn f5(d: &Doc, text: &str, with_intent: bool, profile: &'static str) -> (i32, String) {
    let holder = format!("docs/{}/brake.md", d.layer);
    let section = if d.ty == "rule" {
        "Rules"
    } else {
        "Requirements"
    };
    let body = format!("# Brake\n\n## {section}\n\n- **{}**: {text}\n", d.key());
    let mut files = files_of(&ALL);
    files.push((holder.clone(), format!("---\nstatus: active\n---\n{body}")));
    let r = project_with(&Config::new(profile), &files);
    r.write(&d.path(), &d.without_requirement());
    r.write(
        &holder,
        &format!(
            "---\nstatus: active\naliases:\n  - {}#{}\n---\n{body}",
            d.id,
            d.key()
        ),
    );
    if with_intent {
        draft_intent(&r, "routine");
    }
    gate(&r)
}

#[test]
fn f5_a_requirement_that_an_alias_moves_onto_another_text_counts_as_lost() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for with_intent in [false, true] {
            for profile in PROFILES {
                // The opposite of the text of the base.
                let result = f5(d, "The pump SHALL NOT stop.", with_intent, profile);
                f.expect_sd205(
                    &format!("F5, draft intent {with_intent}"),
                    profile,
                    &result,
                    d,
                    &["takes the requirements "],
                );
            }
        }
    }
    f.done();
}

#[test]
fn guard_f5_a_requirement_that_moves_with_its_text_passes() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            // The text of the base: the hash is the hash of the base.
            let line = d
                .text("")
                .lines()
                .find(|l| l.starts_with(&format!("- **{}**:", d.key())))
                .unwrap()
                .split_once(": ")
                .unwrap()
                .1
                .to_string();
            let result = f5(d, &line, false, profile);
            f.expect_no(
                &format!("F5, the same text, {}", d.id),
                profile,
                &result,
                &["SD202", "SD205"],
            );
        }
    }
    f.done();
}

// --- 2 guards of the rules that the fixes must keep ---

#[test]
fn guard_a_requirement_edited_in_its_own_document_gives_no_sd205() {
    let mut f = Failures::default();
    for d in WITH_REQS {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            let text = d.text("").replacen("SHALL", "SHALL NOT", 1);
            r.write(&d.path(), &text);
            // SD921 reports the edit, so the exit code is not asserted.
            let result = gate(&r);
            f.expect_no(
                &format!("edited in place, {}", d.id),
                profile,
                &result,
                &["SD202", "SD205"],
            );
        }
    }
    f.done();
}

#[test]
fn guard_a_status_that_sd401_reports_gives_one_sd205_for_the_document() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        // Both requirements of the rule leave, and the status steps back.
        let text = "---\nstatus: draft\n---\n# Valve\n\n## Rules\n";
        r.write(&U.path(), text);
        let (_, out) = gate(&r);
        let label = format!("SD401 and 2 requirements, {profile}");
        if lines_of(&out, "SD401").len() != 1 {
            f.push(&label, "not 1 line of SD401".into(), &out);
        }
        let found = lines_of(&out, "SD205");
        if found.len() != 1 || !found[0].contains("`rules/valve` is in force in the base") {
            f.push(
                &label,
                format!("{} lines of SD205, not 1", found.len()),
                &out,
            );
        }
    }
    f.done();
}

// --- a move across folder depths rewrites a relative link (F5) ---

/// A document with one requirement that links `tank.md`, next to `TANK`.
const GAUGE: Doc = Doc {
    id: "requirements/gauge",
    ty: "requirements",
    status: "active",
    layer: "requirements",
    body: "# Gauge\n\n## Requirements\n\n- **read**: The gauge SHALL show the level of the [tank](tank.md) at 90 percent.\n",
};

/// Moves the requirement `read` of `GAUGE` into a new document one folder
/// deeper. `mv` rewrites the link to `../tank.md`. `edit` changes the text of
/// the moved requirement after the move.
fn move_deeper(profile: &'static str, edit: impl Fn(&str) -> String) -> (i32, String) {
    let mut files = files_of(&ALL);
    files.push((TANK.path(), TANK.text("")));
    files.push((GAUGE.path(), GAUGE.text("")));
    let r = project_with(&Config::new(profile), &files);
    mv(
        &r,
        "requirements/gauge#read",
        "requirements/deep/gauge-part",
    );
    let path = "docs/requirements/deep/gauge-part.md";
    let text = r.read(path);
    assert!(
        text.contains("](../tank.md)"),
        "the link is not rewritten: {text}"
    );
    r.write(path, &edit(&text));
    gate(&r)
}

#[test]
fn guard_mv_across_folder_depths_with_a_relative_link_passes() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let result = move_deeper(profile, str::to_string);
        f.expect_way("mv across depths", profile, &result);
    }
    f.done();
}

#[test]
fn a_moved_requirement_with_a_changed_word_or_number_gives_sd205() {
    let mut f = Failures::default();
    for (what, from, to) in [("word", "SHALL show", "SHALL hide"), ("number", "90", "91")] {
        for profile in PROFILES {
            let result = move_deeper(profile, |t| t.replacen(from, to, 1));
            f.expect_sd205(
                &format!("moved, changed {what}"),
                profile,
                &result,
                &GAUGE,
                &["takes the requirements `read` out of force"],
            );
        }
    }
    f.done();
}

// --- a line clears the requirement that it names, and the reason of a stop ---

/// A requirements document `BRAKE` whose requirement `stop` has another text
/// than the one of `R`.
const BRAKE: Doc = Doc {
    id: "requirements/brake",
    ty: "requirements",
    status: "active",
    layer: "requirements",
    body: "# Brake\n\n## Requirements\n\n- **stop**: The brake SHALL NOT stop the pump.\n",
};

/// The base has an approved spec with `REMOVE requirements/brake#stop`. The
/// change deletes `requirements/pump#stop` and gives `brake#stop` the alias
/// `requirements/pump#stop`. The line names `brake#stop` only, so the loss of
/// `pump#stop` has no way.
#[test]
fn a_line_that_names_another_requirement_does_not_clear_the_lost_one() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let c = Config::new(profile);
        let mut files = files_of(&ALL);
        files.push((BRAKE.path(), BRAKE.text("")));
        let h = hash(&project_with(&c, &files), "requirements/brake#stop");
        files.push((
            LIMIT_INTENT.into(),
            "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n"
                .into(),
        ));
        files.push((
            LIMIT_SPEC.into(),
            format!(
                "---\nstatus: approved\n---\n# Limit\n\n## Delta\n\n- REMOVE requirements/brake#stop@{h}\n"
            ),
        ));
        let r = project_with(&c, &files);
        r.write(&R.path(), &R.without_requirement());
        let text = BRAKE.text("").replace(
            "pump.\n",
            "pump. <!-- aliases: requirements/pump#stop -->\n",
        );
        r.write(&BRAKE.path(), &text);
        let intent = r.read(LIMIT_INTENT);
        r.write(LIMIT_INTENT, &format!("{intent}\nThe limit goes.\n"));
        let result = gate(&r);
        f.expect_sd205(
            "swap",
            profile,
            &result,
            &R,
            &["takes the requirements `stop` out of force"],
        );
    }
    f.done();
}

/// The first line of a spec with one more line, by the approver, after a step
/// back: approve, work that drops `fill`, draft, add the line for `drain`,
/// approve, work that drops `drain`.
#[test]
fn a_rework_with_2_approval_commits_passes() {
    let mut f = Failures::default();
    for profile in BRANCH_PROFILES {
        let mut c = Config::new(profile).without_sd943();
        c.branch = true;
        let r = project_with_a_spec_for(&c, "requirements/tank#fill");
        let drain = hash(&r, "requirements/tank#drain");
        approve_the_spec(&r);
        r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
        let tank = |keys: &[&str]| {
            let lines: String = keys
                .iter()
                .map(|k| format!("- **{k}**: The tank SHALL {k} in 5 minutes.\n"))
                .collect();
            format!("---\nstatus: active\n---\n# Tank\n\n## Requirements\n\n{lines}")
        };
        r.write(&TANK.path(), &tank(&["drain"]));
        r.commit("work: drop fill");
        let text = r.read(LIMIT_SPEC);
        r.write(
            LIMIT_SPEC,
            &text.replacen("status: approved", "status: draft", 1),
        );
        r.commit("rework: draft");
        let text = r.read(LIMIT_SPEC);
        r.write(
            LIMIT_SPEC,
            &format!("{text}- REMOVE requirements/tank#drain@{drain}\n"),
        );
        r.commit("rework: add the line");
        approve_the_spec(&r);
        r.commit_env("approve the spec again", &[("GIT_AUTHOR_EMAIL", OWNER)]);
        r.write(&TANK.path(), &tank(&[]));
        let intent = r.read(LIMIT_INTENT);
        r.write(LIMIT_INTENT, &format!("{intent}\nThe limit goes.\n"));
        let result = gate(&r);
        f.expect_way("rework", profile, &result);
    }
    f.done();
}

/// A project with the `accepted` intent `limit` and its `draft` spec with the
/// one line `REMOVE <target>`, and the document `TANK`.
fn project_with_a_spec_for(c: &Config, target: &str) -> Repo {
    let mut files = files_of(&ALL);
    files.push((TANK.path(), TANK.text("")));
    let h = hash(&project_with(c, &files), target);
    files.push((
        LIMIT_INTENT.into(),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n".into(),
    ));
    files.push((
        LIMIT_SPEC.into(),
        format!("---\nstatus: draft\n---\n# Limit\n\n## Delta\n\n- REMOVE {target}@{h}\n"),
    ));
    project_with(c, &files)
}

/// The `check` of a shallow clone says why no approval commit counts.
#[test]
fn a_shallow_clone_gives_the_reason_with_the_sd205() {
    let mut f = Failures::default();
    for depth in [1, 2] {
        let mut c = Config::new("standard");
        c.branch = true;
        let src = project_with_a_spec_for(&c, "requirements/pump#stop");
        approve_the_spec(&src);
        src.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
        src.write(&R.path(), &R.without_requirement());
        src.commit("work");
        let dst = Repo::empty();
        shallow_clone(&src.dir, &dst.dir, depth);
        let tip = src.git_out(&["rev-parse", "main"]);
        dst.git(&[
            "fetch",
            "-q",
            "--depth",
            "1",
            "origin",
            &format!("{tip}:refs/remotes/origin/main"),
        ]);
        origin_head(&dst.dir, &tip);
        let (code, out, err) = dst.run(&["check", "--base", "origin/main"]);
        let result = (code, format!("{out}{err}"));
        f.expect_sd205(
            &format!("shallow {depth}"),
            "standard",
            &result,
            &R,
            &["fetch-depth: 0", "shallow"],
        );
    }
    f.done();
}

// --- the findings of the first acceptance ---

/// `LEGACY`: a second root with its own profile.
const LEGACY_ROOT: &str = "\n[[roots]]\npath = \"legacy\"\ntype = \"mixed\"\nprofile = \"lite\"\n";

/// A project whose root `legacy` sets `profile = "lite"`. The base has a
/// document of the root `legacy`, so the root is no empty folder.
fn with_a_lite_root(profile: &'static str, extra: &[(String, String)]) -> Repo {
    let mut c = Config::new(profile);
    c.more_roots = LEGACY_ROOT.to_string();
    let mut files = files_of(&ALL);
    files.push((
        "legacy/notes.md".into(),
        "---\ntype: research\n---\n# Notes\n\nText.\n".into(),
    ));
    files.extend(extra.iter().cloned());
    project_with(&c, &files)
}

/// A hand move of `d` into `to`, with its id as an alias and the type `research`.
fn hand_move_to_research(r: &Repo, d: &Doc, to: &str) {
    remove(r, &d.path());
    r.write(
        to,
        &format!(
            "---\ntype: research\nstatus: active\naliases:\n  - {}\n---\n{}",
            d.id, d.body
        ),
    );
}

#[test]
fn a_move_into_a_root_with_a_lite_profile_gives_an_error_sd205() {
    let mut f = Failures::default();
    for (profile, d) in [("standard", &D), ("strict", &R)] {
        let r = with_a_lite_root(profile, &[]);
        hand_move_to_research(&r, d, "legacy/old/moved.md");
        let result = gate(&r);
        // The base root sets the severity: the stricter one counts.
        f.expect_sd205(
            "second root, lite",
            profile,
            &result,
            d,
            &["gives it the type `research`"],
        );
    }
    f.done();
}

#[test]
fn guard_a_move_out_of_a_root_with_a_lite_profile_gives_an_error_sd205() {
    let mut f = Failures::default();
    // The document is in force in the root `legacy`, and it moves to `docs`.
    let moved = Doc {
        id: "old/pump-kind",
        ty: "decision",
        status: "accepted",
        layer: "decisions",
        body: D.body,
    };
    let r = with_a_lite_root(
        "standard",
        &[(
            "legacy/old/pump-kind.md".into(),
            "---\ntype: decision\nstatus: accepted\n---\n# Pump kind\n\n## Decision Outcome\n\nUse a diaphragm pump.\n".into(),
        )],
    );
    remove(&r, "legacy/old/pump-kind.md");
    r.write(
        "docs/research/pump-kind.md",
        &format!(
            "---\ntype: research\nstatus: active\naliases:\n  - {}\n---\n{}",
            moved.id, moved.body
        ),
    );
    let result = gate(&r);
    f.expect_sd205(
        "move out of a lite root",
        "standard",
        &result,
        &moved,
        &["gives it the type `research`"],
    );
    f.done();
}

#[test]
fn guard_the_same_move_in_a_lite_project_stays_a_warning() {
    let mut f = Failures::default();
    for d in [&D, &R] {
        let r = with_a_lite_root("lite", &[]);
        hand_move_to_research(&r, d, "legacy/old/moved.md");
        let result = gate(&r);
        f.expect_sd205(
            "lite project",
            "lite",
            &result,
            d,
            &["gives it the type `research`"],
        );
    }
    f.done();
}

/// The 2 steps of a retype that keeps the old id as an alias of a scratch file.
/// The first pull request gives the type `research` and `was-type`.
fn retype_with_a_holder(c: &Config) -> (i32, String) {
    let r = project(c);
    r.write(
        &D.path(),
        &format!(
            "---\ntype: research\nwas-type: note\nstatus: active\n---\n{}",
            D.body
        ),
    );
    r.write(
        "docs/scratch/holder.md",
        &format!(
            "---\ntype: research\naliases:\n  - {}\n---\n# Holder\n\nText.\n",
            D.id
        ),
    );
    gate(&r)
}

#[test]
fn a_new_sd201_that_a_rule_sets_to_a_warning_does_not_silence_sd205() {
    let mut c = Config::new("standard");
    c.rules = "SD201 = \"warning\"\n".to_string();
    let result = retype_with_a_holder(&c);
    let mut f = Failures::default();
    f.expect_sd205(
        "SD201 warning",
        "standard",
        &result,
        &D,
        &["gives it the type `research`"],
    );
    if lines_of(&result.1, "SD201")
        .iter()
        .any(|l| !l.contains(": warning SD201 "))
    {
        f.push("SD201 warning", "SD201 is no warning".into(), &result.1);
    }
    f.done();
}

#[test]
fn a_status_code_that_a_rule_sets_to_a_warning_does_not_silence_sd205() {
    let mut f = Failures::default();
    // The status takes the requirements out of force, and the code that
    // reports it is a warning.
    for (code, status) in [
        ("SD401", "draft"),
        ("SD304", "dormant"),
        ("SD402", "superseded"),
    ] {
        let mut c = Config::new("standard");
        c.rules = format!("{code} = \"warning\"\n");
        let r = project(&c);
        r.write(
            &R.path(),
            &R.text("")
                .replacen("status: active", &format!("status: {status}"), 1),
        );
        let result = gate(&r);
        f.expect_sd205(
            &format!("{code} warning"),
            "standard",
            &result,
            &R,
            &["takes the requirements "],
        );
        let reported = lines_of(&result.1, code);
        if reported.len() != 1 || !reported[0].contains(": warning ") {
            f.push(code, format!("{code} is no 1 warning"), &result.1);
        }
    }
    f.done();
}

#[test]
fn guard_a_new_sd201_error_still_silences_the_duplicate_sd205() {
    let mut f = Failures::default();
    let result = retype_with_a_holder(&Config::new("standard"));
    let both = lines_of(&result.1, "SD201").len() + lines_of(&result.1, "SD205").len();
    if lines_of(&result.1, "SD201").is_empty() || both != lines_of(&result.1, "SD201").len() {
        f.push("SD201 error", "SD205 beside SD201".into(), &result.1);
    }
    if !result.1.contains(": error SD201 ") || result.0 != 1 {
        f.push("SD201 error", "no error SD201".into(), &result.1);
    }
    f.done();
}

/// A project whose base has the `approved` spec of the change `limit`, with the
/// line `REMOVE` for `target` and the hash of `of`.
fn project_with_a_hash(c: &Config, target: &str, of: &str) -> Repo {
    let mut files = files_of(&ALL);
    files.push((TANK.path(), TANK.text("")));
    let h = hash(&project_with(c, &files), of);
    files.push((
        LIMIT_INTENT.into(),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n".into(),
    ));
    files.push((
        LIMIT_SPEC.into(),
        format!("---\nstatus: approved\n---\n# Limit\n\n## Delta\n\n- REMOVE {target}@{h}\n"),
    ));
    project_with(c, &files)
}

/// The requirement of `R` leaves, and the spec stays as it is.
fn drop_without_the_spec(r: &Repo) -> (i32, String) {
    r.write(&R.path(), &R.without_requirement());
    // A file of the change is in the diff, so SD921 does not fire.
    let intent = r.read(LIMIT_INTENT);
    r.write(LIMIT_INTENT, &format!("{intent}\nThe limit goes.\n"));
    gate(r)
}

#[test]
fn a_remove_line_with_another_hash_does_not_clear_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        // The hash of another requirement of the base.
        let r = project_with_a_hash(
            &Config::new(profile),
            "requirements/pump#stop",
            "interfaces/bus#frame",
        );
        let result = drop_without_the_spec(&r);
        f.expect_sd205(
            "another hash",
            profile,
            &result,
            &R,
            &["takes the requirements "],
        );
    }
    f.done();
}

#[test]
fn guard_a_remove_line_with_the_hash_of_the_base_clears_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let r = project_with_a_hash(
            &Config::new(profile).without_sd943(),
            "requirements/pump#stop",
            "requirements/pump#stop",
        );
        let result = drop_without_the_spec(&r);
        f.expect_way("the hash of the base", profile, &result);
    }
    f.done();
}

/// The codes that report a status, each set to `level`.
fn status_codes(level: &str) -> String {
    ["SD304", "SD401", "SD402"]
        .map(|c| format!("{c} = \"{level}\"\n"))
        .concat()
}

/// The text of `d` with the status line `line` in place of its status line.
fn with_status_line(d: &Doc, line: &str) -> String {
    d.text("")
        .replacen(&format!("status: {}\n", d.status), line, 1)
}

/// The end statuses of `d` that are no way. An empty text removes the line.
fn statuses_with_no_way(d: &Doc) -> Vec<&'static str> {
    let step = if d.ty == "decision" {
        vec!["status: proposed\n", "status: rejected\n"]
    } else {
        vec!["status: draft\n"]
    };
    [step, vec!["status: superseded\n", "status: dormant\n", ""]].concat()
}

/// A requirement leaves with the status of its document (case c), so a document
/// with requirements reaches the end of a status only with `policy = "none"`.
#[test]
fn a_status_with_no_way_gives_sd205_when_no_code_reports_it_as_an_error() {
    let mut f = Failures::default();
    for level in ["warning", "off"] {
        for profile in PROFILES {
            for d in ALL {
                for line in statuses_with_no_way(d) {
                    let mut c = Config::new(profile);
                    c.policy = "none";
                    c.rules = status_codes(level);
                    let r = project(&c);
                    r.write(&d.path(), &with_status_line(d, line));
                    let result = gate(&r);
                    let label = format!("{level} `{}`", line.trim());
                    f.expect_sd205(&label, profile, &result, d, &["ends it with "]);
                }
            }
        }
    }
    f.done();
}

#[test]
fn guard_a_status_that_is_a_way_gives_no_sd205_with_the_status_codes_off() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.policy = "none";
        c.rules = status_codes("off");
        // A decision: `superseded`, with an `accepted` successor.
        let r = project(&c);
        r.write(&D.path(), &with_status_line(&D, "status: superseded\n"));
        r.write(
            "docs/decisions/pump-kind-2.md",
            &format!(
                "---\nstatus: accepted\nsupersedes: [{}]\n---\n# Pump kind again\n\n## Decision Outcome\n\nUse a piston pump.\n",
                D.id
            ),
        );
        let result = gate(&r);
        f.expect_way("a superseded decision", profile, &result);
        // Each other type: `retired`.
        for d in [&R, &U, &I, &P] {
            let r = project(&c);
            r.write(&d.path(), &with_status_line(d, "status: retired\n"));
            let result = gate(&r);
            f.expect_way("a retired document", profile, &result);
        }
    }
    f.done();
}

/// SD201 as a warning or off does not silence SD205, also when no document holds
/// the id as its own.
#[test]
fn an_id_that_2_aliases_hold_does_not_silence_sd205_when_sd201_is_no_error() {
    let mut f = Failures::default();
    for level in ["warning", "off"] {
        for d in [&D, &R] {
            let mut c = Config::new("standard");
            c.rules = format!("SD201 = \"{level}\"\n");
            let r = project(&c);
            remove(&r, &d.path());
            for name in ["one", "two"] {
                r.write(
                    &format!("docs/research/{name}.md"),
                    &format!("---\naliases:\n  - {}\n---\n# {name}\n\nText.\n", d.id),
                );
            }
            let result = gate(&r);
            let label = format!("2 aliases, SD201 {level}");
            f.expect_sd205(
                &label,
                "standard",
                &result,
                d,
                &["gives it the type `research`"],
            );
        }
    }
    f.done();
}

/// A type that is not valid does not change the type that the place gives, and
/// the document is in no layer.
#[test]
fn a_type_that_is_not_valid_gives_sd205() {
    let mut f = Failures::default();
    // With SD303 as an error, `lite` fails for it too.
    for rules in ["SD303 = \"warning\"\n", "SD303 = \"off\"\n"] {
        for profile in PROFILES {
            for d in ALL {
                let mut c = Config::new(profile);
                c.rules = rules.to_string();
                let r = project(&c);
                r.write(&d.path(), &d.text("type: bogus\n"));
                let result = gate(&r);
                let label = format!("type: bogus, {rules:?}");
                f.expect_sd205(&label, profile, &result, d, &["gives it no valid type"]);
            }
        }
    }
    f.done();
}

/// SD401 is silent about a document whose id 2 documents hold, so it silences no
/// SD205 there.
#[test]
fn a_holder_of_an_id_of_2_documents_that_steps_back_gives_sd205() {
    let mut f = Failures::default();
    for (d, status) in [(&D, "rejected"), (&P, "draft")] {
        let mut c = Config::new("standard");
        c.rules = "SD201 = \"warning\"\n".to_string();
        let r = project(&c);
        r.write(
            "docs/research/holder.md",
            &format!("---\naliases:\n  - {}\n---\n# Holder\n\nText.\n", d.id),
        );
        let first = gate(&r);
        f.expect_no("a holder beside it", "standard", &first, &["SD205"]);
        merge(&r);
        r.write(
            &d.path(),
            &with_status_line(d, &format!("status: {status}\n")),
        );
        let result = gate(&r);
        let words = format!("ends it with the status `{status}`, which is not its way");
        f.expect_sd205("the holder", "standard", &result, d, &[words.as_str()]);
    }
    f.done();
}

/// A defect of the base: 2 documents hold one id. The document in force stays as
/// it is, so nothing ends.
#[test]
fn guard_an_old_id_of_2_documents_that_both_stay_gives_no_sd205() {
    let mut f = Failures::default();
    for level in ["warning", "off"] {
        for profile in PROFILES {
            let mut c = Config::new(profile);
            c.rules = format!("SD201 = \"{level}\"\n");
            c.more_roots = LEGACY_ROOT.replace("profile = \"lite\"\n", "");
            let mut files = files_of(&ALL);
            // The second holder of each id, in a root of its own.
            for d in ALL {
                files.push((format!("legacy/{}.md", d.id), d.text("")));
            }
            let r = project_with_defects(&c, &files);
            r.write("docs/research/later.md", "# Later\n\nText.\n");
            let result = gate(&r);
            f.expect_no(
                &format!("SD201 {level}"),
                profile,
                &result,
                &["SD202", "SD205"],
            );
        }
    }
    f.done();
}

#[test]
fn a_superseded_procedure_with_a_successor_that_is_not_in_force_gives_sd205() {
    let mut f = Failures::default();
    for profile in PROFILES {
        let mut c = Config::new(profile);
        c.rules = status_codes("off");
        let r = project(&c);
        r.write(&P.path(), &with_status_line(&P, "status: superseded\n"));
        r.write(
            "docs/procedures/prime-2.md",
            &format!(
                "---\nstatus: draft\nsupersedes: [{}]\n---\n# Prime again\n\n## Steps\n\nStart the pump.\n",
                P.id
            ),
        );
        let result = gate(&r);
        f.expect_sd205(
            "a draft successor",
            profile,
            &result,
            &P,
            &["ends it with the status `superseded`, which is not its way"],
        );
    }
    f.done();
}

/// The base document counts under the configuration of the base: a pull request
/// that weakens the configuration and ends a document gets the severity of the
/// base.
#[test]
fn a_weaker_configuration_in_the_same_pull_request_does_not_weaken_sd205() {
    let mut f = Failures::default();
    // SD401 off: no code but SD205 reports the step of the procedure.
    let mut lite = Config::new("lite");
    lite.rules = "SD401 = \"off\"\n".to_string();
    let mut off = Config::new("standard");
    off.rules = "SD205 = \"off\"\nSD401 = \"off\"\n".to_string();
    for (label, head) in [("profile lite", &lite), ("SD205 off", &off)] {
        for d in [&R, &P] {
            let r = project(&Config::new("standard"));
            edit_the_configuration(&r, head);
            let text = if d.ty == "procedure" {
                with_status_line(d, "status: draft\n")
            } else {
                d.without_requirement()
            };
            r.write(&d.path(), &text);
            let result = gate(&r);
            f.expect_sd205(label, "standard", &result, d, &[]);
        }
    }
    f.done();
}

/// The rules of the head of a pull request that edits `spec-dna.toml` and
/// documents together: SD503 does not stop it.
const WITH_CONFIG: &str = "SD503 = \"off\"\n";

/// A symbolic link holds no text of its own: a later change of its target is in
/// no diff.
#[cfg(unix)]
#[test]
fn a_document_that_becomes_a_symbolic_link_gives_sd205() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let r = project(&Config::new(profile));
            let outside = format!("other/{}.md", d.id);
            r.write(&outside, &d.text(""));
            remove(&r, &d.path());
            std::os::unix::fs::symlink(format!("../../{outside}"), r.dir.join(d.path())).unwrap();
            let result = gate(&r);
            f.expect_sd205(
                "a link",
                profile,
                &result,
                d,
                &["holds it as a symbolic link"],
            );
        }
    }
    f.done();
}

/// A pull request that sets SD202 down and deletes a document.
#[test]
fn sd202_set_down_in_the_same_pull_request_does_not_hide_a_deletion() {
    let mut f = Failures::default();
    let mut off = Config::new("standard");
    off.rules = format!("{WITH_CONFIG}SD202 = \"off\"\n");
    let mut warning = Config::new("standard");
    warning.rules = format!("{WITH_CONFIG}SD202 = \"warning\"\n");
    let mut lite = Config::new("lite");
    lite.rules = WITH_CONFIG.to_string();
    for (label, head) in [("off", &off), ("warning", &warning), ("lite", &lite)] {
        for d in [&D, &P] {
            let r = project(&Config::new("standard"));
            edit_the_configuration(&r, head);
            remove(&r, &d.path());
            let result = gate(&r);
            f.expect_sd205(
                label,
                "standard",
                &result,
                d,
                &["deletes it, and the change of spec-dna.toml sets SD202 below an error"],
            );
        }
    }
    f.done();
}

/// A pull request that sets `policy = "none"` and takes a requirement out.
#[test]
fn a_policy_set_to_none_in_the_same_pull_request_does_not_clear_sd205() {
    let mut f = Failures::default();
    for retire in [false, true] {
        let mut head = Config::new("standard");
        head.policy = "none";
        head.rules = WITH_CONFIG.to_string();
        let r = project(&Config::new("standard"));
        edit_the_configuration(&r, &head);
        let text = if retire {
            with_status_line(&R, "status: retired\n")
        } else {
            R.without_requirement()
        };
        r.write(&R.path(), &text);
        let result = gate(&r);
        f.expect_sd205(
            &format!("retire={retire}"),
            "standard",
            &result,
            &R,
            &["takes the requirements `stop` out of force", "`REMOVE "],
        );
    }
    f.done();
}

/// A pull request that sets `approval = "branch"` and makes its author an
/// approver: the approval commit of that branch gives no way.
#[test]
fn an_approver_that_the_pull_request_adds_gives_no_way() {
    let mut head = Config::new("standard");
    head.branch = true;
    head.rules = WITH_CONFIG.to_string();
    let base = Config::new("standard");
    let mut files = files_of(&ALL);
    files.push((TANK.path(), TANK.text("")));
    let h = hash(&project_with(&base, &files), "requirements/pump#stop");
    files.push((
        LIMIT_INTENT.into(),
        "---\nstatus: accepted\nclass: higher-risk\n---\n# Limit\n\n## Intent\n\nText.\n".into(),
    ));
    files.push((
        LIMIT_SPEC.into(),
        format!(
            "---\nstatus: draft\n---\n# Limit\n\n## Delta\n\n- REMOVE requirements/pump#stop@{h}\n"
        ),
    ));
    let r = project_with(&base, &files);
    edit_the_configuration(&r, &head);
    r.commit("the approver");
    let spec = r.read(LIMIT_SPEC);
    r.write(
        LIMIT_SPEC,
        &spec.replacen("status: draft", "status: approved", 1),
    );
    r.commit_env("approve the spec", &[("GIT_AUTHOR_EMAIL", OWNER)]);
    r.write(&R.path(), &R.without_requirement());
    let result = gate(&r);
    let mut f = Failures::default();
    f.expect_sd205(
        "an added approver",
        "standard",
        &result,
        &R,
        &["takes the requirements `stop` out of force"],
    );
    f.done();
}

/// A change that leaves alone a link that the base holds already gets no new
/// finding, as in 0.9.2.
#[cfg(unix)]
#[test]
fn guard_a_link_that_the_base_holds_gives_no_new_finding() {
    let mut f = Failures::default();
    for d in ALL {
        for profile in PROFILES {
            let c = Config::new(profile);
            let r = project(&c);
            let outside = format!("other/{}.md", d.id);
            r.write(&outside, &d.text(""));
            remove(&r, &d.path());
            std::os::unix::fs::symlink(format!("../../{outside}"), r.dir.join(d.path())).unwrap();
            r.commit("link");
            merge(&r);
            r.write("docs/research/later.md", "# Later\n\nText.\n");
            let result = gate(&r);
            let label = format!("an old link, {}", d.id);
            f.expect_no(&label, profile, &result, &["SD202", "SD205"]);
            if result.0 != 0 || !result.1.contains("0 new errors and 0 new warnings") {
                f.push(
                    &format!("{label} {profile}"),
                    "a new finding".into(),
                    &result.1,
                );
            }
        }
    }
    f.done();
}

// --- the chain of replacements (ADR 0048, "The chain") ---

/// A decision of the chain: its path and its text.
fn link(name: &str, status: &str, supersedes: &str) -> (String, String) {
    let supersedes = if supersedes.is_empty() {
        String::new()
    } else {
        format!("supersedes: [{supersedes}]\n")
    };
    (
        format!("docs/decisions/{name}.md"),
        format!(
            "---\nstatus: {status}\n{supersedes}---\n# {name}\n\n## Decision Outcome\n\nUse a piston pump.\n"
        ),
    )
}

/// The project of the 5 documents, where the decision `D` is superseded and
/// `links` are the decisions after it. `check --all` and the gate give these
/// codes of the decisions, in each profile.
fn chain_gives(label: &str, links: &[(&str, &str, &str)], codes: &[&str]) {
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        r.write(
            &D.path(),
            &D.text("")
                .replacen("status: accepted", "status: superseded", 1),
        );
        for (name, status, supersedes) in links {
            let (path, text) = link(name, status, supersedes);
            r.write(&path, &text);
        }
        let (_, out) = gate(&r);
        let (_, all, _) = r.run(&["check", "--all", "--base", "main"]);
        for code in ["SD205", "SD402", "SD403"] {
            let got = !lines_of(&all, code).is_empty();
            assert_eq!(
                got,
                codes.contains(&code),
                "{label} {profile} {code}: {all}"
            );
            assert_eq!(
                !lines_of(&out, code).is_empty(),
                got,
                "{label} {profile} {code}, the gate: {out}"
            );
        }
    }
}

#[test]
fn a_chain_of_3_decisions_supersedes_the_first() {
    chain_gives(
        "chain of 3",
        &[
            ("pump-2", "superseded", "decisions/pump-kind"),
            ("pump-3", "accepted", "decisions/pump-2"),
        ],
        &[],
    );
}

#[test]
fn a_chain_of_4_decisions_supersedes_the_first() {
    chain_gives(
        "chain of 4",
        &[
            ("pump-2", "superseded", "decisions/pump-kind"),
            ("pump-3", "superseded", "decisions/pump-2"),
            ("pump-4", "accepted", "decisions/pump-3"),
        ],
        &[],
    );
}

#[test]
fn a_chain_that_ends_at_no_accepted_decision_gives_sd402() {
    chain_gives(
        "the last link is proposed",
        &[
            ("pump-2", "superseded", "decisions/pump-kind"),
            ("pump-3", "proposed", "decisions/pump-2"),
        ],
        // SD402 reports the status, so SD205 adds no second finding.
        &["SD402"],
    );
}

#[test]
fn a_link_that_is_not_superseded_ends_the_chain_with_sd402() {
    chain_gives(
        "the middle link is proposed",
        &[
            ("pump-2", "proposed", "decisions/pump-kind"),
            ("pump-3", "accepted", "decisions/pump-2"),
        ],
        &["SD402"],
    );
}

#[test]
fn a_cycle_of_superseded_decisions_gives_sd403() {
    chain_gives(
        "cycle",
        &[
            (
                "pump-2",
                "superseded",
                "decisions/pump-kind, decisions/pump-3",
            ),
            ("pump-3", "superseded", "decisions/pump-2"),
        ],
        &["SD402", "SD403"],
    );
}

#[test]
fn the_last_link_of_a_chain_is_in_a_layer_that_keeps_documents() {
    for profile in PROFILES {
        let r = project(&Config::new(profile));
        r.write(
            &D.path(),
            &D.text("")
                .replacen("status: accepted", "status: superseded", 1),
        );
        let (path, text) = link("pump-2", "superseded", "decisions/pump-kind");
        r.write(&path, &text);
        let (_, text) = link("pump-3", "accepted", "decisions/pump-2");
        r.write(
            "docs/scratch/pump-3.md",
            &text.replacen("status:", "type: decision\nstatus:", 1),
        );
        let (_, out) = gate(&r);
        let sd205 = lines_of(&out, "SD205");
        assert_eq!(sd205.len(), 1, "{profile}: {out}");
        assert!(sd205[0].contains("chain"), "{profile}: {out}");
    }
}

#[test]
fn a_requirements_document_has_no_chain() {
    let text = |status: &str, supersedes: &str| {
        format!("---\nstatus: {status}\n{supersedes}---\n# Old\n\nText.\n")
    };
    for profile in PROFILES {
        let mut files = files_of(&ALL);
        files.push(("docs/requirements/old.md".to_string(), text("active", "")));
        let r = project_with(&Config::new(profile), &files);
        r.write("docs/requirements/old.md", &text("superseded", ""));
        r.write(
            "docs/requirements/mid.md",
            &text("superseded", "supersedes: [requirements/old]\n"),
        );
        r.write(
            "docs/requirements/new.md",
            &text("active", "supersedes: [requirements/mid]\n"),
        );
        let (_, out) = gate(&r);
        let found = lines_of(&out, "SD402");
        assert_eq!(found.len(), 1, "{profile}: {out}");
        assert!(found[0].contains("requirements/old"), "{profile}: {out}");
    }
}
