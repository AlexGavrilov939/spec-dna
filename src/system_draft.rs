//! `adopt --system` (ADR 0064): the candidates of the system model and the draft
//! of its LikeC4 source. It reads the files that git tracks or does not ignore,
//! and it changes no file except `<model>/model.c4` with `--write`.

use crate::config::Config;
use crate::json::{self, Obj, Value};
use crate::repo::{Fatal, Repo};
use std::collections::{BTreeMap, BTreeSet};

const MANIFESTS: &str = "package.json Cargo.toml go.mod pyproject.toml pom.xml build.gradle build.gradle.kts composer.json Gemfile Dockerfile";
const COMPOSE: &str = "compose.yaml compose.yml docker-compose.yaml docker-compose.yml";
/// The words that LikeC4 1.62.0 refuses as an id: the result of `likec4 validate` on each
/// word of its grammar. An id has lower case letters only, so a word with a capital is no entry.
const RESERVED: &str = "and border color description dynamic exclude extend extends false from global head icon icons import include is it kind likec4lib line link metadata multiple not notation notes of opacity or order padding predicate rank rgb rgba shape size sizing specification style summary tag tail technology this title true variant view views where with";
const HEAD: &str = "// Draft of the system model. `spec-dna adopt --system` wrote it.\n// A person must edit it: check each title, each path and each description.\n// The draft draws no relation. Comments after the model list what the command found.\n\nspecification {\n    element system\n    element container\n}\n\nmodel {\n";

fn listed(words: &str, word: &str) -> bool {
    words.split(' ').any(|w| w == word)
}

/// One element of kind `container`. `dir` is `None` for a service that has an image
/// and no build.
#[derive(Default)]
struct Cand {
    id: String,
    title: String,
    dir: Option<String>,
    image: Option<String>,
    sources: BTreeSet<String>,
}

/// A service of a compose file. `build` is the text of `build` or of its `context`.
#[derive(Default)]
struct Service {
    name: String,
    build: Option<String>,
    image: Option<String>,
    deps: Vec<String>,
}

/// A directory that a path of the model can name: no quote, glob character or
/// control character, and no part that is empty, `.` or `..`.
fn sane(dir: &str) -> bool {
    let bad = |c: char| c.is_control() || "'\"\\*?[]{}!".contains(c);
    dir.split('/')
        .all(|p| !p.is_empty() && p != "." && p != "..")
        && !dir.chars().any(bad)
}

/// The directory that a build context names, or `None` for a form that is not read.
fn context(text: &str) -> Option<String> {
    let d = text.trim_start_matches("./").trim_end_matches('/');
    (!text.contains([':', '$', '*', '&']) && sane(d)).then(|| d.to_string())
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    let quotes = ['"', '\''];
    v.strip_prefix(quotes)
        .and_then(|r| r.strip_suffix(quotes))
        .unwrap_or(v)
}

/// The services of a compose file. The reader takes the common forms: `build: <dir>`,
/// `build:` with `context:`, `image:`, and `depends_on` as a list, as a map or as
/// `[a, b]`. A service in a flow map, an anchor and a merge key give nothing.
fn compose(text: &str) -> Vec<Service> {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .map(|l| l.split(" #").next().unwrap_or(l).trim_end())
        .filter(|l| !l.trim_start().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| (l.len() - l.trim_start().len(), l.trim_start()))
        .collect();
    // The lines at the first deeper indent below the line `i`.
    let kids = |i: usize| -> Vec<usize> {
        let end = lines[i + 1..]
            .iter()
            .take_while(|l| l.0 > lines[i].0)
            .count();
        let first = lines.get(i + 1).map(|l| l.0);
        (i + 1..i + 1 + end)
            .filter(|&j| Some(lines[j].0) == first)
            .collect()
    };
    let kv = |j: usize| {
        let t = lines[j].1;
        t.split_once(':')
            .map_or((t, ""), |(k, v)| (unquote(k), unquote(v)))
    };
    let Some(root) = lines.iter().position(|l| *l == (0, "services:")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for s in kids(root) {
        let (name, rest) = kv(s);
        let simple = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        if !rest.is_empty() || name.is_empty() || !name.chars().all(simple) {
            continue;
        }
        let mut svc = Service {
            name: name.to_string(),
            ..Service::default()
        };
        let props = kids(s);
        // A merge key or `extends` can bring a build or an image that the reader does not see.
        if props.iter().any(|&p| ["<<", "extends"].contains(&kv(p).0)) {
            continue;
        }
        for p in props {
            let (key, v) = kv(p);
            match key {
                "image" if !v.starts_with(['*', '&', '|', '>', '{', '[', '!']) => {
                    svc.image = Some(v.chars().filter(|c| !c.is_control()).collect());
                }
                "build" if v.is_empty() => {
                    let ctx = kids(p).into_iter().map(kv).find(|k| k.0 == "context");
                    svc.build = Some(ctx.map_or("", |k| k.1).to_string());
                }
                "build" => svc.build = Some(v.to_string()),
                "depends_on" if v.is_empty() => {
                    let item = |c: usize| lines[c].1.strip_prefix("- ").map_or(kv(c).0, unquote);
                    // The items of a list can have the indent of the key.
                    let same =
                        |&j: &usize| lines[j].0 == lines[p].0 && lines[j].1.starts_with("- ");
                    let mut list = kids(p);
                    list.extend((p + 1..lines.len()).take_while(|j| same(j)));
                    svc.deps = list.into_iter().map(|c| item(c).to_string()).collect();
                }
                "depends_on" => {
                    let list = v.trim_matches(['[', ']']).split(',');
                    svc.deps = list.map(|d| unquote(d).to_string()).collect();
                }
                _ => {}
            }
        }
        out.push(svc);
    }
    out
}

/// The values of `path = "<dir>"` in the tables of dependencies of a `Cargo.toml`.
fn cargo_paths(text: &str) -> Vec<String> {
    let (mut on, mut out) = (false, Vec::new());
    for t in text.lines().map(str::trim).filter(|t| !t.starts_with('#')) {
        if t.starts_with('[') {
            on = t.contains("dependencies");
            continue;
        }
        let values = t.split(['{', ',']).filter_map(|s| {
            let rest = s.trim().strip_prefix("path")?;
            rest.trim_start().strip_prefix('=')
        });
        out.extend(
            values
                .filter(|_| on)
                .map(|v| unquote(v.trim().trim_end_matches('}')).to_string()),
        );
    }
    out
}

/// The directory `rel` from the directory `base`, or `None` if it leaves the repository.
fn join(base: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').collect();
    for p in rel.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if p == ".." {
            parts.pop()?;
        } else {
            parts.push(p);
        }
    }
    Some(parts.join("/"))
}

/// The id of an element: lower case ASCII letters, digits and `_`, a letter first,
/// and not a reserved word.
fn make_id(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.ends_with('_') {
            id.push('_');
        }
    }
    let id = id.trim_matches('_');
    let mut id = match id.chars().next() {
        Some(c) if c.is_ascii_lowercase() => id.to_string(),
        Some(_) => format!("app_{id}"),
        None => "app".to_string(),
    };
    if listed(RESERVED, &id) {
        id.push('_');
    }
    id
}

/// A string of LikeC4 in single quotes.
fn quote(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars().filter(|c| !c.is_control()) {
        out.extend((c == '\'' || c == '\\').then_some('\\'));
        out.push(c);
    }
    out + "'"
}

/// A relation to confirm: the id of the source, the id of the target and the reason.
type Rel = (String, String, String);

/// The candidates, the relations to confirm and the directories inside another
/// candidate. `files` are the paths of the listing, and `read` gives a text.
fn find(
    files: &[String],
    read: &dyn Fn(&str) -> Option<String>,
) -> (Vec<Cand>, BTreeSet<Rel>, Vec<String>) {
    let mut dirs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in files {
        if let Some((d, _)) = f
            .rsplit_once('/')
            .filter(|(d, n)| listed(MANIFESTS, n) && sane(d))
        {
            dirs.entry(d.to_string()).or_default().insert(f.clone());
        }
    }
    let mut services = Vec::new();
    for file in COMPOSE.split(' ').filter(|c| files.iter().any(|f| f == c)) {
        services.extend(
            compose(&read(file).unwrap_or_default())
                .into_iter()
                .map(|s| (file, s)),
        );
    }
    for (file, s) in &services {
        let under = |d: &String| files.iter().any(|f| f.starts_with(&format!("{d}/")));
        if let Some(d) = s.build.as_deref().and_then(context).filter(under) {
            dirs.entry(d).or_default().insert(file.to_string());
        }
    }
    // The element of a directory is its outermost candidate.
    let owner = |d: &str| {
        dirs.keys()
            .filter(|o| d.starts_with(&format!("{o}/")))
            .min_by_key(|o| o.len())
    };
    let (mut cands, mut nested) = (Vec::new(), Vec::new());
    for (d, sources) in &dirs {
        match owner(d) {
            Some(o) => nested.push(format!("{d} is inside {o}")),
            None => cands.push(Cand {
                title: d.rsplit('/').next().unwrap_or(d).to_string(),
                dir: Some(d.clone()),
                sources: sources.clone(),
                ..Cand::default()
            }),
        }
    }
    services.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    for (file, s) in &services {
        let (None, Some(image)) = (&s.build, &s.image) else {
            continue;
        };
        if !cands.iter().any(|c| c.dir.is_none() && c.title == s.name) {
            cands.push(Cand {
                title: s.name.clone(),
                image: Some(image.clone()),
                sources: BTreeSet::from([file.to_string()]),
                ..Cand::default()
            });
        }
    }
    let mut used = BTreeSet::new();
    for c in &mut cands {
        let base = make_id(&c.title);
        c.id = base.clone();
        for n in 2.. {
            if used.insert(c.id.clone()) {
                break;
            }
            c.id = format!("{base}_{n}");
        }
    }
    let at = |d: &str| cands.iter().position(|c| c.dir.as_deref() == Some(d));
    let element = |s: &Service| match &s.build {
        Some(b) => context(b).and_then(|d| at(owner(&d).unwrap_or(&d))),
        None => cands
            .iter()
            .position(|c| c.dir.is_none() && c.title == s.name),
    };
    let mut rels = BTreeSet::new();
    let mut add = |from: usize, to: Option<usize>, what: String| {
        if let Some(to) = to.filter(|t| *t != from) {
            rels.insert((cands[from].id.clone(), cands[to].id.clone(), what));
        }
    };
    for (file, s) in &services {
        for dep in &s.deps {
            let to = services
                .iter()
                .find(|(_, o)| o.name == *dep)
                .and_then(|(_, o)| element(o));
            element(s)
                .into_iter()
                .for_each(|from| add(from, to, format!("depends_on in {file}")));
        }
    }
    let manifest = |i: usize, name: &str| -> Option<(String, String)> {
        let path = format!("{}/{name}", cands[i].dir.as_deref()?);
        files
            .contains(&path)
            .then(|| read(&path).map(|t| (path, t)))?
    };
    let packages: Vec<Option<(String, Value)>> = (0..cands.len())
        .map(|i| manifest(i, "package.json").and_then(|(p, t)| Some((p, json::parse(&t).ok()?))))
        .collect();
    let named = packages.iter().enumerate();
    let names: BTreeMap<&str, usize> = named
        .clone()
        .filter_map(|(i, p)| Some((p.as_ref()?.1.get("name").as_str()?, i)))
        .collect();
    for (i, (path, v)) in named.filter_map(|(i, p)| Some((i, p.as_ref()?))) {
        for key in ["dependencies", "devDependencies"] {
            if let Value::Obj(deps) = v.get(key) {
                deps.iter().for_each(|(d, _)| {
                    add(
                        i,
                        names.get(d.as_str()).copied(),
                        format!("dependency in {path}"),
                    )
                });
            }
        }
    }
    for (i, c) in cands.iter().enumerate() {
        let Some((path, text)) = manifest(i, "Cargo.toml") else {
            continue;
        };
        for p in cargo_paths(&text) {
            add(
                i,
                join(c.dir.as_deref().unwrap_or(""), &p).and_then(|d| at(&d)),
                format!("path dependency in {path}"),
            );
        }
    }
    (cands, rels, nested)
}

/// The text of the source, and the list of the candidates as JSON.
fn draft(repo: &Repo, files: &[String]) -> (String, String) {
    let (cands, rels, nested) = find(files, &|p| std::fs::read_to_string(repo.root.join(p)).ok());
    let folder = repo
        .root
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let sys = make_id(&folder);
    let empty = cands.is_empty();
    let mut t = format!(
        "{HEAD}    {sys} = system {}{}",
        quote(&folder),
        if empty { "\n" } else { " {\n" }
    );
    for c in &cands {
        let (id, title) = (&c.id, quote(&c.title));
        t += &match (&c.dir, &c.image) {
            (Some(d), _) => format!(
                "        {id} = container {title} {{\n            metadata {{\n                paths '{d}/**'\n            }}\n        }}\n"
            ),
            (None, image) => format!(
                "        // image: {}\n        {id} = container {title}\n",
                image.as_deref().unwrap_or("")
            ),
        };
    }
    t += if empty { "}\n" } else { "    }\n}\n" };
    if !rels.is_empty() {
        t += "\n// Relations that the command found. Remove the `//` of a line that is true:\n";
        rels.iter()
            .for_each(|(f, to, why)| t += &format!("// {sys}.{f} -> {sys}.{to} '{why}'\n"));
    }
    if !nested.is_empty() {
        t += "\n// Directories inside another candidate. The element of the outer directory owns them:\n";
        nested.iter().for_each(|n| t += &format!("// {n}\n"));
    }
    t += &format!(
        "\nviews {{\n    view index {{\n        include *\n    }}\n    view containers of {sys} {{\n        include *\n    }}\n}}\n"
    );
    let sources = |c: &Cand| c.sources.iter().cloned().collect::<Vec<_>>();
    let list = cands.iter().map(|c| {
        Obj::new()
            .str("id", &c.id)
            .opt_str("path", c.dir.as_deref())
            .strs("sources", &sources(c))
            .end()
    });
    (t, json::array(list))
}

/// `adopt --system [--write] [--json]`.
pub fn run(repo: &Repo, cfg: &Config, write: bool, json: bool) -> Result<u8, Fatal> {
    let model = cfg
        .system
        .as_ref()
        .map_or("docs/system", |s| s.model.as_str());
    let ls = |specs: &[String]| repo.git.list_worktree(specs).map_err(Fatal::Io);
    // A file that is deleted or is a link is no file of the tree.
    let present =
        |p: &String| std::fs::symlink_metadata(repo.root.join(p)).is_ok_and(|m| m.is_file());
    let files: Vec<String> = ls(&[])?.into_iter().filter(present).collect();
    let (text, candidates) = draft(repo, &files);
    let target = format!("{model}/model.c4");
    if write {
        crate::mv::refuse_links(repo, "adopt --system", [target.as_str()])?;
        let source = ls(&[format!(":(literal){model}")])?;
        let source = source
            .into_iter()
            .find(|p| (p.ends_with(".c4") || p.ends_with(".likec4")) && present(p));
        let taken = std::fs::symlink_metadata(repo.root.join(&target)).is_ok();
        if let Some(p) = source.or(taken.then(|| target.clone())) {
            return Err(Fatal::Refused(format!(
                "`{p}` exists, so `adopt --system --write` writes no file and replaces none"
            )));
        }
        crate::mv::write_checked(repo, "adopt --system", &target, &text)?;
    }
    if json {
        let o = Obj::new()
            .str("model", model)
            .str("draft", &text)
            .bool("written", write);
        println!("{}", o.raw("candidates", &candidates).end());
    } else {
        print!("{text}");
    }
    if write {
        eprintln!(
            "spec-dna: wrote {target}. Edit it. If spec-dna.toml has no [system] likec4, add\nthese lines in a change with no other file:\n[system]\nlikec4 = \"1.62.0\"\nThen run `spec-dna system build`."
        );
    }
    Ok(0)
}
