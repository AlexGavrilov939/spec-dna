//! Integration tests of SD205 (`in-force-ended`): a document in force in the base
//! ends with no way of its type (spec of the change `in-force-ended`). The row
//! numbers are the rows of item 1 of docs/dev/0.9.3.md. A test with `guard_` in
//! its name describes a way or a case that gives no SD205: it passes before and
//! after the check exists.
//!
//! Each project is on a branch `main` with one document in force of each of 5
//! types, so each route also shows that the other documents give no diagnostic.
//! Each test runs in the 3 profiles, and it reports each profile that differs.

mod common;

use common::*;
use std::fs;

const PROFILES: [&str; 3] = ["lite", "standard", "strict"];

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
}

impl Config {
    fn new(profile: &'static str) -> Config {
        Config {
            profile,
            policy: "",
            top: String::new(),
            rules: String::new(),
            root: String::new(),
            more_roots: String::new(),
            not_kept: "",
        }
    }

    /// The text after the pin.
    fn text(&self) -> String {
        let policy = match (self.policy, self.profile) {
            ("", "lite") => "two-class",
            ("", _) => "three-class",
            (p, _) => p,
        };
        let mut t = format!(
            "profile = \"{}\"\n{}\n[change]\npolicy = \"{policy}\"\napproval = \"base\"\nhigh-risk-layers = [\"rules\"]\n",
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
    let r = Repo::new();
    write_config(&r, c);
    for (path, text) in files {
        r.write(path, text);
    }
    r.commit("base");
    let (code, out, err) = r.run(&["check", "--all"]);
    assert_eq!(code, 0, "the base is not clean: {out}{err}");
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
            let end = format!(
                "puts it in the layer `{}`, which does not keep documents forever",
                d.layer
            );
            f.expect_sd205("row 19, keep", profile, &result, d, &[&end]);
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
        let c = Config::new(profile);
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
            f.expect_no(&label, profile, &result, &["SD205"]);
        }
    }
    f.done();
}
