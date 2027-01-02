//! The command `system build` (ADR 0063): it validates the LikeC4 model, writes
//! its JSON export and writes the stamp next to the export. The checks SD651 to
//! SD655 and `read_model` read the export and the stamp.

use crate::config::{self, Config, System};
use crate::glob;
use crate::hash;
use crate::json::{self, Value};
use crate::repo::{Fatal, Repo};
use std::collections::BTreeMap;
use std::io::Read;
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
    pub relations: Vec<(String, String, String)>,
}

/// The state of the export on the disk.
pub enum Export {
    Fresh(Model),
    /// SD651: the cause.
    Stale(String),
    /// SD652: the file at fault and the cause.
    Unreadable(String, String),
}

/// Reads a file of at most `MAX_BYTES`. `None`: the file is absent.
fn read_file(root: &Path, rel: &str) -> Result<Option<Vec<u8>>, String> {
    let file = match std::fs::File::open(root.join(rel)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("it cannot be read: {e}")),
    };
    let mut bytes = Vec::new();
    let read = file.take(MAX_BYTES + 1).read_to_end(&mut bytes);
    read.map_err(|e| format!("it cannot be read: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("it is above 64 MiB".to_string());
    }
    Ok(Some(bytes))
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
        let old = &stamp.likec4;
        return Ok(Some(format!(
            "the stamp of `{e}` names LikeC4 {old}, and `[system] likec4` is {v}"
        )));
    }
    if hex(bytes) != stamp.export {
        return Ok(Some(format!(
            "the bytes of the export `{e}` changed after its stamp, for example by an edit by hand"
        )));
    }
    let now = sources_hash(repo, &sys.model)?;
    Ok((now != stamp.sources).then(|| {
        format!("the stamp of `{e}` names the sources {}, and the sources now are {now}; a source of `{}` changed after the build", stamp.sources, sys.model)
    }))
}

/// Reads the export and its stamp. At most 1 cause wins, in this order: the
/// export is absent, the stamp is absent, a file cannot be read, the stamp is
/// bad, the export is bad, the version differs, the export bytes differ, the
/// sources differ. The error is a failure of git.
pub fn load_export(repo: &Repo, config: &Config) -> Result<Export, String> {
    load_with_bytes(repo, config).map(|(export, _)| export)
}

/// `load_export`, and the bytes of a fresh export (empty for another state).
fn load_with_bytes(repo: &Repo, config: &Config) -> Result<(Export, Vec<u8>), String> {
    let sys = config.system.clone().unwrap_or_default();
    let (e, s) = (sys.export.as_str(), format!("{}.stamp", sys.export));
    let stale = |why: String| Ok((Export::Stale(format!("{why}; {BUILD}")), Vec::new()));
    let bad = |path: &str, why: String| Ok((Export::Unreadable(path.to_string(), why), Vec::new()));
    let (bytes, text) = match (read_file(&repo.root, e), read_file(&repo.root, &s)) {
        (Ok(None), _) => return stale(format!("the export `{e}` is missing")),
        (_, Ok(None)) => return stale(format!("the export `{e}` has no stamp `{s}`")),
        (Err(why), _) => return bad(e, why),
        (_, Err(why)) => return bad(&s, why),
        (Ok(Some(b)), Ok(Some(t))) => (b, String::from_utf8_lossy(&t).into_owned()),
    };
    let stamp = match read_stamp(&text) {
        Ok(x) => x,
        Err(why) => return bad(&s, format!("the stamp is bad: {why}")),
    };
    let model = match parse_model(&bytes) {
        Ok(m) => m,
        Err(why) => return bad(e, why),
    };
    match stale_reason(repo, &sys, &stamp, &bytes)? {
        Some(why) => stale(why),
        None => Ok((Export::Fresh(model), bytes)),
    }
}

/// The model of a fresh export. The error is the cause, if the export is stale
/// or unreadable, or if the table `[system]` is absent.
pub fn read_model(repo: &Repo, config: &Config) -> Result<Model, String> {
    if config.system.is_none() {
        return Err("spec-dna.toml has no table `[system]`".to_string());
    }
    match load_export(repo, config)? {
        Export::Fresh(m) => Ok(m),
        Export::Stale(why) => Err(why),
        Export::Unreadable(path, why) => Err(format!("`{path}` is unreadable: {why}; {BUILD}")),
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

/// The globs of `[change] watch-paths` with a glob of the model folder. If a
/// glob of `globs` matches a nested source of the folder, the list stays as it
/// is. Else the list gets `<model>/**` at its end.
pub fn watch_with_model(globs: &[String], model: &str) -> Vec<String> {
    let mut out = globs.to_vec();
    if crate::floor::first_glob(globs, &format!("{model}/x/y.c4")).is_none() {
        out.push(format!("{model}/**"));
    }
    out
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

/// Where the program that runs LikeC4 comes from (rule 2 of the change
/// `system-command`).
#[derive(PartialEq)]
enum Runner {
    /// The environment variable `SPEC_DNA_LIKEC4`.
    Variable,
    /// The key `[system] command`.
    Key,
    /// `npx --yes likec4@<version>`.
    Npx,
}

/// The text of `npx` when the project pins another Node version.
const EBADDEVENGINES: &str = "EBADDEVENGINES";

/// Runs LikeC4 with `args` from the root of the repository. The program is the
/// first of these: the variable `SPEC_DNA_LIKEC4`, the key `[system] command`
/// and `npx`. The output of LikeC4 goes to the standard error, and only if the
/// run fails.
fn run_likec4(repo: &Repo, sys: &System, version: &str, args: &[&str]) -> Result<(), Fatal> {
    let (mut cmd, shown, runner) = if let Some(program) = std::env::var_os("SPEC_DNA_LIKEC4") {
        let shown = program.to_string_lossy().into_owned();
        (Command::new(program), shown, Runner::Variable)
    } else if let Some(value) = &sys.command {
        // A value with a `/` is a path from the root, and it is no path from
        // the folder where the command runs. A value with no `/` is a name.
        let program = if value.contains('/') {
            repo.root.join(value)
        } else {
            value.into()
        };
        (Command::new(program), value.clone(), Runner::Key)
    } else {
        let mut c = Command::new("npx");
        c.args(["--yes", &format!("likec4@{version}")]);
        (c, format!("npx --yes likec4@{version}"), Runner::Npx)
    };
    let out = cmd
        .args(args)
        .current_dir(&repo.root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            let hint = match runner {
                Runner::Key => "`[system] command` must name 1 program: a path from the root of the repository, an absolute path, or a name on the search path",
                _ => "install Node 22.24.0 or later, or set SPEC_DNA_LIKEC4 to a LikeC4 executable",
            };
            Fatal::Io(format!("cannot start `{shown}`: {e}; {hint}"))
        })?;
    if out.status.success() {
        return Ok(());
    }
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    eprint!("{stdout}");
    eprint!("{stderr}");
    if runner == Runner::Npx && (stdout.contains(EBADDEVENGINES) || stderr.contains(EBADDEVENGINES))
    {
        eprintln!(
            "spec-dna: note: `npx` refused to run LikeC4 because the project pins another Node version (`{EBADDEVENGINES}`); set `[system] command` to a program that runs LikeC4, such as a script that starts it in a container"
        );
    }
    let how = match out.status.code() {
        Some(c) => format!("exited with code {c}"),
        None => "was ended by a signal".to_string(),
    };
    Err(Fatal::Refused(format!(
        "`{shown} {}` {how}; the export and the stamp did not change",
        args[0]
    )))
}

/// The name of the temporary file of an export of LikeC4, in the folder `dir`.
/// LikeC4 adds `.json` to an output name that has another suffix.
fn temp_export(dir: &Path) -> std::path::PathBuf {
    dir.join(format!(".spec-dna-system-{}.json", std::process::id()))
}

/// Runs `likec4 validate` and `likec4 export json` (steps 4 and 5 of `system
/// build`), and gives the bytes of the export. The temporary file is in `dir`,
/// and it is removed at each end.
fn run_export(repo: &Repo, sys: &System, version: &str, dir: &Path) -> Result<Vec<u8>, Fatal> {
    let tmp = temp_export(dir);
    let _ = std::fs::remove_file(&tmp);
    let exported = run_likec4(repo, sys, version, &["validate", &sys.model]).and_then(|()| {
        let tmp_arg = tmp.to_string_lossy();
        let args = [
            "export",
            "json",
            "--skip-layout",
            "-o",
            &tmp_arg,
            &sys.model,
        ];
        run_likec4(repo, sys, version, &args)?;
        std::fs::read(&tmp).map_err(|e| Fatal::Io(format!("cannot read the export of LikeC4: {e}")))
    });
    let _ = std::fs::remove_file(&tmp);
    exported
}

/// The version of `[system] likec4`. The error is the stop of exit code 3.
fn pinned_version(sys: &System, what: &str) -> Result<String, Fatal> {
    sys.likec4.clone().ok_or_else(|| {
        Fatal::Config(format!(
            "`spec-dna {what}` needs `[system] likec4` in spec-dna.toml: the version of LikeC4 to run, such as `likec4 = \"1.62.0\"`"
        ))
    })
}

/// Does the steps of `system build` (rule 3 of its spec).
pub fn build(repo: &Repo, config: &Config) -> Result<Built, Fatal> {
    let sys = config.system.clone().unwrap_or_default();
    let version = pinned_version(&sys, "system build")?;
    let stamp_rel = format!("{}.stamp", sys.export);
    // Unless the table says `tracked`, the build writes files that git must not track.
    let tracked = repo.git.ls_files().map_err(Fatal::Io)?;
    for path in [sys.export.as_str(), stamp_rel.as_str()] {
        if !sys.tracked && tracked.iter().any(|t| t.0 == path) {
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
    let bytes = run_export(repo, &sys, &version, dir)?;
    let parsed = parse_export(&bytes)?;
    let elements = elements_of(&parsed).len();
    let bytes = match stable_ids(&bytes, &parsed) {
        Ok(Some(stable)) => stable,
        Ok(None) => bytes,
        Err(id) => {
            eprintln!(
                "spec-dna: warning: the relation id `{id}` is also in another place of the export, or the relation does not hold it as its key and its field `id`, so `system build` wrote the export of LikeC4 as it is; its relation ids can differ in another folder"
            );
            bytes
        }
    };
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
    warn_unignored(repo, &[&sys.export, &stamp_rel], sys.tracked);
    Ok(Built {
        export: sys.export,
        stamp: stamp_rel,
        likec4: version,
        sources,
        export_hash: stamp.export,
        elements,
    })
}

/// The text of a value with no space and the key order of the value.
fn compact(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => out.push_str(&n.to_string()),
        Value::Str(s) => json::string(out, s),
        Value::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                compact(item, out);
            }
            out.push(']');
        }
        Value::Obj(fields) => {
            out.push('{');
            for (i, (k, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json::string(out, k);
                out.push(':');
                compact(item, out);
            }
            out.push('}');
        }
    }
}

/// The relations of an export, in the order of the file: the object
/// `relations`, then the object `relations` of `deployments`.
fn relation_entries(root: &Value) -> Vec<&(String, Value)> {
    let objects = [
        root.get("relations"),
        root.get("deployments").get("relations"),
    ];
    let fields = objects.iter().filter_map(|o| match o {
        Value::Obj(f) => Some(f),
        _ => None,
    });
    fields.flatten().collect()
}

/// Is `id` the form of a relation id of `system build`: `r` and 16 digits?
fn is_stable_id(id: &str) -> bool {
    id.len() == 17 && id.starts_with('r') && id[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Does the export have a relation with an id of another form? `upgrade` asks.
/// It is `false` for an export that it cannot read.
pub fn has_old_relation_ids(root: &Path, export: &str) -> bool {
    let Ok(Some(bytes)) = read_file(root, export) else {
        return false;
    };
    let parsed = std::str::from_utf8(&bytes)
        .map_err(drop)
        .and_then(|t| json::parse(t).map_err(drop));
    parsed.is_ok_and(|v| relation_entries(&v).iter().any(|(id, _)| !is_stable_id(id)))
}

/// The new id of each relation (rule 1 of the change `system-stable-export`).
/// It hashes the text of the relation with no field `id`. A text that 2
/// relations share also takes the number of the relation among them, from 0.
/// The error is an id that the build cannot replace.
fn new_ids(entries: &[&(String, Value)]) -> Result<Vec<(String, String)>, String> {
    let mut texts = Vec::new();
    let mut shared: BTreeMap<String, usize> = BTreeMap::new();
    for (id, relation) in entries {
        let Value::Obj(fields) = relation else {
            return Err(id.clone());
        };
        if !matches!(relation.get("id"), Value::Null) && relation.get("id").as_str() != Some(id) {
            return Err(id.clone());
        }
        let without: Vec<_> = fields.iter().filter(|(k, _)| k != "id").cloned().collect();
        let mut text = String::new();
        compact(&Value::Obj(without), &mut text);
        *shared.entry(text.clone()).or_default() += 1;
        texts.push(text);
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for ((id, _), text) in entries.iter().zip(&texts) {
        let n = seen.entry(text).or_default();
        let input = if shared[text] > 1 {
            format!("{text}\n{n}")
        } else {
            text.clone()
        };
        *n += 1;
        out.push((id.clone(), format!("r{}", hex(input.as_bytes()))));
    }
    Ok(out)
}

/// Gives each relation of an export an id that depends only on the model (rules
/// 1 and 2 of the change `system-stable-export`). The new text differs from the
/// old text in the tokens that are an old id, and only there. `None`: the
/// export has no relation. The error is an old id that is also in another place
/// of the export, or that has no usable relation: the caller keeps the text.
fn stable_ids(bytes: &[u8], root: &Value) -> Result<Option<Vec<u8>>, String> {
    let entries = relation_entries(root);
    if entries.is_empty() {
        return Ok(None);
    }
    let ids = new_ids(&entries)?;
    let mut map: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    for ((old, new), (_, relation)) in ids.iter().zip(&entries) {
        // The key, and the field `id` if there is one.
        let places = 1 + usize::from(relation.get("id").as_str().is_some());
        if map.insert(old, (new, places)).is_some() {
            return Err(old.clone());
        }
    }
    // The entries of the lists `relations` of the edges of the views.
    if let Value::Obj(views) = root.get("views") {
        for (_, view) in views {
            for edge in view.get("edges").as_arr() {
                let listed = edge.get("relations").as_arr().iter();
                for id in listed.filter_map(Value::as_str) {
                    if let Some(entry) = map.get_mut(id) {
                        entry.1 += 1;
                    }
                }
            }
        }
    }
    rewrite(bytes, &map, &ids)
}

/// Replaces each string token of `text` that is an old id with its new id. It
/// counts the tokens of each old id. A count that is not the count of the
/// places of the structure is the error. The other bytes stay.
fn rewrite(
    bytes: &[u8],
    map: &BTreeMap<&str, (&str, usize)>,
    ids: &[(String, String)],
) -> Result<Option<Vec<u8>>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| String::new())?;
    let raw = text.as_bytes();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 0);
    while i < raw.len() {
        if raw[i] != b'"' {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < raw.len() && raw[end] != b'"' {
            end += if raw[end] == b'\\' { 2 } else { 1 };
        }
        let token = &text[i..=end.min(raw.len() - 1)];
        let inner = &token[1..token.len() - 1];
        let decoded = if inner.contains('\\') {
            json::parse(token)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
        } else {
            Some(inner.to_string())
        };
        if let Some((d, (new, _))) = decoded.as_deref().and_then(|d| Some((d, map.get(d)?))) {
            *counts.entry(d.to_string()).or_default() += 1;
            out.push_str(&text[copied..i]);
            out.push('"');
            out.push_str(new);
            out.push('"');
            copied = i + token.len();
        }
        i += token.len();
    }
    out.push_str(&text[copied..]);
    for (old, _) in ids {
        if counts.get(old).copied().unwrap_or(0) != map[old.as_str()].1 {
            return Err(old.clone());
        }
    }
    Ok(Some(out.into_bytes()))
}

/// The object `elements` of an export that `parse_export` accepted.
fn elements_of(root: &Value) -> &[(String, Value)] {
    match root.get("elements") {
        Value::Obj(fields) => fields,
        _ => &[],
    }
}

/// Reads the bytes of an export of LikeC4. They must be JSON with an object
/// `elements`.
fn parse_export(bytes: &[u8]) -> Result<Value, Fatal> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Fatal::Refused("the export of LikeC4 is not UTF-8 text".to_string()))?;
    let value = json::parse(text)
        .map_err(|e| Fatal::Refused(format!("the export of LikeC4 is not valid JSON: {e}")))?;
    match value.get("elements") {
        Value::Obj(_) => Ok(value),
        _ => Err(Fatal::Refused(
            "the export of LikeC4 has no object `elements`; the export and the stamp did not change"
                .to_string(),
        )),
    }
}

/// Warns if git does not ignore one of the files. With `tracked`, it warns
/// if git ignores one of them, because a clone then has no such file.
fn warn_unignored(repo: &Repo, files: &[&str], tracked: bool) {
    if tracked {
        for f in files.iter().filter(|f| repo.git.is_ignored(f)) {
            eprintln!(
                "spec-dna: warning: git ignores `{f}`, so a clone has no such file; remove the rule from `.gitignore`, or set `[system] tracked = false`"
            );
        }
        return;
    }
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

/// What `system build --check` found. The counts are those of the export on
/// the disk, and they are `None` if it is stale or unreadable.
pub struct Checked {
    pub export: String,
    pub likec4: String,
    pub elements: Option<usize>,
    pub relations: Option<usize>,
    pub difference: Option<String>,
    /// The rev of `--base`, as the user gave it. `None`: no `--base`.
    pub base: Option<String>,
    /// True if the items are equal to those of `base`, so LikeC4 did not start.
    pub skipped: bool,
}

/// Every file below the folder `rel` on the disk, also a file that git ignores,
/// as paths from the root and bytes. `None`: a link, a file of another kind or
/// a read that failed. The walk follows no link.
fn disk_files(root: &Path, rel: &str, out: &mut Vec<(String, Vec<u8>)>) -> Option<()> {
    for entry in std::fs::read_dir(root.join(rel)).ok()? {
        let path = format!("{rel}/{}", entry.ok()?.file_name().to_string_lossy());
        let kind = std::fs::symlink_metadata(root.join(&path))
            .ok()?
            .file_type();
        if kind.is_dir() {
            disk_files(root, &path, out)?;
        } else if kind.is_file() {
            out.push((path.clone(), std::fs::read(root.join(&path)).ok()?));
        } else {
            return None;
        }
    }
    Some(())
}

/// The keys of a LikeC4 configuration that make LikeC4 read no file outside
/// the model folder.
const SAFE_KEYS: [&str; 6] = [
    "$schema",
    "name",
    "title",
    "contactPerson",
    "exclude",
    "implicitViews",
];

/// True for a configuration file of LikeC4 that the skip cannot trust. A
/// configuration file has a name that starts with `likec4.config` or `.likec4`
/// (lower case). It is safe only if its name is JSON-like (`.json` or
/// `.likec4rc`), its text is valid JSON, and its top level is an object whose
/// keys are all in `SAFE_KEYS`. Any other file, such as a script, a file with
/// comments or a file with another key, can make LikeC4 read a file outside the
/// folder, so it counts.
fn needs_run(path: &str, bytes: &[u8]) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if !(name.starts_with("likec4.config") || name.starts_with(".likec4")) {
        return false;
    }
    if name != ".likec4rc" && !name.ends_with(".json") {
        return true;
    }
    let parsed = std::str::from_utf8(bytes)
        .map_err(|_| ())
        .and_then(|t| json::parse(t).map_err(|_| ()));
    match parsed {
        Ok(Value::Obj(fields)) => fields.iter().any(|(k, _)| !SAFE_KEYS.contains(&k.as_str())),
        _ => true,
    }
}

/// True if the owner can execute the file (unix). Git records only this bit.
fn is_exec(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o100 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

/// The path of the script of `[system] command` for a read at a commit: the
/// value with no leading `./`. `None`: a path that a commit cannot hold.
fn script_at_base(command: &str) -> Option<String> {
    let mut path = command;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    let bad = path.starts_with('/')
        || path
            .split('/')
            .any(|s| s == ".." || s.is_empty() || s == ".");
    (!bad).then(|| path.to_string())
}

/// The first of the 5 items that differs from the commit `commit`, in the order
/// of rule 3 of the change `system-check-base`, or `None` if all are equal. The
/// error is a failure of git: a reader treats it as a difference.
fn base_difference(
    repo: &Repo,
    config: &Config,
    commit: &str,
    export: &[u8],
) -> Result<Option<&'static str>, String> {
    let sys = config.system.clone().unwrap_or_default();
    let stamp_rel = format!("{}.stamp", sys.export);
    let script = sys.command.as_deref().filter(|c| c.contains('/'));
    let script_base = script.and_then(script_at_base);
    // The files of the model in the commit, and the mode of the script.
    let mut paths = vec![sys.model.clone()];
    paths.extend(script_base.clone());
    let (prefix, mut files, mut linked, mut exec) =
        (format!("{}/", sys.model), vec![], false, None);
    for (mode, path, oid, submodule) in repo.git.ls_tree_modes(commit, &paths)? {
        let plain = !submodule && (mode == "100644" || mode == "100755");
        if script_base.as_deref() == Some(path.as_str()) {
            exec = plain.then_some(mode == "100755");
        }
        if path.starts_with(&prefix) {
            linked |= !plain;
            files.push((path, oid));
        }
    }
    files.sort();
    let mut now_files = Vec::new();
    let walked = disk_files(&repo.root, &sys.model, &mut now_files).is_some();
    now_files.sort();
    // The paths come first: a difference there needs no read of the blobs.
    let same_paths =
        files.len() == now_files.len() && files.iter().zip(&now_files).all(|(a, b)| a.0 == b.0);
    // LikeC4 takes a name after the last `/` or `\`, so such a path hides a configuration.
    let slashed =
        files.iter().any(|f| f.0.contains('\\')) || now_files.iter().any(|f| f.0.contains('\\'));
    if linked || slashed || !walked || !same_paths || now_files.iter().any(|(p, b)| needs_run(p, b))
    {
        return Ok(Some("a file of the model"));
    }
    let at = |path: &str| (commit.to_string(), path.to_string());
    let mut specs = vec![at(&sys.export), at(&stamp_rel), at(config::FILE_NAME)];
    specs.extend(script_base.iter().map(|p| at(p)));
    let got = repo.git.read_at(&specs)?;
    // The blobs are read by id: a read by path looks the path up in a large folder again and again.
    let ids: Vec<String> = files.iter().map(|f| f.1.clone()).collect();
    let blobs = repo.git.read_blobs(&ids)?;
    for ((path, oid), (_, now)) in files.iter().zip(&now_files) {
        let Some(then) = blobs.get(oid) else {
            return Err(format!("cannot read `{path}` at `{commit}`"));
        };
        if then != now || needs_run(path, then) {
            return Ok(Some("a file of the model"));
        }
    }
    // The export of LikeC4 has the absolute path of the folder in a `file://` text.
    if got[0].as_deref() != Some(export) || export.windows(7).any(|w| w == b"file://") {
        return Ok(Some("the export"));
    }
    let now = read_file(&repo.root, &stamp_rel).ok().flatten();
    if now.is_none() || got[1] != now {
        return Ok(Some("the stamp"));
    }
    let then = got[2]
        .as_ref()
        .map(|b| String::from_utf8_lossy(b).into_owned());
    let same_table = then
        .and_then(|t| Config::parse(&t).ok())
        .is_some_and(|c| c.system == config.system);
    if !same_table {
        return Ok(Some("the table `[system]`"));
    }
    if let Some(command) = script {
        let now = read_file(&repo.root, command).ok().flatten();
        let mode = Some(is_exec(&repo.root.join(command)));
        if now.is_none() || script_base.is_none() || got.get(3) != Some(&now) || exec != mode {
            return Ok(Some("the script"));
        }
    }
    Ok(None)
}

/// Does the steps of `system build --check` (rules 5 and 6 of the change
/// `system-tracked`). It changes no file of the tree: its one temporary file
/// is removed at each end. With `base`, it skips LikeC4 if the 5 items equal
/// those of that commit (the change `system-check-base`).
pub fn check(repo: &Repo, config: &Config, base: Option<&str>) -> Result<Checked, Fatal> {
    let sys = config.system.clone().unwrap_or_default();
    let version = pinned_version(&sys, "system build --check")?;
    let mut out = Checked {
        export: sys.export.clone(),
        likec4: version.clone(),
        elements: None,
        relations: None,
        difference: None,
        base: base.map(str::to_string),
        skipped: false,
    };
    let (loaded, old) = load_with_bytes(repo, config).map_err(Fatal::Io)?;
    match loaded {
        Export::Fresh(m) => {
            out.elements = Some(m.elements.len());
            out.relations = Some(m.relations.len());
        }
        Export::Stale(why) => {
            out.difference = Some(why);
            return Ok(out);
        }
        Export::Unreadable(path, why) => {
            out.difference = Some(format!("`{path}` is unreadable: {why}; {BUILD}"));
            return Ok(out);
        }
    }
    let stamp_rel = format!("{}.stamp", sys.export);
    let paths = [sys.export.as_str(), stamp_rel.as_str(), sys.model.as_str()];
    crate::mv::refuse_links(repo, "system build --check", paths)?;
    if let Some(rev) = base {
        let why = match repo.git.commit(rev) {
            None => Some(format!("spec-dna cannot resolve `{rev}` to a commit")),
            Some(commit) => match base_difference(repo, config, &commit, &old) {
                Ok(None) => None,
                Ok(Some(item)) => Some(format!("{item} differs from `{rev}`")),
                Err(e) => Some(format!("git cannot read `{rev}`: {e}")),
            },
        };
        out.skipped = why.is_none();
        if let Some(why) = why {
            eprintln!("spec-dna: note: system build --check: {why}; it runs LikeC4");
        } else {
            return Ok(out);
        }
    }
    let full = repo.root.join(&sys.export);
    let dir = full.parent().unwrap_or(&repo.root);
    // A folder that is not writable stops the command before LikeC4 starts.
    let tmp = temp_export(dir);
    std::fs::write(&tmp, b"")
        .and_then(|()| std::fs::remove_file(&tmp))
        .map_err(|e| {
            Fatal::Io(format!(
                "cannot write in the folder of `{}`: {e}",
                sys.export
            ))
        })?;
    let fresh = run_export(repo, &sys, &version, dir)?;
    let (old, fresh) = (parse_export(&old)?, parse_export(&fresh)?);
    out.difference = difference(&old, &fresh);
    Ok(out)
}

/// A value for a message: 1 line, at most 80 characters.
fn line(s: &str) -> String {
    let cut = s.chars().take(80);
    cut.map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Obj(x), Value::Obj(y)) => {
            let sorted = |o: &[(String, Value)]| {
                let mut v: Vec<(String, Value)> = o.to_vec();
                v.sort_by(|p, q| p.0.cmp(&q.0));
                v
            };
            let (x, y) = (sorted(x), sorted(y));
            x.len() == y.len()
                && x.iter()
                    .zip(&y)
                    .all(|(p, q)| p.0 == q.0 && same(&p.1, &q.1))
        }
        (Value::Arr(x), Value::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        _ => a == b,
    }
}

/// The first difference of the parts that spec-dna reads (rule 6), or `None`.
/// `old` is the export on the disk, and `new` is the run of LikeC4.
fn difference(old: &Value, new: &Value) -> Option<String> {
    let map = |v: &Value| -> BTreeMap<String, Value> { elements_of(v).iter().cloned().collect() };
    let (a, b) = (map(old), map(new));
    let only = a
        .keys()
        .chain(b.keys())
        .filter(|k| a.contains_key(*k) != b.contains_key(*k));
    let build = "run `spec-dna system build`";
    if let Some(id) = only.min() {
        let at = if a.contains_key(id) {
            "the export on disk"
        } else {
            "the run of LikeC4"
        };
        return Some(format!(
            "the element `{}` is only in {at}; {build}",
            line(id)
        ));
    }
    for (id, x) in &a {
        if same(x, &b[id]) {
            continue;
        }
        let field = |v: &Value, k: &str| match v {
            Value::Obj(o) => o.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()),
            _ => None,
        };
        let keys = |v: &Value| match v {
            Value::Obj(o) => o.iter().map(|(n, _)| n.clone()).collect(),
            _ => Vec::new(),
        };
        let mut names: Vec<String> = keys(x).into_iter().chain(keys(&b[id])).collect();
        names.sort();
        let name = names
            .into_iter()
            .find(|k| match (field(x, k), field(&b[id], k)) {
                (Some(p), Some(q)) => !same(&p, &q),
                (p, q) => p.is_some() != q.is_some(),
            });
        let name = name.unwrap_or_else(|| "(value)".to_string());
        return Some(format!(
            "the element `{}` has another value of the field `{}` in the export on disk and in the run of LikeC4; {build}",
            line(id),
            line(&name)
        ));
    }
    let (ra, rb) = (
        relations_of(old.get("relations")),
        relations_of(new.get("relations")),
    );
    if ra.len() != rb.len() {
        return Some(format!(
            "the export on disk has {} relations, and the run of LikeC4 gives {}; {build}",
            ra.len(),
            rb.len()
        ));
    }
    let show = |r: &(String, String, String)| {
        format!("`{} -> {}` titled `{}`", line(&r.0), line(&r.1), line(&r.2))
    };
    let at = ra.iter().zip(&rb).position(|(x, y)| x != y)?;
    Some(format!(
        "the relation {} (in sorted order) is {} in the export on disk and {} in the run of LikeC4; {build}",
        at + 1,
        show(&ra[at]),
        show(&rb[at])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn rule_11_the_model_gives_the_relations_and_the_owner_of_a_path() {
        let json = r#"{"elements":{
            "a":{"id":"a","kind":"k","metadata":{"paths":["src/**"]}},
            "a.b":{"id":"a.b","kind":"k","metadata":{"paths":"src/b"}},
            "a.c":{"id":"a.c","kind":"k","metadata":{"paths":["src/b/**",7,"src/c","","/x"]}}},
            "relations":{"r2":{"source":{"model":"a.c"},"target":{"model":"a.b"},"title":"uses"},
            "r1":{"source":{"model":"a.b"},"target":{"model":"a"}},"r3":{"source":{"model":"a"}}}}"#;
        let m = parse_model(json.as_bytes()).unwrap();
        let rel = |a: &str, b: &str, t: &str| (a.to_string(), b.to_string(), t.to_string());
        assert_eq!(
            m.relations,
            [rel("a.b", "a", ""), rel("a.c", "a.b", "uses")]
        );
        // The deepest id owns the path. `a.b` and `a.c` tie at depth 1: the first id.
        let owner = |p: &str| m.owner(p);
        let got = [
            owner("src/c"),
            owner("src/x.rs"),
            owner("src/b/x.rs"),
            owner("x"),
            owner(""),
        ];
        assert_eq!(got, [Some("a.c"), Some("a"), Some("a.b"), None, None]);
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
