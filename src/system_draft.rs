//! `adopt --system` (ADR 0064): the candidates of the system model and the draft of its
//! LikeC4 source. It reads the files that git lists, and writes only `<model>/model.c4`.

use crate::config::Config;
use crate::json::{self, Obj, Value};
use crate::repo::{Fatal, Repo};
use std::collections::{BTreeMap, BTreeSet};

const MANIFESTS: &str = "package.json Cargo.toml go.mod pyproject.toml pom.xml build.gradle build.gradle.kts composer.json Gemfile Dockerfile";
const COMPOSE: &str = "compose.yaml compose.yml docker-compose.yaml docker-compose.yml";
/// The lower case words that LikeC4 1.62.0 refuses as an id: its keywords, and the names
/// `this it self super likec4lib global` of its validator. The gated test keeps it true.
const RESERVED: &str = "and border color description dynamic exclude extend extends false from global head icon icons import include is it kind likec4lib line link metadata multiple not notation notes of opacity or order padding predicate rank rgb rgba self shape size sizing specification style summary super tag tail technology this title true variant view views where with";
const HEAD: &str = "// Draft of the system model. `spec-dna adopt --system` wrote it.\n// A person must edit it: check each title, each path and each description.\n// The draft draws no relation. Comments in the model list what the command found.\n\nspecification {\n    element system\n    element container\n}\n\nmodel {\n";

/// A container. `dir` is `None` for a service that has an image and no build.
#[derive(Default)]
struct Cand {
    id: String,
    title: String,
    dir: Option<String>,
    image: Option<String>,
    sources: BTreeSet<String>,
}

#[derive(Default)]
struct Service {
    name: String,
    build: Option<String>,
    image: Option<String>,
    deps: Vec<String>,
}

/// A directory that a path of the model can name: no quote, glob or control character.
fn sane(dir: &str) -> bool {
    dir.split('/').all(|p| !matches!(p, "" | "." | ".."))
        && !dir.contains(|c: char| c.is_control() || "'\"\\*?[]{}!".contains(c))
}

/// The directory of a build context, or `None` for a form that is not read.
fn context(text: &str) -> Option<String> {
    let d = text.trim_start_matches("./").trim_end_matches('/');
    (!text.contains([':', '$', '*', '&']) && sane(d)).then(|| d.to_string())
}

fn unquote(v: &str) -> &str {
    v.trim().trim_matches(['"', '\''])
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
    // The lines at the first indent below the line `i`. A list can have the indent of its key.
    let kids = |i: usize| -> Vec<usize> {
        let below =
            |l: &(usize, &str)| l.0 > lines[i].0 || (l.0 == lines[i].0 && l.1.starts_with("- "));
        let first = lines.get(i + 1).map(|l| l.0);
        (i + 1..)
            .zip(&lines[i + 1..])
            .take_while(|(_, l)| below(l))
            .filter(|(_, l)| Some(l.0) == first)
            .map(|(j, _)| j)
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
        if props.iter().any(|&p| ["<<", "extends"].contains(&kv(p).0)) {
            continue;
        }
        for p in props {
            let (key, v) = kv(p);
            match key {
                "image"
                    if !["", "null", "~"].contains(&v)
                        && !v.starts_with(['*', '&', '|', '>', '{', '[', '!']) =>
                {
                    svc.image = Some(v.chars().filter(|c| !c.is_control()).collect());
                }
                "build" => {
                    let ctx = kids(p).into_iter().map(kv).find(|k| k.0 == "context");
                    let text = Some(v).filter(|v| !v.is_empty()).or(ctx.map(|k| k.1));
                    svc.build = Some(text.unwrap_or("").to_string());
                }
                "depends_on" => {
                    let item = |c: usize| lines[c].1.strip_prefix("- ").map_or(kv(c).0, unquote);
                    let flow = v.trim_matches(['[', ']']).split(',');
                    let items = flow.chain(kids(p).into_iter().map(item));
                    svc.deps = items.map(|d| unquote(d).to_string()).collect();
                }
                _ => {}
            }
        }
        out.push(svc);
    }
    out
}

fn cargo_paths(text: &str) -> Vec<String> {
    let (mut on, mut out) = (false, Vec::new());
    for t in text
        .lines()
        .map(|t| t.split('#').next().unwrap_or("").trim())
    {
        if t.starts_with('[') {
            on = t.contains("dependencies");
        } else if on {
            let values = t.split(['{', ',']).filter_map(|s| {
                s.trim()
                    .strip_prefix("path")?
                    .trim_start()
                    .strip_prefix('=')
            });
            out.extend(values.map(|v| unquote(v.trim_end_matches('}')).to_string()));
        }
    }
    out
}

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

fn make_id(name: &str) -> String {
    let flat = name
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    let id = flat.split_whitespace().collect::<Vec<_>>().join("_");
    let id = match id.chars().next() {
        Some(c) if c.is_ascii_digit() => format!("app_{id}"),
        Some(_) => id,
        None => "app".to_string(),
    };
    let reserved = RESERVED.split(' ').any(|w| w == id);
    id + if reserved { "_" } else { "" }
}

fn quote(s: &str) -> String {
    let body = s
        .replace(|c: char| c.is_control(), "")
        .replace('\\', "\\\\");
    format!("'{}'", body.replace('\'', "\\'"))
}

type Rel = (String, String, String);

fn find(
    files: &[String],
    read: &dyn Fn(&str) -> Option<String>,
) -> (Vec<Cand>, BTreeSet<Rel>, Vec<String>) {
    let mut dirs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in files {
        let (d, n) = f.rsplit_once('/').unwrap_or(("", f));
        if MANIFESTS.split(' ').any(|m| m == n) && sane(d) {
            dirs.entry(d.to_string()).or_default().insert(f.clone());
        }
    }
    let mut services = Vec::new();
    for file in COMPOSE.split(' ').filter(|c| files.iter().any(|f| f == c)) {
        for s in compose(&read(file).unwrap_or_default()) {
            services.push((file, s));
        }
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
        if let (None, Some(image)) = (&s.build, &s.image)
            && !cands.iter().any(|c| c.dir.is_none() && c.title == s.name)
        {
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
        let mut n = 1;
        while !used.insert(c.id.clone()) {
            n += 1;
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
    let pkg = |i: usize| {
        let (path, text) = manifest(i, "package.json")?;
        Some((path, json::parse(&text).ok()?))
    };
    let names: BTreeMap<String, usize> = (0..cands.len())
        .filter_map(|i| Some((pkg(i)?.1.get("name").as_str()?.to_string(), i)))
        .collect();
    for (i, c) in cands.iter().enumerate() {
        for (path, v) in pkg(i).into_iter() {
            for key in ["dependencies", "devDependencies"] {
                if let Value::Obj(deps) = v.get(key) {
                    for (d, _) in deps {
                        add(i, names.get(d).copied(), format!("dependency in {path}"));
                    }
                }
            }
        }
        for (path, text) in manifest(i, "Cargo.toml").into_iter() {
            for p in cargo_paths(&text) {
                let dir = join(c.dir.as_deref().unwrap_or(""), &p);
                add(
                    i,
                    dir.and_then(|d| at(&d)),
                    format!("path dependency in {path}"),
                );
            }
        }
    }
    (cands, rels, nested)
}

fn draft(repo: &Repo, files: &[String]) -> (String, String) {
    let (cands, rels, nested) = find(files, &|p| std::fs::read_to_string(repo.root.join(p)).ok());
    let folder = repo
        .root
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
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
    t += if empty { "" } else { "    }\n" };
    if !rels.is_empty() {
        t += "\n    // Relations that the command found. Remove the `//` of a line that is true:\n";
        rels.iter()
            .for_each(|(f, to, why)| t += &format!("    // {sys}.{f} -> {sys}.{to} '{why}'\n"));
    }
    t += "}\n";
    if !nested.is_empty() {
        t += "\n// Directories inside another candidate. The element of the outer directory owns them:\n";
        nested.iter().for_each(|n| t += &format!("// {n}\n"));
    }
    t += &format!(
        "\nviews {{\n    view index {{\n        include *\n    }}\n    view containers of {sys} {{\n        include *\n    }}\n}}\n"
    );
    let list = cands.iter().map(|c| {
        let sources = c.sources.iter().cloned().collect::<Vec<_>>();
        let o = Obj::new()
            .str("id", &c.id)
            .opt_str("path", c.dir.as_deref());
        o.strs("sources", &sources).end()
    });
    (t, json::array(list))
}

pub fn run(repo: &Repo, cfg: &Config, write: bool, json: bool) -> Result<u8, Fatal> {
    let model = cfg.system.as_ref().map_or("docs/system", |s| &s.model[..]);
    let ls = |specs: &[String]| repo.git.list_worktree(specs).map_err(Fatal::Io);
    let present =
        |p: &String| std::fs::symlink_metadata(repo.root.join(p)).is_ok_and(|m| m.is_file());
    let files: Vec<String> = ls(&[])?.into_iter().filter(present).collect();
    let (text, candidates) = draft(repo, &files);
    let target = format!("{model}/model.c4");
    if write {
        if model == ".git" || model.starts_with(".git/") {
            return Err(Fatal::Config(format!(
                "`system.model`: `{model}` is inside `.git`"
            )));
        }
        crate::mv::refuse_links(repo, "adopt --system", [target.as_str()])?;
        let listed = ls(&[format!(":(literal){model}")])?;
        let is_source = |p: &&String| (p.ends_with(".c4") || p.ends_with(".likec4")) && present(p);
        let source = listed.iter().find(is_source).cloned();
        let taken = std::fs::symlink_metadata(repo.root.join(&target)).is_ok();
        if let Some(p) = source.or(taken.then(|| target.clone())) {
            return Err(Fatal::Refused(format!(
                "`{p}` exists, so `adopt --system --write` writes no file and replaces none"
            )));
        }
        crate::mv::write_checked(repo, "adopt --system", &target, &text)?;
    }
    if json {
        let o = Obj::new().str("model", model).str("draft", &text);
        println!(
            "{}",
            o.bool("written", write)
                .raw("candidates", &candidates)
                .end()
        );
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
