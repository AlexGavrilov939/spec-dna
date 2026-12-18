//! Tests that each form of `mv` refuses a path through a symbolic link: the
//! 2-argument move, `--type` and `--split`. A layer folder that is a tracked
//! link to a folder outside the repository must keep the moved text out of
//! that folder, and must leave the tree and the index as they were. The
//! fixtures use example names only.

#![cfg(unix)]

mod common;

use common::*;
use std::path::PathBuf;

const CONFIG: &str = "profile = \"standard\"\n\n[rules]\nSD608 = \"off\"\n\n[[roots]]\npath = \"docs\"\ntype = \"mixed\"\n";

const PRIME: &str =
    "---\nstatus: active\n---\n# Prime\n\n## Steps\n\nOpen the inlet. See [flush](flush.md).\n";
const FLUSH: &str = "---\nstatus: active\n---\n# Flush\n\n## Steps\n\nOpen the outlet. See [prime](prime.md#steps).\n";
const KIND: &str = "---\nstatus: accepted\n---\n# Kind\n\n## Decision Outcome\n\nUse it.\n\n## Amendments\n\nThe pump SHALL run at night.\n";

/// A folder outside the repository, with 1 file in it. `link` makes the layer
/// folder `docs/<layer>` a tracked link to it; `None` makes a normal folder.
struct Case {
    repo: Repo,
    outside: PathBuf,
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.outside);
    }
}

fn case(name: &str, layer: &str, link: bool, files: &[(&str, &str)]) -> Case {
    let repo = Repo::with_config(CONFIG);
    for (path, text) in files {
        repo.write(path, text);
    }
    let outside =
        std::env::temp_dir().join(format!("spec-dna-outside-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "kept\n").unwrap();
    let at = repo.dir.join("docs").join(layer);
    if link {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&outside, &at).unwrap();
    } else {
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("keep.txt"), "kept\n").unwrap();
    }
    repo.commit("base");
    Case { repo, outside }
}

/// The names in the folder outside the repository.
fn outside_names(c: &Case) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&c.outside)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Asserts a refusal that changes no file, no index entry and nothing outside.
fn assert_refused(c: &Case, args: &[&str], layer: &str) {
    let r = &c.repo;
    let status = r.git_out(&["status", "--porcelain"]);
    let index = r.git_out(&["ls-files", "-s"]);
    let (code, out, err) = r.run(args);
    assert_eq!(code, 1, "{args:?}: {out}{err}");
    assert!(
        err.contains(&format!("the symbolic link `docs/{layer}`")),
        "the message names the link: {err}"
    );
    assert!(
        err.contains("does not write or move through a link, so nothing changed"),
        "{err}"
    );
    assert_eq!(outside_names(c), ["keep.txt"], "nothing outside: {args:?}");
    assert_eq!(r.git_out(&["status", "--porcelain"]), status, "{args:?}");
    assert_eq!(r.git_out(&["ls-files", "-s"]), index, "{args:?}");
}

fn procedures() -> Vec<(&'static str, &'static str)> {
    vec![
        ("docs/procedures/prime.md", PRIME),
        ("docs/procedures/flush.md", FLUSH),
    ]
}

#[test]
fn a_move_through_a_link_is_refused_and_a_normal_folder_works() {
    let c = case("move", "rules", true, &procedures());
    assert_refused(&c, &["mv", "procedures/prime", "rules/prime"], "rules");
    // A path that goes below the link is the same case.
    assert_refused(&c, &["mv", "procedures/prime", "rules/deep/prime"], "rules");

    let c = case("move-ok", "rules", false, &procedures());
    let (code, out, err) = c.repo.run(&["mv", "procedures/prime", "rules/prime"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(c.repo.dir.join("docs/rules/prime.md").is_file());
    assert_eq!(outside_names(&c), ["keep.txt"]);
}

#[test]
fn a_type_change_through_a_link_is_refused_and_a_normal_folder_works() {
    let c = case("type", "rules", true, &procedures());
    assert_refused(&c, &["mv", "procedures/prime", "--type", "rule"], "rules");

    let c = case("type-ok", "rules", false, &procedures());
    let (code, out, err) = c.repo.run(&["mv", "procedures/prime", "--type", "rule"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(c.repo.dir.join("docs/rules/prime.md").is_file());
    assert_eq!(outside_names(&c), ["keep.txt"]);
}

#[test]
fn a_split_through_a_link_is_refused_and_a_normal_folder_works() {
    let files = [("docs/decisions/kind.md", KIND)];
    let c = case("split", "research", true, &files);
    // The preview refuses too, so it does not promise a move that fails.
    assert_refused(
        &c,
        &["mv", "decisions/kind", "--split", "--dry-run"],
        "research",
    );
    assert_refused(&c, &["mv", "decisions/kind", "--split"], "research");
    assert_refused(
        &c,
        &[
            "mv",
            "decisions/kind#amendments",
            "research/kind-amendments",
        ],
        "research",
    );

    let c = case("split-ok", "research", false, &files);
    let (code, out, err) = c.repo.run(&["mv", "decisions/kind", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        c.repo
            .dir
            .join("docs/research/kind-amendments.md")
            .is_file()
    );
    assert_eq!(outside_names(&c), ["keep.txt"]);
}

#[test]
fn history_through_a_link_is_refused_and_names_history() {
    let files = [("docs/decisions/kind.md", KIND)];
    let c = case("history", "research", true, &files);
    let args = ["history", "decisions/kind", "docs/research/kind-history.md"];
    assert_refused(&c, &args, "research");
    let (_, _, err) = c.repo.run(&args);
    assert!(
        err.contains("history does not write or move through a link"),
        "{err}"
    );
    assert!(!err.contains("mv does not"), "{err}");
    // A normal folder works.
    let c = case("history-ok", "research", false, &files);
    let (code, out, err) = c
        .repo
        .run(&["history", "decisions/kind", "research/kind-history"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_printed_size_of_a_split_part_is_the_size_of_the_new_file() {
    let files = [("docs/decisions/kind.md", KIND)];
    let c = case("size", "research", false, &files);
    let (code, out, err) = c.repo.run(&["mv", "decisions/kind", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    let line = out
        .lines()
        .find(|l| l.starts_with("decisions/kind#amendments -> "))
        .unwrap_or_else(|| panic!("{out}"));
    let shown: usize = line
        .split(" characters")
        .next()
        .and_then(|head| head.rsplit(", ").next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{line}"));
    // The new file has the front matter, a title, the headings of its type and
    // a link back, so it is larger than the section in the source (44).
    let text = c.repo.read("docs/research/kind-amendments.md");
    let body = text
        .strip_prefix("---\n")
        .and_then(|t| t.split_once("\n---\n"));
    let body = body.map_or(text.as_str(), |t| t.1);
    assert_eq!(shown, body.chars().count(), "{line}\n{text}");
    assert!(shown > "## Amendments\n\nThe pump SHALL run at night.\n".len());
}

#[test]
fn an_index_file_that_is_a_link_is_refused() {
    let c = case("index", "research", false, &procedures());
    let r = &c.repo;
    let target = c.outside.join("readme.md");
    std::fs::write(&target, "# Outside\n").unwrap();
    std::os::unix::fs::symlink(&target, r.dir.join("docs/procedures/README.md")).unwrap();
    r.commit("link");
    let status = r.git_out(&["status", "--porcelain"]);
    let (code, out, err) = r.run(&["index", "docs/procedures/README.md", "--replace"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("the symbolic link `docs/procedures/README.md`")
            && err.contains("index does not write or move through a link"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "# Outside\n");
    assert_eq!(r.git_out(&["status", "--porcelain"]), status);
}

/// `n` characters of plain sentences, in lines.
fn fill(n: usize) -> String {
    const LINE: &str = "The inlet has a filter.\n";
    LINE.repeat(n.div_ceil(LINE.len()))[..n - 1].to_string() + "\n"
}

#[test]
fn the_printed_size_of_each_part_is_the_written_size_and_shows_the_hard_budget() {
    // Each section is under the hard budget of 600. The new file adds its
    // headings, and a link between the 2 parts that the later part rewrites.
    let config = format!("{CONFIG}\n[budgets.procedure]\nsoft = 400\nhard = 600\n");
    let repo = Repo::with_config(&config);
    let text = format!(
        "---\nstatus: active\ntype: procedure\n---\n# Long\n\nRead [checks](#checks) first.\n\n## Prime\n\nSee [checks](#checks).\n{}\n## Checks\n\nSee [prime](#prime).\n{}",
        fill(560),
        fill(560)
    );
    repo.write("docs/procedures/long.md", &text);
    repo.commit("base");
    let (code, out, err) = repo.run(&["mv", "procedures/long", "--split"]);
    assert_eq!(code, 0, "{out}{err}");
    let mut over = 0;
    for (id, file) in [
        ("prime", "docs/procedures/long-prime.md"),
        ("checks", "docs/procedures/long-checks.md"),
    ] {
        let line = out
            .lines()
            .find(|l| l.starts_with(&format!("procedures/long#{id} -> ")))
            .unwrap_or_else(|| panic!("{out}"));
        let shown: usize = line
            .split(" characters")
            .next()
            .and_then(|head| head.rsplit(", ").next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{line}"));
        let written = repo.read(file);
        let body = written
            .strip_prefix("---\n")
            .and_then(|t| t.split_once("\n---\n"))
            .map_or(written.as_str(), |t| t.1);
        assert_eq!(shown, body.chars().count(), "{line}\n{written}");
        assert_eq!(
            line.contains("over the hard budget of 600"),
            shown > 600,
            "{line}"
        );
        over += usize::from(shown > 600);
    }
    assert!(
        over > 0,
        "a new file is over the budget, a section is not: {out}"
    );
}

// The tests below set a tracked link at the old temporary name (`<stem>.spec-dna.tmp`)
// next to the file that a command writes. The link points to a file outside the
// repository, or to a name that does not exist (a dangling link). A write must not
// follow it: the outside file stays as it was, and the destination is a file.

const AGENTS: &str = "# Agents\n\nRead [the prime steps](docs/procedures/prime.md) first.\n";

/// A repository with the project files, 1 tracked link at `link` and a folder
/// outside it. `existing` makes the file that the link points to; if it is
/// false, the link dangles.
struct Trap {
    repo: Repo,
    outside: PathBuf,
    victim: PathBuf,
    existing: bool,
}

impl Drop for Trap {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.outside);
    }
}

fn trap(name: &str, existing: bool, link: &str, prepare: impl Fn(&Repo)) -> Trap {
    let repo = Repo::with_config(CONFIG);
    repo.write("AGENTS.md", AGENTS);
    repo.write("docs/procedures/prime.md", PRIME);
    repo.write("docs/procedures/flush.md", FLUSH);
    repo.write("docs/decisions/kind.md", KIND);
    repo.commit("base");
    prepare(&repo);
    let outside =
        std::env::temp_dir().join(format!("spec-dna-tmplink-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "kept\n").unwrap();
    let victim = outside.join("victim.txt");
    if existing {
        std::fs::write(&victim, "victim\n").unwrap();
    }
    let at = repo.dir.join(link);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&victim, &at).unwrap();
    repo.commit("link");
    Trap {
        repo,
        outside,
        victim,
        existing,
    }
}

/// Runs `args`, then asserts that nothing outside the repository changed, that
/// the repository stages only the 1 link that it had, that no temporary file
/// is left, and that `dest` is a file and no link.
fn assert_trap_held(t: &Trap, args: &[&str], dest: &str) {
    let (code, out, err) = t.repo.run(args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    if t.existing {
        assert_eq!(std::fs::read_to_string(&t.victim).unwrap(), "victim\n");
    } else {
        assert!(
            std::fs::symlink_metadata(&t.victim).is_err(),
            "the dangling link made a file outside: {args:?}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(t.outside.join("keep.txt")).unwrap(),
        "kept\n"
    );
    let mut names: Vec<String> = std::fs::read_dir(&t.outside)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let expect: &[&str] = if t.existing {
        &["keep.txt", "victim.txt"]
    } else {
        &["keep.txt"]
    };
    assert_eq!(names, expect, "{args:?}");
    let links = t
        .repo
        .git_out(&["ls-files", "-s"])
        .lines()
        .filter(|l| l.starts_with("120000"))
        .count();
    assert_eq!(links, 1, "only the link that the repository had: {args:?}");
    let meta = std::fs::symlink_metadata(t.repo.dir.join(dest)).unwrap();
    assert!(meta.is_file(), "{dest} is a file, not a link: {args:?}");
    let left: Vec<String> = walk(&t.repo.dir)
        .into_iter()
        .filter(|p| p.ends_with(".tmp") && !p.ends_with(".spec-dna.tmp"))
        .collect();
    assert!(left.is_empty(), "temporary files are left: {left:?}");
}

/// The relative paths of all names below `dir`, with no `.git`.
fn walk(dir: &std::path::Path) -> Vec<String> {
    fn go(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            if e.file_name() == ".git" {
                continue;
            }
            let p = e.path();
            out.push(p.strip_prefix(base).unwrap().display().to_string());
            if e.file_type().unwrap().is_dir() {
                go(base, &p, out);
            }
        }
    }
    let mut out = Vec::new();
    go(dir, dir, &mut out);
    out
}

#[test]
fn a_type_change_does_not_write_through_a_link_at_the_temporary_name() {
    for existing in [true, false] {
        let t = trap(
            &format!("type-{existing}"),
            existing,
            "docs/rules/prime.spec-dna.tmp",
            |_| {},
        );
        assert_trap_held(
            &t,
            &["mv", "procedures/prime", "--type", "rule"],
            "docs/rules/prime.md",
        );
    }
}

#[test]
fn a_move_does_not_write_through_a_link_at_the_temporary_name() {
    for existing in [true, false] {
        // `flush.md` links to `prime.md`, so the move rewrites it.
        let t = trap(
            &format!("move-{existing}"),
            existing,
            "docs/procedures/flush.spec-dna.tmp",
            |_| {},
        );
        assert_trap_held(
            &t,
            &["mv", "procedures/prime", "procedures/prime2"],
            "docs/procedures/prime2.md",
        );
        assert!(
            t.repo
                .read("docs/procedures/flush.md")
                .contains("prime2.md")
        );
    }
}

#[test]
fn a_split_does_not_write_through_a_link_at_the_temporary_name() {
    for existing in [true, false] {
        let t = trap(
            &format!("split-{existing}"),
            existing,
            "docs/research/kind-amendments.spec-dna.tmp",
            |_| {},
        );
        assert_trap_held(
            &t,
            &["mv", "decisions/kind", "--split"],
            "docs/research/kind-amendments.md",
        );
    }
}

#[test]
fn an_index_does_not_write_through_a_link_at_the_temporary_name() {
    for existing in [true, false] {
        let t = trap(
            &format!("index-{existing}"),
            existing,
            "docs/procedures/README.spec-dna.tmp",
            |r| {
                let (code, out, err) = r.run(&["index", "docs/procedures"]);
                assert_eq!(code, 0, "{out}{err}");
                r.commit("index");
            },
        );
        assert_trap_held(
            &t,
            &["index", "docs/procedures", "--replace"],
            "docs/procedures/README.md",
        );
    }
}

#[test]
fn an_adopt_does_not_write_through_a_link_at_the_temporary_name() {
    for existing in [true, false] {
        let t = trap(
            &format!("adopt-{existing}"),
            existing,
            "docs/rules/prime.spec-dna.tmp",
            |_| {},
        );
        // The answers file is in `.git`, so the tree stays clean.
        let answers = t.repo.dir.join(".git/answers.toml");
        std::fs::write(
            &answers,
            "[types]\n\"docs/procedures/prime.md\" = \"rule\"\n",
        )
        .unwrap();
        let answers = answers.display().to_string();
        assert_trap_held(&t, &["adopt", "--answers", &answers], "docs/rules/prime.md");
        // The move is staged, and the staged text has no link at the destination.
        let staged = t.repo.git_out(&["ls-files", "-s", "docs/rules/prime.md"]);
        assert!(staged.starts_with("100644"), "{staged}");
    }
}

#[test]
fn a_file_at_the_old_temporary_name_does_not_break_a_move() {
    let repo = Repo::with_config(CONFIG);
    repo.write("docs/procedures/prime.md", PRIME);
    repo.write("docs/procedures/flush.md", FLUSH);
    repo.write("docs/procedures/flush.spec-dna.tmp", "plain\n");
    repo.write("docs/procedures/prime2.spec-dna.tmp", "plain\n");
    repo.commit("base");
    let (code, out, err) = repo.run(&["mv", "procedures/prime", "procedures/prime2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(repo.dir.join("docs/procedures/prime2.md").is_file());
    assert!(repo.read("docs/procedures/flush.md").contains("prime2.md"));
    assert_eq!(repo.read("docs/procedures/flush.spec-dna.tmp"), "plain\n");
    assert_eq!(repo.read("docs/procedures/prime2.spec-dna.tmp"), "plain\n");
}

#[test]
fn a_refusal_for_a_path_that_leaves_the_repository_says_so() {
    let repo = Repo::with_config(CONFIG);
    repo.write("docs/procedures/prime.md", PRIME);
    repo.commit("base");
    let (code, out, err) = repo.run(&["mv", "procedures/prime", "../x/prime"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("mv does not write a path that leaves the repository")
            && !err.contains("through a link"),
        "{err}"
    );
    assert!(repo.dir.join("docs/procedures/prime.md").is_file());
    assert_eq!(repo.git_out(&["status", "--porcelain"]), "");
    let (code, out, err) = repo.run(&["mv", "procedures/prime", "a//b"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("mv does not write a path that has an empty part") && !err.contains("link"),
        "{err}"
    );
}
