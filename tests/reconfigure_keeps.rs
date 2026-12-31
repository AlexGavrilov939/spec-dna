//! `init --reconfigure` edits `spec-dna.toml` in place (ADR 0061, rules 1 to 4):
//! each byte outside a changed key stays.

mod common;

use common::Repo;

/// A repository with the files of `init`, and a commit.
fn project() -> Repo {
    let repo = Repo::new();
    repo.write("docs/a.md", "# Notes\n\nSome text.\n");
    let (code, out, err) = repo.run(&["init", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    repo.commit("base");
    repo
}

fn answers(repo: &Repo, text: &str) -> String {
    repo.write("answers.toml", text);
    "answers.toml".to_string()
}

fn reconfigure(repo: &Repo, text: &str) -> (i32, String) {
    let file = answers(repo, text);
    let (code, out, err) = repo.run(&["init", "--reconfigure", "--answers", &file]);
    (code, format!("{out}{err}"))
}

fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// The lines of `old` that `new` does not hold, and the lines of `new` that
/// `old` does not hold.
fn changed<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    let (a, b) = (lines(old), lines(new));
    (
        a.iter().filter(|l| !b.contains(l)).copied().collect(),
        b.iter().filter(|l| !a.contains(l)).copied().collect(),
    )
}

#[test]
fn a_run_with_the_same_answers_writes_no_byte_of_the_file() {
    let repo = project();
    let mut text = repo.read("spec-dna.toml");
    text = format!("# my top comment\n{text}\n# my last comment\n");
    text = text.replace(
        "profile = \"standard\"",
        "# my choice\nprofile = \"standard\"",
    );
    repo.write("spec-dna.toml", &text);
    let (code, out, err) = repo.run(&["init", "--reconfigure", "--non-interactive"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(repo.read("spec-dna.toml"), text);
}

#[test]
fn a_changed_answer_changes_its_line_and_no_comment() {
    let repo = project();
    let text = repo
        .read("spec-dna.toml")
        .replace("[change]  #", "# my note on the table\n[change]  #")
        .replace(
            "profile = \"standard\"",
            "# my choice\nprofile = \"standard\"",
        );
    repo.write("spec-dna.toml", &text);
    repo.commit("comments");
    let file = answers(&repo, "harness-models = [\"verifier=sonnet:medium\"]\n");
    let (_, out, _) = repo.run(&["init", "--reconfigure", "--answers", &file, "--dry-run"]);
    assert!(
        out.contains("change spec-dna.toml (the keys that differ; each comment stays)"),
        "{out}"
    );
    let (code, out) = reconfigure(&repo, "harness-models = [\"verifier=sonnet:medium\"]\n");
    assert_eq!(code, 0, "{out}");
    let new = repo.read("spec-dna.toml");
    let (gone, added) = changed(&text, &new);
    assert_eq!(
        gone.len(),
        1,
        "old lines that are gone: {gone:?}\nnew lines: {added:?}"
    );
    assert!(gone[0].starts_with("verifier = "), "{gone:?}");
    assert_eq!(
        added,
        ["verifier = { claude-code = \"sonnet\", effort = \"medium\" }"]
    );
    assert!(
        new.contains("# my note on the table\n") && new.contains("# my choice\n"),
        "{new}\n{out}"
    );
}

#[test]
fn crlf_and_a_missing_final_newline_stay() {
    let repo = project();
    let text = repo
        .read("spec-dna.toml")
        .replace(
            "profile = \"standard\"",
            "# my choice\nprofile = \"standard\"",
        )
        .replace('\n', "\r\n");
    let text = text.trim_end().to_string();
    repo.write("spec-dna.toml", &text);
    repo.commit("crlf");
    let (code, out) = reconfigure(&repo, "harness-models = [\"verifier=sonnet:medium\"]\n");
    assert_eq!(code, 0, "{out}");
    let new = repo.read("spec-dna.toml");
    assert!(!new.ends_with('\n'), "{new:?}");
    assert!(
        !new.replace("\r\n", "").contains('\n'),
        "a bare LF in {new:?}"
    );
    assert!(
        new.contains("# my choice\r\n") && new.contains("claude-code = \"sonnet\""),
        "{new:?}\n{out}"
    );
    let (gone, added) = changed(&text, &new);
    assert_eq!((gone.len(), added.len()), (1, 1), "{gone:?} {added:?}");
}

#[test]
fn tables_in_an_unusual_order_stay_in_it() {
    let repo = project();
    let text = repo.read("spec-dna.toml");
    // Reverse the blocks that start with a header.
    let mut blocks: Vec<String> = vec![String::new()];
    for l in text.split_inclusive('\n') {
        if l.starts_with('[') {
            blocks.push(String::new());
        }
        blocks.last_mut().unwrap().push_str(l);
    }
    let head = blocks.remove(0);
    blocks.reverse();
    let reversed = format!("{head}{}", blocks.concat());
    assert_eq!(reversed.len(), text.len());
    let headers = |t: &str| -> Vec<String> {
        t.lines()
            .filter(|l| l.starts_with('['))
            .map(String::from)
            .collect()
    };
    repo.write("spec-dna.toml", &reversed);
    repo.commit("reversed");
    let (code, out) = reconfigure(&repo, "harness-models = [\"verifier=sonnet:medium\"]\n");
    assert_eq!(code, 0, "{out}");
    let new = repo.read("spec-dna.toml");
    assert_eq!(headers(&new), headers(&reversed));
    let (gone, added) = changed(&reversed, &new);
    assert_eq!((gone.len(), added.len()), (1, 1), "{gone:?} {added:?}");
}

#[test]
fn a_new_table_goes_to_the_end_and_the_rest_stays() {
    let repo = project();
    let text = repo.read("spec-dna.toml").replace(
        "profile = \"standard\"",
        "# my choice\nprofile = \"standard\"",
    );
    repo.write("spec-dna.toml", &text);
    repo.commit("comment");
    // The level `none` writes no other key of the harness.
    let (code, out) = reconfigure(&repo, "harness = \"none\"\n");
    assert_eq!(code, 0, "{out}");
    let new = repo.read("spec-dna.toml");
    assert!(new.contains("# my choice\n"), "{new}");
    assert!(new.contains("level = \"none\""), "{new}");
    assert!(
        !new.contains("[harness.roles]"),
        "the level none holds no role: {new}"
    );
}
