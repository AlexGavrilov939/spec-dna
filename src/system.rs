//! The command `system build` (ADR 0063): it validates the LikeC4 model, writes
//! its JSON export and writes the stamp next to the export. The checks SD651 to
//! SD655 and `read_model` read the export and the stamp.

use crate::config::{Config, System};
use crate::glob;
use crate::hash;
use crate::json::{self, Value};
use crate::repo::{Fatal, Repo};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

const STAMP_HEADER: &str = "spec-dna-system-stamp 1";
const SOURCES_HEADER: &str = "spec-dna-system 1\n";

/// The stamp of an export: the hash of the sources, the version of the table
/// `[system]` and the hash of the export bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub sources: String,
    pub likec4: String,
    pub export: String,
}

impl Stamp {
    pub fn render(&self) -> String {
        format!(
            "{STAMP_HEADER}\nsources {}\nlikec4 {}\nexport {}\n",
            self.sources, self.likec4, self.export
        )
    }
}

fn is_hash(v: &str) -> bool {
    v.len() == 16 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads the text of a stamp. It refuses a text that is not in the form that
/// `Stamp::render` writes.
pub fn read_stamp(text: &str) -> Result<Stamp, String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next() != Some(STAMP_HEADER) {
        return Err(format!("the first line is not `{STAMP_HEADER}`"));
    }
    let mut value = |key: &str| -> Result<String, String> {
        let line = lines.next().unwrap_or("");
        match line.strip_prefix(key).and_then(|r| r.strip_prefix(' ')) {
            Some(v) if !v.is_empty() && !v.contains(char::is_whitespace) => Ok(v.to_string()),
            _ => Err(format!("the line `{key}` is absent or has no value")),
        }
    };
    let stamp = Stamp {
        sources: value("sources")?,
        likec4: value("likec4")?,
        export: value("export")?,
    };
    if !is_hash(&stamp.sources) || !is_hash(&stamp.export) {
        return Err("a hash is not 16 hexadecimal digits".to_string());
    }
    if lines.any(|l| !l.is_empty()) {
        return Err("the stamp has a line after `export`".to_string());
    }
    Ok(stamp)
}

/// True for a source of the model: a `.c4` or `.likec4` file, or a file named
/// `likec4.config.json`, below the folder `model`.
fn is_source(model: &str, path: &str) -> bool {
    let Some(rest) = path.strip_prefix(model).and_then(|r| r.strip_prefix('/')) else {
        return false;
    };
    let name = rest.rsplit('/').next().unwrap_or(rest);
    name == "likec4.config.json" || name.ends_with(".c4") || name.ends_with(".likec4")
}

/// The hash of the sources of the model: the files that git tracks or does not
/// ignore, sorted by path, as the lines `<path> <hash of the bytes>`.
pub fn sources_hash(repo: &Repo, model: &str) -> Result<String, String> {
    let files = repo.git.list_worktree(&[format!(":(literal){model}")])?;
    let mut text = SOURCES_HEADER.to_string();
    for path in files.iter().filter(|p| is_source(model, p)) {
        match std::fs::read(repo.root.join(path)) {
            Ok(bytes) => text.push_str(&format!("{path} {}\n", hex(&bytes))),
            // A tracked file that is deleted is no source.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read `{path}`: {e}")),
        }
    }
    Ok(hex(text.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    hash::hex(&hash::hash_bytes(bytes))
}

const BUILD: &str = "run `spec-dna system build`";
/// The most bytes of an export or a stamp that a check reads.
const MAX_BYTES: u64 = 64 << 20;

/// An element of the model.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Change 3 reads `kind` and `title`.
pub struct Element {
    pub kind: String,
    pub title: String,
    /// The globs of the metadata `paths`: the strings of a string or of an array.
    pub paths: Vec<String>,
}

/// The model of a fresh export. A relation is the id of its source, the id of
/// its target and its title, sorted: the id of a relation is not stable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub elements: BTreeMap<String, Element>,
    #[allow(dead_code)] // Change 3 reads the relations.
    pub relations: Vec<(String, String, String)>,
}

/// The state of the export on the disk.
pub enum Export {
    Fresh(Model),
    /// SD651: the cause.
    Stale(String),
    /// SD652: the file at fault and the cause.
    Unreadable {
        path: String,
        why: String,
    },
}

/// Reads a file of at most `MAX_BYTES`. `None`: the file is absent.
fn read_file(root: &Path, rel: &str) -> Result<Option<Vec<u8>>, String> {
    let path = root.join(rel);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("it cannot be read: {e}")),
    };
    if !meta.is_file() {
        return Err("it is not a regular file (it is a link or a folder)".to_string());
    }
    if meta.len() > MAX_BYTES {
        return Err("it is above 64 MiB".to_string());
    }
    std::fs::read(&path)
        .map(Some)
        .map_err(|e| format!("it cannot be read: {e}"))
}

/// The metadata `paths` of an element: a string, or the strings of an array.
fn paths_of(v: &Value) -> Vec<String> {
    match v {
        Value::Str(s) => vec![s.clone()],
        Value::Arr(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn relations_of(v: &Value) -> Vec<(String, String, String)> {
    let Value::Obj(fields) = v else {
        return Vec::new();
    };
    let mut out: Vec<(String, String, String)> = fields
        .iter()
        .filter_map(|(_, r)| {
            let end = |k: &str| r.get(k).get("model").as_str().map(str::to_string);
            let title = r.get("title").as_str().unwrap_or("").to_string();
            Some((end("source")?, end("target")?, title))
        })
        .collect();
    out.sort();
    out
}

/// Reads the text of an export. Why it is unreadable is the error.
fn parse_model(bytes: &[u8]) -> Result<Model, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string())?;
    let root = json::parse(text).map_err(|e| format!("it is not valid JSON: {e}"))?;
    let Value::Obj(fields) = root.get("elements") else {
        return Err("it has no object `elements`".to_string());
    };
    let mut model = Model::default();
    for (id, v) in fields {
        let field = |k: &str| v.get(k).as_str().map(str::to_string);
        let (Some(_), Some(kind)) = (field("id"), field("kind")) else {
            return Err(format!(
                "the element `{id}` has no string `id` or no string `kind`"
            ));
        };
        let paths = paths_of(v.get("metadata").get("paths"));
        let title = field("title").unwrap_or_default();
        model
            .elements
            .insert(id.clone(), Element { kind, title, paths });
    }
    model.relations = relations_of(root.get("relations"));
    Ok(model)
}

/// Why a readable export is stale, or `None` if it is fresh.
fn stale_reason(
    repo: &Repo,
    sys: &System,
    stamp: &Stamp,
    bytes: &[u8],
) -> Result<Option<String>, String> {
    let e = &sys.export;
    if let Some(v) = &sys.likec4
        && *v != stamp.likec4
    {
        return Ok(Some(format!(
            "the stamp of `{e}` names LikeC4 {}, and `[system] likec4` is {v}; {BUILD}",
            stamp.likec4
        )));
    }
    if hex(bytes) != stamp.export {
        return Ok(Some(format!(
            "the bytes of the export `{e}` changed after its stamp, for example by an edit by hand; {BUILD}"
        )));
    }
    let now = sources_hash(repo, &sys.model)?;
    Ok((now != stamp.sources).then(|| {
        format!(
            "the stamp of `{e}` names the sources {}, and the sources now are {now}; a source of `{}` changed after the build; {BUILD}",
            stamp.sources, sys.model
        )
    }))
}

fn unreadable(path: &str, why: String) -> Result<Export, String> {
    Ok(Export::Unreadable {
        path: path.to_string(),
        why,
    })
}

/// Reads the export and its stamp. At most 1 cause wins, in this order: the
/// export is absent, the stamp is absent, a file is no regular file or is too
/// big, the stamp is bad, the export is bad, the version differs, the export
/// bytes differ, the sources differ. The error is a failure of git.
pub fn load_export(repo: &Repo, config: &Config) -> Result<Export, String> {
    let sys = config.system.clone().unwrap_or_default();
    let stamp_rel = format!("{}.stamp", sys.export);
    let (export, stamp) = (
        read_file(&repo.root, &sys.export),
        read_file(&repo.root, &stamp_rel),
    );
    let (bytes, text) = match (export, stamp) {
        (Ok(None), _) => {
            return Ok(Export::Stale(format!(
                "the export `{}` is missing; {BUILD}",
                sys.export
            )));
        }
        (_, Ok(None)) => {
            return Ok(Export::Stale(format!(
                "the export `{}` has no stamp `{stamp_rel}`; {BUILD}",
                sys.export
            )));
        }
        (Err(why), _) => return unreadable(&sys.export, why),
        (_, Err(why)) => return unreadable(&stamp_rel, why),
        (Ok(Some(b)), Ok(Some(s))) => (b, String::from_utf8_lossy(&s).into_owned()),
    };
    let stamp = match read_stamp(&text) {
        Ok(s) => s,
        Err(why) => return unreadable(&stamp_rel, format!("the stamp is bad: {why}")),
    };
    let model = match parse_model(&bytes) {
        Ok(m) => m,
        Err(why) => return unreadable(&sys.export, why),
    };
    Ok(match stale_reason(repo, &sys, &stamp, &bytes)? {
        Some(why) => Export::Stale(why),
        None => Export::Fresh(model),
    })
}

/// The model of a fresh export. The error is the cause, if the export is stale
/// or unreadable, or if the table `[system]` is absent.
#[allow(dead_code)] // Change 3 calls it.
pub fn read_model(repo: &Repo, config: &Config) -> Result<Model, String> {
    if config.system.is_none() {
        return Err("spec-dna.toml has no table `[system]`".to_string());
    }
    match load_export(repo, config)? {
        Export::Fresh(m) => Ok(m),
        Export::Stale(why) => Err(why),
        Export::Unreadable { path, why } => Err(format!("`{path}` is unreadable: {why}; {BUILD}")),
    }
}

/// A glob of an element, with 2 texts that each path it matches has: the start
/// before the first wildcard, and the longest segment with no wildcard. Most
/// paths fail one of them, so they need no match.
struct Row<'a> {
    element: usize,
    glob: &'a str,
    start: &'a str,
    literal: &'a str,
}

/// The globs of the elements of a model.
pub struct Matcher<'a> {
    pub ids: Vec<&'a str>,
    rows: Vec<Row<'a>>,
}

impl<'a> Row<'a> {
    fn new(element: usize, glob: &'a str) -> Row<'a> {
        let g = glob.trim_matches('/');
        let start = g[..g.find(['*', '?']).unwrap_or(g.len())].trim_end_matches('/');
        let plain = g.split('/').filter(|s| !s.contains(['*', '?']));
        let literal = plain.max_by_key(|s| s.len()).unwrap_or("");
        Row {
            element,
            glob,
            start,
            literal,
        }
    }

    fn owns(&self, path: &str) -> bool {
        path.starts_with(self.start)
            && path.contains(self.literal)
            && glob::matches_scope(self.glob, path)
    }
}

impl Matcher<'_> {
    /// The indexes (in `ids`, ascending) of the elements that own `path`.
    pub fn owners(&self, path: &str) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for row in &self.rows {
            if out.last() != Some(&row.element) && row.owns(path) {
                out.push(row.element);
            }
        }
        out
    }
}

impl Model {
    /// The matcher of the globs. A glob that is no path from the root of the
    /// repository (empty, with a leading `/`, with a `\` or with a `..` segment)
    /// matches no path.
    pub fn matcher(&self) -> Matcher<'_> {
        let ids: Vec<&str> = self.elements.keys().map(String::as_str).collect();
        let mut rows = Vec::new();
        for (i, el) in self.elements.values().enumerate() {
            for g in el.paths.iter().filter(|g| glob::path_problem(g).is_none()) {
                rows.push(Row::new(i, g));
            }
        }
        Matcher { ids, rows }
    }

    /// The id of the element that owns `path`: the owner with the deepest id (the
    /// most dotted segments), and the first id in order when 2 tie.
    #[allow(dead_code)] // Change 3 calls it.
    pub fn owner(&self, path: &str) -> Option<&str> {
        let m = self.matcher();
        let depth = |id: &str| id.matches('.').count();
        let owners = m.owners(path);
        owners
            .into_iter()
            .map(|i| m.ids[i])
            .max_by_key(|id| (depth(id), std::cmp::Reverse(*id)))
    }
}

/// What a build wrote.
pub struct Built {
    pub export: String,
    pub stamp: String,
    pub likec4: String,
    pub sources: String,
    pub export_hash: String,
    pub elements: usize,
}

/// Runs LikeC4 with `args` from the root of the repository. The output of
/// LikeC4 goes to the standard error, and only if the run fails.
fn run_likec4(repo: &Repo, version: &str, args: &[&str]) -> Result<(), Fatal> {
    let (mut cmd, shown) = match std::env::var_os("SPEC_DNA_LIKEC4") {
        Some(program) => {
            let shown = program.to_string_lossy().into_owned();
            (Command::new(program), shown)
        }
        None => {
            let mut c = Command::new("npx");
            c.args(["--yes", &format!("likec4@{version}")]);
            (c, format!("npx --yes likec4@{version}"))
        }
    };
    let out = cmd
        .args(args)
        .current_dir(&repo.root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            Fatal::Io(format!(
                "cannot start `{shown}`: {e}; install Node 22.24.0 or later, or set SPEC_DNA_LIKEC4 to a LikeC4 executable"
            ))
        })?;
    if out.status.success() {
        return Ok(());
    }
    eprint!("{}", String::from_utf8_lossy(&out.stdout));
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    let how = match out.status.code() {
        Some(c) => format!("exited with code {c}"),
        None => "was ended by a signal".to_string(),
    };
    Err(Fatal::Refused(format!(
        "`{shown} {}` {how}; the export and the stamp did not change",
        args[0]
    )))
}

/// Does the steps of `system build` (rule 3 of its spec).
pub fn build(repo: &Repo, config: &Config) -> Result<Built, Fatal> {
    let sys = config.system.clone().unwrap_or_default();
    let Some(version) = sys.likec4.clone() else {
        return Err(Fatal::Config(
            "`spec-dna system build` needs `[system] likec4` in spec-dna.toml: the version of LikeC4 to run, such as `likec4 = \"1.62.0\"`"
                .to_string(),
        ));
    };
    let stamp_rel = format!("{}.stamp", sys.export);
    // The build writes the export and the stamp, so git must not track them.
    let tracked = repo.git.ls_files().map_err(Fatal::Io)?;
    for path in [sys.export.as_str(), stamp_rel.as_str()] {
        if tracked.iter().any(|t| t.0 == path) {
            return Err(Fatal::Config(format!(
                "`{path}` is a file that git tracks, and `system build` would replace it; set `[system] export` to a path that git does not track, such as `.spec-dna/system.json`"
            )));
        }
    }
    // The model is read, so a link in its path is refused too.
    let paths = [sys.export.as_str(), stamp_rel.as_str(), sys.model.as_str()];
    crate::mv::refuse_links(repo, "system build", paths)?;
    // The hash comes before the run, so a source that changes during the run
    // makes the stamp stale, not false.
    let sources = sources_hash(repo, &sys.model).map_err(Fatal::Io)?;
    let full = repo.root.join(&sys.export);
    let dir = full.parent().unwrap_or(&repo.root);
    std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(format!("{}: {e}", sys.export)))?;
    // LikeC4 adds `.json` to an output name that has another suffix.
    let tmp = dir.join(format!(".spec-dna-system-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let exported = run_likec4(repo, &version, &["validate", &sys.model]).and_then(|()| {
        let tmp_arg = tmp.to_string_lossy();
        let args = [
            "export",
            "json",
            "--skip-layout",
            "-o",
            &tmp_arg,
            &sys.model,
        ];
        run_likec4(repo, &version, &args)?;
        std::fs::read(&tmp).map_err(|e| Fatal::Io(format!("cannot read the export of LikeC4: {e}")))
    });
    let _ = std::fs::remove_file(&tmp);
    let bytes = exported?;
    let elements = count_elements(&bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let write = |path: &Path, text: &str| {
        crate::mv::write_file(path, text)
            .map_err(|e| Fatal::Io(format!("cannot write `{}`: {e}", path.display())))
    };
    // A failed write of the stamp puts the old export back (or removes the new
    // one), so a failed build leaves the old pair.
    let old = std::fs::read(&full).ok();
    write(&full, &text)?;
    let stamp = Stamp {
        sources: sources.clone(),
        likec4: version.clone(),
        export: hex(&bytes),
    };
    if let Err(e) = write(&repo.root.join(&stamp_rel), &stamp.render()) {
        match old.map(|b| crate::mv::write_temp(dir, &b)) {
            Some(Ok(tmp)) => {
                let _ = std::fs::rename(&tmp, &full).inspect_err(|_| {
                    let _ = std::fs::remove_file(&tmp);
                });
            }
            _ => {
                let _ = std::fs::remove_file(&full);
            }
        }
        return Err(e);
    }
    warn_unignored(repo, &[&sys.export, &stamp_rel]);
    Ok(Built {
        export: sys.export,
        stamp: stamp_rel,
        likec4: version,
        sources,
        export_hash: stamp.export,
        elements,
    })
}

/// The number of elements of an export. The export must be JSON with an object
/// `elements`.
fn count_elements(bytes: &[u8]) -> Result<usize, Fatal> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Fatal::Refused("the export of LikeC4 is not UTF-8 text".to_string()))?;
    let value = json::parse(text)
        .map_err(|e| Fatal::Refused(format!("the export of LikeC4 is not valid JSON: {e}")))?;
    match value.get("elements") {
        Value::Obj(fields) => Ok(fields.len()),
        _ => Err(Fatal::Refused(
            "the export of LikeC4 has no object `elements`; the export and the stamp did not change"
                .to_string(),
        )),
    }
}

/// Warns if git tracks one of the files, or does not ignore it.
fn warn_unignored(repo: &Repo, files: &[&str]) {
    let specs: Vec<String> = files.iter().map(|f| format!(":(literal){f}")).collect();
    let listed = repo.git.list_worktree(&specs).unwrap_or_default();
    if !listed.is_empty() {
        eprintln!(
            "spec-dna: warning: git does not ignore {}; add the line `/{}*` to `.gitignore`",
            listed
                .iter()
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(" and "),
            files[0]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn stamp() -> Stamp {
        Stamp {
            sources: "0123456789abcdef".to_string(),
            likec4: "1.62.0".to_string(),
            export: "fedcba9876543210".to_string(),
        }
    }

    #[test]
    fn rule_5_a_stamp_reads_back_as_it_was_written() {
        assert_eq!(read_stamp(&stamp().render()), Ok(stamp()));
        let crlf = stamp().render().replace('\n', "\r\n");
        assert_eq!(read_stamp(&crlf), Ok(stamp()));
    }

    #[test]
    fn rule_5_read_stamp_refuses_a_bad_stamp() {
        let good = stamp().render();
        let bad = [
            String::new(),
            good.replace("stamp 1", "stamp 2"),
            good.replace("sources 0123456789abcdef\n", ""),
            good.replace("0123456789abcdef", "0123456789ABCDEF"),
            good.replace("fedcba9876543210", "fedcba98"),
            good.replace("likec4 1.62.0", "likec4 "),
            good.replace("likec4 1.62.0", "likec4 1 2"),
            format!("{good}extra 1\n"),
        ];
        for text in bad {
            assert!(read_stamp(&text).is_err(), "{text:?}");
        }
    }

    const EXPORT: &str = r#"{"elements":{
        "a":{"id":"a","kind":"k","title":"A","metadata":{"paths":["src/**"]}},
        "a.b":{"id":"a.b","kind":"k","metadata":{"paths":"src/b"}},
        "a.c":{"id":"a.c","kind":"k","metadata":{"paths":["src/b/**",7,"src/c","","/x"]}},
        "z":{"id":"z","kind":"k","metadata":{"paths":"src/b"}}},
        "relations":{"r2":{"source":{"model":"a.c"},"target":{"model":"a.b"},"title":"uses"},
        "r1":{"source":{"model":"a.b"},"target":{"model":"z"}},"r3":{"source":{"model":"a"}}}}"#;
    const ROOTS: &str = "spec-dna = \"0.1.0\"\n[[roots]]\npath = \"docs\"\n";

    #[test]
    fn rule_11_the_model_has_the_elements_the_relations_and_the_owner() {
        let m = parse_model(EXPORT.as_bytes()).unwrap();
        assert_eq!(
            m.elements.keys().collect::<Vec<_>>(),
            ["a", "a.b", "a.c", "z"]
        );
        assert_eq!(m.elements["a"].title, "A");
        assert_eq!(m.elements["a.c"].paths, ["src/b/**", "src/c", "", "/x"]);
        let rel = |a: &str, b: &str, t: &str| (a.to_string(), b.to_string(), t.to_string());
        assert_eq!(
            m.relations,
            [rel("a.b", "z", ""), rel("a.c", "a.b", "uses")]
        );
        // The deepest id owns the path. `a.b` and `a.c` tie at depth 1: the first id.
        let owner = |p: &str| m.owner(p);
        assert_eq!(owner("src/c"), Some("a.c"));
        assert_eq!(owner("src/x.rs"), Some("a"));
        assert_eq!(owner("src/b/x.rs"), Some("a.b"));
        assert_eq!(owner("other/x.rs"), None);
        // A glob that is no path from the root owns nothing.
        assert_eq!((owner(""), owner("x")), (None, None));
        assert_eq!(Model::default().owner("src/c"), None);
    }

    #[test]
    fn rule_11_the_quick_tests_of_a_glob_never_hide_an_owner() {
        let globs = r#"["**/c/*.go","*.toml","a?c/x","docs/**","src/*/z.rs"]"#;
        let json = format!(
            r#"{{"elements":{{"y":{{"id":"y","kind":"k","metadata":{{"paths":{globs}}}}}}}}}"#
        );
        let m = parse_model(json.as_bytes()).unwrap();
        for p in [
            "a/c/f.go",
            "c/f.go",
            "x.toml",
            "abc/x",
            "docs",
            "docs/a/b.md",
            "src/q/z.rs",
        ] {
            assert_eq!(m.owner(p), Some("y"), "{p}");
        }
        for p in [
            "c/f.rs",
            "a/c/d/f.go",
            "x.tomls",
            "ac/x",
            "doc/a.md",
            "src/q/r/z.rs",
        ] {
            assert_eq!(m.owner(p), None, "{p}");
        }
    }

    #[test]
    fn rule_11_read_model_returns_the_fresh_model_and_the_cause_otherwise() {
        let dir = std::env::temp_dir().join(format!("spec-dna-system-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("docs/system")).unwrap();
        std::fs::write(dir.join("docs/system/m.c4"), "model {}\n").unwrap();
        let git = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status();
        assert!(git.unwrap().success());
        let repo = Repo::discover(&dir).unwrap();
        let conf =
            |v: &str| Config::parse(&format!("{ROOTS}[system]\nlikec4 = \"{v}\"\n")).unwrap();
        let (cfg, other) = (conf("1.0.0"), conf("2.0.0"));
        let err = |c: &Config| read_model(&repo, c).unwrap_err();
        assert!(err(&cfg).contains("is missing"), "{}", err(&cfg));
        let sources = sources_hash(&repo, "docs/system").unwrap();
        let stamp = Stamp {
            sources,
            likec4: "1.0.0".to_string(),
            export: hex(EXPORT.as_bytes()),
        };
        std::fs::create_dir_all(dir.join(".spec-dna")).unwrap();
        std::fs::write(dir.join(".spec-dna/system.json"), EXPORT).unwrap();
        std::fs::write(dir.join(".spec-dna/system.json.stamp"), stamp.render()).unwrap();
        assert_eq!(read_model(&repo, &cfg).unwrap().elements.len(), 4);
        assert!(err(&other).contains("LikeC4 1.0.0"), "{}", err(&other));
        assert!(err(&Config::parse(ROOTS).unwrap()).contains("no table `[system]`"));
        std::fs::write(dir.join("docs/system/m.c4"), "model { }\n").unwrap();
        assert!(
            err(&cfg).contains("a source of `docs/system` changed"),
            "{}",
            err(&cfg)
        );
        std::fs::write(dir.join(".spec-dna/system.json.stamp"), "bad").unwrap();
        assert!(err(&cfg).contains("the stamp is bad"), "{}", err(&cfg));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rule_5_a_source_is_a_c4_file_a_likec4_file_or_the_config_file() {
        for p in [
            "m/a.c4",
            "m/x/a.likec4",
            "m/likec4.config.json",
            "m/x/likec4.config.json",
        ] {
            assert!(is_source("m", p), "{p}");
        }
        for p in ["m/a.md", "m/a.c4.bak", "m/other.json", "a.c4", "mm/a.c4"] {
            assert!(!is_source("m", p), "{p}");
        }
    }
}
