//! A property of the link forms: for each form of the table
//! `tests/fixtures/link_forms/table.txt`, after `mv`, `mv --type` and `adopt`
//! move the target, `check` gives no SD102 and no "locked text links a file
//! that no longer exists" for a plain document and for the locked text of an
//! accepted decision. The command follows the link, or it names the link and
//! stops. The fixtures use example names only.

mod common;

use common::*;

const CONFIG: &str = "profile = \"standard\"\n\n[change]\npolicy = \"three-class\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

/// The forms of the table: the label and the body.
fn table() -> Vec<(String, String)> {
    let text = include_str!("fixtures/link_forms/table.txt");
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        // The lines before the first label are the comment of the file.
        if let Some(label) = line.strip_prefix("=== ") {
            out.push((label.to_string(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out.into_iter()
        .map(|(l, b)| (l, b.replace("\\r", "\r").replace("\\t", "\t")))
        .collect()
}

fn project(branch: &str) -> Repo {
    let r = Repo::with_config(CONFIG);
    r.write(
        "docs/procedures/prime(1).md",
        "---\nstatus: active\n---\n# Prime\n\n## Steps\n\nOpen the inlet.\n",
    );
    r.write("docs/img/a.png", "png");
    for (label, body) in table() {
        r.write(
            &format!("docs/notes/{label}.md"),
            &format!("---\ntype: research\n---\n# Note {label}\n\n## Text\n\n{body}"),
        );
        r.write(
            &format!("docs/decisions/{label}.md"),
            &format!(
                "---\nstatus: accepted\n---\n# Kind {label}\n\n## Decision Outcome\n\nUse it.\n\n{body}"
            ),
        );
    }
    r.commit("base");
    origin_head(&r.dir, "main");
    r.git(&["switch", "-q", "-c", branch]);
    r
}

/// The documents with a link that `check` finds broken, or that the locked
/// text of a decision names with a path that is gone.
fn broken(r: &Repo) -> Vec<String> {
    let (code, out, err) = r.run(&["check", "--all"]);
    let mut found: Vec<String> = format!("{out}{err}")
        .lines()
        .filter(|l| l.contains("SD102") || l.contains("no longer exists"))
        .map(|l| l.split(':').next().unwrap_or(l).to_string())
        .collect();
    found.sort();
    found.dedup();
    if found.is_empty() {
        assert_eq!(code, 0, "{out}{err}");
    }
    found
}

fn gate_errors(r: &Repo) -> String {
    r.commit("change");
    let (code, out, err) = r.run(&["check", "--base", "main"]);
    if code == 0 {
        String::new()
    } else {
        format!("{out}{err}")
    }
}

fn answers(r: &Repo, text: &str) -> String {
    let path = r.dir.join(".git/answers.toml");
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn assert_property(r: &Repo, how: &str) {
    let found = broken(r);
    assert!(
        found.is_empty(),
        "{how}: {} documents have a link that was not followed:\n{}",
        found.len(),
        found.join("\n")
    );
    let errors = gate_errors(r);
    assert!(errors.is_empty(), "{how}: {errors}");
}

#[test]
fn the_table_has_about_40_forms() {
    assert!(table().len() >= 40, "{}", table().len());
}

#[test]
fn mv_follows_each_form_of_the_table_or_stops() {
    let r = project("work");
    let (code, out, err) = r.run(&["mv", "procedures/prime(1)", "procedures/deep/moved"]);
    if code == 0 {
        assert_property(&r, "mv");
    } else {
        // A stop names the link and changes no file.
        assert_eq!(r.git_out(&["status", "--porcelain"]), "", "{out}{err}");
        panic!("mv stopped: {out}{err}");
    }
}

#[test]
fn mv_type_follows_each_form_of_the_table_or_stops() {
    let r = project("work");
    let (code, out, err) = r.run(&["mv", "procedures/prime(1)", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_property(&r, "mv --type");
}

#[test]
fn adopt_follows_each_form_of_the_table_or_stops() {
    let r = project("adopt");
    let file = answers(&r, "[types]\n\"procedures/prime(1)\" = \"rule\"\n");
    let (code, out, err) = r.run(&["adopt", "--answers", &file]);
    assert_eq!(code, 0, "{out}{err}");
    assert_property(&r, "adopt");
}
