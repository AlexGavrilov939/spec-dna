//! `adopt --system` (ADR 0064): the candidates of the system model and the draft of its
//! LikeC4 source. It reads the files that git lists, and writes only `<model>/model.c4`.

use crate::config::Config;
use crate::json::{self, Obj, Value};
use crate::repo::{Fatal, Repo};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const MANIFESTS: &str = "package.json Cargo.toml go.mod pyproject.toml pom.xml build.gradle build.gradle.kts composer.json Gemfile Dockerfile";
const COMPOSE: &str = "compose.yaml compose.yml docker-compose.yaml docker-compose.yml";
/// The lower case words that LikeC4 1.62.0 refuses as an id: its keywords, and the names
/// `this it self super likec4lib global` of its validator. The gated test keeps it true.
const RESERVED: &str = "and border color description dynamic exclude extend extends false from global head icon icons import include is it kind likec4lib line link metadata multiple not notation notes of opacity or order padding predicate rank rgb rgba self shape size sizing specification style summary super tag tail technology this title true variant view views where with";
const HEAD: &str = "// Draft of the system model. `spec-dna adopt --system` wrote it.\n// A person must edit it: check each title, each path and each description.\n// The draft draws no relation. Comments in the model list what the command found.\n\nspecification {\n    element system\n    element container\n}\n\nmodel {\n";

/// A container. `dir` is `None` for a service that has an image and no build, and for a
/// root service (`root`).
#[derive(Default)]
struct Cand {
    id: String,
    title: String,
    dir: Option<String>,
    image: Option<String>,
    /// True for a service whose build context is the root of the repository.
    root: bool,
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

/// True for the build context `.` or `./`: the root of the repository.
fn is_root(text: &str) -> bool {
    matches!(text, "." | "./")
}

fn unquote(v: &str) -> &str {
    v.trim().trim_matches(['"', '\''])
}

/// The keys of a mapping that the draft reads. `None`: the mapping has no such key.
#[derive(Clone, Default)]
struct Keys {
    build: Option<String>,
    /// `Some(None)`: the key is there, and its value is not read.
    image: Option<Option<String>>,
    deps: Option<Vec<String>>,
}

/// The lines of a compose file, and the lines that an alias can name.
struct Reader<'a> {
    lines: Vec<(usize, &'a str)>,
    /// For each name: the line of each `key: &name` that has a block mapping below it, in the
    /// order of the file, and the count of the lines of that mapping.
    anchors: HashMap<&'a str, Vec<(usize, usize)>>,
    /// The lines in the lists of `anchors`.
    anchored: HashSet<usize>,
    /// The keys of an anchor mapping read at a level, with the lines that its merges counted.
    read: RefCell<HashMap<(usize, usize), (Keys, usize)>>,
}

/// A merge goes through at most 4 anchors.
const MERGE_DEPTH: usize = 4;
/// The work for 1 service: the count of lines of anchor mappings that the reader reads.
const MERGE_LINES: usize = 10_000;

/// The name of an anchor or an alias: the text after the mark up to a space, a comma or one of
/// `[]{}`.
fn anchor_name(text: &str, mark: char) -> Option<&str> {
    let name = text.trim().strip_prefix(mark)?;
    (!name.is_empty() && !name.contains([' ', ',', '[', ']', '{', '}'])).then_some(name)
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        let lines = text
            .lines()
            .map(|l| l.split(" #").next().unwrap_or(l).trim_end())
            .filter(|l| !l.trim_start().is_empty() && !l.trim_start().starts_with('#'))
            .map(|l| (l.len() - l.trim_start().len(), l.trim_start()))
            .collect();
        let mut r = Reader {
            lines,
            anchors: HashMap::new(),
            anchored: HashSet::new(),
            read: RefCell::default(),
        };
        for i in 0..r.lines.len() {
            let name = r.lines[i]
                .1
                .split_once(':')
                .and_then(|(_, v)| anchor_name(v, '&'));
            // A block mapping: the next line is deeper, and it is no list item.
            let block = r
                .lines
                .get(i + 1)
                .is_some_and(|n| n.0 > r.lines[i].0 && !n.1.starts_with("- "));
            if let (Some(name), true) = (name, block) {
                let lines = r.span(i);
                r.anchors.entry(name).or_default().push((i, lines));
                r.anchored.insert(i);
            }
        }
        r
    }

    /// The count of the lines below the line `i`. A list can have the indent of its key.
    fn span(&self, i: usize) -> usize {
        let (indent, _) = self.lines[i];
        let below = |l: &&(usize, &str)| l.0 > indent || (l.0 == indent && l.1.starts_with("- "));
        self.lines[i + 1..].iter().take_while(below).count()
    }

    /// The lines at the first indent below the line `i`.
    fn kids(&self, i: usize) -> Vec<usize> {
        let first = self.lines.get(i + 1).map(|l| l.0);
        (i + 1..i + 1 + self.span(i))
            .filter(|&j| Some(self.lines[j].0) == first)
            .collect()
    }

    fn kv(&self, j: usize) -> (&'a str, &'a str) {
        let t = self.lines[j].1;
        t.split_once(':')
            .map_or((t, ""), |(k, v)| (unquote(k), unquote(v)))
    }

    /// The keys that the mapping with the lines `props` has of its own.
    fn own(&self, props: &[usize]) -> Keys {
        let mut keys = Keys::default();
        for &p in props {
            let (key, v) = self.kv(p);
            match key {
                "image" => {
                    let read = !["", "null", "~"].contains(&v)
                        && !v.starts_with(['*', '&', '|', '>', '{', '[', '!']);
                    keys.image =
                        Some(read.then(|| v.chars().filter(|c| !c.is_control()).collect()));
                }
                "build" => {
                    let ctx = self
                        .kids(p)
                        .into_iter()
                        .map(|k| self.kv(k))
                        .find(|k| k.0 == "context");
                    let text = Some(v).filter(|v| !v.is_empty()).or(ctx.map(|k| k.1));
                    keys.build = Some(text.unwrap_or("").to_string());
                }
                "depends_on" => {
                    let item = |c: usize| {
                        self.lines[c]
                            .1
                            .strip_prefix("- ")
                            .map_or(self.kv(c).0, unquote)
                    };
                    let flow = v.trim_matches(['[', ']']).split(',');
                    let items = flow.chain(self.kids(p).into_iter().map(item));
                    keys.deps = Some(items.map(|d| unquote(d).to_string()).collect());
                }
                _ => {}
            }
        }
        keys
    }

    /// The names in the value of the merge key on the line `m`: `*a`, `[*a, *b]` or a block
    /// list, one at a time. An item that is no alias gives `None`. The outer `None`: no item.
    fn aliases(&self, m: usize) -> Option<Box<dyn Iterator<Item = Option<&'a str>> + '_>> {
        let v = self.kv(m).1;
        if v.is_empty() {
            let kids = self.kids(m);
            let item = move |k: usize| self.lines[k].1.strip_prefix("- ");
            let items = kids
                .into_iter()
                .map(move |k| item(k).and_then(|i| anchor_name(i, '*')));
            return (self.span(m) > 0).then(|| Box::new(items) as Box<_>);
        }
        let items: Box<dyn Iterator<Item = &'a str>> = match v.strip_prefix('[') {
            Some(f) => Box::new(f.strip_suffix(']').unwrap_or(f).split(',')),
            None => Box::new(std::iter::once(v)),
        };
        Some(Box::new(items.map(|i| anchor_name(i, '*'))))
    }

    /// The keys of the anchor mapping on the line `at`. The reader keeps them, and a second read
    /// counts the same lines as the first.
    fn anchor_keys(&self, at: usize, level: usize, work: &Cell<usize>) -> Option<Keys> {
        if let Some((keys, lines)) = self.read.borrow().get(&(at, level)) {
            work.set(work.get() + lines);
            return (work.get() <= MERGE_LINES).then(|| keys.clone());
        }
        let before = work.get();
        let keys = self.keys(&self.kids(at), level, work)?;
        let lines = work.get() - before;
        self.read
            .borrow_mut()
            .insert((at, level), (keys.clone(), lines));
        Some(keys)
    }

    /// The keys of the mapping with the lines `props`, and the keys of the mappings that its
    /// merge key names as defaults. `None`: the mapping gives nothing (it has `extends`, or its
    /// merge key is not read).
    /// `work` counts the lines of the anchor mappings that the reader reads for 1 service (a
    /// mapping that it meets again counts again): above `MERGE_LINES`, the service gives nothing.
    fn keys(&self, props: &[usize], level: usize, work: &Cell<usize>) -> Option<Keys> {
        let key = |p: &usize, name: &str| self.kv(*p).0 == name;
        if props.iter().any(|p| key(p, "extends")) {
            return None;
        }
        let mut out = self.own(props);
        let merges: Vec<usize> = props.iter().copied().filter(|p| key(p, "<<")).collect();
        match merges[..] {
            [] => {}
            [m] if level < MERGE_DEPTH => {
                // An alias names the last anchor before it.
                for name in self.aliases(m)? {
                    let lines = self.anchors.get(name?)?;
                    let (at, size) = lines[lines.partition_point(|l| l.0 < m).checked_sub(1)?];
                    work.set(work.get() + size);
                    if work.get() > MERGE_LINES {
                        return None;
                    }
                    let base = self.anchor_keys(at, level + 1, work)?;
                    out.build = out.build.or(base.build);
                    out.image = out.image.or(base.image);
                    out.deps = out.deps.or(base.deps);
                }
            }
            _ => return None,
        }
        Some(out)
    }
}

/// The services of a compose file. The reader takes the common forms: `build: <dir>`,
/// `build:` with `context:`, `image:`, and `depends_on` as a list, as a map or as
/// `[a, b]`. A merge key (`<<: *a`, `<<: [*a, *b]` or a block list) gives the keys `build`,
/// `image` and `depends_on` of the anchors as defaults. A service line that has only an anchor
/// (`web: &web`) is a service. A service in a flow map, a service with `extends` and a service
/// with a merge key that the reader cannot follow give nothing.
fn compose(text: &str) -> Vec<Service> {
    let r = Reader::new(text);
    let Some(root) = r.lines.iter().position(|l| *l == (0, "services:")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for s in r.kids(root) {
        let (name, rest) = r.kv(s);
        let simple = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        // A line `web: &web` is a service, and it is the mapping of the anchor `web`.
        let anchored = r.anchored.contains(&s);
        if !(rest.is_empty() || anchored) || name.is_empty() || !name.chars().all(simple) {
            continue;
        }
        if let Some(keys) = r.keys(&r.kids(s), 0, &Cell::new(0)) {
            out.push(Service {
                name: name.to_string(),
                build: keys.build,
                image: keys.image.flatten(),
                deps: keys.deps.unwrap_or_default(),
            });
        }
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
        let root = s.build.as_deref().is_some_and(is_root);
        let image = match (&s.build, &s.image) {
            (None, Some(image)) => Some(image.clone()),
            _ => None,
        };
        if (image.is_some() || root) && !cands.iter().any(|c| c.dir.is_none() && c.title == s.name)
        {
            cands.push(Cand {
                title: s.name.clone(),
                image,
                root,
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
        Some(b) if is_root(b) => cands.iter().position(|c| c.root && c.title == s.name),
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

/// The name of the repository: the last segment of a URL, with no final `/` and no `.git`.
/// The URL can hold a user name and a token, so only this segment leaves the function.
fn repo_name(url: &str) -> Option<String> {
    let url = url.split(['?', '#']).next().unwrap_or("").trim();
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, p)| p),
        None => url.split_once(':').map_or(url, |(_, p)| p),
    };
    let last = path.rsplit(['/', '\\']).find(|s| !s.is_empty())?;
    let name = last.strip_suffix(".git").unwrap_or(last);
    // A name has no user name, token or host, and no text that an id or a title can hold badly.
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    (!matches!(name, "" | "." | "..") && name.chars().all(plain)).then(|| name.to_string())
}

/// The name of the system: the name of the repository in the URL of the remote `origin`, else
/// the folder of the main checkout (a worktree has the folder of its main checkout), else the
/// folder of the root.
fn system_name(repo: &Repo) -> String {
    let main = || {
        let common = repo.git.common_dir()?;
        let dir = (common.file_name()? == ".git").then(|| common.parent())??;
        Some(dir.file_name()?.to_string_lossy().to_string())
    };
    repo.git
        .remote_url("origin")
        .and_then(|url| repo_name(&url))
        .or_else(main)
        .unwrap_or_else(|| {
            let root = repo.root.file_name().unwrap_or_default();
            root.to_string_lossy().to_string()
        })
}

fn draft(repo: &Repo, files: &[String]) -> (String, String) {
    let (cands, rels, nested) = find(files, &|p| std::fs::read_to_string(repo.root.join(p)).ok());
    let folder = system_name(repo);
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
            _ if c.root => format!(
                "        // build context: the root of the repository\n        {id} = container {title}\n"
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
